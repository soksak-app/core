//! The layers of a window ([layers](../../../docs/spec/plugins.md#layers)): `core.layer.place` turns a tab of a content card of the
//! shown space into a layer of that space and on a layer changes only its frame and whether it is shown, `core.layer.show|hide|off`
//! show, hide and end a layer, and `core.layers` lists the layers of the shown space. One model holds a layer: its tab stays in the
//! data of its home card at its place with the mark `layer {frame, shown}`, which the stored layout and `core.grid` carry. The card
//! neither selects nor draws the tab; the surface keeps its id, its view, its session and its origin. A layer without a home, whose card
//! closed or that `core.layout.open` opened, is a tab of the member `layers` of the stored layout of its space, which no card holds, so
//! no tab is in two places.

use serde_json::{Value, json};

use crate::{
    card_commands::{card_data_of, card_node_mut, same_json},
    layout::{
        card_data, groups::GroupTree, state::read_state, tree::is_place, window_sidebars::SIDES,
    },
    shell::Model,
};

/// LAYER_COMMANDS are the commands that [Model::layer_command] runs.
pub const LAYER_COMMANDS: [&str; 5] = [
    "core.layer.place",
    "core.layer.show",
    "core.layer.hide",
    "core.layer.off",
    "core.layer.drag",
];

/// DEFAULT_FRAME is the frame of a layer that a place without `frame` makes.
pub const DEFAULT_FRAME: Frame = Frame {
    x: 80.,
    y: 80.,
    width: 640.,
    height: 420.,
};

/// LEAST is the least width and height of the frame of a layer, the size down to which its head resizes it
/// ([layer head](../../../docs/spec/plugins.md#layer-head)).
pub const LEAST: (f64, f64) = (200., 120.);

/// LayerDrag is the drag of the chip of the head of a layer: its tab, whether a move came after its start, and the card of its drop
/// target with the rectangle of that card in plane points, or none, that rectangle in points of the window, and the last point of the
/// drag in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerDrag {
    pub tab: String,
    pub moved: bool,
    pub card: Option<String>,
    pub preview: Option<crate::layout::outline::Rect>,
    pub target: Option<crate::layout::outline::Rect>,
    pub point: (f64, f64),
}

/// LayerDropDrawing is what the top layer draws for the drag of the chip of a layer, as canvas 9 of Main.dc.html draws it: the drop
/// target over the card under the point in points of the window, or none, and the chip ghost at the point with the title of the chip
/// ([layers](../../../docs/spec/plugins.md#layers)).
#[derive(Clone, Debug, PartialEq)]
pub struct LayerDropDrawing {
    pub target: Option<crate::layout::outline::Rect>,
    pub point: (f64, f64),
    pub title: String,
}

/// Frame is the frame of a layer in points of the content of the window, from its top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    /// read returns the frame of the parameter value `{x, y, width, height}`, and refuses a coordinate that is no finite number and
    /// a size below [LEAST].
    pub fn read(value: &Value) -> Result<Self, String> {
        let refused = || "frame needs finite x and y and a size of at least 200 by 120".to_string();
        let number = |key: &str| {
            value[key]
                .as_f64()
                .filter(|number| number.is_finite())
                .ok_or_else(refused)
        };
        let frame = Self {
            x: number("x")?,
            y: number("y")?,
            width: number("width")?,
            height: number("height")?,
        };
        if frame.width < LEAST.0 || frame.height < LEAST.1 {
            return Err(refused());
        }
        Ok(frame)
    }

    /// value returns the frame as `core.layers` and the answer of a place report it.
    pub fn value(&self) -> Value {
        json!({"x": self.x, "y": self.y, "width": self.width, "height": self.height})
    }
}

/// Layer is a layer of a window as the stored layout of its space holds it: the project and the space that it belongs to, the stored
/// record of its tab, its frame, whether it is shown, and its home, the card that holds its tab, empty for a layer without a home.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub project: String,
    pub space: String,
    pub tab: Value,
    pub frame: Frame,
    pub shown: bool,
    pub home: String,
}

impl Layer {
    /// mark returns the mark of the tab of the layer with frame and shown, `{frame, shown}`.
    pub fn mark(frame: Frame, shown: bool) -> Value {
        json!({"frame": frame.value(), "shown": shown})
    }

    /// id returns the tab id of the layer.
    pub fn id(&self) -> &str {
        // default: checkStoredTab (stored.go:357) does not require a text id, so a tab without one is keyed by the empty id.
        self.tab["id"].as_str().unwrap_or_default()
    }
}

