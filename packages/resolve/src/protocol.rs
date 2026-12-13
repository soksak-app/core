//! The reader of the plugin UI protocol (docs/spec/plugin-ui.md): it checks the messages ui.state, ui.patch and
//! ui.rows.reply of a service and applies them to the surface state. The readers of JavaScript (packages/plugin-api/ui-protocol.js),
//! of the Go sok (ui_protocol.go) and of the Rust sok (ui_protocol.rs) hold the same rules until the hosts draw with this crate; all
//! replay docs/spec/cases/plugin-ui-protocol.json. A refusal carries the text of the spec and leaves the surface state as it was.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use serde_json::{Map, Value};

/// The caps of a surface (docs/spec/plugin-ui.md "Caps").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiCaps {
    pub nodes: usize,
    /// The levels of nodes inside nodes of one tree.
    pub depth: usize,
    /// The spec nodes read for one tree, with those that draw nothing.
    pub steps: usize,
    pub state_bytes: usize,
    pub patch_ops: usize,
    pub window_rows: usize,
}

const MAX_INTEGER: u64 = 9_007_199_254_740_991;
const STATE_PARAMS: &str = "view call ui.state params must be {surface, revision, state, lists?}";
const PATCH_PARAMS: &str = "view call ui.patch params must be {surface, base, revision, ops}";
const ROWS_PARAMS: &str =
    "view call ui.rows.reply params must be {surface, list, revision, from, rows}";
const OP_SHAPE: &str = "must be one of add, remove, replace, move, rows.insert, rows.remove, rows.set with their members";

/// One held row of a list window.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiRow {
    pub key: String,
    pub value: Value,
}

/// The window of a list: its length, the index of the first held row, and the held rows.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiWindow {
    pub length: u64,
    pub from: u64,
    pub rows: Vec<UiRow>,
}

/// The surface state that core holds for one surface.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiSurface {
    pub revision: u64,
    pub state: Map<String, Value>,
    pub lists: BTreeMap<String, UiWindow>,
    pub inert: bool,
}

impl UiSurface {
    /// A new surface state: revision 0, an empty state, no list, live.
    pub fn new() -> Self {
        UiSurface {
            revision: 0,
            state: Map::new(),
            lists: BTreeMap::new(),
            inert: false,
        }
    }
}

impl Default for UiSurface {
    fn default() -> Self {
        Self::new()
    }
}

/// The reply to a message: `outcome` is applied, unchanged, need-state or stale, `current` the revision after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiReply {
    pub outcome: &'static str,
    pub current: u64,
}

/// A refusal of a message: `reason` is the key that core.ui.load counts, `text` the text of the spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiRefusal {
    pub reason: &'static str,
    pub text: String,
}

fn refuse(reason: &'static str, text: impl Into<String>) -> UiRefusal {
    UiRefusal {
        reason,
        text: text.into(),
    }
}

/// The place of a value in its parent container.
#[derive(Debug)]
enum Slot {
    Index(usize),
    Name(String),
}

/// The inverse of one change of the state; `tokens` lead from the root to the parent container.
#[derive(Debug)]
enum StateUndo {
    /// A value inserted into an array; undo removes it.
    Inserted { tokens: Vec<String>, index: usize },
    /// A value removed from its parent; undo puts it back.
    Removed {
        tokens: Vec<String>,
        slot: Slot,
        old: Value,
    },
    /// A value set in place; undo puts `old` back, or removes the member when it was absent.
    Set {
        tokens: Vec<String>,
        slot: Slot,
        old: Option<Value>,
    },
    /// A value moved: undo of `added` takes it out of its new place, and it goes back to `slot`.
    Moved {
        tokens: Vec<String>,
        slot: Slot,
        added: Box<StateUndo>,
    },
}

/// The inverse of the change of the rows of one window.
#[derive(Debug)]
enum RowsUndo {
    None,
    Set {
        index: usize,
        old: Value,
    },
    Removed {
        start: usize,
        rows: Vec<UiRow>,
    },
    Inserted {
        pos: usize,
        count: usize,
        front: Vec<UiRow>,
        back: Vec<UiRow>,
    },
    Replaced(Vec<UiRow>),
}

#[derive(Debug)]
enum Entry {
    Surface(Box<UiSurface>),
    Revision(u64),
    State(StateUndo),
    List {
        name: String,
        length: u64,
        from: u64,
        rows: RowsUndo,
    },
}

