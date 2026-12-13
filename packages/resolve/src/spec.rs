//! The check of a tree at its mount and the form of it that the resolver reads: every value, test and format is read once
//! ([surface spec](../../../docs/spec/plugin-ui.md#surface-spec)).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::text::{token, tokens};

/// Kind is what the resolver knows of a component: the slots of its children, the prop of its text when it is a field, the suffixes of
/// its named parts, its required and color props, and the contexts that it gives its children.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    #[serde(default)]
    pub slots: Vec<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub parts: Vec<String>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub provides: Vec<Provide>,
}

/// Prop is a prop that a node must hold (required) or whose value names a theme token (color).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    pub name: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub color: bool,
}

/// Provide is the context that a kind gives its children while its prop param has the value value.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provide {
    pub param: String,
    pub value: Value,
    pub context: String,
}

/// Val is a value of a spec: a pointer into the state or into the row, a text with the texts of other values, or the value itself.
#[derive(Debug)]
pub enum Val {
    State(Vec<String>),
    Row(Vec<String>),
    Format(Box<Format>),
    Literal(Value),
}

/// Format is a text with the texts of its values; at is its place in the spec.
#[derive(Debug)]
pub struct Format {
    pub at: String,
    pub pieces: Vec<Piece>,
}

/// Piece is a piece of a format: a text, or the value name.
#[derive(Debug)]
pub enum Piece {
    Text(String),
    Value(String, Val),
}

#[derive(Debug)]
pub enum Test {
    Eq(Val, Val),
    Ne(Val, Val),
    In(Val, Val),
    Empty(Val),
    Not(Box<Test>),
}

/// Param is a param of an event: a value, or the typed text of a field of the same row, which is read at the event.
#[derive(Debug)]
pub enum Param {
    Value(Val),
    Draft(String),
}

#[derive(Debug)]
pub struct Event {
    pub at: String,
    pub command: Val,
    pub params: Vec<(String, Param)>,
    pub value_name: String,
    pub on: Vec<String>,
}

#[derive(Debug)]
pub struct Suggest {
    pub at: String,
    pub list: String,
    pub command: Val,
    pub item: Option<Node>,
}

/// Node is a node of a tree; at is its place, the pointer in the spec, or `<tree>#<pointer>` inside a tree that a Region draws.
#[derive(Debug)]
pub struct Node {
    pub at: String,
    pub when: Option<Test>,
    pub slot: Option<String>,
    pub body: Body,
}

#[derive(Debug)]
pub enum Body {
    Switch {
        on: Val,
        cases: BTreeMap<String, Node>,
        default: Option<Box<Node>>,
    },
    Each {
        items: Val,
        key: Val,
        item: Box<Node>,
    },
    Region {
        name: String,
        state: RegionState,
    },
    Element(Box<Element>),
}

/// RegionState is the state that a Region gives its tree: one value, or an object of values.
#[derive(Debug)]
pub enum RegionState {
    One(Val),
    Members(Vec<(String, Val)>),
}

#[derive(Debug)]
pub struct Element {
    pub kind: String,
    pub data: Rc<Kind>,
    pub props: Vec<(String, Val)>,
    pub expose: String,
    pub press: Option<Event>,
    pub select: Option<Event>,
    pub commit: Option<Event>,
    pub suggest: Option<Suggest>,
    pub children: Vec<Node>,
    /// list is the name and the stick of a List.
    pub list: Option<(String, String)>,
    pub item: Option<Node>,
    pub seat: bool,
}

/// Spec is the mounted tree with the trees that its Regions name.
#[derive(Debug)]
pub struct Spec {
    pub root: Rc<Node>,
    pub trees: HashMap<String, Rc<Node>>,
    /// names are the element names that the trees declare, with the named parts of their kinds.
    pub names: BTreeSet<String>,
}

const MEMBERS: [&str; 20] = [
    "kind",
    "props",
    "children",
    "id",
    "item",
    "on",
    "cases",
    "default",
    "when",
    "expose",
    "press",
    "commit",
    "select",
    "region",
    "virtual",
    "stick",
    "suggest",
    "keys",
    "autoFocus",
    "slot",
];

