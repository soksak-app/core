//! The drag of a group header ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)): a press and drag on the
//! header of a group card outside its controls moves the group card. While it is dragged, each point resolves by the target search
//! of the rule of sizes ([target search](../../../docs/spec/groups.md#target-search)), `core.drag` reports the drag with `tab` `""`,
//! the group card as `card`, the resolved `target` and as `preview` the rectangle that the move gives the group card, and the release
//! runs `core.card.move {card, target, side}` with that target. A release with no target changes nothing and shows no error.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{
    declarations::declarations,
    layout::{
        groups::GroupTree,
        outline::Rect,
        targets::{Anchor, DROP_EDGE, DropTarget, TargetOptions},
    },
    shell::Model,
};

/// HeaderDrag is the value that GPUI carries while the header of the group card `card` is dragged.
#[derive(Clone, Debug)]
pub struct HeaderDrag {
    pub card: String,
}

/// GroupDragging is the drag of a group header in progress: the dragged group card, the band where the drag entered its line, the
/// resolved target of the last point and the rectangle that the move to it gives the group card in plane points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupDragging {
    pub card: String,
    anchor: Option<Anchor>,
    target: Option<DropTarget>,
    preview: Option<Rect>,
}

impl GroupDragging {
    /// move_params returns the parameters of the `core.card.move` that the release runs, or None for a release with no target.
    pub fn move_params(&self) -> Option<Value> {
        let (target, side) = match self.target.as_ref()? {
            DropTarget::Add { target, side, .. } => (named(target), *side),
            DropTarget::Centre(card) => (json!(card), "centre"),
            // A group card holds no tabs, so a tab strip is no target of it.
            DropTarget::Strip(_) => return None,
        };
        Some(json!({"card": self.card, "target": target, "side": side}))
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
    /// drag_begin starts the drag of the header of the group card card.
    pub fn drag_begin(&mut self, card: &str) {
        self.dragging = Some(GroupDragging {
            card: card.to_string(),
            ..GroupDragging::default()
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

    /// drag_end ends the drag in progress and returns it.
    pub fn drag_end(&mut self) -> Option<GroupDragging> {
        self.dragging.take()
    }

    /// drag_status returns the value of `core.drag`: the drag of a group header with `tab` `""`, the group card, its target with the
    /// zone of its side and its preview in plane points, or null without a drag, and the refusal of a preview JSON cannot carry
    /// with its path.
    pub fn drag_status(&self) -> Result<Value, String> {
        let Some(dragging) = self.dragging.as_ref() else {
            return Ok(Value::Null);
        };
        let target = dragging
            .move_params()
            .map(|params| json!({"card": params["target"], "zone": params["side"]}));
        let preview = match dragging.preview {
            Some(rect) => {
                let [x, y, w, h] = rect.finite("preview")?;
                json!({"x": x, "y": y, "w": w, "h": h})
            }
            None => Value::Null,
        };
        Ok(
            json!({"tab": "", "card": dragging.card, "moved": true, "target": target, "preview": preview}),
        )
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