/// The undo log of one applied message: undo restores the surface state of before the message, so a renderer that
/// refuses the tree of a frame (the cap `nodes`) undoes the messages of that frame in reverse order without copying
/// the state.
#[derive(Debug, Default)]
pub struct UiUndo {
    entries: Vec<Entry>,
}

impl UiUndo {
    /// Calls each with the list and the key of every row that the message took out of a held window.
    pub fn removed_rows(&self, mut each: impl FnMut(&str, &str)) {
        for entry in &self.entries {
            if let Entry::List {
                name,
                rows: RowsUndo::Removed { rows, .. },
                ..
            } = entry
            {
                rows.iter().for_each(|row| each(name, &row.key));
            }
        }
    }

    /// Restores the surface state of before the message.
    pub fn undo(self, surface: &mut UiSurface) {
        for entry in self.entries.into_iter().rev() {
            match entry {
                Entry::Surface(saved) => *surface = *saved,
                Entry::Revision(revision) => surface.revision = revision,
                Entry::State(change) => {
                    let mut root = Value::Object(std::mem::take(&mut surface.state));
                    change.undo(&mut root);
                    if let Value::Object(state) = root {
                        surface.state = state;
                    }
                }
                Entry::List {
                    name,
                    length,
                    from,
                    rows,
                } => {
                    if let Some(window) = surface.lists.get_mut(&name) {
                        window.length = length;
                        window.from = from;
                        rows.undo(window);
                    }
                }
            }
        }
    }
}

impl StateUndo {
    /// Undoes the change and returns the value that it took out of the state, if any.
    fn undo(self, root: &mut Value) -> Option<Value> {
        match self {
            StateUndo::Inserted { tokens, index } => match container_at(root, &tokens) {
                Some(Value::Array(items)) if index < items.len() => Some(items.remove(index)),
                _ => None,
            },
            StateUndo::Removed { tokens, slot, old } => {
                put_back(root, &tokens, slot, old);
                None
            }
            StateUndo::Set { tokens, slot, old } => match (container_at(root, &tokens), slot) {
                (Some(Value::Array(items)), Slot::Index(index)) => {
                    match (items.get_mut(index), old) {
                        (Some(place), Some(old)) => Some(std::mem::replace(place, old)),
                        _ => None,
                    }
                }
                (Some(Value::Object(map)), Slot::Name(name)) => match old {
                    Some(old) => map.insert(name, old),
                    None => map.remove(&name),
                },
                _ => None,
            },
            StateUndo::Moved {
                tokens,
                slot,
                added,
            } => {
                if let Some(value) = added.undo(root) {
                    put_back(root, &tokens, slot, value);
                }
                None
            }
        }
    }
}

fn put_back(root: &mut Value, tokens: &[String], slot: Slot, value: Value) {
    match (container_at(root, tokens), slot) {
        (Some(Value::Array(items)), Slot::Index(index)) => {
            let index = index.min(items.len());
            items.insert(index, value);
        }
        (Some(Value::Object(map)), Slot::Name(name)) => {
            map.insert(name, value);
        }
        _ => {}
    }
}

impl RowsUndo {
    fn undo(self, window: &mut UiWindow) {
        match self {
            RowsUndo::None => {}
            RowsUndo::Set { index, old } => {
                if let Some(row) = window.rows.get_mut(index) {
                    row.value = old;
                }
            }
            RowsUndo::Removed { start, rows } => {
                let start = start.min(window.rows.len());
                window.rows.splice(start..start, rows);
            }
            RowsUndo::Inserted {
                pos,
                count,
                front,
                back,
            } => {
                let mut held = front;
                held.append(&mut window.rows);
                held.extend(back);
                let stop = (pos + count).min(held.len());
                held.drain(pos.min(stop)..stop);
                window.rows = held;
            }
            RowsUndo::Replaced(rows) => window.rows = rows,
        }
    }
}

// --- shapes ---

/// A JSON number that is a whole number from 0 to 2^53 - 1, as Number.isSafeInteger of JavaScript with value >= 0.
fn count_of(value: &Value) -> Option<u64> {
    let Value::Number(number) = value else {
        return None;
    };
    if let Some(whole) = number.as_u64() {
        return (whole <= MAX_INTEGER).then_some(whole);
    }
    let real = number.as_f64()?;
    if real.fract() == 0.0 && real >= 0.0 && real <= MAX_INTEGER as f64 {
        Some(real as u64)
    } else {
        None
    }
}

