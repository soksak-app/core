//! The tree of the content cards of a layout, the `root` of the `layout` of a window snapshot
//! ([window snapshot](../../../../docs/spec/exposure.md#window-snapshot)): a cut along `x` is a row, a cut along `y`
//! a column, and a card whose id is a window side is a place card outside the tree.

use serde_json::{Value, json};
use soksak_sok::json_write::Finite;

use super::state::{Axis, Node};

/// The ids of the place cards, the window sidebars.
pub const PLACE_CARDS: [&str; 4] = ["left", "right", "top", "bottom"];

/// Whether `id` names a place card.
pub fn is_place(id: &str) -> bool {
    PLACE_CARDS.contains(&id)
}

/// The tree of the content cards of `root` without frames and tabs: a split `{direction, size, children}` and a
/// card `{card, size}`, where each size is the share of the node among the content of its split. `None` when the
/// layout holds no content card, and the refusal of a share JSON cannot carry with its path.
pub fn content_tree(root: &Node) -> Result<Option<Value>, String> {
    let Some(mut tree) = content(root)? else {
        return Ok(None);
    };
    tree["size"] = json!(1.0);
    Ok(Some(tree))
}

fn content(node: &Node) -> Result<Option<Value>, String> {
    match node {
        Node::Card(card) if is_place(&card.id) => Ok(None),
        Node::Card(card) => Ok(Some(json!({"card": card.id}))),
        // A group card is a member of its level: its inner node stands in its place.
        Node::Box { inner, .. } => content(inner),
        Node::Cut { axis, kids } => {
            let mut kept: Vec<(f64, Value)> = Vec::new();
            for (share, kid) in kids {
                if let Some(tree) = content(kid)? {
                    kept.push((*share, tree));
                }
            }
            if kept.len() <= 1 {
                return Ok(kept.into_iter().next().map(|(_, tree)| tree));
            }
            let total: f64 = kept.iter().map(|(share, _)| share).sum();
            let mut children = Vec::new();
            for (share, mut tree) in kept {
                tree["size"] = json!(Finite::at("size", share / total)?);
                children.push(tree);
            }
            let direction = match axis {
                Axis::X => "row",
                Axis::Y => "column",
            };
            Ok(Some(json!({"direction": direction, "children": children})))
        }
    }
}
