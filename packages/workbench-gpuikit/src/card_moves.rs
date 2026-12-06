//! The moves of the cards and the boundaries of the shown space ([commands](../../../docs/spec/groups.md#commands)):
//! `core.card.move` moves a content card or a group card beside a target, into a group card, into the place of a content card, or
//! joins its tabs to the tab strip of a content card, and answers its target as resolved after the move
//! ([idempotency](../../../docs/spec/groups.md#idempotency)); `core.boundary.move` and `core.boundary.center` move one line of the
//! grid across every group card.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{
    card_commands::{card_data_of, card_node_mut},
    layout::{grid::target_of, groups::GroupTree, state::Axis},
    shell::Model,
};

/// MOVE_COMMANDS are the commands that [Model::move_command] runs.
pub const MOVE_COMMANDS: [&str; 3] = [
    "core.card.move",
    "core.boundary.move",
    "core.boundary.center",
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
            "core.boundary.move" | "core.boundary.center" => self.boundary(tree, command, params),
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
            .and_then(|at| usize::try_from(at).ok())
            .filter(|at| *at <= count)
            .ok_or_else(|| {
                format!("index {index} is outside the tabs of card {into}, 0 to {count}")
            })?;
        let from = card_data_of(&tree, card);
        let tabs = from["tabs"].as_array().cloned().unwrap_or_default();
        tree.close(card)
            .map_err(|error| format!("card {card} cannot move to strip of {into}: {error}"))?;
        self.store_layout(&tree, &[])?;
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], &into)
            .ok_or_else(|| format!("no card {into}"))?;
        let data = &mut node["data"];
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