/// Reader checks trees and reads them.
pub struct Reader<'a> {
    pub surface: &'a str,
    pub kinds: &'a HashMap<String, Rc<Kind>>,
    pub tokens: &'a BTreeSet<String>,
    pub trees: &'a Map<String, Value>,
}

/// Holder is what takes a node: a kind with slots, or the holder named kind that takes one node without a slot, for a root and a row.
/// given tells that a node between them that draws nothing named the slot.
#[derive(Clone, Copy)]
struct Holder<'a> {
    kind: &'a str,
    slots: Option<&'a [String]>,
    given: bool,
}

impl Holder<'_> {
    /// takes reports whether a node of the slot slot has its place in the holder.
    fn takes(&self, slot: Option<&str>) -> bool {
        match (slot, self.slots) {
            (None, None) => true,
            (Some(_), None) => false,
            (None, Some(_)) if self.given => true,
            (Some(slot), Some(slots)) => slots.iter().any(|each| each == slot),
            // A child without slot goes into children, or into the only slot of its holder.
            (None, Some(slots)) => slots.len() == 1 || slots.iter().any(|each| each == "children"),
        }
    }
}

/// Found is what a check of all trees needs: the names that nodes declare and the drafts that events read, by place.
#[derive(Default)]
struct Found {
    names: BTreeSet<String>,
    fields: BTreeSet<String>,
    drafts: Vec<(String, String)>,
    trees: Vec<String>,
}

type Read<T> = Result<T, String>;

fn names_of(object: &Map<String, Value>) -> Vec<&String> {
    let mut names: Vec<&String> = object.keys().collect();
    names.sort_unstable();
    names
}

/// pieces splits a template into texts and names (true); {{ and }} write one brace, and a lone brace gives none.
fn pieces(template: &str) -> Option<Vec<(String, bool)>> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '}' if chars.peek() == Some(&ch) => {
                chars.next();
                text.push(ch);
            }
            '{' => {
                let mut name = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        '{' => return None,
                        each => name.push(each),
                    }
                }
                pieces.push((std::mem::take(&mut text), false));
                pieces.push((name, true));
            }
            '}' => return None,
            each => text.push(each),
        }
    }
    pieces.push((text, false));
    Some(pieces)
}

/// format_of is the template and the values of a value of the form {format, values}.
fn format_of(value: &Value) -> Option<(&str, &Map<String, Value>)> {
    let object = value.as_object().filter(|object| object.len() == 2)?;
    Some((
        object.get("format")?.as_str()?,
        object.get("values")?.as_object()?,
    ))
}

/// alone is the text of the only member name of value.
fn alone<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    let object = value.as_object().filter(|object| object.len() == 1)?;
    object.get(name)?.as_str()
}

