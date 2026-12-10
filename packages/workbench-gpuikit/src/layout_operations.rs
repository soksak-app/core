//! The layout operations of a window on its shown space ([acting on a layout](../../../docs/spec/cli.md#acting-on-a-layout)):
//! `core.layout.open` selects the first equal tab of a plugin in a card or its neighbour, or adds one to the card, or splits the card
//! with it, `core.file.open` opens a file of the project in the plugin that opens its extension, `core.layout.select` makes a tab active and focuses its card, and `core.layout.close` closes a tab as the close control of
//! the tab does, `core.layout.move` moves a tab with its id and params into a card or beside it, and `core.layout.balance` gives every
//! child of every cut an equal share. `current` names the focused card, or the active tab of the focused card, at each application, and a card or a tab outside
//! the shown space fails with the space that holds it. Each operation decides and changes the layout in one update of the window,
//! so the window applies them one at a time.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{
    binder::Binder,
    card_commands::{card_data_of, card_node_mut, same_json},
    layout::{card_data, cuts::unknown_side, groups::GroupTree, tree::is_place},
    plugins::{choose_opener, open_path},
    shell::{Model, Screen},
};

/// LAYOUT_COMMANDS are the commands that [Model::layout_command] runs.
pub const LAYOUT_COMMANDS: [&str; 6] = [
    "core.layout.open",
    "core.file.open",
    "core.layout.move",
    "core.layout.select",
    "core.layout.close",
    "core.layout.balance",
];

/// SIDES are the sides toward which `core.layout.open` splits a card.
const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// CURRENT names the focused card, or the active tab of the focused card, in a layout operation.
pub(crate) const CURRENT: &str = "current";

impl Model {
    /// layout_command runs the command command of [LAYOUT_COMMANDS] with params for caller on the shown space, whose plane the last
    /// frame drew at the size plane, and returns its answer. A window that shows no project refuses it with `no project is shown`.
    pub fn layout_command(
        &mut self,
        command: &str,
        params: &Value,
        caller: &Value,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        // The open names a card and the other operations a tab.
        let tab = || {
            params["tab"]
                .as_str()
                .ok_or_else(|| format!("{command}: the parameter tab is no text"))
        };
        match command {
            "core.layout.open" => self.open_layout_tab(params, caller, plane),
            "core.file.open" => self.open_file(params, plane),
            "core.layout.move" => self.move_layout_tab(tab()?, params, plane),
            "core.layout.select" => {
                let tree = self.plane_tree(plane)?;
                // A layer without a home has no card to select it in, so the select shows and raises it
                // ([layers](../../../docs/spec/plugins.md#layers)).
                if self.is_loose_layer(tab()?) {
                    self.show_loose_layer(tab()?)?;
                    return Ok(json!({"card": null, "tab": tab()?}));
                }
                let (card, tab) = self.layout_tab(&tree, tab()?)?;
                // The select of the tab of a layer returns it into its card ([layers](../../../docs/spec/plugins.md#layers)).
                if self.is_shown_layer(&tab) {
                    return self.move_layer_tab(
                        &tab,
                        &card,
                        &json!({"tab": tab, "card": card}),
                        plane,
                    );
                }
                self.show_layout_tab(&tree, &card, &tab)?;
                Ok(json!({"card": card, "tab": tab}))
            }
            "core.layout.close" => {
                let tree = self.plane_tree(plane)?;
                let tab = tab()?;
                // No tab of the window takes the id of a tab that the window closed, so a closed tab is in no layout.
                if self.closed_tabs.contains(tab) {
                    return Ok(json!({"closed": true}));
                }
                // The close of a layer without a home is `core.layer.off` of it ([layers](../../../docs/spec/plugins.md#layers)).
                if self.is_loose_layer(tab) {
                    return self.close_tab(tab, binder, plane);
                }
                let (_, tab) = self.layout_tab(&tree, tab)?;
                self.close_tab(&tab, binder, plane)
            }
            // The balance keeps the arrangement and gives every child of every cut an equal share, the resize rule of the card
            // auto-arrange command ([card commands on a group card](../../../docs/spec/groups.md#card-commands-on-a-group-card)).
            "core.layout.balance" => {
                let mut tree = self.plane_tree(plane)?;
                if let Some(shown) = self.shown_fullscreen(&tree) {
                    return Err(format!(
                        "the layout does not change while card {shown} is fullscreen; restore the arrangement first"
                    ));
                }
                tree.balance(false)?;
                self.store_layout(&tree, &[])?;
                Ok(Value::Null)
            }
            _ => Err(format!("{command} is no layout operation")),
        }
    }

