//! A mounted surface: it takes requests in their order, draws once after them and answers what changed.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::build::{Build, Builder, Local, Name, Place, Refusal, held, window, write_texts};
use crate::protocol::{UiCaps, UiSurface, UiUndo, apply_ui_message};
use crate::spec::{Body, Kind, Node, Reader, Spec, Suggest};
use crate::text::{word, write_text, write_value};

/// Mount is what a surface needs: its name, its spec, the trees that a Region can name, the kinds and the theme tokens of the host, the
/// caps, and the own cap of bytes of the surface.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mount {
    pub surface: String,
    pub spec: Value,
    #[serde(default)]
    pub trees: Map<String, Value>,
    pub kinds: HashMap<String, Kind>,
    pub tokens: BTreeSet<String>,
    pub caps: UiCaps,
    #[serde(default)]
    pub max_bytes: Option<usize>,
}

/// Request is one request of a host.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", deny_unknown_fields)]
enum Request {
    /// A message of the service (plugin-ui.md#messages).
    Message {
        call: String,
        params: Value,
    },
    /// The rows of a list that the host shows, and a list that it no longer draws.
    View {
        list: String,
        first: usize,
        visible: usize,
    },
    Hide {
        list: String,
    },
    /// The ui.scroll of the service.
    Scroll {
        list: String,
        to: String,
    },
    /// A text typed into a field.
    Type {
        name: String,
        row: String,
        text: String,
    },
    /// An event of the drawn node at path, or of the element name in the row row.
    Press {
        #[serde(default)]
        path: Option<String>,
        #[serde(default)]
        name: String,
        #[serde(default)]
        row: String,
        event: String,
        #[serde(default)]
        value: Option<Value>,
    },
    Commit {
        name: String,
        row: String,
        on: String,
        #[serde(default)]
        composing: bool,
    },
    /// The command that read the fields names ran.
    Clear {
        names: Vec<String>,
        row: String,
    },
    /// The open suggestion list of a field at caret, after the key key or the mark of a row.
    Suggest {
        name: String,
        row: String,
        caret: usize,
        #[serde(default)]
        key: Option<String>,
        #[serde(default)]
        mark: Option<String>,
    },
    Suggested {
        name: String,
        row: String,
        answer: Value,
    },
    /// The service ended.
    End,
    /// The element names that the trees declare.
    Elements,
    /// The whole drawn tree in the answer, not only what changed.
    Tree,
}

/// Open is the suggestion list of a field: the keys of its rows, the marked one, and whether it was closed while its rows stay.
#[derive(Clone, Debug, Default)]
struct Open {
    keys: Vec<String>,
    mark: usize,
    closed: bool,
}

/// Asked is the range of rows that was asked of a list, and whether its reply is still to come.
struct Asked {
    from: usize,
    count: usize,
    waits: bool,
}

/// Surface is a mounted surface.
pub struct Surface {
    surface: String,
    spec: Spec,
    tokens: BTreeSet<String>,
    caps: UiCaps,
    max_bytes: Option<usize>,
    state: UiSurface,
    local: Local,
    tree: Build,
    /// drawn is the JSON text of each drawn node by its path.
    drawn: HashMap<String, Rc<str>>,
    asked: BTreeMap<String, Asked>,
    scrolled: BTreeMap<String, (usize, usize, usize)>,
    scrolls: BTreeMap<String, String>,
    opens: HashMap<Name, Open>,
    problems: BTreeSet<String>,
}

/// Reply is the answer of one request: its JSON text, or the outcome of a message, which a refused frame replaces.
enum Reply {
    Text(String),
    Message(String),
}

/// Turn is what the requests of one update did.
#[derive(Default)]
struct Turn {
    replies: Vec<Reply>,
    undos: Vec<UiUndo>,
    /// removed are the rows that messages took out of held windows, and added the rows that they put in.
    removed: Vec<(String, String)>,
    added: BTreeSet<(String, String)>,
    /// whole tells that a ui.state replaced the windows of the lists.
    whole: bool,
    waits: Vec<String>,
    refused: Vec<Refusal>,
    /// local tells that a view, a typed text or a scroll changed what the tree draws.
    local: bool,
    all: bool,
}

