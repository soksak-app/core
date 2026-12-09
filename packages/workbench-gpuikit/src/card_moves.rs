//! The moves of the cards and the boundaries of the shown space ([commands](../../../docs/spec/groups.md#commands)):
//! `core.card.move` moves a content card or a group card beside a target, into a group card, into the place of a content card, or
//! joins its tabs to the tab strip of a content card, and answers its target as resolved after the move
//! ([idempotency](../../../docs/spec/groups.md#idempotency)); `core.boundary.move` and `core.boundary.center` move one line of the
//! grid across every group card. `core.tab.move` moves a tab into the tab strip or to the end of the tabs of a content card, or into a
//! new card beside a node, the only tab of a card moving its card ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{
    card_commands::{card_data_of, card_node_mut},
    layout::{card_data, grid::target_of, groups::GroupTree, state::Axis, tree::is_place},
    shell::Model,
};

/// ZONES are the zones of `core.tab.move`.
const ZONES: [&str; 6] = ["centre", "left", "right", "top", "bottom", "strip"];

/// MOVE_COMMANDS are the commands that [Model::move_command] runs.
pub const MOVE_COMMANDS: [&str; 5] = [
    "core.card.move",
    "core.tab.move",
    "core.boundary.move",
    "core.boundary.center",
    "core.grid.size",
];