    /// layout_status returns the value of the status `core.layout`: the stored layout of the shown space, whose plane the last frame
    /// drew at the size plane, or null while the window shows no plane
    /// ([status and queries](../../../docs/spec/groups.md#status-and-queries)).
    pub fn layout_status(&self, plane: Option<Size<Pixels>>) -> Value {
        match (self.screen(), plane, self.opened()) {
            (Screen::Home, _, _) | (_, None, _) | (_, _, None) => Value::Null,
            (_, Some(_), Some(project)) => project
                .active_space()
                .map_or(Value::Null, |space| space["layout"].clone()),
        }
    }

    /// open_layout_tab runs `core.layout.open {card, plugin, params, side, neighbour}` or `{card, path, side, neighbour}` on the shown
    /// space of the plane of the size plane: it selects the first tab of the plugin whose params equal params as JSON values in the
    /// target card, the card or with side its neighbour toward side, and answers `{card, tab}`; otherwise it adds such a tab to the
    /// card, or with side to the neighbour when neighbour is true and the card has one, or splits the card toward side with it by the
    /// rule of sizes. A path stands for the plugin that opens its extension with the params `{path}` in its normal form. With the
    /// presentation `modal` it opens a modal whose place is the card, side and neighbour and whose opener is the surface of caller, or
    /// `core` for a caller that is no surface (Model::open_modal). A list of cards is refused, since the gpuikit workbench runs no list.
    pub(crate) fn open_layout_tab(
        &mut self,
        params: &Value,
        caller: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        // A layer without a home has no card, so the declaration does not require card: the layer refuses card, path, side and
        // neighbour, and every other presentation requires card and refuses frame and shown
        // ([acting on a layout](../../../docs/spec/cli.md#acting-on-a-layout)).
        let has = |keys: &[&str]| keys.iter().any(|key| params.get(*key).is_some());
        if params["presentation"] == "layer" {
            if has(&["card", "path", "side", "neighbour"]) {
                return Err("invalid params for core.layout.open".to_string());
            }
            return self.open_loose_layer(params, plane);
        }
        if !has(&["card"]) {
            return Err("command core.layout.open: parameter card is required".to_string());
        }
        if has(&["frame", "shown"]) {
            return Err("invalid params for core.layout.open".to_string());
        }
        let plugin = params.get("plugin").and_then(Value::as_str);
        let path = params.get("path").and_then(Value::as_str);
        let side = params.get("side").and_then(Value::as_str);
        // default: an open without neighbour does not open beside the neighbour.
        let neighbour = params["neighbour"].as_bool().unwrap_or(false);
        // default: an open without a presentation opens a tab; the declared schema takes only tab and modal.
        let modal = params["presentation"] == "modal";
        match () {
            _ if plugin.is_some() && path.is_some() => {
                return Err("core.layout.open takes plugin or path, not both".to_string());
            }
            _ if plugin.is_none() && path.is_none() => {
                return Err("core.layout.open needs plugin or path".to_string());
            }
            _ if path.is_some() && params.get("params").is_some() => {
                return Err("core.layout.open takes params only with plugin".to_string());
            }
            _ if side.is_some_and(|side| !SIDES.contains(&side)) => {
                // default: the guard holds a side here, so the empty side is not reached.
                return Err(unknown_side(side.unwrap_or_default()));
            }
            _ if neighbour && side.is_none() => return Err("neighbour needs a side".to_string()),
            _ if path.is_some() && modal => {
                return Err("core.layout.open takes path only for a tab".to_string());
            }
            _ => {}
        }
        let card = params["card"].as_str().ok_or_else(|| {
            format!("core.layout.open: the card {} is no card id; the gpuikit workbench runs no list of cards", params["card"])
        })?;
        let tree = self.plane_tree(plane)?;
        let card = self.layout_card(&tree, card)?;
        self.changeable(&tree, &card)?;
        if modal {
            // The card, the side and neighbour are the place of the modal, checked now as the open of a tab checks them.
            let place = json!({"card": card, "side": side, "neighbour": neighbour});
            // default: a modal opens only with plugin, which the checks above require, so the empty plugin is not reached.
            // default: a caller that is no surface opens the modal as core.
            let opener = caller["surface"]
                .as_str()
                .filter(|_| caller["kind"] == "surface")
                // default: a caller that is no surface opens the modal as core.
                .unwrap_or("core");
            return self.open_modal(
                // default: a modal opens only with a plugin, which the checks above require.
                plugin.unwrap_or_default(),
                params.get("params"),
                place,
                opener,
            );
        }
        let (plugin, tab_params) = match path {
            Some(path) => {
                let file = open_path(path)?;
                (
                    choose_opener(&self.plugins, &file)?,
                    Some(json!({"path": file})),
                )
            }
            None => (
                // default: an open without path names its plugin, which the checks above require, so the empty plugin is not reached.
                plugin.unwrap_or_default().to_string(),
                params.get("params").cloned(),
            ),
        };
        let wanted = self
            .surface_plugin(&plugin)?
            .tab_params(tab_params.as_ref())?
            // default: a tab stored without params has the params null.
            .unwrap_or(Value::Null);
        let beside = side.and_then(|side| {
            tree.neighbour(&card, side)
                .filter(|other| !tree.is_group(other))
        });
        let targets = match side {
            Some(_) => beside.iter().cloned().collect(),
            // A group card selects the first equal tab among the content cards inside it in workbench order
            // (docs/spec/groups.md#card-commands-on-a-group-card).
            None if tree.is_group(&card) => tree.content_inside(&card),
            None => vec![card.clone()],
        };
        for target in targets {
            let found = card_data::tabs_of(&card_data_of(&tree, &target))
                .into_iter()
                .find(|tab| {
                    tab["plugin"] == plugin.as_str()
                        // default: a tab stored without params has the params null.
                        && same_json(tab.get("params").unwrap_or(&Value::Null), &wanted)
                });
            if let Some(tab) = found.and_then(|tab| tab["id"].as_str().map(str::to_string)) {
                self.show_layout_tab(&tree, &target, &tab)?;
                return Ok(json!({"card": target, "tab": tab}));
            }
        }
        let wanted = (!wanted.is_null()).then_some(wanted);
        match (side, beside) {
            // With neighbour a new tab joins the neighbour toward the side, and the card splits only when it has none.
            (Some(_), Some(target)) if neighbour => {
                self.added_tab(&target, &plugin, wanted.as_ref(), plane)
            }
            (Some(side), _) => self.split_card(&card, side, &plugin, wanted.as_ref(), plane),
            (None, _) => self.added_tab(&card, &plugin, wanted.as_ref(), plane),
        }
    }

