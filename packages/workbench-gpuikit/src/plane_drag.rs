//! The drag of a group header ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)): a press and drag on the
//! name of a group card, which fills its header outside its controls, moves the group card. While it is dragged, each point resolves by the target search
//! of the rule of sizes ([target search](../../../docs/spec/groups.md#target-search)), `core.drag` reports the drag with `tab` `""`,
//! the group card as `card`, the resolved `target` and as `preview` the rectangle that the move gives the group card, and the release
//! runs `core.card.move {card, target, side}` with that target. A release with no target changes nothing and shows no error.

use std::rc::Rc;

use gpui_kit::{App, Pixels, Size, Window};
use serde_json::{Value, json};

use crate::{
    declarations::declarations,
    layout::{
        groups::GroupTree,
        outline::Rect,
        state::Axis,
        targets::{Anchor, DROP_EDGE, DropTarget, TargetOptions},
    },
    settings_controls::Command,
    shell::Model,
};

/// HeaderDrag is the value that GPUI carries while the name of a group card is dragged: the drag command of the name,
/// `core.card.move {card}` of the dragged group card, which the release completes with the target of the drop.
#[derive(Clone, Debug)]
pub struct HeaderDrag {
    pub command: Command,
}

/// HeaderHold starts the drag of the name of a group card: it takes the drag.
pub type HeaderHold = Rc<dyn Fn(&HeaderDrag, &mut Window, &mut App)>;

/// DividerDrag is the value that GPUI carries while a divider is dragged ([drawing](../../../docs/spec/groups.md#drawing)): the drag
/// command of the divider, `core.boundary.move` with the axis and the line of its boundary, and whether the line runs across y, so the
/// pointer moves it along y.
#[derive(Clone, Debug)]
pub struct DividerDrag {
    pub command: Command,
    pub across_y: bool,
}

/// DividerHold starts the drag of a divider: it takes the drag and the point of the pointer along its axis in the stage.
pub type DividerHold = Rc<dyn Fn(&DividerDrag, f64, &mut Window, &mut App)>;

/// DividerDragging is the drag of a divider in progress: its drag command, where its line stood when the drag started (base), the
/// point of the pointer along the axis in the stage where it started (from) and where it is now (at).
#[derive(Clone, Debug, PartialEq)]
pub struct DividerDragging {
    command: Command,
    base: f64,
    from: f64,
    at: f64,
}

impl DividerDragging {
    /// line returns the axis and the line of the boundary that the drag moves, from the params of its command.
    pub fn line(&self) -> Option<(Axis, f64)> {
        let params = &self.command.params;
        Some((
            Axis::parse(params["axis"].as_str()?)?,
            params["line"].as_f64()?,
        ))
    }

    /// position returns where the drag puts the line: where it stood, moved as far as the pointer moved.
    pub fn position(&self) -> f64 {
        self.base + self.at - self.from
    }
}

/// GroupDragging is the drag of a group header in progress: its drag command, the dragged group card, the band where the drag entered
/// its line, the resolved target of the last point and the rectangle that the move to it gives the group card in plane points.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupDragging {
    pub command: Command,
    pub card: String,
    anchor: Option<Anchor>,
    target: Option<DropTarget>,
    preview: Option<Rect>,
}

impl GroupDragging {
    /// move_params returns the parameters of the drag command that the release runs, its params with the target and the side of the
    /// drop, or None for a release with no target.
    pub fn move_params(&self) -> Option<Value> {
        let (target, side) = match self.target.as_ref()? {
            DropTarget::Add { target, side, .. } => (named(target), *side),
            DropTarget::Centre(card) => (json!(card), "centre"),
            // A group card holds no tabs, so a tab strip is no target of it.
            DropTarget::Strip(_) => return None,
        };
        let mut params = self.command.params.clone();
        params["target"] = target;
        params["side"] = json!(side);
        Some(params)
    }

    /// preview returns the rectangle of the drop preview in plane points, or None while the drag has no target.
    pub fn preview(&self) -> Option<Rect> {
        self.preview
    }
}

/// named returns the target of a move as `core.card.move` takes it: one identifier, or the list of the identifiers of the kids of a
/// cut or a run.
fn named(target: &[String]) -> Value {
    match target {
        [one] => json!(one),
        many => json!(many),
    }
}

/// options returns the measures of the target search of a dragged group card: the tab strip of `head-h`, which is part of the body
/// of its card for a group card, the edge share of a body, the band `drop-band` and its margin `drop-band-margin`.
fn options() -> TargetOptions {
    let d = declarations();
    TargetOptions {
        header_px: f64::from(d.number("head-h")),
        edge: DROP_EDGE,
        band: f64::from(d.number("drop-band")),
        band_margin: f64::from(d.number("drop-band-margin")),
        group: true,
    }
}

