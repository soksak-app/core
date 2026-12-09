//! The tab state store of a window, the entries of `tab-state.json` ([projects](../../../docs/spec/projects.md#persistence)): per
//! tab id, section surface id and tab overlay surface id, an entry with the optional fields `state {format, value}`, `kept` and
//! `label`. The window reads the store once through the host call `workspace {kind: "tabState"}`, changes entries in memory, and
//! writes each changed entry with `workspace {kind: "tabStatePut", tab, entry}`, at most once per second
//! ([memory saver](../../../docs/spec/plugins.md#memory-saver), [overlay state](../../../docs/spec/plugins.md#overlay-state)).

use std::{collections::BTreeSet, time::Duration};

use serde_json::{Map, Value, json};

use crate::shell::Model;

/// FORMAT is the only format of `tab-state.json` that the store reads.
const FORMAT: u64 = 1;

/// ORDER is the order of the host calls of the store: its read and its writes run one after another.
pub const ORDER: &str = "tab-state";

/// DELAY is the time between the first change of an entry that no write took and the write of the changed entries, which keeps
/// the writes of one entry to at most one per second.
pub const DELAY: Duration = Duration::from_secs(1);

/// TabStates is the tab state store of a window: the entries of the store once it is open, None before, and the keys whose entries
/// changed since their last write.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabStates {
    entries: Option<Map<String, Value>>,
    pending: BTreeSet<String>,
}

impl TabStates {
    /// is_open returns whether the store read `tab-state.json`.
    pub fn is_open(&self) -> bool {
        self.entries.is_some()
    }

    /// open takes document, the answer of `workspace {kind: "tabState"}`: null for a store without `tab-state.json`, which opens
    /// empty, or `{format: 1, tabs}`. Another format and another form are refused with the file and what it holds.
    pub fn open(&mut self, document: &Value) -> Result<(), String> {
        let entries = match document {
            Value::Null => Map::new(),
            Value::Object(members) => {
                if members.get("format").and_then(Value::as_u64) != Some(FORMAT) {
                    return Err(format!(
                        "tab-state.json: format must be {FORMAT}, not {}",
                        // default: the error names a missing format as null.
                        members.get("format").unwrap_or(&Value::Null)
                    ));
                }
                members
                    .get("tabs")
                    .and_then(Value::as_object)
                    .cloned()
                    .ok_or_else(|| {
                        format!(
                            "tab-state.json: tabs is {}, not an object",
                            // default: the error names missing tabs as null.
                            members.get("tabs").unwrap_or(&Value::Null)
                        )
                    })?
            }
            other => return Err(format!("tab-state.json is {other}, not an object")),
        };
        self.entries = Some(entries);
        Ok(())
    }

    /// state returns the field `state {format, value}` of the entry of key, None for a key without state, and refuses a read before
    /// the store is open.
    pub fn state(&self, key: &str) -> Result<Option<&Value>, String> {
        Ok(self.opened()?.get(key).and_then(|entry| entry.get("state")))
    }

    /// set_state sets the field `state` of the entry of key to `{format, value}`, keeps the other fields of the entry and marks the
    /// entry for its write; it refuses a write before the store is open.
    pub fn set_state(&mut self, key: &str, format: u64, value: Value) -> Result<(), String> {
        let entries = self
            .entries
            .as_mut()
            .ok_or("the tab state store is not open")?;
        let entry = entries
            .entry(key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        entry["state"] = json!({"format": format, "value": value});
        self.pending.insert(key.to_string());
        Ok(())
    }

    /// remove removes the entry of key and marks it for its write, which removes it from the store; a store that is not open and an
    /// entry that it does not hold change nothing.
    pub fn remove(&mut self, key: &str) {
        if let Some(entries) = self.entries.as_mut()
            && entries.remove(key).is_some()
        {
            self.pending.insert(key.to_string());
        }
    }

    /// kept returns whether the entry of key holds the mark `kept` of `core.tab.keep`, and refuses a read before the store is open
    /// ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub fn kept(&self, key: &str) -> Result<bool, String> {
        Ok(self
            .opened()?
            .get(key)
            .is_some_and(|entry| entry["kept"] == Value::Bool(true)))
    }