fn error_of(refusal: &Refusal) -> String {
    let mut text = String::from("{\"error\":");
    write_text(&mut text, &refusal.text);
    text.push_str(",\"reason\":");
    write_text(&mut text, refusal.reason);
    text.push('}');
    text
}

fn error_text(error: &str) -> Reply {
    let mut text = String::from("{\"error\":");
    write_text(&mut text, error);
    text.push('}');
    Reply::Text(text)
}

fn done() -> Reply {
    Reply::Text("{}".into())
}

fn call_text(call: Option<&Value>, inert: bool) -> String {
    let mut text = String::from("{\"call\":");
    write_value(&mut text, call.unwrap_or(&Value::Null)); // default: no command runs, null
    if inert {
        text.push_str(",\"inert\":true");
    }
    text.push('}');
    text
}

/// suggest_word is the rest of the word before caret, in code points, while that word starts with @.
fn suggest_word(text: &str, caret: usize) -> Option<String> {
    let before: Vec<char> = text.chars().take(caret).collect();
    let start = before
        .iter()
        .rposition(|ch| ch.is_whitespace())
        .map_or(0, |at| at + 1);
    let word: String = before[start..].iter().collect();
    word.strip_prefix('@').map(str::to_lowercase)
}

/// suggest_of is the suggest of the field name in node or the nodes inside it.
fn suggest_of<'a>(node: &'a Node, name: &str) -> Option<&'a Suggest> {
    match &node.body {
        Body::Switch { cases, default, .. } => cases
            .values()
            .chain(default.as_deref())
            .find_map(|node| suggest_of(node, name)),
        Body::Each { item, .. } => suggest_of(item, name),
        Body::Region { .. } => None,
        Body::Element(element) => {
            if element.expose == name && element.suggest.is_some() {
                return element.suggest.as_ref();
            }
            element
                .children
                .iter()
                .chain(element.item.as_ref())
                .find_map(|node| suggest_of(node, name))
        }
    }
}

impl Surface {
    /// mount checks the spec and its trees and gives the surface at revision 0, which draws nothing until a state applies.
    pub fn mount(mount: Mount) -> Result<Self, String> {
        let kinds = mount
            .kinds
            .into_iter()
            .map(|(name, kind)| (name, Rc::new(kind)))
            .collect();
        let spec = Reader {
            surface: &mount.surface,
            kinds: &kinds,
            tokens: &mount.tokens,
            trees: &mount.trees,
        }
        .read(&mount.spec)?;
        Ok(Self {
            surface: mount.surface,
            spec,
            tokens: mount.tokens,
            caps: mount.caps,
            max_bytes: mount.max_bytes,
            state: UiSurface::new(),
            local: Local::default(),
            tree: Build::default(),
            drawn: HashMap::new(),
            asked: BTreeMap::new(),
            scrolled: BTreeMap::new(),
            scrolls: BTreeMap::new(),
            opens: HashMap::new(),
            problems: BTreeSet::new(),
        })
    }

    /// mount_json mounts the surface of a JSON text.
    pub fn mount_json(input: &[u8]) -> Result<Self, String> {
        let mount = serde_json::from_slice(input).map_err(|error| format!("mount: {error}"))?;
        Self::mount(mount)
    }

    /// update_json runs the requests of a JSON array and gives the answer as JSON (docs/spec/plugin-ui.md#the-resolver).
    pub fn update_json(&mut self, input: &[u8]) -> String {
        match serde_json::from_slice::<Vec<Request>>(input) {
            Ok(requests) => self.update(requests),
            Err(error) => {
                let mut text = String::from("{\"error\":");
                write_text(&mut text, &format!("requests: {error}"));
                text.push('}');
                text
            }
        }
    }

