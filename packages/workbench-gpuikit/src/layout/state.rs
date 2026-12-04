//! The state of a grid: its slicing tree `{root}` ([the model](../../../../packages/soksak/docs/layout.md#the-model)).
//! The reader accepts only this form and refuses another with the reason of the layout library.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use super::number::text;

/// The axis of a cut: `x` divides along the width, `y` along the height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

impl Axis {
    pub fn parse(name: &str) -> Option<Axis> {
        match name {
            "x" => Some(Axis::X),
            "y" => Some(Axis::Y),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
        }
    }
}

/// A card of the tree. `data` is `None` when the card has no member `data`, and `Some(Value::Null)` when it holds
/// `null`, so a stored card is written back as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub data: Option<Value>,
    pub fixed: bool,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

/// A node of the slicing tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Card(Card),
    /// A rectangle of the host around its inner node, such as a group card.
    Box {
        id: String,
        data: Option<Value>,
        inner: Box<Node>,
    },
    /// A cut along its axis into its kids, each with its share of the extent of the cut.
    Cut {
        axis: Axis,
        kids: Vec<(f64, Node)>,
    },
}

/// The shares of a cut sum to 1 within a billionth.
const SHARE_SUM: f64 = 1e-9;

impl Node {
    /// The cards of the subtree in the order of the tree.
    pub fn cards(&self) -> Vec<&Card> {
        let mut cards = Vec::new();
        self.walk_cards(&mut cards);
        cards
    }

    fn walk_cards<'a>(&'a self, cards: &mut Vec<&'a Card>) {
        match self {
            Node::Card(card) => cards.push(card),
            Node::Box { inner, .. } => inner.walk_cards(cards),
            Node::Cut { kids, .. } => kids.iter().for_each(|(_, kid)| kid.walk_cards(cards)),
        }
    }

    /// The node in the stored form.
    pub fn to_json(&self) -> Value {
        match self {
            Node::Card(card) => {
                let mut node = Map::new();
                node.insert("card".into(), Value::String(card.id.clone()));
                node.insert("fixed".into(), Value::Bool(card.fixed));
                if let Some(data) = &card.data {
                    node.insert("data".into(), data.clone());
                }
                if let Some(width) = card.width {
                    node.insert("width".into(), json!(width));
                }
                if let Some(height) = card.height {
                    node.insert("height".into(), json!(height));
                }
                Value::Object(node)
            }
            Node::Box { id, data, inner } => {
                let mut node = Map::new();
                node.insert("box".into(), Value::String(id.clone()));
                if let Some(data) = data {
                    node.insert("data".into(), data.clone());
                }
                node.insert("inner".into(), inner.to_json());
                Value::Object(node)
            }
            Node::Cut { axis, kids } => json!({
                "cut": axis.name(),
                "kids": kids.iter().map(|(share, kid)| json!({"share": share, "node": kid.to_json()})).collect::<Vec<_>>(),
            }),
        }
    }
}

/// Reads the state `{root}`.
pub fn read_state(state: &Value) -> Result<Node, String> {
    let Value::Object(members) = state else {
        return Err(format!(
            "soksak: the state {} is not {{root}}",
            compact(state)
        ));
    };
    if members.contains_key("xs") || members.contains_key("ys") || members.contains_key("cards") {
        return Err("soksak: the state holds xs, ys and cards, which is the earlier form; the state is {root}".into());
    }
    if members.contains_key("paidBy") {
        return Err(
            "soksak: the state holds paidBy, which the layout does not record; the state is {root}"
                .into(),
        );
    }
    let others: Vec<&str> = members
        .keys()
        .filter(|key| *key != "root")
        .map(String::as_str)
        .collect();
    if !others.is_empty() {
        return Err(format!(
            "soksak: the state holds {}; the state is {{root}}",
            others.join(", ")
        ));
    }
    let Some(root) = members.get("root") else {
        return Err("soksak: the state holds no root; the state is {root}".into());
    };
    let node = read_node(root, "root")?;
    let mut ids = HashSet::new();
    check_ids(&node, &mut ids)?;
    Ok(node)
}