fn has_exactly(value: &Value, required: &[&str], optional: &[&str]) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    required.iter().all(|name| map.contains_key(*name))
        && map
            .keys()
            .all(|name| required.contains(&name.as_str()) || optional.contains(&name.as_str()))
}

fn is_row(row: &Value) -> bool {
    has_exactly(row, &["key", "value"], &[]) && row["key"].is_string()
}

fn is_list_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let Some((first, rest)) = bytes.split_first() else {
        return false;
    };
    bytes.len() <= 64
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && rest
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

/// The rows of checked row values.
fn rows_of(rows: &[Value]) -> Vec<UiRow> {
    rows.iter()
        .map(|row| UiRow {
            // default: the rows were checked before, so every row has its key; empty is never reached.
            key: row["key"].as_str().unwrap_or_default().to_string(),
            value: row["value"].clone(),
        })
        .collect()
}

/// The first key of checked row values that a row before it holds.
fn first_twice<'a>(keys: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut seen = HashSet::new();
    keys.into_iter().find(|key| !seen.insert(*key))
}

// --- sizes ---

fn object_size(map: &Map<String, Value>) -> usize {
    let mut size = 2 + map.len().saturating_sub(1);
    for (name, value) in map {
        size += 2 + name.len() + 1 + ui_value_size(value);
    }
    size
}

/// The size of a JSON value by the counting rule of plugin-ui.md "Caps".
pub fn ui_value_size(value: &Value) -> usize {
    match value {
        Value::Null | Value::Bool(true) => 4,
        Value::Bool(false) => 5,
        Value::Number(_) => 8,
        Value::String(text) => 2 + text.len(),
        Value::Array(items) => {
            2 + items.len().saturating_sub(1) + items.iter().map(ui_value_size).sum::<usize>()
        }
        Value::Object(map) => object_size(map),
    }
}

/// The bytes of a surface state: its state and the key and value of each held row.
pub fn ui_surface_bytes(surface: &UiSurface) -> usize {
    let mut size = object_size(&surface.state);
    for window in surface.lists.values() {
        for row in &window.rows {
            size += 2 + row.key.len() + ui_value_size(&row.value);
        }
    }
    size
}

fn check_bytes(surface: &UiSurface, name: &str, max_bytes: usize) -> Result<(), UiRefusal> {
    let bytes = ui_surface_bytes(surface);
    if bytes > max_bytes {
        return Err(refuse(
            "stateBytes",
            format!("ui {name}: state of {bytes} bytes exceeds {max_bytes}"),
        ));
    }
    Ok(())
}

// --- ui.state ---

fn check_window(surface: &str, name: &str, window: &Value) -> Result<UiWindow, UiRefusal> {
    if !is_list_name(name) {
        return Err(refuse(
            "shape",
            format!("ui {surface}: list name {name} must match ^[a-z0-9][a-z0-9-]{{0,63}}$"),
        ));
    }
    let shape = || {
        refuse(
            "shape",
            format!("ui {surface}: list {name} window must be {{length, from, rows}}"),
        )
    };
    if !has_exactly(window, &["length", "from", "rows"], &[]) {
        return Err(shape());
    }
    let (Some(length), Some(from), Some(rows)) = (
        count_of(&window["length"]),
        count_of(&window["from"]),
        window["rows"].as_array(),
    ) else {
        return Err(shape());
    };
    if from > length {
        return Err(shape());
    }
    if let Some(index) = rows.iter().position(|row| !is_row(row)) {
        return Err(refuse(
            "shape",
            format!("ui {surface}: list {name} row {index} must be {{key, value}}"),
        ));
    }
    let end = from + rows.len() as u64;
    if end > length {
        return Err(refuse(
            "shape",
            format!("ui {surface}: list {name} rows {from}..{end} exceed the length {length}"),
        ));
    }
    if let Some(twice) = first_twice(
        rows.iter()
            // default: the rows were checked before, so every row has its key; empty is never reached.
            .map(|row| row["key"].as_str().unwrap_or_default()),
    ) {
        return Err(refuse(
            "shape",
            format!("ui {surface}: list {name} holds the key {twice} twice"),
        ));
    }
    Ok(UiWindow {
        length,
        from,
        rows: rows_of(rows),
    })
}

