//! The build of a drawn tree: a pure function of the spec, the surface state and the local input. Each drawn node is one JSON text
//! under its path, so two builds are compared and answered without a copy of the state.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use serde_json::{Map, Value};

use crate::protocol::{UiCaps, UiSurface};
use crate::spec::{Body, Element, Event, Format, Node, Param, Piece, RegionState, Spec, Test, Val};
use crate::text::{equal, step, token, word, write_text, write_value};

/// EMPTY_ROW is the kind of the row that stands for a row of the window that is not held.
pub const EMPTY_ROW: &str = "ListEmptyRow";

/// Refusal is why a tree is not drawn: the reason that the host counts and its text.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub reason: &'static str,
    pub text: String,
}

/// Place is a row that a field stands in: the repeat that drew it and its key there.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Each(String, String),
    List(String, String),
}

/// Field is a text widget: text is the text that it shows; clean is the text that it last took from its prop or sent by a commit, so a
/// person typed while text differs from it; base is the last value of its prop, none for a widget without one; rows are its places.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub text: String,
    pub clean: String,
    pub base: Option<String>,
    pub rows: Vec<Place>,
}

/// Name is an element name with its row key.
pub type Name = (String, String);

/// Local is the local input that a build reads: the fields, the views of the lists and the last text of each format.
#[derive(Default)]
pub struct Local {
    pub fields: HashMap<Name, Field>,
    pub views: BTreeMap<String, (usize, usize)>,
    pub texts: HashMap<String, String>,
}

/// Named is a drawn node that has an element name: its path, and whether it is a field.
pub struct Named {
    pub path: String,
    pub field: bool,
}

/// Build is a drawn tree and what the draw changes of the local input once the tree is taken.
#[derive(Default)]
pub struct Build {
    /// root are the paths of the first nodes and drawn the JSON text of each node, in the order of the draw, holders after their nodes.
    pub root: Vec<String>,
    pub drawn: Vec<(String, Rc<str>)>,
    pub nodes: usize,
    pub named: HashMap<Name, Named>,
    pub fields: Vec<(Name, Field)>,
    pub texts: HashMap<String, String>,
    pub problems: Vec<String>,
    /// keys are the row keys of each drawn Each, by its path.
    pub keys: HashMap<String, HashSet<String>>,
    /// states are the states of the trees that drew a field with a suggest, which the rows of its suggestion list read.
    pub states: HashMap<Name, Value>,
    lists: HashSet<String>,
    seats: HashSet<Name>,
}

/// Scope is what the values of a node read: the state of its tree and the row.
#[derive(Clone, Copy)]
struct Scope<'a> {
    state: Root<'a>,
    row: &'a Value,
}

#[derive(Clone, Copy)]
enum Root<'a> {
    Surface(&'a Map<String, Value>),
    Tree(&'a Value),
}

/// Spot is where a node is drawn: its path, the row key, the slot that a node without an element handed down, and the contexts.
#[derive(Clone, Copy)]
struct Spot<'a> {
    path: &'a str,
    row: &'a str,
    slot: &'a str,
    contexts: &'a [String],
    depth: usize,
}

/// Builder draws a tree.
pub struct Builder<'a> {
    pub surface: &'a str,
    pub spec: &'a Spec,
    pub state: &'a UiSurface,
    pub local: &'a Local,
    pub caps: &'a UiCaps,
    pub tokens: &'a BTreeSet<String>,
    pub out: Build,
    steps: usize,
    places: Vec<Place>,
}

static NULL: Value = Value::Null;

type Done = Result<(), Refusal>;

/// window is the range of list that a host draws: the visible rows with a screen on each side, else the held rows.
pub fn window(
    state: &UiSurface,
    views: &BTreeMap<String, (usize, usize)>,
    cap: usize,
    list: &str,
) -> (usize, usize) {
    let (length, held, count) = held(state, list);
    let Some(&(first, visible)) = views.get(list) else {
        return (held, held + count.min(cap));
    };
    let first = first.min(length.saturating_sub(visible));
    let from = first.saturating_sub(visible);
    let end = first
        .saturating_add(visible.saturating_mul(2))
        .min(length)
        .min(from + cap);
    (from, end.max(from))
}