fn check_ids(node: &Node, ids: &mut HashSet<String>) -> Result<(), String> {
    let id = match node {
        Node::Card(card) => Some(&card.id),
        Node::Box { id, .. } => Some(id),
        Node::Cut { .. } => None,
    };
    if let Some(id) = id
        && !ids.insert(id.clone())
    {
        return Err(format!("soksak: card {id} is stored twice"));
    }
    match node {
        Node::Card(_) => Ok(()),
        Node::Box { inner, .. } => check_ids(inner, ids),
        Node::Cut { kids, .. } => kids.iter().try_for_each(|(_, kid)| check_ids(kid, ids)),
    }
}

fn compact(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn not_a_node(value: &Value) -> String {
    format!(
        "soksak: the node {} is not a card, a box or a cut",
        compact(value)
    )
}

fn size(value: Option<&Value>, node: &Value) -> Result<Option<f64>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => match number.as_f64() {
            Some(px) if px.is_finite() && px >= 0.0 => Ok(Some(px)),
            _ => Err(not_a_node(node)),
        },
        Some(_) => Err(not_a_node(node)),
    }
}

fn read_node(value: &Value, path: &str) -> Result<Node, String> {
    let Value::Object(members) = value else {
        return Err(not_a_node(value));
    };
    if let Some(id) = members.get("card") {
        let Value::String(id) = id else {
            return Err(not_a_node(value));
        };
        if members
            .keys()
            .any(|key| !matches!(key.as_str(), "card" | "data" | "fixed" | "width" | "height"))
        {
            return Err(not_a_node(value));
        }
        let fixed = match members.get("fixed") {
            None => false,
            Some(Value::Bool(fixed)) => *fixed,
            Some(_) => return Err(not_a_node(value)),
        };
        return Ok(Node::Card(Card {
            id: id.clone(),
            data: members.get("data").cloned(),
            fixed,
            width: size(members.get("width"), value)?,
            height: size(members.get("height"), value)?,
        }));
    }
    if let Some(id) = members.get("box") {
        let Value::String(id) = id else {
            return Err(not_a_node(value));
        };
        if members
            .keys()
            .any(|key| !matches!(key.as_str(), "box" | "data" | "inner"))
        {
            return Err(not_a_node(value));
        }
        let Some(inner) = members.get("inner") else {
            return Err(not_a_node(value));
        };
        let inner = read_node(inner, &format!("{path}.inner"))?;
        return Ok(Node::Box {
            id: id.clone(),
            data: members.get("data").cloned(),
            inner: Box::new(inner),
        });
    }
    if let Some(axis) = members.get("cut") {
        let Some(axis) = axis.as_str().and_then(Axis::parse) else {
            return Err(not_a_node(value));
        };
        if members
            .keys()
            .any(|key| !matches!(key.as_str(), "cut" | "kids"))
        {
            return Err(not_a_node(value));
        }
        let Some(Value::Array(items)) = members.get("kids") else {
            return Err(not_a_node(value));
        };
        let not_canonical =
            |reason: String| format!("soksak: the cut {path} is not canonical: {reason}");
        if items.len() < 2 {
            return Err(not_canonical(format!(
                "it has {} kids, fewer than two",
                items.len()
            )));
        }
        let mut kids = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let Value::Object(kid) = item else {
                return Err(not_a_node(item));
            };
            let (Some(share), Some(node)) = (kid.get("share"), kid.get("node")) else {
                return Err(not_a_node(item));
            };
            let Some(share) = share.as_f64() else {
                return Err(not_canonical(format!(
                    "kid {index} has the share {}",
                    compact(share)
                )));
            };
            if share.is_nan() || share <= 0.0 || !share.is_finite() {
                return Err(not_canonical(format!(
                    "kid {index} has the share {}",
                    text(share)
                )));
            }
            let node = read_node(node, &format!("{path}.kids[{index}]"))?;
            if let Node::Cut { axis: inner, .. } = &node
                && *inner == axis
            {
                return Err(not_canonical(format!(
                    "kid {index} is a cut along {}",
                    axis.name()
                )));
            }
            kids.push((share, node));
        }
        let sum: f64 = kids.iter().map(|(share, _)| share).sum();
        if (sum - 1.0).abs() > SHARE_SUM {
            return Err(not_canonical(format!("the shares sum to {}", text(sum))));
        }
        return Ok(Node::Cut { axis, kids });
    }
    Err(not_a_node(value))
}