fn apply_state(
    surface: &mut UiSurface,
    params: &Value,
    caps: &UiCaps,
    max_bytes: usize,
    kept: &mut Vec<Entry>,
) -> Result<UiReply, UiRefusal> {
    let shape = || refuse("shape", STATE_PARAMS);
    if !has_exactly(params, &["surface", "revision", "state"], &["lists"]) {
        return Err(shape());
    }
    let name = match params["surface"].as_str() {
        Some(name) if !name.is_empty() => name,
        _ => return Err(shape()),
    };
    let (Some(revision), Some(state)) =
        (count_of(&params["revision"]), params["state"].as_object())
    else {
        return Err(shape());
    };
    let empty = Map::new();
    let lists = match params.get("lists") {
        None => &empty,
        Some(Value::Object(lists)) => lists,
        Some(_) => return Err(shape()),
    };
    let mut names: Vec<&String> = lists.keys().collect();
    names.sort();
    let mut windows = BTreeMap::new();
    for list in &names {
        windows.insert(
            (*list).clone(),
            check_window(name, list, &lists[list.as_str()])?,
        );
    }
    if revision <= surface.revision {
        return Ok(UiReply {
            outcome: "unchanged",
            current: surface.revision,
        });
    }
    for list in &names {
        let count = windows[list.as_str()].rows.len();
        if count > caps.window_rows {
            return Err(refuse(
                "windowRows",
                format!(
                    "ui {name}: list {list} window of {count} rows exceeds {}",
                    caps.window_rows
                ),
            ));
        }
    }
    let next = UiSurface {
        revision,
        state: state.clone(),
        lists: windows,
        inert: false,
    };
    check_bytes(&next, name, max_bytes)?;
    kept.push(Entry::Surface(Box::new(std::mem::replace(surface, next))));
    Ok(UiReply {
        outcome: "applied",
        current: surface.revision,
    })
}

// --- JSON pointer ops on the state ---

fn pointer(path: &str) -> Option<Vec<String>> {
    let rest = path.strip_prefix('/')?;
    let mut tokens = vec![];
    for raw in rest.split('/') {
        let mut chars = raw.chars().peekable();
        while let Some(character) = chars.next() {
            if character == '~' && !matches!(chars.peek(), Some('0') | Some('1')) {
                return None;
            }
        }
        tokens.push(raw.replace("~1", "/").replace("~0", "~"));
    }
    Some(tokens)
}

/// The index of an array token `0` or `[1-9][0-9]*`; a number past usize is None, out of range of every array.
fn index_of(token: &str) -> Option<usize> {
    let bytes = token.as_bytes();
    let canonical = !bytes.is_empty()
        && bytes.iter().all(u8::is_ascii_digit)
        && (bytes[0] != b'0' || bytes.len() == 1);
    // silent: a canonical digit token that overflows usize names no index, so the pointer resolves to nothing.
    if canonical { token.parse().ok() } else { None }
}

/// Walks to the parent of the last token; `missing` is the text of a missing step.
fn parent_mut<'a>(
    root: &'a mut Value,
    tokens: &[String],
    path: &str,
    missing: &str,
) -> Result<&'a mut Value, String> {
    let mut current = root;
    for token in &tokens[..tokens.len().saturating_sub(1)] {
        current = match current {
            Value::Array(items) => {
                let index = match index_of(token) {
                    Some(index) if index < items.len() => index,
                    _ => return Err(format!("index out of range at {path}")),
                };
                &mut items[index]
            }
            Value::Object(map) => match map.get_mut(token.as_str()) {
                Some(value) => value,
                None => return Err(format!("{missing} {path}")),
            },
            _ => return Err(format!("{missing} {path}")),
        };
    }
    Ok(current)
}

fn container_at<'a>(root: &'a mut Value, tokens: &[String]) -> Option<&'a mut Value> {
    let mut current = root;
    for token in tokens {
        current = match current {
            // silent: a token that is not an index names no item of an array, so the pointer resolves to nothing.
            Value::Array(items) => items.get_mut(token.parse::<usize>().ok()?)?,
            Value::Object(map) => map.get_mut(token.as_str())?,
            _ => return None,
        };
    }
    Some(current)
}

fn last_token(tokens: &[String]) -> &str {
    // default: an empty pointer has no last token, which is the empty name of the root.
    tokens.last().map(String::as_str).unwrap_or_default()
}