/// held is the length of list, the index of its first held row and the number of held rows.
pub fn held(state: &UiSurface, list: &str) -> (usize, usize, usize) {
    state.lists.get(list).map_or((0, 0, 0), |window| {
        // default: a count beyond the address space of the host is no row that it holds.
        let of = |count: u64| usize::try_from(count).unwrap_or(usize::MAX);
        (of(window.length), of(window.from), window.rows.len())
    })
}

impl<'a> Builder<'a> {
    pub fn new(
        surface: &'a str,
        spec: &'a Spec,
        state: &'a UiSurface,
        local: &'a Local,
        caps: &'a UiCaps,
        tokens: &'a BTreeSet<String>,
    ) -> Self {
        Self {
            surface,
            spec,
            state,
            local,
            caps,
            tokens,
            out: Build::default(),
            steps: 0,
            places: Vec::new(),
        }
    }

    /// tree draws the whole tree.
    pub fn tree(mut self) -> Result<Build, Refusal> {
        let spot = Spot {
            path: "0",
            row: "",
            slot: "",
            contexts: &[],
            depth: 0,
        };
        let mut root = Vec::new();
        self.node(&self.spec.root, self.surface_scope(&NULL), spot, &mut root)?;
        self.finish(root)
    }

    /// row draws one row of a suggestion list at path; tree is the state of the tree that drew the field, when a Region did.
    pub fn row(
        mut self,
        node: &Node,
        tree: Option<&Value>,
        value: &Value,
        key: &str,
        path: &str,
    ) -> Result<Build, Refusal> {
        let spot = Spot {
            path,
            row: key,
            slot: "",
            contexts: &[],
            depth: 0,
        };
        let state = self.state;
        let scope = Scope {
            state: tree.map_or(Root::Surface(&state.state), Root::Tree),
            row: value,
        };
        let mut root = Vec::new();
        self.node(node, scope, spot, &mut root)?;
        self.finish(root)
    }

