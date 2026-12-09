//! The undo toast of the settings tab: a change that the open tab makes shows `<label>: <old> → <new>` with the button `되돌리기` for
//! five seconds, the button runs the change with the old value and removes the toast, and a new toast replaces the one shown, as the
//! page and mygo keep it ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).

use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::{declarations::declarations, shell::Model};

/// DELAY is the time the toast of a change stays on the tab, which runs on the deadlines of the toasts of the window
/// ([toasts](../../../docs/spec/notifications.md#toasts)).
pub const DELAY: Duration = Duration::from_millis(5000);

/// toast_id returns the id of the undo toast of serial among the toasts of the window, which gives each new toast its own deadline.
pub fn toast_id(serial: u64) -> String {
    format!("core.settings-tab.toast/{serial}")
}

/// Undo is the toast of the last change on the tab: its serial, which tells a toast from the one that replaced it, the key, the label,
/// the scope and the old and new values; mode is the mode before a theme change, and reset says that the undo removes the project value,
/// because the key had none before the change. text is the text of the toast.
#[derive(Clone, Debug, PartialEq)]
pub struct Undo {
    pub serial: u64,
    pub key: String,
    pub label: String,
    pub scope: String,
    pub old: Value,
    pub new: Value,
    pub mode: Option<Value>,
    pub reset: bool,
    pub text: String,
}

impl Undo {
    /// command returns the command and the params that undo the change: the theme with its old mode, the reset of the project value of
    /// the key, or the change of the key to its old value in its scope.
    pub fn command(&self) -> (&'static str, Value) {
        if self.key == "theme" {
            let mut params = Map::from_iter([
                ("name".to_string(), self.old.clone()),
                ("scope".to_string(), json!(self.scope)),
            ]);
            if let Some(mode) = &self.mode {
                params.insert("mode".to_string(), mode.clone());
            }
            return ("core.settings.theme", Value::Object(params));
        }
        if self.reset {
            return (
                "core.settings.reset",
                json!({"keys": [self.key], "scope": "project"}),
            );
        }
        (
            "core.settings.change",
            json!({"key": self.key, "value": self.old, "scope": self.scope}),
        )
    }
}

/// quiet tells whether a change of key shows no toast: the sets, the links, the diagnostics switches and the orders of the windows
/// and the cards.
pub fn quiet(key: &str) -> bool {
    matches!(
        key,
        "sets" | "links" | "diagnostics.log" | "diagnostics.performance"
    ) || key.ends_with(".win.order")
        || key.ends_with(".card.order")
}

/// side_name returns the name of a side, which a side switch and a sidebar order show.
fn side_name(side: &str) -> Option<&'static str> {
    match side {
        "left" => Some("왼쪽"),
        "right" => Some("오른쪽"),
        "top" => Some("위"),
        "bottom" => Some("아래"),
        _ => None,
    }
}

/// item returns the declared row of the setting key on a page of the settings tab, or None.
fn item(key: &str) -> Option<Value> {
    fn find(value: &Value, key: &str) -> Option<Value> {
        match value {
            Value::Object(object) if object.get("key").and_then(Value::as_str) == Some(key) => {
                Some(value.clone())
            }
            Value::Object(object) => object.values().find_map(|value| find(value, key)),
            Value::Array(items) => items.iter().find_map(|value| find(value, key)),
            _ => None,
        }
    }
    declarations()
        .settings_pages()
        .iter()
        .find_map(|page| find(page, key))
}

/// label returns the label of the row of key, or the key for a setting without a row.
pub fn label(key: &str) -> String {
    item(key)
        .and_then(|row| row["label"].as_str().map(str::to_string))
        .unwrap_or_else(|| key.to_string())
}

/// value_text returns a value of a toast as a control shows it: a switch shows 켬 or 끔, a choice the label of its option, and any
/// other value its text.
pub fn value_text(key: &str, value: &Value) -> String {
    if let Some(on) = value.as_bool() {
        return if on { "켬" } else { "끔" }.to_string();
    }
    let chosen = item(key).and_then(|row| {
        row["values"].as_array().and_then(|values| {
            values
                .iter()
                .find(|option| option["value"] == *value)
                .and_then(|option| option["label"].as_str().map(str::to_string))
        })
    });
    chosen.unwrap_or_else(|| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    })
}