fn container_tokens(tokens: &[String]) -> Vec<String> {
    tokens[..tokens.len().saturating_sub(1)].to_vec()
}

/// Checks that the path holds a value.
fn read_value(root: &mut Value, tokens: &[String], path: &str) -> Result<(), String> {
    let last = last_token(tokens);
    match parent_mut(root, tokens, path, "no value at")? {
        Value::Array(items) => match index_of(last) {
            Some(index) if index < items.len() => Ok(()),
            _ => Err(format!("index out of range at {path}")),
        },
        Value::Object(map) if map.contains_key(last) => Ok(()),
        _ => Err(format!("no value at {path}")),
    }
}

/// Removes the value at the path and returns it with its place.
fn remove_at(root: &mut Value, tokens: &[String], path: &str) -> Result<(Value, Slot), String> {
    let last = last_token(tokens);
    match parent_mut(root, tokens, path, "no value at")? {
        Value::Array(items) => match index_of(last) {
            Some(index) if index < items.len() => Ok((items.remove(index), Slot::Index(index))),
            _ => Err(format!("index out of range at {path}")),
        },
        Value::Object(map) => match map.remove(last) {
            Some(value) => Ok((value, Slot::Name(last.to_string()))),
            None => Err(format!("no value at {path}")),
        },
        _ => Err(format!("no value at {path}")),
    }
}

/// Adds the value at the path; a refusal gives the value back.
fn add_at(
    root: &mut Value,
    tokens: &[String],
    path: &str,
    value: Value,
) -> Result<StateUndo, (String, Value)> {
    let last = last_token(tokens);
    let parent = match parent_mut(root, tokens, path, "no container for") {
        Ok(parent) => parent,
        Err(text) => return Err((text, value)),
    };
    match parent {
        Value::Array(items) => {
            let index = if last == "-" {
                Some(items.len())
            } else {
                index_of(last)
            };
            match index {
                Some(index) if index <= items.len() => {
                    items.insert(index, value);
                    Ok(StateUndo::Inserted {
                        tokens: container_tokens(tokens),
                        index,
                    })
                }
                _ => Err((format!("index out of range at {path}"), value)),
            }
        }
        Value::Object(map) => {
            let old = map.insert(last.to_string(), value);
            Ok(StateUndo::Set {
                tokens: container_tokens(tokens),
                slot: Slot::Name(last.to_string()),
                old,
            })
        }
        _ => Err((format!("no container for {path}"), value)),
    }
}

fn replace_at(
    root: &mut Value,
    tokens: &[String],
    path: &str,
    value: Value,
) -> Result<StateUndo, String> {
    let last = last_token(tokens);
    let (slot, old) = match parent_mut(root, tokens, path, "no value at")? {
        Value::Array(items) => match index_of(last) {
            Some(index) if index < items.len() => (
                Slot::Index(index),
                std::mem::replace(&mut items[index], value),
            ),
            _ => return Err(format!("index out of range at {path}")),
        },
        Value::Object(map) => match map.get_mut(last) {
            Some(place) => (
                Slot::Name(last.to_string()),
                std::mem::replace(place, value),
            ),
            None => return Err(format!("no value at {path}")),
        },
        _ => return Err(format!("no value at {path}")),
    };
    Ok(StateUndo::Set {
        tokens: container_tokens(tokens),
        slot,
        old: Some(old),
    })
}

// --- list ops on windows ---

fn insert_rows(
    window: &mut UiWindow,
    list: &str,
    at: u64,
    rows: Vec<UiRow>,
    cap: usize,
) -> Result<RowsUndo, String> {
    if at > window.length {
        return Err(format!("index {at} out of range of list {list}"));
    }
    let count = rows.len();
    let end = window.from + window.rows.len() as u64;
    if at < window.from {
        window.length += count as u64;
        window.from += count as u64;
        return Ok(RowsUndo::None);
    }
    if at > end {
        window.length += count as u64;
        return Ok(RowsUndo::None);
    }
    let pos = (at - window.from) as usize;
    let twice = first_twice(
        window.rows[..pos]
            .iter()
            .chain(rows.iter())
            .chain(window.rows[pos..].iter())
            .map(|row| row.key.as_str()),
    )
    .map(str::to_string);
    if let Some(twice) = twice {
        return Err(format!("list {list} holds the key {twice} twice"));
    }
    window.length += count as u64;
    window.rows.splice(pos..pos, rows);
    let over = window.rows.len().saturating_sub(cap);
    let mut front = vec![];
    let mut back = vec![];
    if over > 0 {
        if at - window.from >= end - at {
            front = window.rows.drain(..over).collect();
            window.from += over as u64;
        } else {
            let keep = window.rows.len() - over;
            back = window.rows.drain(keep..).collect();
        }
    }
    Ok(RowsUndo::Inserted {
        pos,
        count,
        front,
        back,
    })
}