    fn update(&mut self, requests: Vec<Request>) -> String {
        let mut turn = Turn::default();
        for request in requests {
            let reply = self.request(request, &mut turn);
            turn.replies.push(reply);
        }
        let mut changes = None;
        if self.state.revision > 0 && (!turn.undos.is_empty() || turn.local) {
            changes = self.draw(&mut turn);
        }
        self.answer(turn, changes)
    }

    fn request(&mut self, request: Request, turn: &mut Turn) -> Reply {
        match request {
            Request::Message { call, params } => self.message(&call, &params, turn),
            Request::View {
                list,
                first,
                visible,
            } => {
                turn.local |=
                    self.local.views.insert(list, (first, visible)) != Some((first, visible));
                done()
            }
            Request::Hide { list } => {
                turn.local |= self.local.views.remove(&list).is_some();
                self.scrolled.remove(&list);
                self.scrolls.remove(&list);
                done()
            }
            Request::Scroll { list, to } => {
                if to != "start" && to != "end" {
                    return error_text(
                        "view call ui.scroll params must be {surface, list, to} with to start or end",
                    );
                }
                if !self.local.views.contains_key(&list) {
                    return error_text(&self.say(&format!("list {list} is not drawn")));
                }
                self.scrolls.insert(list, to);
                done()
            }
            Request::Type { name, row, text } => {
                let key = (name, row);
                if !self.tree.named.get(&key).is_some_and(|named| named.field) {
                    let (name, row) = key;
                    let of = if row.is_empty() {
                        name
                    } else {
                        format!("{name} of row {row}")
                    };
                    return error_text(&self.say(&format!("{of} is no drawn text field")));
                }
                self.set_text(key, text, turn);
                done()
            }
            Request::Press {
                path,
                name,
                row,
                event,
                value,
            } => {
                let path = path.or_else(|| {
                    let named = self.tree.named.get(&(name, row))?;
                    Some(named.path.clone())
                });
                let node = path.and_then(|path| self.node_at(&path));
                Reply::Text(self.press(node.as_ref(), &event, value))
            }
            Request::Commit {
                name,
                row,
                on,
                composing,
            } => Reply::Text(self.commit((name, row), &on, composing)),
            Request::Clear { names, row } => {
                for name in names {
                    let key = (name, row.clone());
                    // A field of a prop follows its prop instead.
                    if self
                        .local
                        .fields
                        .get(&key)
                        .is_some_and(|field| field.base.is_none())
                    {
                        self.set_text(key, String::new(), turn);
                    }
                }
                done()
            }
            Request::Suggest {
                name,
                row,
                caret,
                key,
                mark,
            } => Reply::Text(self.suggest((name, row), caret, key.as_deref(), mark.as_deref())),
            Request::Suggested { name, row, answer } => {
                let Some(text) = answer["text"].as_str() else {
                    return Reply::Text("{\"caret\":null}".into());
                };
                let length = text.chars().count();
                let caret = answer["caret"]
                    .as_f64()
                    .filter(|caret| caret.fract() == 0.0)
                    .map_or(length, |caret| (caret.max(0.0) as usize).min(length));
                self.set_text((name, row), text.into(), turn);
                Reply::Text(format!("{{\"caret\":{caret}}}"))
            }
            Request::End => {
                self.state.inert = true;
                done()
            }
            Request::Elements => {
                let names: Vec<String> = self.spec.names.iter().cloned().collect();
                let mut text = String::from("{\"names\":");
                write_texts(&mut text, &names);
                text.push('}');
                Reply::Text(text)
            }
            Request::Tree => {
                turn.all = true;
                done()
            }
        }
    }

    fn say(&self, text: &str) -> String {
        format!("ui {}: {text}", self.surface)
    }

    fn set_text(&mut self, key: Name, text: String, turn: &mut Turn) {
        let field = self.local.fields.entry(key).or_default(); // default: a field that no person typed into holds no text
        turn.local |= field.text != text;
        field.text = text;
    }

    fn node_at(&self, path: &str) -> Option<Value> {
        // silent: the resolver wrote this text itself, so it reads.
        serde_json::from_str(self.drawn.get(path)?).ok()
    }

