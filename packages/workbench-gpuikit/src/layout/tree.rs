//! The tree of the content cards of a layout, the `root` of the `layout` of a window snapshot
//! ([window snapshot](../../../../docs/spec/exposure.md#window-snapshot)): a cut along `x` is a row, a cut along `y`
//! a column, and a card whose id is a window side is a place card outside the tree.

use serde_json::{Value, json};

use super::state::{Axis, Node};

/// The ids of the place cards, the window sidebars.
pub const PLACE_CARDS: [&str; 4] = ["left", "right", "top", "bottom"];

/// Whether `id` names a place card.
pub fn is_place(id: &str) -> bool {
    PLACE_CARDS.contains(&id)
}

/// The tree of the content cards of `root` without frames and tabs: a split `{direction, size, children}` and a
/// card `{card, size}`, where each size is the share of the node among the content of its split. `None` when the
/// layout holds no content card.
pub fn content_tree(root: &Node) -> Option<Value> {
    let mut tree = content(root)?;
    tree["size"] = json!(1.0);
    Some(tree)
}

fn content(node: &Node) -> Option<Value> {
    match node {
        Node::Card(card) if is_place(&card.id) => None,
        Node::Card(card) => Some(json!({"card": card.id})),
        // A group card is a member of its level: its inner node stands in its place.
        Node::Box { inner, .. } => content(inner),
        Node::Cut { axis, kids } => {
            let kept: Vec<(f64, Value)> = kids
                .iter()
                .filter_map(|(share, kid)| content(kid).map(|tree| (*share, tree)))
                .collect();
            if kept.len() <= 1 {
                return kept.into_iter().next().map(|(_, tree)| tree);
            }
            let total: f64 = kept.iter().map(|(share, _)| share).sum();
            let children: Vec<Value> = kept
                .into_iter()
                .map(|(share, mut tree)| {
                    tree["size"] = json!(share / total);
                    tree
                })
                .collect();
            let direction = match axis {
                Axis::X => "row",
                Axis::Y => "column",
            };
            Some(json!({"direction": direction, "children": children}))
        }
    }
}