fn remove_rows(window: &mut UiWindow, list: &str, at: u64, count: u64) -> Result<RowsUndo, String> {
    if at + count > window.length {
        return Err(format!("index {at} out of range of list {list}"));
    }
    let held_end = window.from + window.rows.len() as u64;
    let start = at.max(window.from) - window.from;
    let stop = (at + count).min(held_end).saturating_sub(window.from);
    let removed = if stop > start {
        window.rows.drain(start as usize..stop as usize).collect()
    } else {
        vec![]
    };
    window.from -= (at + count).min(window.from).saturating_sub(at);
    window.length -= count;
    Ok(RowsUndo::Removed {
        start: start as usize,
        rows: removed,
    })
}

fn op_is_fine(op: &Value) -> bool {
    let Some(kind) = op.get("op").and_then(Value::as_str) else {
        return false;
    };
    let members: &[&str] = match kind {
        "add" | "replace" => &["op", "path", "value"],
        "remove" => &["op", "path"],
        "move" => &["op", "from", "path"],
        "rows.insert" => &["op", "list", "at", "rows"],
        "rows.remove" => &["op", "list", "at", "count"],
        "rows.set" => &["op", "list", "key", "value"],
        _ => return false,
    };
    if !has_exactly(op, members, &[]) {
        return false;
    }
    match kind {
        "add" | "remove" | "replace" => op["path"].is_string(),
        "move" => op["from"].is_string() && op["path"].is_string(),
        "rows.insert" => {
            op["list"].is_string()
                && count_of(&op["at"]).is_some()
                && op["rows"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().all(is_row))
        }
        "rows.remove" => {
            op["list"].is_string()
                && count_of(&op["at"]).is_some()
                && count_of(&op["count"]).is_some_and(|count| count >= 1)
        }
        _ => op["list"].is_string() && op["key"].is_string(),
    }
}

fn tokens_of(path: &str) -> Result<Vec<String>, String> {
    pointer(path).ok_or_else(|| format!("{path} is not a JSON pointer"))
}

