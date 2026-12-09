//! The state of a grid: its slicing tree `{root}` ([the model](../../../../packages/soksak/docs/layout.md#the-model)).
//! The reader accepts only this form and refuses another with the reason of the layout library.

use std::collections::HashSet;

use serde_json::{Map, Value, json};
use soksak_sok::json_write::Finite;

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
    /// The declared px sizes: finite, refused with their path where they enter, so the tree writes them into JSON as
    /// they are ([rules](../../../../docs/spec/hosts.md#rules)).
    pub width: Option<Finite>,
    pub height: Option<Finite>,
}

impl Card {
    /// The px size that the card declares on `axis`.
    pub fn size(&self, axis: Axis) -> Option<f64> {
        match axis {
            Axis::X => self.width,
            Axis::Y => self.height,
        }
        .map(Finite::get)
    }

    /// Declares the px size of the card on `axis`, or removes it with `None`.
    pub fn set_size(&mut self, axis: Axis, size: Option<Finite>) {
        match axis {
            Axis::X => self.width = size,
            Axis::Y => self.height = size,
        }
    }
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

    /// The node in the stored form; refuses a share of a cut that JSON cannot carry with its path below the node, such as
    /// `kids[1].share`, instead of writing it as null ([rules](../../../../docs/spec/hosts.md#rules)).
    pub fn to_json(&self) -> Result<Value, String> {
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
                Ok(Value::Object(node))
            }
            Node::Box { id, data, inner } => {
                let mut node = Map::new();
                node.insert("box".into(), Value::String(id.clone()));
                if let Some(data) = data {
                    node.insert("data".into(), data.clone());
                }
                node.insert(
                    "inner".into(),
                    inner.to_json().map_err(|error| format!("inner.{error}"))?,
                );
                Ok(Value::Object(node))
            }
            Node::Cut { axis, kids } => {
                let kids = kids
                    .iter()
                    .enumerate()
                    .map(|(index, (share, kid))| {
                        Ok(json!({
                            "share": Finite::at(&format!("kids[{index}].share"), *share)?,
                            "node": kid.to_json().map_err(|error| format!("kids[{index}].node.{error}"))?,
                        }))
                    })
                    .collect::<Result<Vec<Value>, String>>()?;
                Ok(json!({"cut": axis.name(), "kids": kids}))
            }
        }
    }
}

/// Reads the state `{root}`, and refuses a state that is no canonical slicing tree with the reason of the layout
/// library, in the order of its walk: the form of a node, then the kids and the shares of a cut, then each kid in
/// order, and each id at the node that names it.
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
    // default: a state without root reads the root null, which read_node refuses as no node.
    let root = members.get("root").unwrap_or(&Value::Null);
    let mut ids = HashSet::new();
    read_node(root, "root", &mut ids)
}

fn compact(value: &Value) -> String {
    value.to_string()
}

fn not_a_node(value: &Value) -> String {
    format!(
        "soksak: the node {} is not a card, a box or a cut",
        compact(value)
    )
}

/// A px size of a card node: absent, or a finite number.
fn size(value: Option<&Value>, node: &Value) -> Result<Option<Finite>, String> {
    match value {
        None => Ok(None),
        Some(Value::Number(number)) => match number.as_f64().map(Finite::try_from) {
            Some(Ok(px)) => Ok(Some(px)),
            _ => Err(not_a_node(node)),
        },
        Some(_) => Err(not_a_node(node)),
    }
}

/// The form of a node: a card, a box or a cut with exactly the members of that form.
enum Form {
    Card,
    Box,
    Cut(Axis),
}