impl Reader<'_> {
    /// read checks spec and the trees that it reaches, and reads them.
    pub fn read(&self, spec: &Value) -> Read<Spec> {
        let mut found = Found::default();
        let root_of = Holder {
            kind: "the root",
            slots: None,
            given: false,
        };
        let root = Rc::new(self.node(spec, "", root_of, &mut found)?);
        let mut trees = HashMap::new();
        while let Some(name) = found.trees.pop() {
            if trees.contains_key(&name) {
                continue;
            }
            let at = format!("{name}#");
            let tree = self.node(&self.trees[&name], &at, root_of, &mut found)?;
            trees.insert(name, Rc::new(tree));
        }
        found.drafts.sort();
        if let Some((at, name)) = found
            .drafts
            .iter()
            .find(|(_, name)| !found.fields.contains(name))
        {
            return Err(self.say(&format!("draft at {at} names no element {name}")));
        }
        Ok(Spec {
            root,
            trees,
            names: found.names,
        })
    }

    fn say(&self, text: &str) -> String {
        format!("ui {}: {text}", self.surface)
    }

    fn form(&self, at: &str, member: &str, form: &str) -> String {
        self.say(&format!("node at {at} member {member} must be {form}"))
    }

    /// check_value refuses a format whose template has a lone brace or names no value.
    fn check_value(&self, value: &Value, at: &str) -> Read<()> {
        let Some((template, values)) = format_of(value) else {
            return Ok(());
        };
        let pieces = pieces(template)
            .ok_or_else(|| self.say(&format!("format at {at} has an unclosed brace")))?;
        if let Some((name, _)) = pieces
            .iter()
            .find(|(name, is_name)| *is_name && !values.contains_key(name))
        {
            return Err(self.say(&format!("format at {at} names no value {name}")));
        }
        for name in names_of(values) {
            self.check_value(&values[name], &format!("{at}/values/{}", token(name)))?;
        }
        Ok(())
    }

    /// value reads a checked value.
    fn value(&self, value: &Value, at: &str) -> Val {
        if let Value::String(slot) = value {
            if let Some(pointer) = slot.strip_prefix("item:")
                && (pointer.is_empty() || pointer.starts_with('/'))
            {
                return Val::Row(tokens(pointer));
            }
            if slot.starts_with('/') {
                return Val::State(tokens(slot));
            }
        }
        if let Some(text) = alone(value, "text") {
            return Val::Literal(Value::String(text.into()));
        }
        if let Some((template, values)) = format_of(value) {
            let pieces = pieces(template)
                .unwrap_or_default() // default: check_value refused a template with a lone brace
                .into_iter()
                .filter(|(text, is_name)| *is_name || !text.is_empty())
                .map(|(text, is_name)| {
                    if is_name {
                        let value_at = format!("{at}/values/{}", token(&text));
                        let value = self.value(&values[&text], &value_at);
                        Piece::Value(text, value)
                    } else {
                        Piece::Text(text)
                    }
                })
                .collect();
            return Val::Format(Box::new(Format {
                at: at.into(),
                pieces,
            }));
        }
        Val::Literal(value.clone())
    }

    /// test reads a when test of the node at node that is exactly one of eq, ne, in, empty and not.
    fn test(&self, test: &Value, node: &str, at: &str) -> Read<Test> {
        let refused = || {
            self.say(&format!(
                "when at {node} must be one of eq, ne, in, empty, not"
            ))
        };
        let (op, operand) = test
            .as_object()
            .filter(|object| object.len() == 1)
            .and_then(|object| object.iter().next())
            .ok_or_else(refused)?;
        let here = format!("{at}/{op}");
        match op.as_str() {
            "not" => Ok(Test::Not(Box::new(self.test(operand, node, &here)?))),
            "empty" => {
                self.check_value(operand, &here)?;
                Ok(Test::Empty(self.value(operand, &here)))
            }
            "eq" | "ne" | "in" => {
                let Some([a, b]) = operand.as_array().map(Vec::as_slice) else {
                    return Err(refused());
                };
                let (a_at, b_at) = (format!("{here}/0"), format!("{here}/1"));
                self.check_value(a, &a_at)?;
                self.check_value(b, &b_at)?;
                let (a, b) = (self.value(a, &a_at), self.value(b, &b_at));
                Ok(match op.as_str() {
                    "eq" => Test::Eq(a, b),
                    "ne" => Test::Ne(a, b),
                    _ => Test::In(a, b),
                })
            }
            _ => Err(refused()),
        }
    }

    /// shape refuses a member of another form than the schema of a node gives it (docs/spec/plugin-ui-node.schema.json).
    fn shape(&self, object: &Map<String, Value>, at: &str) -> Read<()> {
        let text = "a text that is not empty";
        let is_text = |value: &Value| value.as_str().is_some_and(|text| !text.is_empty());
        if !object.get("kind").is_some_and(is_text) {
            return Err(self.form(at, "kind", text));
        }
        for (name, value) in names_of(object)
            .into_iter()
            .map(|name| (name, &object[name]))
        {
            let form = match name.as_str() {
                "props" | "cases" | "virtual" if !value.is_object() => "an object",
                "children" | "keys" if !value.is_array() => "an array",
                "expose" if !value.is_string() => "a text",
                "id" | "slot" if !is_text(value) => text,
                "stick" if value != "end" => "end",
                "autoFocus" if !value.is_boolean() => "true or false",
                "press" | "select" | "commit" | "suggest" | "region" if !value.is_object() => {
                    "an object"
                }
                _ => continue,
            };
            return Err(self.form(at, name, form));
        }
        for slot in ["press", "select", "commit", "suggest"] {
            let Some(event) = object.get(slot).and_then(Value::as_object) else {
                continue;
            };
            let here = |member: &str| format!("{slot}/{member}");
            let command = event.get("command");
            if !command.is_some_and(|command| is_text(command) || command.is_object()) {
                return Err(self.form(at, &here("command"), "a value"));
            }
            if slot == "suggest" && !event.get("list").is_some_and(is_text) {
                return Err(self.form(at, &here("list"), text));
            }
            if event
                .get("params")
                .is_some_and(|params| !params.is_object())
            {
                return Err(self.form(at, &here("params"), "an object"));
            }
            if event.get("valueName").is_some_and(|name| !is_text(name)) {
                return Err(self.form(at, &here("valueName"), text));
            }
            let trigger = |on: &Value| matches!(on.as_str(), Some("enter" | "blur" | "input"));
            if event.get("on").is_some_and(|on| {
                !on.as_array()
                    .is_some_and(|on| !on.is_empty() && on.iter().all(trigger))
            }) {
                return Err(self.form(at, &here("on"), "an array of enter, blur and input"));
            }
        }
        Ok(())
    }

    /// check_props refuses a node that misses a required prop, or whose color is a literal that names no theme token.
    fn check_props(&self, kind: &str, props: &Map<String, Value>, at: &str) -> Read<()> {
        // default: a kind that the host did not name has no prop to check.
        for prop in self.kinds.get(kind).iter().flat_map(|kind| &kind.props) {
            let Some(value) = props.get(&prop.name) else {
                if prop.required {
                    return Err(self.say(&format!(
                        "node {kind} at {at} misses the prop {}",
                        prop.name
                    )));
                }
                continue;
            };
            let at = format!("{at}/props/{}", token(&prop.name));
            if prop.color
                && let Val::Literal(Value::String(color)) = self.value(value, &at)
                && !self.tokens.contains(&color)
            {
                return Err(self.say(&format!("color {color} at {at} is no theme token")));
            }
        }
        Ok(())
    }

    /// event reads an event slot of a node.
    fn event(&self, node: &Map<String, Value>, slot: &str, at: &str) -> Option<Event> {
        let event = node.get(slot)?.as_object()?;
        let at = format!("{at}/{slot}");
        let empty = Map::new();
        let params = event
            .get("params")
            .and_then(Value::as_object)
            .unwrap_or(&empty); // default: an event without params gives none
        Some(Event {
            command: self.value(&event["command"], &format!("{at}/command")),
            params: names_of(params)
                .into_iter()
                .map(|name| {
                    let value = &params[name];
                    let param = match alone(value, "draft").filter(|_| slot != "commit") {
                        Some(field) => Param::Draft(field.into()),
                        None => {
                            Param::Value(self.value(value, &format!("{at}/params/{}", token(name))))
                        }
                    };
                    (name.clone(), param)
                })
                .collect(),
            // default: a chosen value and a typed text go under value, and a field commits on Enter and on blur (plugin-ui.md).
            value_name: event
                .get("valueName")
                .and_then(Value::as_str)
                .unwrap_or("value")
                .into(),
            on: event.get("on").and_then(Value::as_array).map_or_else(
                || vec!["enter".into(), "blur".into()],
                |on| {
                    on.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                },
            ),
            at,
        })
    }

    /// node checks the node at the place at and the nodes inside it, and reads them.
    fn node(&self, node: &Value, at: &str, holder: Holder, found: &mut Found) -> Read<Node> {
        let Some(object) = node.as_object() else {
            return Err(self.say(&format!("node at {at} must be an object")));
        };
        if let Some(name) = names_of(object)
            .into_iter()
            .find(|name| !MEMBERS.contains(&name.as_str()))
        {
            return Err(self.say(&format!("node at {at} has no member {name}")));
        }
        self.shape(object, at)?;
        let when = match object.get("when") {
            Some(when) => Some(self.test(when, at, &format!("{at}/when"))?),
            None => None,
        };
        let empty = Map::new();
        let props = object
            .get("props")
            .and_then(Value::as_object)
            .unwrap_or(&empty); // default: a node without props has none
        self.check_values(object, props, at)?;
        let kind = object["kind"].as_str().unwrap_or_default(); // default: shape refused a kind that is no text
        self.check_props(kind, props, at)?;
        let slot = object.get("slot").and_then(Value::as_str);
        // A node that draws nothing needs no place of its own; what it draws is checked.
        let draws = !matches!(kind, "Switch" | "Each" | "Region");
        if (draws || slot.is_some()) && !holder.takes(slot) {
            return Err(self.say(&format!(
                "node at {at} names no slot {} of {}",
                slot.unwrap_or("children"), // default: a child without slot goes into children
                holder.kind
            )));
        }
        let inside = Holder {
            given: holder.given || slot.is_some(),
            ..holder
        };
        let body = self.body(object, props, kind, at, inside, found)?;
        Ok(Node {
            at: at.into(),
            when,
            slot: slot.filter(|slot| *slot != "children").map(str::to_string),
            body,
        })
    }

    /// check_values checks the values of a node by their places.
    fn check_values(
        &self,
        object: &Map<String, Value>,
        props: &Map<String, Value>,
        at: &str,
    ) -> Read<()> {
        let mut values = BTreeMap::new();
        for (name, value) in props {
            values.insert(format!("{at}/props/{}", token(name)), value);
        }
        if props.contains_key("state")
            && object["kind"] == "Region"
            && let Some(members) = props["state"].as_object()
        {
            for (name, value) in members {
                values.insert(format!("{at}/props/state/{}", token(name)), value);
            }
        }
        if let Some(on) = object.get("on") {
            values.insert(format!("{at}/on"), on);
        }
        for slot in ["press", "select", "commit", "suggest"] {
            let Some(event) = object.get(slot) else {
                continue;
            };
            if let Some(command) = event.get("command") {
                values.insert(format!("{at}/{slot}/command"), command);
            }
            for (name, value) in event
                .get("params")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                values.insert(format!("{at}/{slot}/params/{}", token(name)), value);
            }
        }
        for (pointer, value) in values {
            self.check_value(value, &pointer)?;
        }
        Ok(())
    }

    fn body(
        &self,
        object: &Map<String, Value>,
        props: &Map<String, Value>,
        kind: &str,
        at: &str,
        holder: Holder,
        found: &mut Found,
    ) -> Read<Body> {
        let prop = |name: &str| {
            props.get(name).map_or(Val::Literal(Value::Null), |value| {
                self.value(value, &format!("{at}/props/{name}"))
            })
        };
        let none = |name: &str| -> Read<()> {
            if object.get("children").is_some() {
                return Err(self.say(&format!(
                    "node at {at}/children/0 names no slot children of {name}"
                )));
            }
            Ok(())
        };
        match kind {
            "Switch" => {
                none(kind)?;
                let mut cases = BTreeMap::new();
                let from = object.get("cases").and_then(Value::as_object);
                for (name, case) in from
                    .into_iter()
                    .flat_map(|from| names_of(from).into_iter().map(|name| (name, &from[name])))
                {
                    let case_at = format!("{at}/cases/{}", token(name));
                    cases.insert(name.clone(), self.node(case, &case_at, holder, found)?);
                }
                let default = match object.get("default") {
                    Some(node) => Some(Box::new(self.node(
                        node,
                        &format!("{at}/default"),
                        holder,
                        found,
                    )?)),
                    None => None,
                };
                let on = object.get("on").unwrap_or(&Value::Null); // default: a Switch without on takes its default
                Ok(Body::Switch {
                    on: self.value(on, &format!("{at}/on")),
                    cases,
                    default,
                })
            }
            "Each" => {
                none(kind)?;
                if !props.contains_key("key") {
                    return Err(self.say(&format!("Each at {at} needs a key")));
                }
                let item = object
                    .get("item")
                    .ok_or_else(|| self.form(at, "item", "a node"))?;
                Ok(Body::Each {
                    items: prop("items"),
                    key: prop("key"),
                    item: Box::new(self.node(item, &format!("{at}/item"), holder, found)?),
                })
            }
            "Region" => {
                none(kind)?;
                // default: a name that is no text names no tree.
                let name = props
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !self.trees.contains_key(name) {
                    return Err(self.say(&format!("Region at {at} names no tree {name}")));
                }
                found.trees.push(name.into());
                let state = props.get("state");
                let state = match state.and_then(Value::as_object) {
                    Some(members)
                        if format_of(&props["state"]).is_none()
                            && alone(&props["state"], "text").is_none() =>
                    {
                        RegionState::Members(
                            names_of(members)
                                .into_iter()
                                .map(|name| {
                                    let at = format!("{at}/props/state/{}", token(name));
                                    (name.clone(), self.value(&members[name], &at))
                                })
                                .collect(),
                        )
                    }
                    _ => RegionState::One(prop("state")),
                };
                Ok(Body::Region {
                    name: name.into(),
                    state,
                })
            }
            _ => self.element(object, props, kind, at, found),
        }
    }

    fn element(
        &self,
        object: &Map<String, Value>,
        props: &Map<String, Value>,
        kind: &str,
        at: &str,
        found: &mut Found,
    ) -> Read<Body> {
        let seat = kind == "Seat";
        // default: a kind that the host did not name takes children and has nothing else to check; a Seat takes none.
        let data = self.kinds.get(kind).cloned().unwrap_or_else(|| {
            Rc::new(Kind {
                slots: if seat {
                    Vec::new()
                } else {
                    vec!["children".into()]
                },
                ..Kind::default()
            })
        });
        let expose = object
            .get("expose")
            .and_then(Value::as_str)
            .unwrap_or_default(); // default: a node without expose has no element name
        let field = data.field.is_some() || object.contains_key("commit");
        if field && expose.is_empty() {
            return Err(self.form(at, "expose", "the name of the field"));
        }
        if !expose.is_empty() {
            found.fields.insert(expose.into());
            found.names.insert(expose.into());
            for part in &data.parts {
                if part != "suggest" {
                    found.names.insert(format!("{expose}.{part}"));
                }
            }
            if object.contains_key("suggest") {
                found.names.insert(format!("{expose}.suggest"));
            }
        }
        let press = self.event(object, "press", at);
        let select = self.event(object, "select", at);
        for event in [&press, &select].into_iter().flatten() {
            for (name, param) in &event.params {
                if let Param::Draft(of) = param {
                    let at = format!("{}/params/{}", event.at, token(name));
                    found.drafts.push((at, of.clone()));
                }
            }
        }
        let holder = Holder {
            kind,
            slots: Some(&data.slots),
            given: false,
        };
        let row = Holder {
            slots: None,
            ..holder
        };
        let mut nested = BTreeMap::new();
        let children = object.get("children").and_then(Value::as_array);
        for (i, child) in children.into_iter().flatten().enumerate() {
            nested.insert(format!("{at}/children/{i}"), (i, child));
        }
        let mut read = BTreeMap::new();
        for (child_at, (i, child)) in nested {
            read.insert(i, self.node(child, &child_at, holder, found)?);
        }
        let item = match object.get("item") {
            Some(item) => Some(self.node(item, &format!("{at}/item"), row, found)?),
            None => None,
        };
        let suggest = match object.get("suggest").and_then(Value::as_object) {
            Some(suggest) => {
                let at = format!("{at}/suggest");
                let item = match suggest.get("item") {
                    Some(item) => Some(self.node(item, &format!("{at}/item"), row, found)?),
                    None => None,
                };
                Some(Suggest {
                    // default: shape refused a suggest whose list is no text.
                    list: suggest["list"].as_str().unwrap_or_default().into(),
                    command: self.value(&suggest["command"], &format!("{at}/command")),
                    item,
                    at,
                })
            }
            None => None,
        };
        let id = object.get("id").and_then(Value::as_str);
        Ok(Body::Element(Box::new(Element {
            kind: kind.into(),
            props: names_of(props)
                .into_iter()
                .map(|name| {
                    let value = self.value(&props[name], &format!("{at}/props/{}", token(name)));
                    (name.clone(), value)
                })
                .collect(),
            data,
            expose: expose.into(),
            press,
            select,
            commit: self.event(object, "commit", at),
            suggest,
            children: read.into_values().collect(),
            // default: a List without stick keeps its place.
            list: id.filter(|_| kind == "List").map(|id| {
                let stick = object.get("stick").and_then(Value::as_str);
                (id.into(), stick.unwrap_or_default().into())
            }),
            item,
            seat,
        })))
    }
}