    /// message applies a message of the service; a reply to another request than the last of its list is stale.
    fn message(&mut self, call: &str, params: &Value, turn: &mut Turn) -> Reply {
        let outcome = |outcome: &str, current: u64| {
            Reply::Message(format!(
                "{{\"outcome\":\"{outcome}\",\"current\":{current}}}"
            ))
        };
        if call == "ui.rows.reply" && !self.requested(params) {
            return outcome("stale", self.state.revision);
        }
        let applied = apply_ui_message(&mut self.state, call, params, &self.caps, self.max_bytes);
        let (reply, undo) = match applied {
            Ok(applied) => applied,
            Err(refused) => {
                let refusal = Refusal {
                    reason: refused.reason,
                    text: refused.text,
                };
                let text = error_of(&refusal);
                turn.refused.push(refusal);
                return Reply::Message(text);
            }
        };
        if reply.outcome == "applied" {
            undo.removed_rows(|list, key| turn.removed.push((list.into(), key.into())));
            for op in params["ops"].as_array().into_iter().flatten() {
                if let (Some(list), Some(rows)) = (op["list"].as_str(), op["rows"].as_array()) {
                    for key in rows.iter().filter_map(|row| row["key"].as_str()) {
                        turn.added.insert((list.into(), key.into()));
                    }
                }
            }
            if call == "ui.state" {
                turn.whole = true;
            } else if let Some(list) = params["list"].as_str() {
                turn.waits.push(list.into());
            }
            turn.undos.push(undo);
        }
        outcome(reply.outcome, reply.current)
    }

    /// requested reports whether a rows reply has the range of the last request of its list, or the shorter tail at the end of the list.
    fn requested(&self, params: &Value) -> bool {
        let (Some(list), Some(from), Some(rows)) = (
            params["list"].as_str(),
            params["from"].as_u64(),
            params["rows"].as_array(),
        ) else {
            return true; // the reader refuses the shape.
        };
        let Some(asked) = self.asked.get(list) else {
            return false;
        };
        let (from, count) = (from as usize, rows.len());
        from == asked.from
            && (count == asked.count
                || count < asked.count && from + count == held(&self.state, list).0)
    }

    fn build(&self) -> Result<Build, Refusal> {
        Builder::new(
            &self.surface,
            &self.spec,
            &self.state,
            &self.local,
            &self.caps,
            &self.tokens,
        )
        .tree()
    }

    /// draw builds the tree and takes it; a refused tree undoes the messages of the turn, and what is local is drawn without them.
    fn draw(&mut self, turn: &mut Turn) -> Option<String> {
        let refusal = match self.build() {
            Ok(tree) => {
                self.end_texts(turn, &tree);
                return Some(self.take(tree, turn.all));
            }
            Err(refusal) => refusal,
        };
        let had_messages = !turn.undos.is_empty();
        for undo in std::mem::take(&mut turn.undos).into_iter().rev() {
            undo.undo(&mut self.state);
        }
        for reply in &mut turn.replies {
            if let Reply::Message(text) = reply {
                *text = error_of(&refusal);
            }
        }
        (turn.whole, turn.waits) = (false, Vec::new());
        turn.refused.push(refusal);
        if had_messages && turn.local && self.state.revision > 0 {
            match self.build() {
                Ok(tree) => return Some(self.take(tree, turn.all)),
                Err(refusal) => turn.refused.push(refusal),
            }
        }
        None
    }

    /// end_texts forgets the typed texts whose row is known to be gone (notes/resolve-rules.md, section 4).
    fn end_texts(&mut self, turn: &Turn, tree: &Build) {
        let state = &self.state;
        let gone = |place: &Place| match place {
            Place::Each(path, key) => tree.keys.get(path).is_some_and(|keys| !keys.contains(key)),
            Place::List(list, key) => {
                let name = (list.clone(), key.clone());
                let (length, _, count) = held(state, list);
                let holds = || {
                    state
                        .lists
                        .get(list)
                        .is_some_and(|window| window.rows.iter().any(|row| row.key == *key))
                };
                (turn.removed.contains(&name) && !turn.added.contains(&name)
                    || turn.whole && count == length)
                    && !holds()
            }
        };
        self.local
            .fields
            .retain(|_, field| !field.rows.iter().any(gone));
    }