/// Runs one checked op on the state `root` and the windows `lists`, and logs its inverse.
fn run_op(
    root: &mut Value,
    lists: &mut BTreeMap<String, UiWindow>,
    op: &Value,
    caps: &UiCaps,
    log: &mut Vec<Entry>,
) -> Result<(), String> {
    // default: the op was checked before it runs, so it has its op name; empty is never reached.
    let kind = op["op"].as_str().unwrap_or_default();
    // default: the op was checked before it runs, so it has its path; empty is never reached.
    let path = op["path"].as_str().unwrap_or_default();
    match kind {
        "add" => {
            let tokens = tokens_of(path)?;
            let change =
                add_at(root, &tokens, path, op["value"].clone()).map_err(|(text, _)| text)?;
            log.push(Entry::State(change));
        }
        "remove" => {
            let tokens = tokens_of(path)?;
            let (old, slot) = remove_at(root, &tokens, path)?;
            log.push(Entry::State(StateUndo::Removed {
                tokens: container_tokens(&tokens),
                slot,
                old,
            }));
        }
        "replace" => {
            let tokens = tokens_of(path)?;
            let change = replace_at(root, &tokens, path, op["value"].clone())?;
            log.push(Entry::State(change));
        }
        "move" => {
            // default: a checked move op has its from path; empty is never reached.
            let from_path = op["from"].as_str().unwrap_or_default();
            let from = tokens_of(from_path)?;
            let to = tokens_of(path)?;
            if path.starts_with(&format!("{from_path}/")) {
                return Err(format!("cannot move {from_path} into itself"));
            }
            read_value(root, &from, from_path)?;
            if path == from_path {
                return Ok(());
            }
            let (value, slot) = remove_at(root, &from, from_path)?;
            match add_at(root, &to, path, value) {
                Ok(added) => log.push(Entry::State(StateUndo::Moved {
                    tokens: container_tokens(&from),
                    slot,
                    added: Box::new(added),
                })),
                Err((text, value)) => {
                    log.push(Entry::State(StateUndo::Removed {
                        tokens: container_tokens(&from),
                        slot,
                        old: value,
                    }));
                    return Err(text);
                }
            }
        }
        _ => {
            // default: a checked row op has its list name; empty is never reached.
            let list = op["list"].as_str().unwrap_or_default();
            let Some(window) = lists.get_mut(list) else {
                return Err(format!("no list {list}"));
            };
            let (length, from) = (window.length, window.from);
            let rows = match kind {
                "rows.insert" => {
                    // default: a checked rows.insert op has its index; 0 is never reached.
                    let at = count_of(&op["at"]).unwrap_or_default();
                    let rows =
                        // default: a checked rows.insert op has its rows; no rows is never reached.
                        rows_of(op["rows"].as_array().map(Vec::as_slice).unwrap_or_default());
                    insert_rows(window, list, at, rows, caps.window_rows)?
                }
                "rows.remove" => {
                    // default: a checked rows.remove op has its index; 0 is never reached.
                    let at = count_of(&op["at"]).unwrap_or_default();
                    // default: a checked rows.remove op has its count; 0 is never reached.
                    let count = count_of(&op["count"]).unwrap_or_default();
                    remove_rows(window, list, at, count)?
                }
                _ => {
                    // default: a checked row op has its row key; empty is never reached.
                    let key = op["key"].as_str().unwrap_or_default();
                    match window.rows.iter().position(|row| row.key == key) {
                        Some(index) => RowsUndo::Set {
                            index,
                            old: std::mem::replace(
                                &mut window.rows[index].value,
                                op["value"].clone(),
                            ),
                        },
                        None => RowsUndo::None,
                    }
                }
            };
            log.push(Entry::List {
                name: list.to_string(),
                length,
                from,
                rows,
            });
        }
    }
    Ok(())
}

fn apply_patch(
    surface: &mut UiSurface,
    params: &Value,
    caps: &UiCaps,
    max_bytes: usize,
    kept: &mut Vec<Entry>,
) -> Result<UiReply, UiRefusal> {
    let shape = || refuse("shape", PATCH_PARAMS);
    if !has_exactly(params, &["surface", "base", "revision", "ops"], &[]) {
        return Err(shape());
    }
    let name = match params["surface"].as_str() {
        Some(name) if !name.is_empty() => name,
        _ => return Err(shape()),
    };
    let (Some(base), Some(revision), Some(ops)) = (
        count_of(&params["base"]),
        count_of(&params["revision"]),
        params["ops"].as_array(),
    ) else {
        return Err(shape());
    };
    if let Some(index) = ops.iter().position(|op| !op_is_fine(op)) {
        return Err(refuse(
            "shape",
            format!("view call ui.patch op {index} {OP_SHAPE}"),
        ));
    }
    if revision <= base {
        return Err(refuse(
            "revision",
            format!("ui {name}: patch revision {revision} must be above its base {base}"),
        ));
    }
    if surface.inert || base != surface.revision {
        return Ok(UiReply {
            outcome: "need-state",
            current: surface.revision,
        });
    }
    if ops.len() > caps.patch_ops {
        return Err(refuse(
            "patchOps",
            format!(
                "ui {name}: patch of {} ops exceeds {}",
                ops.len(),
                caps.patch_ops
            ),
        ));
    }
    let mut log = vec![];
    let mut root = Value::Object(std::mem::take(&mut surface.state));
    let mut failed = None;
    for (index, op) in ops.iter().enumerate() {
        if let Err(text) = run_op(&mut root, &mut surface.lists, op, caps, &mut log) {
            failed = Some(format!("ui {name}: op {index}: {text}"));
            break;
        }
    }
    if let Value::Object(state) = root {
        surface.state = state;
    }
    let checked = match failed {
        Some(text) => Err(refuse("op", text)),
        None => check_bytes(surface, name, max_bytes),
    };
    if let Err(refusal) = checked {
        UiUndo { entries: log }.undo(surface);
        return Err(refusal);
    }
    log.push(Entry::Revision(surface.revision));
    kept.append(&mut log);
    surface.revision = revision;
    Ok(UiReply {
        outcome: "applied",
        current: surface.revision,
    })
}