impl Model {
    /// move_command runs the command command of [MOVE_COMMANDS] with params on the shown space, whose plane the last frame drew at
    /// the size plane, and returns its answer.
    pub fn move_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let tree = self.plane_tree(plane)?;
        match command {
            "core.card.move" => self.move_card(tree, params),
            "core.tab.move" => self.move_tab(tree, params, plane),
            "core.boundary.move" | "core.boundary.center" => self.boundary(tree, command, params),
            "core.grid.size" => self.grid_size(tree, params),
            _ => Err(format!("{command} is no move of a card or a boundary")),
        }
    }

    /// boundary reads the axis and the line of `core.boundary.move` or `core.boundary.center` and runs it on tree.
    fn boundary(
        &mut self,
        tree: GroupTree,
        command: &str,
        params: &Value,
    ) -> Result<Value, String> {
        let axis = params["axis"]
            .as_str()
            .and_then(Axis::parse)
            .ok_or_else(|| format!("{command}: the parameter axis is not x or y"))?;
        let line = params["line"]
            .as_i64()
            .ok_or_else(|| format!("{command}: the parameter line is no integer"))?;
        self.move_line(tree, command, axis, line as f64, params)
    }

    /// grid_size runs `core.grid.size {card, axis, size}` on tree: the content card takes the size in points on the axis and the
    /// window stores the layout when it changed, as the page sets the size on its grid; a card that the grid does not hold, an axis
    /// other than x or y and a size that is no finite number from zero fail with `cannot size <card> on <axis>`, the text of the page.
    fn grid_size(&mut self, mut tree: GroupTree, params: &Value) -> Result<Value, String> {
        let shown = |value: &Value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let refused = || {
            format!(
                "cannot size {} on {}",
                shown(&params["card"]),
                shown(&params["axis"])
            )
        };
        let card = params["card"].as_str().ok_or_else(refused)?;
        let axis = params["axis"]
            .as_str()
            .and_then(Axis::parse)
            .ok_or_else(refused)?;
        let size = params["size"].as_f64().ok_or_else(refused)?;
        let before = tree.stored();
        if !tree.set_size(card, Some(axis), Some(size)) {
            return Err(refused());
        }
        if tree.stored() != before {
            self.store_layout(&tree, &[])?;
        }
        Ok(Value::Null)
    }

    /// move_card runs `core.card.move {card, target, side, index}` on tree. A move that changes the layout stores it and focuses the
    /// moved card, or for a group card the first content card inside it, and a move to where the card stands changes nothing and
    /// keeps the focus ([focus](../../../docs/spec/groups.md#focus)). The exchange with a content card answers `{card}`, and every
    /// other move answers `{card, target, side}` with the vacated slot of the card after the move.
    fn move_card(&mut self, mut tree: GroupTree, params: &Value) -> Result<Value, String> {
        let card = params["card"]
            .as_str()
            .ok_or("core.card.move: the parameter card is no text")?
            .to_string();
        let side = params["side"]
            .as_str()
            .ok_or("core.card.move: the parameter side is no text")?;
        let target = target_of(&params["target"]);
        for id in std::iter::once(&card).chain(&target) {
            if !tree.holds(id) {
                return Err(self.out_of_layout(id));
            }
        }
        self.changeable(&tree, &card)?;
        if params.get("index").is_some() && side != "strip" {
            return Err("index is given with side strip only".to_string());
        }
        if side == "strip" {
            return self.join_strip(tree, &card, &target, params.get("index"));
        }
        let exchange = side == "centre"
            && !tree.is_group(&target[0])
            && !tree.grid().vacates(&card, &target, side);
        let before = tree.stored();
        tree.move_card(&card, &target, side)?;
        if tree.stored() != before {
            self.store_layout(&tree, &[])?;
            self.focus_card(Some((&tree, &card)))?;
        }
        if exchange {
            return Ok(json!({"card": card}));
        }
        let (slot, toward) = tree.grid().vacated_slot(&card);
        let slot = match slot.as_slice() {
            [one] => json!(one),
            _ => json!(slot),
        };
        Ok(json!({"card": card, "target": slot, "side": toward}))
    }

    /// move_tab runs `core.tab.move {tab, card, zone, index?}` on tree. A tab that moves into the tab strip of a content card at index,
    /// the place among the other tabs of the card, or to the end of its tabs with the zone centre, is its selected tab and is answered
    /// by that card with the zone strip and its index; the card that its only tab left closes when the layout can close it. A tab
    /// that moves to a side of a node, or to the centre of a group card, moves into a new card that the layout puts there, and the
    /// only tab of a card moves its card, which keeps its id; both are answered by the vacated slot of their card. The card that holds
    /// the tab is focused ([idempotency](../../../docs/spec/groups.md#idempotency)).
    fn move_tab(
        &mut self,
        mut tree: GroupTree,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let tab = params["tab"]
            .as_str()
            .ok_or("core.tab.move: the parameter tab is no text")?;
        let zone = params["zone"]
            .as_str()
            .ok_or("core.tab.move: the parameter zone is no text")?;
        if !ZONES.contains(&zone) {
            return Err(format!(
                "core.tab.move: the zone {zone} is not centre, left, right, top, bottom or strip"
            ));
        }
        let target = target_of(&params["card"]);
        if target.is_empty() {
            return Err("core.tab.move: the parameter card names no card".to_string());
        }
        for id in &target {
            if !tree.holds(id) {
                return Err(self.out_of_layout(id));
            }
            if is_place(id) {
                return Err(format!(
                    "card {id} is a window sidebar; a card does not move beside it"
                ));
            }
        }
        if self.is_loose_layer(tab) {
            return self.move_loose_tab(&tree, tab, &target, zone, params.get("index"), plane);
        }
        let (from, tab) = self.layout_tab(&tree, tab)?;
        self.changeable(&tree, &from)?;
        let joins = zone == "strip" || (zone == "centre" && !tree.is_group(&target[0]));
        if joins && target.len() > 1 {
            return Err(format!(
                "tab {tab} moves to the {zone} of one card, not of {}",
                target.join(", ")
            ));
        }
        if zone == "strip" && tree.is_group(&target[0]) {
            return Err(format!(
                "card {} is a group and has no tab strip",
                target[0]
            ));
        }
        match (zone, params.get("index")) {
            ("strip", None) => return Err("index is required with zone strip".to_string()),
            (zone, Some(_)) if zone != "strip" => {
                return Err("index is given with zone strip only".to_string());
            }
            _ => {}
        }
        let source = card_data::tabs_of(&card_data_of(&tree, &from));
        let mut moving = source
            .iter()
            .find(|held| held["id"] == tab.as_str())
            .cloned()
            .ok_or_else(|| format!("card {from} holds no tab {tab}"))?;
        // The tab of a layer that stays in its home card changes only its place, and one that leaves it ends the layer
        // ([layers](../../../docs/spec/plugins.md#layers)).
        let layered = card_data::is_layer_tab(&moving);
        if layered && !(joins && target[0] == from) {
            if let Some(members) = moving.as_object_mut() {
                members.remove("layer");
            }
        }
        if joins {
            let into = target[0].clone();
            let others = card_data::tabs_of(&card_data_of(&tree, &into))
                .iter()
                .filter(|held| held["id"] != tab.as_str())
                .count();
            let at = match params.get("index") {
                Some(index) => index
                    .as_i64()
                    // silent: an index that is no usize is refused below as outside the tabs.
                    .and_then(|at| usize::try_from(at).ok())
                    .filter(|at| *at <= others)
                    .ok_or_else(|| {
                        format!("index {index} is outside the tabs of card {into}, 0 to {others}")
                    })?,
                None => others,
            };
            if layered && into == from {
                let layout = self.shown_layout_mut()?;
                let node = card_node_mut(&mut layout["state"]["root"], &from)
                    .ok_or_else(|| format!("card {from} is not in the stored layout"))?;
                // default: a card without tabs holds none.
                let mut held = node["data"]["tabs"].as_array().cloned().unwrap_or_default();
                if zone == "strip" {
                    held.retain(|held| held["id"] != tab.as_str());
                    held.insert(at, moving);
                    node["data"]["tabs"] = Value::Array(held.clone());
                }
                // default: the tab that the card holds has a place.
                let index = held
                    .iter()
                    .position(|held| held["id"] == tab.as_str())
                    // default: the card holds the moved tab, so the tab has a place in it.
                    .unwrap_or_default();
                return Ok(json!({"tab": tab, "card": from, "zone": "strip", "index": index}));
            }
            let layout = self.shown_layout_mut()?;
            let root = &mut layout["state"]["root"];
            let node = card_node_mut(root, &from)
                .ok_or_else(|| format!("card {from} is not in the stored layout"))?;
            card_data::remove_tab(&mut node["data"], &tab);
            card_data::settle_active_tab(&mut node["data"]);
            let node = card_node_mut(root, &into)
                .ok_or_else(|| format!("card {into} is not in the stored layout"))?;
            let data = &mut node["data"];
            // default: a card without tabs holds none.
            let mut held = data["tabs"].as_array().cloned().unwrap_or_default();
            held.insert(at, moving);
            data["tabs"] = Value::Array(held);
            data["activeId"] = json!(tab);
            layout["focusedId"] = json!(into);
            // A card that its only tab left closes when the layout can close it, and stays as an empty card otherwise.
            if source.len() == 1 && from != into {
                let mut tree = self.plane_tree(plane)?;
                if let Ok(closed) = tree.close(&from) {
                    self.store_layout(&tree, &closed)?;
                }
            }
            return Ok(json!({"tab": tab, "card": into, "zone": "strip", "index": at}));
        }
        let refused = |error: String| {
            format!(
                "tab {tab} cannot move to the {zone} of {}: {error}",
                target.join(", ")
            )
        };
        let holder = match source.len() {
            1 => {
                let before = tree.stored();
                tree.move_card(&from, &target, zone).map_err(refused)?;
                // A card that already stands where the move puts it, such as its vacated slot, stays and nothing is stored.
                if tree.stored() != before {
                    self.store_layout(&tree, &[])?;
                }
                // The only tab of a card moves its card, whose id stays: a layer tab ends its layer and the card selects it.
                if layered {
                    let layout = self.shown_layout_mut()?;
                    let node = card_node_mut(&mut layout["state"]["root"], &from)
                        .ok_or_else(|| format!("card {from} is not in the stored layout"))?;
                    node["data"]["tabs"] = json!([moving]);
                    node["data"]["activeId"] = json!(tab);
                }
                from
            }
            _ => {
                let born = tree.insert(&target, zone).map_err(refused)?;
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
        let (slot, toward) = tree.grid().vacated_slot(&holder);
        let slot = match slot.as_slice() {
            [one] => json!(one),
            _ => json!(slot),
        };
        Ok(json!({"tab": tab, "card": slot, "zone": toward}))
    }

    /// move_loose_tab runs `core.tab.move` of the tab of a layer without a home: every move ends the layer by the rules of the move
    /// ([layers](../../../docs/spec/plugins.md#layers)). The centre and the strip of a card take the tab into it, at index for the
    /// strip, and an edge of a card, or the centre of a group card, puts it into a new card there. The answer is that of a move of a
    /// tab of a card.
    fn move_loose_tab(
        &mut self,
        tree: &GroupTree,
        tab: &str,
        target: &[String],
        zone: &str,
        index: Option<&Value>,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        if target.len() > 1 {
            return Err(format!(
                "tab {tab} moves to the {zone} of one card, not of {}",
                target.join(", ")
            ));
        }
        let card = target[0].as_str();
        match (zone, index) {
            ("strip", None) => return Err("index is required with zone strip".to_string()),
            (zone, Some(_)) if zone != "strip" => {
                return Err("index is given with zone strip only".to_string());
            }
            _ => {}
        }
        if zone == "strip" && tree.is_group(card) {
            return Err(format!("card {card} is a group and has no tab strip"));
        }
        let at = match index {
            Some(index) => {
                let count = card_data::tabs_of(&card_data_of(tree, card)).len();
                Some(
                    index
                        .as_i64()
                        // silent: an index that is no usize is refused below as outside the tabs.
                        .and_then(|at| usize::try_from(at).ok())
                        .filter(|at| *at <= count)
                        .ok_or_else(|| {
                            format!(
                                "index {index} is outside the tabs of card {card}, 0 to {count}"
                            )
                        })?,
                )
            }
            None => None,
        };
        let params = match zone {
            "strip" | "centre" => json!({"tab": tab, "card": card}),
            side => json!({"tab": tab, "card": card, "side": side}),
        };
        let moved = self.move_layer_tab(tab, card, &params, plane)?;
        // default: a move answers the card that holds the tab.
        let holder = moved["card"].as_str().unwrap_or_default().to_string();
        if let Some(at) = at {
            let layout = self.shown_layout_mut()?;
            let node = card_node_mut(&mut layout["state"]["root"], &holder)
                .ok_or_else(|| format!("card {holder} is not in the stored layout"))?;
            // default: a card without tabs holds none.
            let mut held = node["data"]["tabs"].as_array().cloned().unwrap_or_default();
            if let Some(from) = held.iter().position(|held| held["id"] == tab) {
                let moving = held.remove(from);
                held.insert(at, moving);
                node["data"]["tabs"] = Value::Array(held);
            }
        }
        let tree = self.plane_tree(plane)?;
        let held = card_data::tabs_of(&card_data_of(&tree, &holder));
        if held.len() > 1 {
            // default: the card that holds the tab has a place for it.
            let index = held
                .iter()
                .position(|held| held["id"] == tab)
                // default: the holder card holds the tab, so the tab has a place in it.
                .unwrap_or_default();
            return Ok(json!({"tab": tab, "card": holder, "zone": "strip", "index": index}));
        }
        let (slot, toward) = tree.grid().vacated_slot(&holder);
        let slot = match slot.as_slice() {
            [one] => json!(one),
            _ => json!(slot),
        };
        Ok(json!({"tab": tab, "card": slot, "zone": toward}))
    }

    /// join_strip joins every tab of the content card card, in its order, to the tab strip of the one content card of target at index,
    /// makes the active tab of card the active tab of that card, closes card, focuses that card and answers `{card}` with it.
    fn join_strip(
        &mut self,
        mut tree: GroupTree,
        card: &str,
        target: &[String],
        index: Option<&Value>,
    ) -> Result<Value, String> {
        tree.check_move(card, target, "strip")?;
        let into = target[0].clone();
        let index = index.ok_or("index is required with side strip")?;
        let into_data = card_data_of(&tree, &into);
        let count = into_data["tabs"].as_array().map_or(0, Vec::len);
        let at = index
            .as_i64()
            // silent: an index that is no usize is refused below as outside the tabs.
            .and_then(|at| usize::try_from(at).ok())
            .filter(|at| *at <= count)
            .ok_or_else(|| {
                format!("index {index} is outside the tabs of card {into}, 0 to {count}")
            })?;
        let from = card_data_of(&tree, card);
        // default: a card without tabs holds none.
        let tabs = from["tabs"].as_array().cloned().unwrap_or_default();
        tree.close(card)
            .map_err(|error| format!("card {card} cannot move to strip of {into}: {error}"))?;
        self.store_layout(&tree, &[])?;
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], &into)
            .ok_or_else(|| format!("no card {into}"))?;
        let data = &mut node["data"];
        // default: a card without tabs holds none.
        let mut joined = data["tabs"].as_array().cloned().unwrap_or_default();
        joined.splice(at..at, tabs);
        data["tabs"] = Value::Array(joined);
        // A card without an active tab gives the target no selected tab, and the target keeps its own.
        if !from["activeId"].is_null() {
            data["activeId"] = from["activeId"].clone();
        }
        layout["focusedId"] = json!(into);
        Ok(json!({"card": into}))
    }

    /// move_line runs `core.boundary.move {axis, line, position}` or `core.boundary.center {axis, line}` on tree: the group tree moves
    /// the whole line and stops where a card would be drawn below its minimum or the groups would lose their form
    /// ([minimum size](../../../docs/spec/groups.md#minimum-size)); the window stores the layout when the line moved and answers
    /// `{position}`, where the line stands.
    fn move_line(
        &mut self,
        mut tree: GroupTree,
        command: &str,
        axis: Axis,
        line: f64,
        params: &Value,
    ) -> Result<Value, String> {
        if !tree.grid().has_boundary(axis, line) {
            let name = match axis {
                Axis::X => "x",
                Axis::Y => "y",
            };
            return Err(format!("no {name} boundary at line {line}"));
        }
        let before = tree.stored();
        let position = match command {
            "core.boundary.move" => {
                let position = params["position"]
                    .as_f64()
                    .ok_or_else(|| format!("{command}: the parameter position is no number"))?;
                tree.move_boundary(axis, line, position)
            }
            _ => tree.center_boundary(axis, line),
        };
        if tree.stored() != before {
            self.store_layout(&tree, &[])?;
        }
        Ok(json!({"position": position}))
    }
}