    /// take makes tree the drawn tree and gives what changed: the roots, the changed nodes and the paths that are gone.
    fn take(&mut self, mut tree: Build, all: bool) -> String {
        for (name, field) in tree.fields.drain(..) {
            self.local.fields.insert(name, field);
        }
        self.local.texts = std::mem::take(&mut tree.texts);
        let mut text = String::new();
        if all || tree.root != self.tree.root {
            text.push_str(",\"root\":");
            write_texts(&mut text, &tree.root);
        }
        let mut before = std::mem::take(&mut self.drawn);
        self.drawn.reserve(tree.drawn.len());
        let mut set = String::new();
        for (path, node) in tree.drawn.drain(..) {
            if before.remove(&path).as_ref() != Some(&node) || all {
                if !set.is_empty() {
                    set.push(',');
                }
                set.push_str(&node);
            }
            self.drawn.insert(path, node);
        }
        if !set.is_empty() {
            text.push_str(",\"set\":[");
            text.push_str(&set);
            text.push(']');
        }
        if !before.is_empty() {
            let mut gone: Vec<String> = before.into_keys().collect();
            gone.sort_unstable();
            text.push_str(",\"gone\":");
            write_texts(&mut text, &gone);
        }
        self.tree = tree;
        text
    }

    /// answer writes the answer of an update; a member that has nothing to tell is left out.
    fn answer(&mut self, turn: Turn, changes: Option<String>) -> String {
        if turn.whole {
            self.asked
                .values_mut()
                .for_each(|asked| asked.waits = false);
        }
        for list in &turn.waits {
            if let Some(asked) = self.asked.get_mut(list) {
                asked.waits = false;
            }
        }
        let mut text = String::from("{\"replies\":[");
        for (i, reply) in turn.replies.iter().enumerate() {
            if i > 0 {
                text.push(',');
            }
            let (Reply::Text(reply) | Reply::Message(reply)) = reply;
            text.push_str(reply);
        }
        text.push_str(&format!(
            "],\"revision\":{},\"inert\":{},\"nodes\":{}",
            self.state.revision, self.state.inert, self.tree.nodes
        ));
        match changes {
            Some(changes) => text.push_str(&changes),
            None if turn.all => {
                text.push_str(",\"root\":");
                write_texts(&mut text, &self.tree.root);
                let mut paths: Vec<&String> = self.drawn.keys().collect();
                paths.sort_unstable();
                let nodes: Vec<&str> = paths.iter().map(|path| &*self.drawn[*path]).collect();
                text.push_str(&format!(",\"set\":[{}]", nodes.join(",")));
            }
            None => {}
        }
        self.ask(&mut text);
        self.tell_scrolled(&mut text);
        if !self.scrolls.is_empty() {
            text.push_str(",\"scrolls\":");
            write_value(&mut text, &json!(std::mem::take(&mut self.scrolls)));
        }
        if !turn.refused.is_empty() {
            let refused: Vec<String> = turn.refused.iter().map(error_of).collect();
            text.push_str(&format!(",\"refused\":[{}]", refused.join(",")));
        }
        let mut fresh = std::mem::take(&mut self.tree.problems);
        fresh.retain(|problem| self.problems.insert(problem.clone()));
        if !fresh.is_empty() {
            text.push_str(",\"problems\":");
            write_texts(&mut text, &fresh);
        }
        text.push('}');
        text
    }