    fn surface_scope<'s>(&self, row: &'s Value) -> Scope<'s>
    where
        'a: 's,
    {
        Scope {
            state: Root::Surface(&self.state.state),
            row,
        }
    }

    fn finish(mut self, root: Vec<String>) -> Result<Build, Refusal> {
        if self.out.nodes > self.caps.nodes {
            let text = format!(
                "{} nodes exceed the cap {}",
                self.out.nodes, self.caps.nodes
            );
            return Err(self.refusal("nodes", &text));
        }
        self.out.root = root;
        Ok(self.out)
    }

    fn refusal(&self, reason: &'static str, text: &str) -> Refusal {
        Refusal {
            reason,
            text: format!("ui {}: {text}", self.surface),
        }
    }

    fn shape(&self, text: &str) -> Refusal {
        self.refusal("shape", text)
    }

    /// node draws node at spot and adds the paths of the nodes that it gives to its holder to paths.
    fn node(&mut self, node: &Node, scope: Scope, spot: Spot, paths: &mut Vec<String>) -> Done {
        self.steps += 1;
        if self.steps > self.caps.steps {
            let text = format!("the tree takes more than {} steps", self.caps.steps);
            return Err(self.refusal("steps", &text));
        }
        if spot.depth >= self.caps.depth {
            let text = format!("the tree is deeper than the cap {}", self.caps.depth);
            return Err(self.refusal("depth", &text));
        }
        if let Some(test) = &node.when
            && !self.test(test, scope, spot.path)
        {
            return Ok(());
        }
        let spot = Spot {
            slot: node.slot.as_deref().unwrap_or(spot.slot),
            depth: spot.depth + 1,
            ..spot
        };
        match &node.body {
            Body::Switch { on, cases, default } => {
                let on = self.value(on, scope, spot.path).into_owned();
                let name = word(&on).filter(|_| !on.is_null());
                if let Some((name, case)) = name.and_then(|name| cases.get_key_value(&name)) {
                    let path = format!("{}/{}", spot.path, token(name));
                    return self.node(
                        case,
                        scope,
                        Spot {
                            path: &path,
                            ..spot
                        },
                        paths,
                    );
                }
                let Some(default) = default else {
                    return Ok(());
                };
                let path = format!("{}/default", spot.path);
                self.node(
                    default,
                    scope,
                    Spot {
                        path: &path,
                        ..spot
                    },
                    paths,
                )
            }
            Body::Each { items, key, item } => {
                self.each(&node.at, items, key, item, scope, spot, paths)
            }
            Body::Region { name, state } => {
                let state = match state {
                    RegionState::One(value) => self.value(value, scope, spot.path).into_owned(),
                    RegionState::Members(members) => Value::Object(
                        members
                            .iter()
                            .map(|(name, value)| {
                                let value = self.value(value, scope, spot.path).into_owned();
                                (name.clone(), value)
                            })
                            .collect(),
                    ),
                };
                let scope = Scope {
                    state: Root::Tree(&state),
                    row: &NULL,
                };
                let tree = self.spec.trees[name].clone();
                self.node(&tree, scope, spot, paths)
            }
            Body::Element(element) => {
                self.element(&node.at, element, scope, spot)?;
                paths.push(spot.path.into());
                Ok(())
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn each(
        &mut self,
        at: &str,
        items: &Val,
        key: &Val,
        item: &Node,
        scope: Scope,
        spot: Spot,
        paths: &mut Vec<String>,
    ) -> Done {
        let items = self.value(items, scope, spot.path);
        // default: items that are no array draw no row.
        let Some(elements) = items.as_array() else {
            return Ok(());
        };
        let mut keys = HashSet::with_capacity(elements.len());
        for (i, element) in elements.iter().enumerate() {
            let row = Scope {
                row: element,
                ..scope
            };
            let own = word(&self.value(key, row, spot.path)).filter(|own| !own.is_empty());
            let Some(own) = own else {
                return Err(self.shape(&format!("Each at {at} element {i} has no key")));
            };
            if !keys.insert(own.clone()) {
                return Err(self.shape(&format!("Each at {at} holds the key {own} twice")));
            }
            let path = format!("{}/{}", spot.path, token(&own));
            self.places.push(Place::Each(spot.path.into(), own.clone()));
            let row_spot = Spot {
                path: &path,
                row: &own,
                ..spot
            };
            self.node(item, row, row_spot, paths)?;
            self.places.pop();
        }
        self.out.keys.insert(spot.path.into(), keys);
        Ok(())
    }

    fn element(&mut self, at: &str, element: &Element, scope: Scope, spot: Spot) -> Done {
        self.out.nodes += 1;
        let mut json = String::with_capacity(128);
        json.push_str("{\"path\":");
        write_text(&mut json, spot.path);
        member_text(&mut json, "kind", &element.kind);
        member_text(&mut json, "row", spot.row);
        member_text(&mut json, "name", &element.expose);
        member_text(&mut json, "slot", spot.slot);
        let mut provided = Vec::new();
        let mut field_prop = None;
        json.push_str(",\"props\":{");
        let mut first = true;
        for (name, value) in &element.props {
            let value = self.value(value, scope, spot.path);
            for provide in &element.data.provides {
                if provide.param == *name && equal(&provide.value, &value) {
                    provided.push(provide.context.clone());
                }
            }
            if element.data.field.as_ref() == Some(name) {
                field_prop = value.as_str().map(str::to_string);
            }
            if element
                .data
                .props
                .iter()
                .any(|prop| prop.color && prop.name == *name)
                && !value
                    .as_str()
                    .is_some_and(|color| self.tokens.contains(color))
            {
                let mut shown = String::new();
                match value.as_ref() {
                    Value::String(text) => shown.push_str(text),
                    other => write_value(&mut shown, other),
                }
                return Err(self.shape(&format!(
                    "color {shown} at {at}/props/{} is no theme token",
                    token(name)
                )));
            }
            if element.seat && name == "name" {
                // default: a seat whose name has no text is the seat of the empty name.
                let seat = word(&value).unwrap_or_default();
                if !self.out.seats.insert((seat.clone(), spot.row.into())) {
                    return Err(self.shape(&format!("seat {seat} is drawn twice")));
                }
            }
            comma(&mut json, &mut first);
            write_text(&mut json, name);
            json.push(':');
            write_value(&mut json, &value);
        }
        json.push('}');
        let is_field = element.data.field.is_some() || element.commit.is_some();
        self.name(element, spot, is_field)?;
        self.events(&mut json, element, scope, spot)?;
        if is_field {
            let text = self.field(&element.expose, spot.row, field_prop);
            member_text(&mut json, "draft", &text);
            if let Some(commit) = &element.commit {
                json.push_str(",\"commit\":");
                if !self.event(&mut json, commit, scope, spot)? {
                    json.push_str("null");
                }
            }
            if let Some(suggest) = &element.suggest {
                let Some(command) = word(&self.value(&suggest.command, scope, spot.path)) else {
                    let text = format!("command at {}/command is no text", suggest.at);
                    return Err(self.shape(&text));
                };
                json.push_str(",\"suggest\":{\"list\":");
                write_text(&mut json, &suggest.list);
                json.push_str(",\"command\":");
                write_text(&mut json, &command);
                json.push('}');
                if let Root::Tree(state) = scope.state {
                    let name = (element.expose.clone(), spot.row.to_string());
                    self.out.states.insert(name, state.clone());
                }
            }
        }
        if !spot.contexts.is_empty() {
            json.push_str(",\"context\":");
            write_texts(&mut json, spot.contexts);
        }
        let contexts: Cow<[String]> = if provided.is_empty() {
            Cow::Borrowed(spot.contexts)
        } else {
            Cow::Owned([spot.contexts, &provided].concat())
        };
        let inside = Spot {
            slot: "",
            contexts: &contexts,
            ..spot
        };
        let mut children = Vec::new();
        for (i, child) in element.children.iter().enumerate() {
            let path = format!("{}/{i}", spot.path);
            self.node(
                child,
                scope,
                Spot {
                    path: &path,
                    ..inside
                },
                &mut children,
            )?;
        }
        if let (Some((id, stick)), Some(item)) = (&element.list, &element.item) {
            self.list(&mut json, id, stick, item, scope, inside, &mut children)?;
        }
        if !children.is_empty() {
            json.push_str(",\"children\":");
            write_texts(&mut json, &children);
        }
        json.push('}');
        self.out.drawn.push((spot.path.into(), json.into()));
        Ok(())
    }

    /// name records the element name of a node, and refuses a second node of the name and the row key of a field.
    fn name(&mut self, element: &Element, spot: Spot, is_field: bool) -> Done {
        if element.expose.is_empty() {
            return Ok(());
        }
        let name = (element.expose.clone(), spot.row.to_string());
        if let Some(named) = self.out.named.get(&name) {
            if is_field || named.field {
                let of = if spot.row.is_empty() {
                    String::new()
                } else {
                    format!(" of row {}", spot.row)
                };
                let text = format!("element {}{of} is drawn twice", element.expose);
                return Err(self.shape(&text));
            }
            return Ok(());
        }
        let named = Named {
            path: spot.path.into(),
            field: is_field,
        };
        self.out.named.insert(name, named);
        Ok(())
    }

    fn events(&mut self, json: &mut String, element: &Element, scope: Scope, spot: Spot) -> Done {
        let mut written = String::new();
        for (name, event) in [("press", &element.press), ("select", &element.select)] {
            let Some(event) = event else { continue };
            let before = written.len();
            if before > 0 {
                written.push(',');
            }
            write_text(&mut written, name);
            written.push(':');
            if !self.event(&mut written, event, scope, spot)? {
                written.truncate(before);
            }
        }
        if !written.is_empty() {
            json.push_str(",\"events\":{");
            json.push_str(&written);
            json.push('}');
        }
        Ok(())
    }

    /// event writes the event with its params, and the fields whose typed text it reads; false for an empty command, which is no event.
    fn event(
        &mut self,
        json: &mut String,
        event: &Event,
        scope: Scope,
        spot: Spot,
    ) -> Result<bool, Refusal> {
        let Some(command) = word(&self.value(&event.command, scope, spot.path)) else {
            return Err(self.shape(&format!("command at {}/command is no text", event.at)));
        };
        if command.is_empty() {
            return Ok(false);
        }
        json.push_str("{\"command\":");
        write_text(json, &command);
        json.push_str(",\"params\":{");
        let mut first = true;
        for (name, param) in &event.params {
            if let Param::Value(value) = param {
                let value = self.value(value, scope, spot.path);
                comma(json, &mut first);
                write_text(json, name);
                json.push(':');
                write_value(json, &value);
            }
        }
        json.push('}');
        let mut first = true;
        for (name, param) in &event.params {
            if let Param::Draft(field) = param {
                json.push_str(if first { ",\"reads\":{" } else { "," });
                first = false;
                write_text(json, name);
                json.push(':');
                write_text(json, field);
            }
        }
        if !first {
            json.push('}');
        }
        if !event.at.ends_with("/press") {
            member_text(json, "valueName", &event.value_name);
        }
        if event.at.ends_with("/commit") {
            json.push_str(",\"on\":");
            write_texts(json, &event.on);
        }
        json.push('}');
        Ok(true)
    }

    /// field is the text of the field name in the row row, whose prop is now: a new prop replaces the text unless a person typed since.
    fn field(&mut self, name: &str, row: &str, now: Option<String>) -> String {
        let name: Name = (name.into(), row.into());
        let known = self.local.fields.get(&name);
        let mut field = known.cloned().unwrap_or_default(); // default: a field drawn for the first time holds no text
        if now.is_some() && field.base != now {
            if field.text == field.clean {
                field.text = now.clone().unwrap_or_default(); // default: now is a text here
                field.clean.clone_from(&field.text);
            }
            field.base = now;
        }
        field.rows.clone_from(&self.places);
        let text = field.text.clone();
        if known != Some(&field) {
            self.out.fields.push((name, field));
        }
        text
    }

    #[allow(clippy::too_many_arguments)]
    fn list(
        &mut self,
        json: &mut String,
        id: &str,
        stick: &str,
        item: &Node,
        scope: Scope,
        spot: Spot,
        paths: &mut Vec<String>,
    ) -> Done {
        if !self.out.lists.insert(id.into()) {
            return Err(self.shape(&format!("list {id} is drawn twice")));
        }
        let state = self.state;
        let (length, held_from, _) = held(state, id);
        let (from, end) = window(state, &self.local.views, self.caps.window_rows, id);
        json.push_str(",\"list\":{\"id\":");
        write_text(json, id);
        json.push_str(&format!(",\"length\":{length},\"from\":{from}"));
        member_text(json, "stick", stick);
        json.push('}');
        let rows = state.lists.get(id).map_or(&[][..], |window| &window.rows);
        for index in from..end {
            let Some(row) = index.checked_sub(held_from).and_then(|at| rows.get(at)) else {
                // A row that is not held has no key yet, so its index names it.
                let path = format!("{}/#{index}", spot.path);
                let text =
                    format!("{{\"path\":\"{path}\",\"kind\":\"{EMPTY_ROW}\",\"props\":{{}}}}");
                self.out.nodes += 1;
                self.out.drawn.push((path.clone(), text.into()));
                paths.push(path);
                continue;
            };
            let path = format!("{}/{}", spot.path, token(&row.key));
            self.places.push(Place::List(id.into(), row.key.clone()));
            let row_scope = Scope {
                row: &row.value,
                ..scope
            };
            let row_spot = Spot {
                path: &path,
                row: &row.key,
                ..spot
            };
            self.node(item, row_scope, row_spot, paths)?;
            self.places.pop();
        }
        Ok(())
    }

    /// value resolves value; path is the path of the node that reads it.
    fn value<'s>(&mut self, value: &'s Val, scope: Scope<'s>, path: &str) -> Cow<'s, Value> {
        match value {
            Val::Literal(value) => Cow::Borrowed(value),
            Val::Row(tokens) => Cow::Borrowed(walk(Some(scope.row), tokens)),
            Val::State(tokens) => Cow::Borrowed(match scope.state {
                Root::Tree(state) => walk(Some(state), tokens),
                Root::Surface(state) => walk(state.get(&tokens[0]), &tokens[1..]),
            }),
            Val::Format(format) => Cow::Owned(Value::String(self.format(format, scope, path))),
        }
    }

    /// format writes the text of a format; a value that has no text is reported once, and the format keeps its last text.
    fn format(&mut self, format: &Format, scope: Scope, path: &str) -> String {
        let mut text = String::new();
        let mut failed = false;
        for piece in &format.pieces {
            match piece {
                Piece::Text(each) => text.push_str(each),
                Piece::Value(name, value) => match word(&self.value(value, scope, path)) {
                    Some(word) => text.push_str(&word),
                    None => {
                        let problem = format!(
                            "ui {}: format at {} value {name} is not a text, number, boolean or null",
                            self.surface, format.at
                        );
                        if !self.out.problems.contains(&problem) {
                            self.out.problems.push(problem);
                        }
                        failed = true;
                        break;
                    }
                },
            }
        }
        // Only the place of a format that can fail needs its last text, and a value of any format can.
        let key = format!("{path}\u{0}{}", format.at);
        if failed {
            // default: a format that never had a text shows the empty one after its problem.
            text = self.local.texts.get(&key).cloned().unwrap_or_default();
        }
        self.out.texts.insert(key, text.clone());
        text
    }

    fn test(&mut self, test: &Test, scope: Scope, path: &str) -> bool {
        match test {
            Test::Not(test) => !self.test(test, scope, path),
            Test::Empty(value) => match self.value(value, scope, path).as_ref() {
                Value::Null => true,
                Value::String(text) => text.is_empty(),
                Value::Array(items) => items.is_empty(),
                Value::Object(members) => members.is_empty(),
                Value::Bool(_) | Value::Number(_) => false,
            },
            Test::Eq(a, b) | Test::Ne(a, b) => {
                let a = self.value(a, scope, path);
                let same = equal(&a, &self.value(b, scope, path));
                same == matches!(test, Test::Eq(..))
            }
            Test::In(a, b) => {
                let a = self.value(a, scope, path);
                let b = self.value(b, scope, path);
                b.as_array()
                    .is_some_and(|choices| choices.iter().any(|choice| equal(&a, choice)))
            }
        }
    }
}

/// walk is the value that tokens lead to from value, or null.
fn walk<'s>(mut value: Option<&'s Value>, tokens: &[String]) -> &'s Value {
    for token in tokens {
        value = value.and_then(|value| step(value, token));
    }
    value.unwrap_or(&NULL) // default: a pointer to nothing reads null (plugin-ui.md#surface-spec)
}

fn comma(json: &mut String, first: &mut bool) {
    if !*first {
        json.push(',');
    }
    *first = false;
}

/// member_text writes the member name with the text text, and nothing for an empty text.
fn member_text(json: &mut String, name: &str, text: &str) {
    if !text.is_empty() {
        json.push_str(",\"");
        json.push_str(name);
        json.push_str("\":");
        write_text(json, text);
    }
}

/// write_texts writes an array of texts.
pub fn write_texts(json: &mut String, texts: &[String]) {
    json.push('[');
    for (i, text) in texts.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        write_text(json, text);
    }
    json.push(']');
}