impl Model {
    /// layer_command runs the command command of [LAYER_COMMANDS] with params on the shown space of the plane of the size plane and
    /// returns its answer.
    pub fn layer_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
        drawn: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        let tab = params["tab"]
            .as_str()
            .ok_or_else(|| format!("{command}: the parameter tab is no text"))?;
        match command {
            "core.layer.place" => {
                let shown = match params.get("shown") {
                    None => None,
                    Some(Value::Bool(shown)) => Some(*shown),
                    Some(_) => return Err("invalid params for core.layer.place".to_string()),
                };
                let home = match params.get("home") {
                    None => None,
                    Some(Value::String(home)) => Some(home.as_str()),
                    Some(_) => return Err("invalid params for core.layer.place".to_string()),
                };
                self.place_layer(tab, home, params.get("frame"), shown, plane)
            }
            "core.layer.show" | "core.layer.hide" => {
                let layer = self.shown_layer(tab)?;
                let shown = command == "core.layer.show";
                self.mark_layer(&layer, Some(Layer::mark(layer.frame, shown)))?;
                Ok(json!({"tab": tab, "shown": shown}))
            }
            "core.layer.off" => {
                let layer = self.shown_layer(tab)?;
                if self.modified.contains(tab) {
                    return Err(format!("tab {tab} holds changes that are not saved"));
                }
                // The tab leaves its home card, which stays as it is, also without a tab, as it stood while the layer floated, or the
                // list of the layers without a home.
                self.leave_layer_place(&layer)?;
                self.overlays_open.remove(tab);
                self.directories.remove(tab);
                self.labels.remove(tab);
                self.footers.remove(tab);
                self.tab_errors.remove(tab);
                self.closed_tabs.insert(tab.to_string());
                self.withdraw_tab_notices(tab);
                Ok(json!({"closed": true}))
            }
            "core.layer.drag" => self.drag_layer(tab, params, plane, drawn),
            _ => Err(format!("{command} is no layer command")),
        }
    }

    /// place_layer runs `core.layer.place {tab, home?, frame?, shown?}`: a layer of the shown space takes frame and shown and keeps the
    /// rest, and with another home moves into it as its last tab, and a tab of a content card of the shown space stays at its place in
    /// its card, its home, or joins the content card home as its last tab as `core.layout.move {tab, card: home}` takes it, with the
    /// mark of a layer at frame, or at [DEFAULT_FRAME], shown unless shown is false; the card that keeps or loses the tab selects the tab
    /// that a close would select or draws the empty state, and home keeps its selected tab. Every refusal comes before the tab moves.
    fn place_layer(
        &mut self,
        tab: &str,
        home: Option<&str>,
        frame: Option<&Value>,
        shown: Option<bool>,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        let frame = frame.map(Frame::read).transpose()?;
        if let Ok(layer) = self.shown_layer(tab) {
            // default: an update without a frame keeps the frame of the layer.
            let frame = frame.unwrap_or(layer.frame);
            // default: an update without shown keeps the shown state of the layer.
            let mark = Layer::mark(frame, shown.unwrap_or(layer.shown));
            let home = match home {
                Some(home) => {
                    let tree = self.plane_tree(plane)?;
                    self.layer_home(&tree, home, &layer.home)?
                }
                None => layer.home.clone(),
            };
            if home == layer.home {
                self.mark_layer(&layer, Some(mark))?;
            } else {
                // A layer that moves to another home leaves its former home as the move of a layer does, which keeps that card, or
                // leaves the list of the layers without a home.
                self.leave_layer_place(&layer)?;
                let mut record = layer.tab.clone();
                record["layer"] = mark;
                self.push_home_tab(&home, record)?;
            }
            return Ok(json!({"tab": tab, "frame": frame.value()}));
        }
        let tree = self.plane_tree(plane)?;
        let (card, tab) = self.layout_tab(&tree, tab)?;
        let record = card_data::tabs_of(&card_data_of(&tree, &card))
            .into_iter()
            .find(|held| held["id"] == tab.as_str())
            .ok_or_else(|| format!("card {card} holds no tab {tab}"))?;
        // default: a stored tab may have no plugin (layout/stored.json), and the empty plugin names no loaded plugin.
        let plugin = record["plugin"].as_str().unwrap_or_default();
        if !self.declares_layer(plugin) {
            return Err(format!(
                "plugin {plugin} does not declare the presentation layer"
            ));
        }
        let home = match home {
            Some(home) => self.layer_home(&tree, home, &card)?,
            None => card.clone(),
        };
        // default: a card without a drawn active tab keeps none.
        let mut kept = None;
        if home != card {
            // The tab joins home as core.layout.move {tab, card: home} takes it, and home keeps its selected tab, because the tab
            // becomes a layer before anything draws.
            kept = card_data::active_tab(&card_data_of(&tree, &home))
                .filter(|active| !card_data::is_layer_tab(active))
                .and_then(|active| active["id"].as_str().map(str::to_string));
            self.move_layout_tab(&tab, &json!({"card": home}), plane)?;
        }
        // default: a place without frame puts the layer at DEFAULT_FRAME, and a place without shown makes a shown layer
        // ([layers](../../../docs/spec/plugins.md#layers)).
        let frame = frame.unwrap_or(DEFAULT_FRAME);
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], &home)
            .ok_or_else(|| format!("card {home} is not in the stored layout"))?;
        let data = &mut node["data"];
        if let Some(held) = data["tabs"]
            .as_array_mut()
            .and_then(|tabs| tabs.iter_mut().find(|held| held["id"] == tab.as_str()))
        {
            // default: a layer mark without shown is shown, as a tab opens on a layer.
            held["layer"] = Layer::mark(frame, shown.unwrap_or(true));
        }
        if home != card {
            data["activeId"] = kept.map_or(Value::Null, Value::String);
        }
        card_data::settle_active_tab(data);
        // A layer that is placed stands above the layers placed before it.
        self.layer_turns += 1;
        self.layer_order.insert(tab.clone(), (self.layer_turns, 0));
        Ok(json!({"tab": tab, "frame": frame.value()}))
    }

    /// layer_home resolves the home that a place names for a layer whose tab is in the card from on tree: a content card of the shown
    /// space, which the layout can change when it is another card.
    fn layer_home(&self, tree: &GroupTree, home: &str, from: &str) -> Result<String, String> {
        let card = self.layout_card(tree, home)?;
        if tree.is_group(&card) {
            return Err(format!(
                "card {card} is a group card, not the home of a layer"
            ));
        }
        if card != from {
            self.changeable(tree, &card)?;
        }
        Ok(card)
    }

    /// push_home_tab puts the tab record at the end of the tabs of the content card home of the shown space, which keeps its selected
    /// tab; an empty card stored without data takes data.
    fn push_home_tab(&mut self, home: &str, record: Value) -> Result<(), String> {
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], home)
            .ok_or_else(|| format!("card {home} is not in the stored layout"))?;
        let data = &mut node["data"];
        // default: an empty card stored without data selects no tab.
        let active = data.get("activeId").cloned().unwrap_or(Value::Null);
        card_data::append_tab(data, record);
        data["activeId"] = active;
        card_data::settle_active_tab(data);
        Ok(())
    }

    /// raise_layer raises the shown layer of the shown space whose tab is id when another shown layer stands above it: the layer takes the
    /// next number of the window as its raise, and its host stands at the top of its layer
    /// ([surface host container](../../../docs/spec/native-surfaces.md#surface-host-container)). A layer that this window did not place
    /// takes its turn here first, in the order of `core.grid`. It returns whether it raised the layer.
    pub(crate) fn raise_layer(&mut self, id: &str) -> bool {
        let layers = self.shown_layers();
        if !layers.iter().any(|layer| layer.id() == id && layer.shown) {
            return false;
        }
        for layer in &layers {
            if !self.layer_order.contains_key(layer.id()) {
                self.layer_turns += 1;
                self.layer_order
                    .insert(layer.id().to_string(), (self.layer_turns, 0));
            }
        }
        let turn = self.layer_order[id].0;
        let above = layers
            .iter()
            .any(|layer| layer.id() != id && layer.shown && self.layer_order[layer.id()].0 > turn);
        if !above {
            return false;
        }
        self.layer_turns += 1;
        self.layer_order
            .insert(id.to_string(), (self.layer_turns, self.layer_turns));
        true
    }

    /// layer_raise returns the raise of the layer whose tab is id, 0 while it was never raised.
    pub fn layer_raise(&self, id: &str) -> u64 {
        self.layer_order.get(id).map_or(0, |order| order.1)
    }

    /// layer_raises returns the tab and the raise of each layer of the shown space in the order of `core.layers`.
    pub fn layer_raises(&self) -> Vec<(String, u64)> {
        self.shown_layers()
            .iter()
            .map(|layer| (layer.id().to_string(), self.layer_raise(layer.id())))
            .collect()
    }

    /// declares_layer returns whether the loaded plugin declares the presentation layer.
    fn declares_layer(&self, plugin: &str) -> bool {
        self.plugins.iter().any(|loaded| {
            loaded.id == plugin
                && loaded
                    .presentations
                    .iter()
                    .any(|presentation| presentation == "layer")
        })
    }

    /// leave_layer_place takes the tab of the layer of the shown space out of its place: its home card, which selects the tab that a
    /// close would select and stays, or the list of the layers without a home, which the layout stores only while it holds a layer.
    pub(crate) fn leave_layer_place(&mut self, layer: &Layer) -> Result<(), String> {
        let id = layer.id().to_string();
        if layer.home.is_empty() {
            let layout = self.shown_layout_mut()?;
            let empty = match layout.get_mut("layers").and_then(Value::as_array_mut) {
                Some(layers) => {
                    layers.retain(|tab| tab["id"] != id.as_str());
                    layers.is_empty()
                }
                None => false,
            };
            if empty && let Some(members) = layout.as_object_mut() {
                members.remove("layers");
            }
            return Ok(());
        }
        let data = self.home_data_mut(layer)?;
        card_data::remove_tab(data, &id);
        card_data::settle_active_tab(data);
        Ok(())
    }

    /// keep_layers puts the tab records of layers at the end of the list of the layers without a home of the shown space, each a layer
    /// at its frame, shown or closed ([layers](../../../docs/spec/plugins.md#layers)).
    pub(crate) fn keep_layers(&mut self, layers: Vec<Value>) -> Result<(), String> {
        if layers.is_empty() {
            return Ok(());
        }
        let layout = self.shown_layout_mut()?;
        if !layout["layers"].is_array() {
            layout["layers"] = json!([]);
        }
        if let Some(list) = layout["layers"].as_array_mut() {
            list.extend(layers);
        }
        Ok(())
    }

    /// show_loose_layer runs the select of the tab of a layer without a home: no card holds the tab to select it in, so the layer is
    /// shown and stands above the other layers, and it stays a layer ([layers](../../../docs/spec/plugins.md#layers)).
    pub(crate) fn show_loose_layer(&mut self, tab: &str) -> Result<(), String> {
        let layer = self.shown_layer(tab)?;
        if !layer.shown {
            self.mark_layer(&layer, Some(Layer::mark(layer.frame, true)))?;
        }
        self.raise_layer(tab);
        Ok(())
    }

    /// open_loose_layer runs `core.layout.open {plugin, params?, presentation: "layer", frame?, shown?}` on the shown space of the
    /// plane of the size plane ([layers](../../../docs/spec/plugins.md#layers)): it opens a tab of the plugin with the params as a layer
    /// without a home at the end of the list of the space, at frame or at [DEFAULT_FRAME], shown unless shown is false, or takes the
    /// layer without a home that holds a tab of the plugin with the same params, so a second application answers the same tab. The
    /// answer is `{card: null, tab}`.
    pub(crate) fn open_loose_layer(
        &mut self,
        params: &Value,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        let shown = match params.get("shown") {
            None => None,
            Some(Value::Bool(shown)) => Some(*shown),
            Some(_) => return Err("invalid params for core.layout.open".to_string()),
        };
        let plugin = params
            .get("plugin")
            .and_then(Value::as_str)
            .ok_or("core.layout.open needs plugin or path")?;
        self.surface_plugin(plugin)?;
        if !self.declares_layer(plugin) {
            return Err(format!(
                "plugin {plugin} does not declare the presentation layer"
            ));
        }
        let frame = params.get("frame").map(Frame::read).transpose()?;
        let wanted = self
            .surface_plugin(plugin)?
            .tab_params(params.get("params"))?
            // default: a tab stored without params has the params null.
            .unwrap_or(Value::Null);
        let tree = self.plane_tree(plane)?;
        let found = self.shown_layers().into_iter().find(|layer| {
            layer.home.is_empty()
                && layer.tab["plugin"] == plugin
                // default: a tab stored without params has the params null.
                && same_json(layer.tab.get("params").unwrap_or(&Value::Null), &wanted)
        });
        if let Some(found) = found {
            // default: an open without shown shows the layer.
            let mark = Layer::mark(frame.unwrap_or(found.frame), shown.unwrap_or(true));
            self.mark_layer(&found, Some(mark))?;
            return Ok(json!({"card": null, "tab": found.id()}));
        }
        // The new tab takes its origin from the active tab of the focused card, as a new tab of that card does
        // ([tab origin](../../../docs/spec/projects.md#tab-origin)); a window without a focused card has no source tab.
        let focused = self
            .opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["layout"]["focusedId"].as_str())
            .filter(|card| tree.holds(card) && !tree.is_group(card) && !is_place(card))
            .map(str::to_string);
        let origin = match focused {
            Some(card) => self.source_origin(&tree, &card),
            None => json!({"directory": null}),
        };
        let mut tab = self.new_tab(plugin, params.get("params"), origin)?;
        // default: an open without frame puts the layer at DEFAULT_FRAME, and an open without shown shows it.
        tab["layer"] = Layer::mark(frame.unwrap_or(DEFAULT_FRAME), shown.unwrap_or(true));
        // default: a new tab has a text id.
        let id = tab["id"].as_str().unwrap_or_default().to_string();
        let named = self.tabs_named()? + 1;
        self.shown_layout_mut()?["named"] = json!(named);
        self.keep_layers(vec![tab])?;
        // A layer that opens stands above the layers placed before it.
        self.layer_turns += 1;
        self.layer_order.insert(id.clone(), (self.layer_turns, 0));
        Ok(json!({"card": null, "tab": id}))
    }

    /// is_loose_layer returns whether tab is the tab of a layer of the shown space without a home.
    pub(crate) fn is_loose_layer(&self, tab: &str) -> bool {
        self.shown_layer(tab)
            .is_ok_and(|layer| layer.home.is_empty())
    }

    /// home_data_mut returns the stored data of the home card of the layer of the shown space.
    fn home_data_mut(&mut self, layer: &Layer) -> Result<&mut Value, String> {
        let layout = self.shown_layout_mut()?;
        card_node_mut(&mut layout["state"]["root"], &layer.home)
            .map(|node| &mut node["data"])
            .ok_or_else(|| format!("card {} is not in the stored layout", layer.home))
    }

    /// mark_layer gives the tab of the layer of the shown space the mark, or takes its mark away for None.
    fn mark_layer(&mut self, layer: &Layer, mark: Option<Value>) -> Result<(), String> {
        let id = layer.id().to_string();
        // A layer without a home is a tab of the list of the layers without a home.
        let tabs = match layer.home.is_empty() {
            // A member is taken with get_mut: an index of a mutable value would store a missing member null.
            true => self.shown_layout_mut()?.get_mut("layers"),
            false => self.home_data_mut(layer)?.get_mut("tabs"),
        };
        let tab = tabs
            .and_then(Value::as_array_mut)
            .and_then(|tabs| tabs.iter_mut().find(|held| held["id"] == id.as_str()))
            .ok_or_else(|| format!("card {} holds no tab {id}", layer.home))?;
        match mark {
            Some(mark) => tab["layer"] = mark,
            None => {
                if let Some(members) = tab.as_object_mut() {
                    members.remove("layer");
                }
            }
        }
        Ok(())
    }

    /// drag_layer runs `core.layer.drag {tab, x, y, phase}`: the drag of the chip of the layer tab follows the points of the window
    /// that its view sends, the content card under the point is its drop target, a drop over a card moves the tab into it as
    /// `core.layout.move` does, and a drop over no card or a cancel keeps the layer. drawn is the place of the plane in the window
    /// that the last frame drew ([layers](../../../docs/spec/plugins.md#layers)).
    fn drag_layer(
        &mut self,
        tab: &str,
        params: &Value,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
        drawn: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        self.shown_layer(tab)?;
        let invalid = || "invalid params for core.layer.drag".to_string();
        let phase = params["phase"].as_str().ok_or_else(invalid)?;
        let dragged = self
            .current_layer_drag()
            .is_some_and(|drag| drag.tab == tab);
        if phase != "start" && !dragged {
            return Err(format!("tab {tab} is not dragged"));
        }
        let none = json!({"tab": tab, "card": null});
        if phase == "cancel" {
            self.layer_drag = None;
            return Ok(none);
        }
        let (x, y) = (
            params["x"].as_f64().ok_or_else(invalid)?,
            params["y"].as_f64().ok_or_else(invalid)?,
        );
        let target = self.layer_drop_card(x, y, plane, drawn);
        if phase == "drop" {
            self.layer_drag = None;
            let Some((card, _)) = target else {
                return Ok(none);
            };
            let moved = self.move_layout_tab(tab, &json!({"tab": tab, "card": card}), plane)?;
            return Ok(json!({"tab": tab, "card": moved["card"]}));
        }
        let card = target.as_ref().map(|(card, _)| card.clone());
        // The drop target of the top layer stands over the card in points of the window: its rectangle from the place of the plane.
        let origin = drawn.map_or((0., 0.), |drawn| {
            (f64::from(f32::from(drawn.origin.x)), f64::from(f32::from(drawn.origin.y)))
        });
        self.layer_drag = Some(LayerDrag {
            tab: tab.to_string(),
            moved: phase == "move",
            card: card.clone(),
            preview: target.as_ref().map(|(_, rect)| *rect),
            target: target.map(|(_, rect)| crate::layout::outline::Rect {
                x: origin.0 + rect.x,
                y: origin.1 + rect.y,
                ..rect
            }),
            point: (x, y),
        });
        Ok(json!({"tab": tab, "card": card}))
    }

    /// current_layer_drag returns the drag of the chip of a layer while its layer is a layer of the shown space; the drag ends with
    /// its layer and with a change of the shown space.
    pub(crate) fn current_layer_drag(&mut self) -> Option<&LayerDrag> {
        let ended = self
            .layer_drag
            .as_ref()
            .is_some_and(|drag| self.shown_layer(&drag.tab).is_err());
        if ended {
            self.layer_drag = None;
        }
        self.layer_drag.as_ref()
    }

    /// layer_drop_preview returns the rectangle of the drop target of the drag of the chip of a layer in plane points, the card
    /// under the point, which the plane draws as its drop preview, or None without such a drag or while it has no target.
    pub fn layer_drop_preview(&self) -> Option<crate::layout::outline::Rect> {
        self.layer_drag
            .as_ref()
            .filter(|drag| self.shown_layer(&drag.tab).is_ok())?
            .preview
    }

    /// layer_drop_drawing returns what the top layer draws for the drag of the chip of a layer of the shown space, or None without
    /// one. The ghost copies the chip, which names the tab by its plugin before the tab reports a title.
    pub fn layer_drop_drawing(&self) -> Option<LayerDropDrawing> {
        let drag = self.layer_drag.as_ref()?;
        let layer = self.shown_layer(&drag.tab).ok()?;
        let title = self.labels.get(layer.id()).cloned().unwrap_or_else(|| { // default: before a title arrives, use the tab plugin id.
            // default: a tab record without a plugin is named by the empty text, as the chip names it.
            layer.tab["plugin"].as_str().unwrap_or_default().to_string()
        });
        Some(LayerDropDrawing {
            target: drag.target,
            point: drag.point,
            title: title.to_string(),
        })
    }

    /// layer_drag_status returns the value of `core.drag` for the drag of the chip of a layer, which has no card and drops on the
    /// centre of a content card, or None without such a drag.
    pub fn layer_drag_status(&self) -> Option<Value> {
        let drag = self
            .layer_drag
            .as_ref()
            .filter(|drag| self.shown_layer(&drag.tab).is_ok())?;
        let target = drag
            .card
            .as_ref()
            .map(|card| json!({"card": card, "zone": "centre"}));
        let preview = drag
            .preview
            .map(|rect| json!({"x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h}));
        Some(
            json!({"tab": drag.tab, "card": "", "moved": drag.moved, "target": target,
            "preview": preview, "layer": true}),
        )
    }

    /// layer_drop_card returns the content card of the shown plane under the window point x, y with its rectangle in plane points,
    /// or None: a point inside the frame of a shown layer is over that layer, and a window sidebar and a place are no drop target.
    fn layer_drop_card(
        &self,
        x: f64,
        y: f64,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
        drawn: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    ) -> Option<(String, crate::layout::outline::Rect)> {
        let within = |left: f64, top: f64, width: f64, height: f64| {
            x >= left && x < left + width && y >= top && y < top + height
        };
        let over_layer = self.shown_layers().iter().any(|layer| {
            layer.shown
                && within(
                    layer.frame.x,
                    layer.frame.y,
                    layer.frame.width,
                    layer.frame.height,
                )
        });
        if over_layer {
            return None;
        }
        let origin = drawn?.origin;
        let (left, top) = (
            f64::from(f32::from(origin.x)),
            f64::from(f32::from(origin.y)),
        );
        // silent: a plane whose tree does not read has no drop target; the drawing of the plane reports the error of the tree.
        let tree = self.plane_tree(plane).ok()?;
        tree.cards()
            .into_iter()
            .filter(|card| {
                !tree.is_group(card) && !is_place(card) && !SIDES.contains(&card.as_str())
            })
            .find_map(|card| {
                let rect = tree.rect(&card)?;
                within(left + rect.x, top + rect.y, rect.w, rect.h).then_some((card, rect))
            })
    }

    /// is_shown_layer returns whether tab is the tab of a layer of the shown space.
    pub(crate) fn is_shown_layer(&self, tab: &str) -> bool {
        self.shown_layer(tab).is_ok()
    }

    /// move_layer_tab runs `core.layout.move {tab, card, side?}` on the tab of a layer of the shown space
    /// ([layers](../../../docs/spec/plugins.md#layers)): the layer ends and its tab record joins card as its last tab, or a new card
    /// of the group card, or with side a new card that a split of card toward side makes, as a drop of the tab does; an empty card
    /// splits as every card does. The record keeps its surface id, so the view stays. A refusal keeps the layer, and a repeat finds
    /// the tab in its target as a move of the tab of a card does.
    pub(crate) fn move_layer_tab(
        &mut self,
        tab: &str,
        card: &str,
        params: &Value,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        let side = params.get("side").and_then(Value::as_str);
        let mut tree = self.plane_tree(plane)?;
        let card = self.layout_card(&tree, card)?;
        self.changeable(&tree, &card)?;
        let layer = self.shown_layer(tab)?;
        // A return into the home card keeps the place of the tab, which the card selects again.
        if side.is_none() && card == layer.home {
            self.mark_layer(&layer, None)?;
            let tree = self.plane_tree(plane)?;
            self.show_layout_tab(&tree, &card, tab)?;
            return Ok(json!({"card": card, "tab": tab}));
        }
        let mut record = layer.tab.clone();
        if let Some(members) = record.as_object_mut() {
            members.remove("layer");
        }
        let holder = if side.is_some() || tree.is_group(&card) {
            let (born, zone) = match side {
                Some(side) => (tree.split(&card, side), side),
                // A move without a side puts the tab in the centre of the card.
                None => (tree.add(&card), "centre"),
            };
            let born =
                born.map_err(|_| format!("tab {tab} cannot move to the {zone} of {card}"))?;
            self.store_layout(&tree, &[])?;
            self.fill_card(&born, record)?;
            born
        } else {
            let layout = self.shown_layout_mut()?;
            let node = card_node_mut(&mut layout["state"]["root"], &card)
                .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
            card_data::append_tab(&mut node["data"], record);
            card
        };
        // The tab leaves its home card, or the list of the layers without a home, once the move is known to fit, so a refusal keeps
        // the layer.
        self.leave_layer_place(&layer)?;
        let tree = self.plane_tree(plane)?;
        self.show_layout_tab(&tree, &holder, tab)?;
        Ok(json!({"card": holder, "tab": tab}))
    }

    /// select_layer_tab runs `core.tab.select` of the tab of a layer of the shown space: the layer ends and its tab returns to its
    /// home card at its place, as `core.layout.move {tab, card: home}` does, and a layer without a home is shown and raised
    /// ([layers](../../../docs/spec/plugins.md#layers)).
    pub(crate) fn select_layer_tab(
        &mut self,
        tab: &str,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        let home = self.shown_layer(tab)?.home;
        if home.is_empty() {
            self.show_loose_layer(tab)?;
            return Ok(Value::Null);
        }
        self.move_layer_tab(tab, &home, &json!({"tab": tab, "card": home}), plane)?;
        Ok(Value::Null)
    }

    /// shown_project_and_space returns the id of the shown project and of its active space, or None while the window shows no project.
    pub(crate) fn shown_project_and_space(&self) -> Option<(String, String)> {
        let project = self.opened()?;
        let space = project.active_space()?["id"].as_str()?;
        Some((project.id.clone(), space.to_string()))
    }

    /// shown_layer returns the layer of the shown space whose tab is tab, or refuses a tab that is no layer of it.
    fn shown_layer(&self, tab: &str) -> Result<Layer, String> {
        self.shown_layers()
            .into_iter()
            .find(|layer| layer.id() == tab)
            .ok_or_else(|| format!("tab {tab} is no layer of window {}", self.window))
    }

    /// shown_layers returns the layers of the shown space in the order of `core.grid`, the order of its cards and of their tabs.
    pub(crate) fn shown_layers(&self) -> Vec<Layer> {
        let Some(project) = self.opened() else {
            return Vec::new();
        };
        project
            .active_space()
            .map(|space| space_layers(&project.id, space))
            // default: no active space has no layers.
            .unwrap_or_default()
    }

    /// window_layers returns the layers of every space of the projects of the window.
    pub(crate) fn window_layers(&self) -> Vec<Layer> {
        self.open
            .iter()
            .filter_map(|id| self.project(id))
            .flat_map(|project| {
                project.record["spaces"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|space| space_layers(&project.id, space))
                    .collect::<Vec<Layer>>()
            })
            .collect()
    }

    /// layers_status returns the value of `core.layers`: the layers of the shown space in the order of `core.grid`, each with the
    /// title of its tab, its home, null for a layer without a home, and the activity of its tab.
    pub fn layers_status(&self) -> Value {
        Value::Array(
            self.shown_layers()
                .iter()
                .map(|layer| {
                    json!({
                        "tab": layer.id(),
                        "plugin": layer.tab["plugin"],
                        // default: a tab whose view reported no title has the title null.
                        "title": self.labels.get(layer.id()).map_or(Value::Null, |label| json!(label)),
                        "frame": layer.frame.value(),
                        "shown": layer.shown,
                        "home": (!layer.home.is_empty()).then_some(layer.home.as_str()),
                        "activity": self.tab_activity_of(layer.id()),
                        // No workbench follows a note status before F1983-5, so a tab has no note
                        // ([activity](../../../docs/spec/activity.md)).
                        "note": null,
                    })
                })
                .collect(),
        )
    }

    /// folded_layers folds the layers of the shown space in the order of `core.layers` (Status bar).
    pub fn folded_layers(&self) -> crate::layer_status::Folded {
        let layers: Vec<_> = self.shown_layers().iter().map(|layer| crate::layer_status::FoldableLayer {
            tab: layer.id().to_string(),
            shown: layer.shown,
            home: (!layer.home.is_empty()).then(|| layer.home.clone()),
            activity: self.tab_activity_of(layer.id()).map(str::to_string),
        }).collect();
        crate::layer_status::fold_layers(&layers)
    }

    /// folded_layers applies the shared status-bar folding rule to the layers of the shown space.
    pub fn folded_layers(&self) -> crate::layer_status::Folded {
        let foldable: Vec<_> = self.shown_layers().iter().map(|layer| crate::layer_status::FoldableLayer {
            tab: layer.id().to_string(),
            shown: layer.shown,
            home: (!layer.home.is_empty()).then(|| layer.home.clone()),
            activity: self.tab_activity_of(layer.id()).map(str::to_string),
        }).collect();
        crate::layer_status::fold_layers(&foldable)
    }

    /// is_layer returns whether the tab id is the tab of a layer of a project of the window.
    pub fn is_layer(&self, id: &str) -> bool {
        self.window_layers().iter().any(|layer| layer.id() == id)
    }

    /// open_layers prepares the layers of the project id that the window opens: a window that opens a project shows its stored layers
    /// closed, and a layer tab whose plugin is not loaded or does not declare the presentation layer loses its mark and is a tab of its
    /// card again ([owned members](../../../docs/spec/projects.md#owned-members)). A space that the window shows again keeps its
    /// layers, because the window keeps the layout of each space of its projects.
    pub(crate) fn open_layers(&mut self, id: &str) {
        let layered: Vec<String> = self
            .plugins
            .iter()
            .filter(|loaded| self.declares_layer(&loaded.id))
            .map(|loaded| loaded.id.clone())
            .collect();
        let Some(project) = self.projects.iter_mut().find(|project| project.id == id) else {
            return;
        };
        for space in project.record["spaces"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            close_layers(&mut space["layout"]["state"]["root"], &layered);
            // A layer without a home has no card to join, so it keeps its mark also while its plugin is not loaded or does not
            // declare the presentation layer, and it stays closed.
            // get_mut reads the layers without a home: an index of a mutable value would store a missing member layers null,
            // which checkStoredLayers refuses.
            for tab in space
                .get_mut("layout")
                .and_then(|layout| layout.get_mut("layers"))
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if tab.get("layer").is_some() {
                    tab["layer"]["shown"] = json!(false);
                }
            }
        }
    }
}

/// space_layers returns the layers of the stored space of the project in the order of its cards and of their tabs, and then its layers
/// without a home in the order of their list.
fn space_layers(project: &str, space: &Value) -> Vec<Layer> {
    // default: a space without an id holds no layer; the reader of the projects refuses it.
    let id = space["id"].as_str().unwrap_or_default();
    // silent: a layout that does not read holds no layer; the check of the stored layout refuses it when the space opens.
    let Ok(root) = read_state(&space["layout"]["state"]) else {
        return Vec::new();
    };
    let mut layers = Vec::new();
    for card in root.cards() {
        let Some(data) = card.data.as_ref() else {
            continue;
        };
        for tab in card_data::tabs_of(data) {
            let Some(mark) = tab.get("layer") else {
                continue;
            };
            // silent: the check of the stored layout refuses a mark that does not read, so a held mark reads.
            let (Ok(frame), Some(shown)) = (Frame::read(&mark["frame"]), mark["shown"].as_bool())
            else {
                continue;
            };
            layers.push(Layer {
                project: project.to_string(),
                space: id.to_string(),
                frame,
                shown,
                home: card.id.clone(),
                tab,
            });
        }
    }
    for tab in space["layout"]["layers"].as_array().into_iter().flatten() {
        // silent: the check of the stored layout refuses an entry without a mark that reads, so a held entry reads.
        let (Ok(frame), Some(shown)) = (
            Frame::read(&tab["layer"]["frame"]),
            tab["layer"]["shown"].as_bool(),
        ) else {
            continue;
        };
        layers.push(Layer {
            project: project.to_string(),
            space: id.to_string(),
            frame,
            shown,
            home: String::new(),
            tab: tab.clone(),
        });
    }
    layers
}

/// close_layers hides every layer tab under the stored node and takes the mark from a layer tab whose plugin is not one of layered.
fn close_layers(node: &mut Value, layered: &[String]) {
    // A member is taken with get_mut: an index of a mutable value would write the member null into a card or a box, which the
    // layout then refuses as no node.
    if let Some(kids) = node.get_mut("kids").and_then(Value::as_array_mut) {
        for kid in kids {
            if let Some(kid) = kid.get_mut("node") {
                close_layers(kid, layered);
            }
        }
        return;
    }
    if let Some(inner) = node.get_mut("inner") {
        close_layers(inner, layered);
        return;
    }
    let Some(data) = node.get_mut("data") else {
        return;
    };
    let Some(tabs) = data.get_mut("tabs").and_then(Value::as_array_mut) else {
        return;
    };
    let mut unmarked = false;
    for tab in tabs.iter_mut() {
        if tab.get("layer").is_none() {
            continue;
        }
        // default: a stored tab may have no plugin (checkStoredTab checks it only when present).
        let plugin = tab["plugin"].as_str().unwrap_or_default().to_string();
        if layered.contains(&plugin) {
            tab["layer"]["shown"] = json!(false);
        } else if let Some(members) = tab.as_object_mut() {
            members.remove("layer");
            unmarked = true;
        }
    }
    if unmarked {
        card_data::settle_active_tab(data);
    }
}