/// text returns the text of the toast of a change: a side switch names its side, a sidebar order lists its sides, and any other change
/// shows `<label>: <old> → <new>`.
pub fn text(key: &str, label: &str, old: &Value, new: &Value) -> String {
    if let Some(side) = side_name(key) {
        return format!(
            "{side} 사이드바 보이기: {} → {}",
            value_text(key, old),
            value_text(key, new)
        );
    }
    if key == "sidebarOrder" {
        let names: Vec<&str> = new
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().and_then(side_name))
                    .collect()
            })
            .unwrap_or_default();
        return format!("배치 순서: {}", names.join(" → "));
    }
    format!(
        "{label}: {} → {}",
        value_text(key, old),
        value_text(key, new)
    )
}

impl Model {
    /// undo_toast returns the id of the shown undo toast among the toasts of the window, or None.
    pub fn undo_toast(&self) -> Option<String> {
        self.settings
            .undo
            .as_ref()
            .map(|undo| toast_id(undo.serial))
    }

    /// settings_tab_status returns the value of `core.settings-tab`: the shown page, the scope, the text of the menu search, the
    /// filter of Installed, the plugin of a plugin page and its back page, the edited set, the open confirmation and the shown undo
    /// toast as `{key, label, old, new}` ([status](../../../docs/spec/settings.md#status)).
    pub fn settings_tab_status(&self) -> Value {
        let tab = &self.settings;
        let plugin_page = tab.page == "plugin";
        json!({
            "page": tab.page,
            "scope": self.settings_scope(),
            "find": tab.find,
            "filter": tab.filter,
            "plugin": if plugin_page { json!(tab.plugin) } else { Value::Null },
            "back": tab.back,
            "editing": tab.editing,
            "confirm": match &tab.confirm {
                Some(crate::shell::Confirm::Set(id)) => json!({"kind": "set", "id": id}),
                Some(crate::shell::Confirm::Plugin(id)) => json!({"kind": "plugin", "id": id}),
                None => Value::Null,
            },
            "undo": match &tab.undo {
                Some(undo) => json!({"key": undo.key, "label": undo.label, "old": undo.old, "new": undo.new}),
                None => Value::Null,
            },
        })
    }

    /// scoped returns the stored value of key in scope before a change and whether the shown project overrides it: the value of the
    /// project in the scope `project` while it overrides the key, else the common value or the declared default.
    fn scoped(&self, key: &str, scope: &str) -> (Value, bool) {
        let overridden = self
            .settings_project()
            .and_then(|project| project.settings.get(key))
            .cloned();
        match (scope, overridden) {
            ("project", Some(value)) => (value, true),
            _ => (
                self.common
                    .get(key)
                    // default: a key that the common settings do not store takes its declared default.
                    .unwrap_or_else(|| self.default(key))
                    .clone(),
                false,
            ),
        }
    }

    /// undo_of returns the toast of command with params while the settings tab is open: `core.settings.change {key, value, scope}`
    /// shows the change of its key and `core.settings.theme {name, mode, scope}` the change of the theme; a quiet key, an unchanged
    /// theme, a closed tab and another command show none. serial is the serial of the new toast.
    pub fn undo_of(&self, command: &str, params: &Value, serial: u64) -> Option<Undo> {
        if !self.settings.open {
            return None;
        }
        // default: a change without a scope is a change of the common settings.
        let scope = params["scope"].as_str().unwrap_or("common").to_string();
        match command {
            "core.settings.change" => {
                let key = params["key"].as_str().filter(|key| !quiet(key))?;
                let (old, overridden) = self.scoped(key, &scope);
                let new = crate::settings_values::control_value(key, &params["value"]);
                let label = label(key);
                Some(Undo {
                    serial,
                    key: key.to_string(),
                    text: text(key, &label, &old, &new),
                    label,
                    reset: scope == "project" && !overridden,
                    scope,
                    old,
                    new,
                    mode: None,
                })
            }
            "core.settings.theme" => {
                let new = params["name"].clone();
                let (old, _) = self.scoped("theme", &scope);
                if old == new {
                    return None;
                }
                let (mode, _) = self.scoped("mode", &scope);
                Some(Undo {
                    serial,
                    key: "theme".to_string(),
                    label: "테마".to_string(),
                    text: format!(
                        "테마: {} → {}",
                        value_text("theme", &old),
                        value_text("theme", &new)
                    ),
                    scope,
                    old,
                    new,
                    mode: Some(mode),
                    reset: false,
                })
            }
            _ => None,
        }
    }
}