    /// open_file runs `core.file.open {path, card}` on the shown space of the plane of the size plane: the file path, in the normal
    /// form of the path of a tab, opens in the plugin whose `surface.opens` declares its extension. The first tab of that plugin with
    /// the params `{path}` among the content cards of the space in workbench order becomes active and its card focused; otherwise a
    /// tab with those params joins card, or the focused card without card. The answer is `{card, tab}`. A window that shows no
    /// project refuses it with `this window shows no project` ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    fn open_file(&mut self, params: &Value, plane: Option<Size<Pixels>>) -> Result<Value, String> {
        if self.screen() == Screen::Home || self.opened().is_none() {
            return Err("this window shows no project".to_string());
        }
        let path = params["path"]
            .as_str()
            .ok_or_else(|| "core.file.open: the parameter path is no text".to_string())?;
        let file = open_path(path)?;
        let plugin = choose_opener(&self.plugins, &file)?;
        let wanted = self
            .surface_plugin(&plugin)?
            .tab_params(Some(&json!({ "path": file })))?
            // default: a tab stored without params has the params null.
            .unwrap_or(Value::Null);
        let tree = self.plane_tree(plane)?;
        for target in tree.cards().into_iter().filter(|card| !tree.is_group(card)) {
            let found = card_data::tabs_of(&card_data_of(&tree, &target))
                .into_iter()
                .find(|tab| {
                    tab["plugin"] == plugin.as_str()
                        // default: a tab stored without params has the params null.
                        && same_json(tab.get("params").unwrap_or(&Value::Null), &wanted)
                });
            if let Some(tab) = found.and_then(|tab| tab["id"].as_str().map(str::to_string)) {
                self.show_layout_tab(&tree, &target, &tab)?;
                return Ok(json!({"card": target, "tab": tab}));
            }
        }
        let card = match params.get("card") {
            // default: an open without card adds the tab to the focused card.
            None => CURRENT,
            Some(card) => card
                .as_str()
                .ok_or_else(|| format!("core.file.open: the card {card} is no card id"))?,
        };
        let card = self.layout_card(&tree, card)?;
        self.changeable(&tree, &card)?;
        let wanted = (!wanted.is_null()).then_some(wanted);
        self.added_tab(&card, &plugin, wanted.as_ref(), plane)
    }

    /// move_layout_tab runs `core.layout.move {tab, card, side}` on the shown space of the plane of the size plane: the target is the
    /// card, or with side its neighbour toward side, and a target that holds the tab, a group card holding the tabs of the cards
    /// inside it, selects it and changes nothing else. Otherwise the tab joins the card as its last tab, as a drop on its centre does,
    /// or the card splits toward side into a new card that holds the tab, as a drop on that edge does; the only tab of a card moves its
    /// card, whose id stays, and a card that the tab leaves without tabs closes. The answer names the card that holds the tab, which is
    /// focused. A move that the layout refuses fails with `tab <id> cannot move to the <side> of <card>`.
    pub(crate) fn move_layout_tab(
        &mut self,
        tab: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let side = params.get("side").and_then(Value::as_str);
        if let Some(side) = side.filter(|side| !SIDES.contains(side)) {
            return Err(unknown_side(side));
        }
        let card = params["card"]
            .as_str()
            .ok_or_else(|| "core.layout.move: the parameter card is no text".to_string())?;
        if self.is_shown_layer(tab) {
            return self.move_layer_tab(tab, card, params, plane);
        }
        let mut tree = self.plane_tree(plane)?;
        let (from, tab) = self.layout_tab(&tree, tab)?;
        let card = self.layout_card(&tree, card)?;
        self.changeable(&tree, &card)?;
        let target = match side {
            Some(side) => tree.neighbour(&card, side),
            None => Some(card.clone()),
        };
        let holds = target.is_some_and(|target| {
            target == from
                || (tree.is_group(&target) && tree.content_inside(&target).contains(&from))
        });
        if holds {
            self.show_layout_tab(&tree, &from, &tab)?;
            return Ok(json!({"card": from, "tab": tab}));
        }
        let refused = |_| {
            format!(
                "tab {tab} cannot move to the {} of {card}",
                // default: a move without a side puts the tab in the centre of the card.
                side.unwrap_or("centre")
            )
        };
        let source = card_data::tabs_of(&card_data_of(&tree, &from));
        let moving = source
            .iter()
            .find(|held| held["id"] == tab.as_str())
            .cloned()
            .ok_or_else(|| format!("card {from} holds no tab {tab}"))?;
        let holder = match side {
            None if !tree.is_group(&card) => {
                let layout = self.shown_layout_mut()?;
                let root = &mut layout["state"]["root"];
                let node = card_node_mut(root, &from)
                    .ok_or_else(|| format!("card {from} is not in the stored layout"))?;
                card_data::remove_tab(&mut node["data"], &tab);
                card_data::settle_active_tab(&mut node["data"]);
                let node = card_node_mut(root, &card)
                    .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
                card_data::append_tab(&mut node["data"], moving);
                // A card that its only tab left closes when the layout can close it, and stays as an empty card otherwise.
                if source.len() == 1 {
                    let mut tree = self.plane_tree(plane)?;
                    if let Ok(closed) = tree.close(&from) {
                        self.store_layout(&tree, &closed)?;
                    }
                }
                card
            }
            _ if source.len() == 1 => {
                let before = tree.stored();
                // default: a move without a side puts the tab in the centre of the card.
                tree.move_card(&from, std::slice::from_ref(&card), side.unwrap_or("centre"))
                    .map_err(refused)?;
                // A card that already stands where the move puts it, such as its vacated slot, stays and nothing is stored.
                if tree.stored() != before {
                    self.store_layout(&tree, &[])?;
                }
                from
            }
            _ => {
                let born = match side {
                    Some(side) => tree.split(&card, side),
                    None => tree.add(&card),
                }
                .map_err(refused)?;
                self.store_layout(&tree, &[])?;
                self.fill_card(&born, moving)?;
                let layout = self.shown_layout_mut()?;
                let node = card_node_mut(&mut layout["state"]["root"], &from)
                    .ok_or_else(|| format!("card {from} is not in the stored layout"))?;
                card_data::remove_tab(&mut node["data"], &tab);
                card_data::settle_active_tab(&mut node["data"]);
                born
            }
        };
        self.shown_layout_mut()?["focusedId"] = json!(holder);
        Ok(json!({"card": holder, "tab": tab}))
    }

    /// added_tab adds a tab of plugin with params to the card id, as `core.card.add-tab` does, and answers the card that holds it,
    /// which the add focused, and the tab.
    fn added_tab(
        &mut self,
        id: &str,
        plugin: &str,
        params: Option<&Value>,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let added = self.add_tab(id, plugin, params, plane)?;
        let card = self
            .opened()
            .and_then(|project| project.active_space())
            .map(|space| space["layout"]["focusedId"].clone())
            // default: a window without an active space has no focused card.
            .unwrap_or(Value::Null);
        Ok(json!({"card": card, "tab": added["tab"]}))
    }

    /// layout_card resolves the card of a layout operation on tree: `current` is the focused card, and a card that is no card of the
    /// plane, or a window sidebar, fails with the place where it is.
    pub(crate) fn layout_card(&self, tree: &GroupTree, id: &str) -> Result<String, String> {
        if id == CURRENT {
            return self
                .opened()
                .and_then(|project| project.active_space())
                .and_then(|space| space["layout"]["focusedId"].as_str())
                .filter(|focused| tree.holds(focused) && !is_place(focused))
                .map(str::to_string)
                .ok_or_else(|| {
                    format!(
                        "card current names no card: window {} has no focused card",
                        self.window
                    )
                });
        }
        if tree.holds(id) && !is_place(id) {
            return Ok(id.to_string());
        }
        Err(self.out_of_layout(id))
    }

    /// layout_tab resolves the tab of a layout operation on tree to its card and itself: `current` is the active tab of the focused
    /// card, and a tab that no card of the plane holds fails with the place where it is.
    pub(crate) fn layout_tab(
        &self,
        tree: &GroupTree,
        id: &str,
    ) -> Result<(String, String), String> {
        if id == CURRENT {
            let card = self.layout_card(tree, id)?;
            let active = card_data::active_tab(&card_data_of(tree, &card))
                .and_then(|tab| tab["id"].as_str().map(str::to_string))
                .ok_or_else(|| {
                    format!(
                        "tab current names no tab: card {card} of window {} has no active tab",
                        self.window
                    )
                })?;
            return Ok((card, active));
        }
        if let Some(card) = tree
            .cards()
            .into_iter()
            .find(|card| holds_tab(&card_data_of(tree, card), id))
        {
            return Ok((card, id.to_string()));
        }
        Err(self.outside("tab", id, &|root| node_holds_tab(root, id)))
    }

    /// show_layout_tab makes tab the active tab of the card card of tree and focuses the card, and leaves a tab that is already active
    /// in the focused card of a shown arrangement as it is. A card that a fullscreen card hides restores the arrangement
    /// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
    pub(crate) fn show_layout_tab(
        &mut self,
        tree: &GroupTree,
        card: &str,
        tab: &str,
    ) -> Result<(), String> {
        let hidden = self.shown_fullscreen(tree).is_some_and(|shown| {
            !tree
                .content_inside(&shown)
                .iter()
                .any(|inside| inside == card)
        });
        let layout = self.shown_layout_mut()?;
        let focused = layout["focusedId"] == card;
        let node = card_node_mut(&mut layout["state"]["root"], card)
            .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
        if node["data"]["activeId"] == tab && focused && !hidden {
            return Ok(());
        }
        node["data"]["activeId"] = json!(tab);
        layout["focusedId"] = json!(card);
        if hidden {
            self.picker = None;
            self.fullscreen = None;
        }
        Ok(())
    }
}

/// holds_tab returns whether the card data data holds the tab id.
fn holds_tab(data: &Value, id: &str) -> bool {
    card_data::tabs_of(data).iter().any(|tab| tab["id"] == id)
}

/// node_holds_tab returns whether a card under the stored node holds the tab id.
fn node_holds_tab(node: &Value, id: &str) -> bool {
    holds_tab(&node["data"], id)
        || node
            .get("inner")
            .is_some_and(|inner| node_holds_tab(inner, id))
        || node["kids"]
            .as_array()
            .is_some_and(|kids| kids.iter().any(|kid| node_holds_tab(&kid["node"], id)))
}