// --- ui.rows.reply ---

fn apply_rows(
    surface: &mut UiSurface,
    params: &Value,
    caps: &UiCaps,
    max_bytes: usize,
    kept: &mut Vec<Entry>,
) -> Result<UiReply, UiRefusal> {
    let shape = || refuse("shape", ROWS_PARAMS);
    if !has_exactly(
        params,
        &["surface", "list", "revision", "from", "rows"],
        &[],
    ) {
        return Err(shape());
    }
    let name = match params["surface"].as_str() {
        Some(name) if !name.is_empty() => name,
        _ => return Err(shape()),
    };
    let (Some(list), Some(revision), Some(from), Some(rows)) = (
        params["list"].as_str(),
        count_of(&params["revision"]),
        count_of(&params["from"]),
        params["rows"].as_array(),
    ) else {
        return Err(shape());
    };
    if let Some(index) = rows.iter().position(|row| !is_row(row)) {
        return Err(refuse(
            "shape",
            format!("ui {name}: list {list} row {index} must be {{key, value}}"),
        ));
    }
    if revision < surface.revision {
        return Ok(UiReply {
            outcome: "stale",
            current: surface.revision,
        });
    }
    if revision > surface.revision {
        return Ok(UiReply {
            outcome: "need-state",
            current: surface.revision,
        });
    }
    let Some(window) = surface.lists.get_mut(list) else {
        return Err(refuse("shape", format!("ui {name}: no list {list}")));
    };
    let end = from + rows.len() as u64;
    if end > window.length {
        return Err(refuse(
            "shape",
            format!(
                "ui {name}: list {list} rows {from}..{end} exceed the length {}",
                window.length
            ),
        ));
    }
    if let Some(twice) = first_twice(
        rows.iter()
            // default: the rows were checked before, so every row has its key; empty is never reached.
            .map(|row| row["key"].as_str().unwrap_or_default()),
    ) {
        return Err(refuse(
            "shape",
            format!("ui {name}: list {list} holds the key {twice} twice"),
        ));
    }
    if rows.len() > caps.window_rows {
        return Err(refuse(
            "windowRows",
            format!(
                "ui {name}: rows reply of {} exceeds {}",
                rows.len(),
                caps.window_rows
            ),
        ));
    }
    let (length, old_from) = (window.length, window.from);
    window.from = from;
    let old_rows = std::mem::replace(&mut window.rows, rows_of(rows));
    let entry = Entry::List {
        name: list.to_string(),
        length,
        from: old_from,
        rows: RowsUndo::Replaced(old_rows),
    };
    if let Err(refusal) = check_bytes(surface, name, max_bytes) {
        UiUndo {
            entries: vec![entry],
        }
        .undo(surface);
        return Err(refusal);
    }
    kept.push(entry);
    Ok(UiReply {
        outcome: "applied",
        current: surface.revision,
    })
}

/// Applies one message of a service to the surface state `surface` of core and returns its reply and the undo log
/// that restores the surface state of before the message. `caps` are the caps and `max_bytes` the declared `maxBytes`
/// of the surface (default `caps.state_bytes`). A refusal carries the text of the spec and changes nothing.
pub fn apply_ui_message(
    surface: &mut UiSurface,
    command: &str,
    params: &Value,
    caps: &UiCaps,
    max_bytes: Option<usize>,
) -> Result<(UiReply, UiUndo), UiRefusal> {
    // default: a message without its own limit is bounded by the state bytes of the caps (spec).
    let max_bytes = max_bytes.unwrap_or(caps.state_bytes);
    let mut kept = vec![];
    let reply = match command {
        "ui.state" => apply_state(surface, params, caps, max_bytes, &mut kept)?,
        "ui.patch" => apply_patch(surface, params, caps, max_bytes, &mut kept)?,
        "ui.rows.reply" => apply_rows(surface, params, caps, max_bytes, &mut kept)?,
        _ => {
            return Err(refuse(
                "shape",
                format!("view call {command} is not a message of the plugin UI protocol"),
            ));
        }
    };
    Ok((reply, UiUndo { entries: kept }))
}

/// Makes the surface inert after the end of its service (plugin-ui.md "Service end").
pub fn make_ui_surface_inert(surface: &mut UiSurface) {
    surface.inert = true;
}