    /// ask writes the requests of the windows that the held rows do not cover and that no request in flight asks for.
    fn ask(&mut self, text: &mut String) {
        if self.state.revision == 0 {
            return;
        }
        let mut first = true;
        for list in self.local.views.keys() {
            if self.asked.get(list).is_some_and(|asked| asked.waits) {
                continue;
            }
            let (from, end) = window(&self.state, &self.local.views, self.caps.window_rows, list);
            let (_, held_from, count) = held(&self.state, list);
            if end <= from || held_from <= from && end <= held_from + count {
                continue;
            }
            text.push_str(if first { ",\"rows\":[" } else { "," });
            first = false;
            let asked = Asked {
                from,
                count: end - from,
                waits: true,
            };
            let request = json!({"surface": self.surface, "list": list, "from": from, "count": asked.count,
                "revision": self.state.revision});
            write_value(text, &request);
            self.asked.insert(list.clone(), asked);
        }
        if !first {
            text.push(']');
        }
    }

    /// tell_scrolled writes the view of each list whose view or length changed since it was last told.
    fn tell_scrolled(&mut self, text: &mut String) {
        let mut told = true;
        for (list, &(first, visible)) in &self.local.views {
            let length = held(&self.state, list).0;
            let now = (first, visible, length);
            if self.scrolled.insert(list.clone(), now) == Some(now) {
                continue;
            }
            text.push_str(if told { ",\"scrolled\":[" } else { "," });
            told = false;
            let view = json!({"surface": self.surface, "list": list, "first": first, "visible": visible,
                "length": length, "atEnd": first.saturating_add(visible) >= length});
            write_value(text, &view);
        }
        if !told {
            text.push(']');
        }
    }

    /// press gives the command that an event of a drawn node runs, with the typed texts that it reads now and the chosen value.
    fn press(&self, node: Option<&Value>, event: &str, value: Option<Value>) -> String {
        let Some(drawn) = node.and_then(|node| node["events"].get(event)) else {
            return call_text(None, false);
        };
        if self.state.inert {
            return call_text(None, true);
        }
        let mut params = drawn["params"].as_object().cloned().unwrap_or_default(); // default: an event is always written with its params
        let row = node
            .and_then(|node| node["row"].as_str())
            .unwrap_or_default(); // default: a node outside a row has the empty row key
        let mut reads: BTreeSet<String> = BTreeSet::new();
        for (param, field) in drawn["reads"].as_object().into_iter().flatten() {
            let field = field.as_str().unwrap_or_default(); // default: a field is always written as its name
            reads.insert(field.into());
            let key = (field.to_string(), row.to_string());
            // A field that holds no text leaves its param out.
            if let Some(field) = self
                .local
                .fields
                .get(&key)
                .filter(|field| !field.text.is_empty())
            {
                params.insert(param.clone(), field.text.clone().into());
            }
        }
        if let (Some(value), Some(name)) = (value, drawn["valueName"].as_str()) {
            params.insert(name.into(), value);
        }
        let mut call = json!({"command": drawn["command"], "params": params});
        if !reads.is_empty() {
            call["reads"] = json!(reads);
        }
        call_text(Some(&call), false)
    }

    /// commit gives the command that a field commits on on: none for an Enter during a composition, for an on that its commit does not
    /// name, and for the blur of a field that shows its prop as it is.
    fn commit(&mut self, key: Name, on: &str, composing: bool) -> String {
        let node = self
            .tree
            .named
            .get(&key)
            .and_then(|named| self.node_at(&named.path));
        let Some(commit) = node
            .as_ref()
            .map(|node| &node["commit"])
            .filter(|commit| commit.is_object())
        else {
            return call_text(None, false);
        };
        if self.state.inert {
            return call_text(None, true);
        }
        let named = commit["on"]
            .as_array()
            .is_some_and(|all| all.iter().any(|each| each == on));
        if composing && on == "enter" || !named {
            return call_text(None, false);
        }
        let field = self.local.fields.entry(key).or_default(); // default: a field that no person typed into holds no text
        if on == "blur" && field.base.is_some() && field.text == field.clean {
            return call_text(None, false);
        }
        field.clean.clone_from(&field.text);
        let mut params = commit["params"].as_object().cloned().unwrap_or_default(); // default: a commit is always written with its params
        let name = commit["valueName"].as_str().unwrap_or("value"); // default: a commit is always written with its valueName
        params.insert(name.into(), field.text.clone().into());
        let call = json!({"command": commit["command"], "params": params});
        call_text(Some(&call), false)
    }

