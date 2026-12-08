//! The layers of a window ([layers](../../../docs/spec/plugins.md#layers)): `core.layer.place` turns a tab of a content card of the
//! shown space into a layer of that space and on a layer changes only its frame, `core.layer.show|hide|off` show, hide and end a
//! layer, and `core.layers` lists the layers of the shown space. A layer keeps the stored record of its tab and its surface id, so its
//! view, its session and its origin stay. The layout of the window holds the tab of a layer in no card while it is a layer, and the
//! write of the layout puts it back as the last tab of its home card, so the stored form of a layout does not change and the tab
//! returns as a tab after a restart ([Model::layout_write](crate::shell::Model::layout_write)).

use serde_json::{Value, json};

use crate::{
    card_commands::{card_data_of, card_node_mut},
    layout::{card_data, state::read_state, tree::is_place, window_sidebars::SIDES},
    shell::{Model, Project},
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
/// target with the rectangle of that card in plane points, or none.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerDrag {
    pub tab: String,
    pub moved: bool,
    pub card: Option<String>,
    pub preview: Option<crate::layout::outline::Rect>,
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

/// Layer is a layer of a window: the project and the space that it belongs to, the stored record of its tab, its frame, whether it
/// is shown, and its home, the card that its tab left.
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
    /// id returns the tab id of the layer.
    pub fn id(&self) -> &str {
        // default: a layer takes only a stored tab, whose id the reader of the layout requires as text.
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
                self.place_layer(tab, params.get("frame"), shown, plane)
            }
            "core.layer.show" | "core.layer.hide" => {
                let at = self.shown_layer(tab)?;
                self.layers[at].shown = command == "core.layer.show";
                Ok(json!({"tab": tab, "shown": self.layers[at].shown}))
            }
            "core.layer.off" => {
                let at = self.shown_layer(tab)?;
                if self.modified.contains(tab) {
                    return Err(format!("tab {tab} holds changes that are not saved"));
                }
                self.layers.remove(at);
                self.overlays_open.remove(tab);
                self.directories.remove(tab);
                self.labels.remove(tab);
                self.tab_errors.remove(tab);
                self.closed_tabs.insert(tab.to_string());
                self.withdraw_tab_notices(tab);
                Ok(json!({"closed": true}))
            }
            "core.layer.drag" => self.drag_layer(tab, params, plane, drawn),
            _ => Err(format!("{command} is no layer command")),
        }
    }

    /// place_layer runs `core.layer.place {tab, frame?}`: a layer of the shown space takes frame and keeps the rest, and a tab of a
    /// content card of the shown space leaves its card, which selects its first tab or becomes an empty card, and becomes a shown
    /// layer at frame, or at [DEFAULT_FRAME], whose home is that card.
    fn place_layer(
        &mut self,
        tab: &str,
        frame: Option<&Value>,
        shown: Option<bool>,
        plane: Option<gpui_kit::Size<gpui_kit::Pixels>>,
    ) -> Result<Value, String> {
        let frame = frame.map(Frame::read).transpose()?;
        if let Ok(at) = self.shown_layer(tab) {
            if let Some(frame) = frame {
                self.layers[at].frame = frame;
            }
            if let Some(shown) = shown {
                self.layers[at].shown = shown;
            }
            return Ok(json!({"tab": tab, "frame": self.layers[at].frame.value()}));
        }
        let tree = self.plane_tree(plane)?;
        let (card, tab) = self.layout_tab(&tree, tab)?;
        let record = card_data::tabs_of(&card_data_of(&tree, &card))
            .into_iter()
            .find(|held| held["id"] == tab.as_str())
            .ok_or_else(|| format!("card {card} holds no tab {tab}"))?;
        // default: a stored tab may have no plugin (layout/stored.json), and the empty plugin names no loaded plugin.
        let plugin = record["plugin"].as_str().unwrap_or_default();
        let declares = self.plugins.iter().any(|loaded| {
            loaded.id == plugin
                && loaded
                    .presentations
                    .iter()
                    .any(|presentation| presentation == "layer")
        });
        if !declares {
            return Err(format!(
                "plugin {plugin} does not declare the presentation layer"
            ));
        }
        let (project, space) = self
            .shown_project_and_space()
            .ok_or_else(|| "no project is shown".to_string())?;
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], &card)
            .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
        card_data::remove_tab(&mut node["data"], &tab);
        card_data::settle_active_tab(&mut node["data"]);
        // default: a place without frame puts the layer at DEFAULT_FRAME ([layers](../../../docs/spec/plugins.md#layers)).
        let frame = frame.unwrap_or(DEFAULT_FRAME);
        self.layers.push(Layer {
            project,
            space,
            tab: record,
            frame,
            // default: a place without shown makes a shown layer.
            shown: shown.unwrap_or(true),
            home: card,
        });
        Ok(json!({"tab": tab, "frame": frame.value()}))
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
        self.layer_drag = Some(LayerDrag {
            tab: tab.to_string(),
            moved: phase == "move",
            card: card.clone(),
            preview: target.map(|(_, rect)| rect),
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
        let shown = self.shown_project_and_space()?;
        let over_layer = self.layers.iter().any(|layer| {
            layer.shown
                && layer.project == shown.0
                && layer.space == shown.1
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
        let at = self.shown_layer(tab)?;
        let record = self.layers[at].tab.clone();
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
        self.layers.remove(at);
        let tree = self.plane_tree(plane)?;
        self.show_layout_tab(&tree, &holder, tab)?;
        Ok(json!({"card": holder, "tab": tab}))
    }

    /// shown_project_and_space returns the id of the shown project and of its active space, or None while the window shows no project.
    pub(crate) fn shown_project_and_space(&self) -> Option<(String, String)> {
        let project = self.opened()?;
        let space = project.active_space()?["id"].as_str()?;
        Some((project.id.clone(), space.to_string()))
    }

    /// shown_layer returns the position of the layer tab of the shown space among the layers of the window, or refuses a tab that is
    /// no layer of it.
    fn shown_layer(&self, tab: &str) -> Result<usize, String> {
        let shown = self.shown_project_and_space();
        self.layers
            .iter()
            .position(|layer| {
                layer.id() == tab
                    && shown.as_ref().is_some_and(|(project, space)| {
                        layer.project == *project && layer.space == *space
                    })
            })
            .ok_or_else(|| format!("tab {tab} is no layer of window {}", self.window))
    }

    /// layers_status returns the value of `core.layers`: the layers of the shown space in the order of their places, each with the
    /// title of its tab, its home while that card is a content card of the space and else null, and the activity of its tab.
    pub fn layers_status(&self) -> Value {
        let Some((project, space)) = self.shown_project_and_space() else {
            return json!([]);
        };
        let state = self
            .opened()
            .and_then(Project::active_space)
            .map(|space| space["layout"]["state"].clone())
            // default: a shown project without a space holds no card.
            .unwrap_or(Value::Null);
        Value::Array(
            self.layers
                .iter()
                .filter(|layer| layer.project == project && layer.space == space)
                .map(|layer| {
                    let home = content_card(&state, &layer.home).then(|| layer.home.clone());
                    json!({
                        "tab": layer.id(),
                        "plugin": layer.tab["plugin"],
                        // default: a tab whose view reported no title has the title null.
                        "title": self.labels.get(layer.id()).map_or(Value::Null, |label| json!(label)),
                        "frame": layer.frame.value(),
                        "shown": layer.shown,
                        "home": home,
                        "activity": self.tab_activity_of(layer.id()),
                        // No workbench follows a note status before F1983-5, so a tab has no note
                        // ([activity](../../../docs/spec/activity.md)).
                        "note": null,
                    })
                })
                .collect(),
        )
    }

    /// layer_tabs returns the stored record of the tab of each layer of the projects of the window, which the window holds as it
    /// holds the tabs of the cards of their spaces.
    pub(crate) fn layer_tabs(&self) -> Vec<Value> {
        self.layers
            .iter()
            .filter(|layer| self.open.contains(&layer.project))
            .map(|layer| layer.tab.clone())
            .collect()
    }

    /// is_layer returns whether the tab id is the tab of a layer of a project of the window.
    pub fn is_layer(&self, id: &str) -> bool {
        self.layers
            .iter()
            .any(|layer| layer.id() == id && self.open.contains(&layer.project))
    }

    /// drop_left_layers ends the layers of a project that the window no longer holds and of a space that its project no longer
    /// has: the write of the layout of that project put their tabs back in their cards.
    pub(crate) fn drop_left_layers(&mut self) {
        let open = self.open.clone();
        let projects = self.projects.clone();
        self.layers.retain(|layer| {
            open.contains(&layer.project)
                && projects
                    .iter()
                    .find(|project| project.id == layer.project)
                    .is_some_and(|project| {
                        project.record["spaces"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|space| space["id"] == layer.space.as_str())
                    })
        });
    }

    /// stored_spaces returns the spaces of project as its layout write stores them: the tab of each layer of a space is the last tab
    /// of its home card, or of the focused card when home is no content card of the space, or else of the first content card, and it
    /// is selected only when that card has no other tab.
    pub(crate) fn stored_spaces(&self, project: &Project) -> Value {
        let mut spaces = project.record["spaces"].clone();
        for layer in self
            .layers
            .iter()
            .filter(|layer| layer.project == project.id)
        {
            let Some(space) = spaces
                .as_array_mut()
                .into_iter()
                .flatten()
                .find(|space| space["id"] == layer.space.as_str())
            else {
                continue;
            };
            let layout = &mut space["layout"];
            let state = layout["state"].clone();
            let focused = layout["focusedId"].as_str().map(str::to_string);
            let card = [Some(layer.home.clone()), focused]
                .into_iter()
                .flatten()
                .find(|card| content_card(&state, card))
                .or_else(|| first_content_card(&state["root"]));
            let Some(card) = card else {
                continue;
            };
            let Some(node) = card_node_mut(&mut layout["state"]["root"], &card) else {
                continue;
            };
            let data = &mut node["data"];
            let alone = card_data::tabs_of(data).is_empty();
            if let Some(tabs) = data.get_mut("tabs").and_then(Value::as_array_mut) {
                tabs.push(layer.tab.clone());
            }
            if alone {
                data["activeId"] = json!(layer.id());
            }
        }
        spaces
    }
}

/// content_card returns whether the stored state holds the content card id.
fn content_card(state: &Value, id: &str) -> bool {
    !is_place(id)
        && read_state(state).is_ok_and(|root| {
            root.cards().iter().any(|card| {
                card.id == id
                    && card
                        .data
                        .as_ref()
                        .is_some_and(|data| data["tabs"].is_array())
            })
        })
}

/// first_content_card returns the first content card under the stored node in the order of the tree, None for a tree without one.
fn first_content_card(node: &Value) -> Option<String> {
    if let Some(kids) = node["kids"].as_array() {
        return kids.iter().find_map(|kid| first_content_card(&kid["node"]));
    }
    if let Some(inner) = node.get("inner") {
        return first_content_card(inner);
    }
    node["card"]
        .as_str()
        .filter(|id| !is_place(id) && node["data"]["tabs"].is_array())
        .map(str::to_string)
}