fn form(value: &Value) -> Result<Form, String> {
    let Value::Object(members) = value else {
        return Err(not_a_node(value));
    };
    let only = |allowed: &[&str]| members.keys().all(|key| allowed.contains(&key.as_str()));
    if matches!(members.get("card"), Some(Value::String(_)))
        && only(&["card", "data", "fixed", "width", "height"])
    {
        if !matches!(members.get("fixed"), None | Some(Value::Bool(_))) {
            return Err(not_a_node(value));
        }
        size(members.get("width"), value)?;
        size(members.get("height"), value)?;
        return Ok(Form::Card);
    }
    if matches!(members.get("box"), Some(Value::String(_)))
        && members.contains_key("inner")
        && only(&["box", "data", "inner"])
    {
        return Ok(Form::Box);
    }
    if let Some(axis) = members
        .get("cut")
        .and_then(Value::as_str)
        .and_then(Axis::parse)
        && only(&["cut", "kids"])
        && let Some(Value::Array(kids)) = members.get("kids")
    {
        for kid in kids {
            let fits = matches!(kid, Value::Object(kid)
                if kid.keys().all(|key| key == "share" || key == "node")
                    && kid.contains_key("node")
                    && matches!(kid.get("share"), Some(Value::Number(_))));
            if !fits {
                return Err(not_a_node(value));
            }
        }
        return Ok(Form::Cut(axis));
    }
    Err(not_a_node(value))
}

fn read_node(value: &Value, path: &str, ids: &mut HashSet<String>) -> Result<Node, String> {
    let shape = form(value)?;
    let Some(members) = value.as_object() else {
        return Err(not_a_node(value));
    };
    let mut seen = |id: &str| -> Result<(), String> {
        if id.is_empty() {
            return Err("soksak: a card has no id".into());
        }
        if !ids.insert(id.to_string()) {
            return Err(format!("soksak: card {id} is stored twice"));
        }
        Ok(())
    };
    match shape {
        Form::Card => {
            let Some(id) = members["card"].as_str().map(str::to_string) else {
                return Err(not_a_node(value));
            };
            seen(&id)?;
            Ok(Node::Card(Card {
                id,
                data: members.get("data").cloned(),
                fixed: members
                    .get("fixed")
                    .and_then(Value::as_bool)
                    // default: a card without the member fixed is not fixed ({card, fixed?}).
                    .unwrap_or(false),
                width: size(members.get("width"), value)?,
                height: size(members.get("height"), value)?,
            }))
        }
        Form::Box => {
            let Some(id) = members["box"].as_str().map(str::to_string) else {
                return Err(not_a_node(value));
            };
            seen(&id)?;
            let inner = read_node(&members["inner"], &format!("{path}.inner"), ids)?;
            Ok(Node::Box {
                id,
                data: members.get("data").cloned(),
                inner: Box::new(inner),
            })
        }
        Form::Cut(axis) => {
            let Some(items) = members["kids"].as_array().cloned() else {
                return Err(not_a_node(value));
            };
            let not_canonical =
                |reason: String| format!("soksak: the cut {path} is not canonical: {reason}");
            if items.len() < 2 {
                return Err(not_canonical("it has fewer than two kids".into()));
            }
            let mut sum = 0.0;
            let mut shares = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let Some(share) = item["share"].as_f64() else {
                    return Err(not_canonical(format!(
                        "the share of kid {index} is no number"
                    )));
                };
                if !share.is_finite() || share <= 0.0 {
                    return Err(not_canonical(format!(
                        "the share of kid {index} is {}",
                        text(share)
                    )));
                }
                sum += share;
                shares.push(share);
            }
            if (sum - 1.0).abs() > SHARE_SUM {
                return Err(not_canonical(format!("its shares sum to {}", text(sum))));
            }
            let mut kids = Vec::new();
            for (index, (item, share)) in items.iter().zip(shares).enumerate() {
                let at = format!("{path}.{index}");
                let kid = &item["node"];
                if let Form::Cut(inner) = form(kid)?
                    && inner == axis
                {
                    return Err(format!(
                        "soksak: the cut {at} is not canonical: it is a cut along the axis of its cut"
                    ));
                }
                kids.push((share, read_node(kid, &at, ids)?));
            }
            Ok(Node::Cut { axis, kids })
        }
    }
}