    /// label returns the field `label` of the entry of key, the last title that the tab reported, or None for a key without one and
    /// for a store that is not open ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub fn label(&self, key: &str) -> Option<&str> {
        self.entries.as_ref()?.get(key)?.get("label")?.as_str()
    }

    /// set_label sets the field `label` of the entry of key to label, removes it for None, keeps the other fields of the entry and
    /// marks the entry for its write; it refuses a write before the store is open.
    pub fn set_label(&mut self, key: &str, label: Option<&str>) -> Result<(), String> {
        let entries = self
            .entries
            .as_mut()
            .ok_or("the tab state store is not open")?;
        let entry = entries
            .entry(key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        match label {
            Some(label) => entry["label"] = json!(label),
            None => {
                if let Some(fields) = entry.as_object_mut() {
                    fields.remove("label");
                }
            }
        }
        self.pending.insert(key.to_string());
        Ok(())
    }

    /// set_kept sets the mark `kept` of the entry of key when kept is true and removes it when kept is false, keeps the other fields
    /// of the entry and marks the entry for its write; it refuses a write before the store is open.
    pub fn set_kept(&mut self, key: &str, kept: bool) -> Result<(), String> {
        let entries = self
            .entries
            .as_mut()
            .ok_or("the tab state store is not open")?;
        let entry = entries
            .entry(key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if kept {
            entry["kept"] = Value::Bool(true);
        } else if let Some(fields) = entry.as_object_mut() {
            fields.remove("kept");
        }
        self.pending.insert(key.to_string());
        Ok(())
    }

    /// has_pending returns whether an entry changed since its last write.
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// take_pending returns the writes of the changed entries in key order, each `(key, entry)` with the entry, or null for an entry
    /// without a field, which the put removes, and clears the marks.
    pub fn take_pending(&mut self) -> Vec<(String, Value)> {
        let pending = std::mem::take(&mut self.pending);
        // default: a write is marked only while the store is open, and an open store keeps its entries.
        let entries = self.entries.as_ref();
        pending
            .into_iter()
            .map(|key| {
                let entry = entries
                    .and_then(|entries| entries.get(&key))
                    .filter(|entry| entry.as_object().is_some_and(|fields| !fields.is_empty()))
                    .cloned()
                    // default: a tab without a kept entry keeps null.
                    .unwrap_or(Value::Null);
                (key, entry)
            })
            .collect()
    }

    /// opened returns the entries of the open store, and refuses a store that is not open.
    fn opened(&self) -> Result<&Map<String, Value>, String> {
        self.entries
            .as_ref()
            .ok_or_else(|| "the tab state store is not open".to_string())
    }
}

impl Model {
    /// tab_state answers the view call command, `tab.state.read` or `tab.state.write`, of the view of the tab surface of plugin
    /// with params from the open tab state store, in the entry of the tab id ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    /// A read answers the stored value, null without one, and refuses a stored state of another format than `surface.unload`
    /// declares; a write stores params as `{format, value}` and answers null, and refuses a value whose JSON text is larger than
    /// `maxBytes`, which keeps the stored state. Both are refused to a plugin without `surface.unload`.
    pub fn tab_state(
        &mut self,
        surface: &str,
        plugin: &str,
        command: &str,
        params: &Value,
    ) -> Result<Value, String> {
        let declared = self
            .plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .and_then(|loaded| loaded.unload)
            .ok_or_else(|| format!("view call {command}: the tab state is not declared"))?;
        if command == "tab.state.write" {
            let bytes = params.to_string().len() as u64;
            if bytes > declared.max_bytes {
                return Err(format!(
                    "tab {surface} state of {bytes} bytes exceeds {}",
                    declared.max_bytes
                ));
            }
            self.tab_states
                .set_state(surface, declared.format, params.clone())?;
            return Ok(Value::Null);
        }
        let Some(state) = self.tab_states.state(surface)? else {
            return Ok(Value::Null);
        };
        match state["format"].as_u64() {
            Some(format) if format == declared.format => Ok(state["value"].clone()),
            _ => Err(format!(
                "tab {surface} state format {} is not {}",
                state["format"], declared.format
            )),
        }
    }
}