impl Model {
    /// drag_begin starts the drag of the name of a group card with its drag command, `core.card.move {card}` of the dragged group card.
    pub fn drag_begin(&mut self, command: Command) {
        // default: a drag command without a card drags no group card of the tree, and its release has no target.
        let card = command.params["card"]
            .as_str()
            // default: a drag command without a card drags no group card, and its release has no target.
            .unwrap_or_default()
            .to_string();
        self.dragging = Some(GroupDragging {
            command,
            card,
            anchor: None,
            target: None,
            preview: None,
        });
    }

    /// drag_to resolves the drag in progress at the point x, y of the plane of the size plane: its target and the rectangle that the
    /// move to it gives the group card. A target that the move refuses, as the drawn minimum refuses it, shows no preview and is no
    /// target, so its release changes nothing ([minimum size](../../../docs/spec/groups.md#minimum-size)).
    pub fn drag_to(&mut self, x: f64, y: f64, plane: Option<Size<Pixels>>) -> Result<(), String> {
        let Some(dragging) = self.dragging.as_ref() else {
            return Ok(());
        };
        let tree = self.plane_tree(plane)?;
        let (target, anchor) = tree.drag_at(dragging.anchor.as_ref(), x, y, options());
        let card = dragging.card.clone();
        let resolved = target.and_then(|target| {
            let preview = preview_of(&tree, &card, &target)?;
            Some((target, preview))
        });
        let dragging = self.dragging.as_mut().ok_or("the drag ended")?;
        dragging.anchor = anchor;
        (dragging.target, dragging.preview) = match resolved {
            Some((target, preview)) => (Some(target), Some(preview)),
            None => (None, None),
        };
        Ok(())
    }

    /// divider_hold starts the drag of a divider with its drag command at the point from of the pointer along its axis in the stage, its
    /// line standing at base.
    pub fn divider_hold(&mut self, command: Command, base: f64, from: f64) {
        self.divider_dragging = Some(DividerDragging {
            command,
            base,
            from,
            at: from,
        });
    }

    /// divider_to moves the drag of a divider in progress to the point at of the pointer along its axis in the stage.
    pub fn divider_to(&mut self, at: f64) {
        if let Some(dragging) = self.divider_dragging.as_mut() {
            dragging.at = at;
        }
    }

    /// divider_preview returns the axis and the line of the boundary that the drag of a divider in progress moves and where it puts
    /// it, which the plane draws while the drag lasts, or None without one.
    pub fn divider_preview(&self) -> Option<(Axis, f64, f64)> {
        let dragging = self.divider_dragging.as_ref()?;
        let (axis, line) = dragging.line()?;
        Some((axis, line, dragging.position()))
    }

    /// divider_release ends the drag of a divider in progress and returns its drag command and the position where it leaves the line,
    /// which the release runs once ([minimum size](../../../docs/spec/groups.md#minimum-size)), or None without one.
    pub fn divider_release(&mut self) -> Option<(Command, f64)> {
        let dragging = self.divider_dragging.take()?;
        let position = dragging.position();
        Some((dragging.command, position))
    }

    /// drag_end ends the drag in progress and returns it.
    pub fn drag_end(&mut self) -> Option<GroupDragging> {
        self.dragging.take()
    }

    /// drag_status returns the value of `core.drag`: the drag of a group header with `tab` `""`, the group card, its target with the
    /// zone of its side and its preview in plane points, or null without a drag.
    pub fn drag_status(&self) -> Value {
        let Some(dragging) = self.dragging.as_ref() else {
            return Value::Null;
        };
        let target = dragging
            .move_params()
            .map(|params| json!({"card": params["target"], "zone": params["side"]}));
        let preview = dragging
            .preview
            .map(|rect| json!({"x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h}));
        json!({"tab": "", "card": dragging.card, "moved": true, "target": target, "preview": preview})
    }
}

/// preview_of returns the drawn rectangle that the move of the group card card to target gives it on tree: its own rectangle for its
/// vacated slot, or None when the layout refuses the move ([target search](../../../docs/spec/groups.md#target-search)).
fn preview_of(tree: &GroupTree, card: &str, target: &DropTarget) -> Option<Rect> {
    let (target, side) = match target {
        DropTarget::Add { target, side, .. } => (target.clone(), *side),
        DropTarget::Centre(id) => (vec![id.clone()], "centre"),
        DropTarget::Strip(_) => return None,
    };
    if tree.grid().vacates(card, &target, side) {
        return tree.rect(card);
    }
    let mut moved = tree.clone();
    // silent: a target that the move refuses draws no preview, and the drop reports the refusal.
    moved.move_card(card, &target, side).ok()?;
    moved.rect(card)
}