    /// suggest gives the open suggestion list of a field at caret, after a key or the mark of a row: the rows of its list whose name
    /// starts with the word after @, without case.
    fn suggest(&mut self, at: Name, caret: usize, key: Option<&str>, mark: Option<&str>) -> String {
        let closed = || String::from("{\"rows\":[]}");
        let node = self
            .tree
            .named
            .get(&at)
            .and_then(|named| self.node_at(&named.path));
        let command = node.as_ref().map(|node| &node["suggest"]["command"]);
        let suggest = std::iter::once(&self.spec.root)
            .chain(self.spec.trees.values())
            .find_map(|tree| suggest_of(tree, &at.0));
        let text = self.local.fields.get(&at).map_or("", |field| &field.text);
        let word = suggest_word(text, caret)
            .filter(|_| command.is_some_and(Value::is_string) && !self.state.inert);
        let (Some(suggest), Some(prefix)) = (suggest, word) else {
            self.opens.remove(&at);
            return closed();
        };
        let name_of = |value: &Value| word_of(value.get("name"));
        let rows: Vec<_> = self
            .state
            .lists
            .get(&suggest.list)
            .into_iter()
            .flat_map(|window| &window.rows)
            .filter(|row| name_of(&row.value).to_lowercase().starts_with(&prefix))
            .collect();
        let keys: Vec<String> = rows.iter().map(|row| row.key.clone()).collect();
        let open = self.opens.entry(at.clone()).or_default(); // default: a list that was not open starts at its first row
        if open.keys != keys {
            *open = Open {
                keys,
                ..Open::default()
            };
        }
        if open.closed || rows.is_empty() {
            return closed();
        }
        if let Some(index) = mark.and_then(|mark| open.keys.iter().position(|key| key == mark)) {
            open.mark = index;
        }
        let mut call = None;
        match key {
            Some("ArrowDown") => open.mark = (open.mark + 1) % rows.len(),
            Some("ArrowUp") => open.mark = (open.mark + rows.len() - 1) % rows.len(),
            Some("Escape") => open.closed = true,
            Some("Enter" | "Tab") => {
                open.closed = true;
                call = Some(json!({"command": command,
                    "params": {"name": name_of(&rows[open.mark].value), "text": text, "caret": caret}}));
            }
            _ => {}
        }
        let mut out = String::from("{\"rows\":[");
        if !open.closed {
            for (i, row) in rows.iter().enumerate() {
                let builder = Builder::new(
                    &self.surface,
                    &self.spec,
                    &self.state,
                    &self.local,
                    &self.caps,
                    &self.tokens,
                );
                let path = format!("suggest/{}", crate::text::token(&row.key));
                let drawn = match &suggest.item {
                    Some(item) => {
                        builder.row(item, self.tree.states.get(&at), &row.value, &row.key, &path)
                    }
                    None => Ok(Build::default()),
                };
                let build = match drawn {
                    Ok(build) => build,
                    Err(refusal) => return error_of(&refusal),
                };
                if i > 0 {
                    out.push(',');
                }
                out.push_str("{\"key\":");
                write_text(&mut out, &row.key);
                out.push_str(",\"root\":");
                write_texts(&mut out, &build.root);
                let nodes: Vec<&str> = build.drawn.iter().map(|(_, node)| &**node).collect();
                out.push_str(&format!(",\"set\":[{}]}}", nodes.join(",")));
            }
        }
        out.push(']');
        if !open.closed {
            out.push_str(",\"mark\":");
            write_text(&mut out, &open.keys[open.mark]);
        }
        if key.is_some() {
            out.push_str(",\"call\":");
            write_value(&mut out, &call.unwrap_or(Value::Null)); // default: a key that runs no command gives null
        }
        out.push('}');
        out
    }
}

/// word_of is the text of value, the empty text for a value of no text.
fn word_of(value: Option<&Value>) -> String {
    value.and_then(word).unwrap_or_default() // default: a row whose name has no text has the empty name
}
