//! The key text of the shortcuts of `shortcuts.json` ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)):
//! the text of a key on the platform, such as ⌘F on macOS and Ctrl+F on Linux and Windows, which a hint of a control shows
//! ([controls](../../../docs/spec/settings.md#controls)), the keystroke of GPUI of a key, which a key binding of the workbench binds,
//! and the rows of the keys of the window with their conditions.

use std::sync::OnceLock;

use gpui_kit::Keystroke;
use serde_json::{Value, json};

use crate::declarations::{Shortcut, declarations};
use crate::platform::MAC_KEYS;
use crate::shell::{Model, Screen};

/// KeyTextTable is the key text of one platform: the modifiers in their display order with their text, the text after each
/// modifier, and the text of the named keys of `shortcuts.json`. A key outside the table has no key text.
struct KeyTextTable {
    modifiers: [(&'static str, &'static str); 4],
    after: &'static str,
    keys: [(&'static str, &'static str); 8],
}

/// MAC_KEY_TEXT is the key text of macOS.
const MAC_KEY_TEXT: KeyTextTable = KeyTextTable {
    modifiers: [("ctrl", "⌃"), ("opt", "⌥"), ("shift", "⇧"), ("cmd", "⌘")],
    after: "",
    keys: [
        ("Backspace", "⌫"),
        ("Enter", "↩"),
        ("Escape", "⎋"),
        ("Tab", "⇥"),
        ("ArrowUp", "↑"),
        ("ArrowDown", "↓"),
        ("ArrowLeft", "←"),
        ("ArrowRight", "→"),
    ],
};

/// NAMED_KEY_TEXT is the key text of Linux and Windows, where cmd and ctrl are both the Control key.
const NAMED_KEY_TEXT: KeyTextTable = KeyTextTable {
    modifiers: [
        ("cmd", "Ctrl"),
        ("ctrl", "Ctrl"),
        ("opt", "Alt"),
        ("shift", "Shift"),
    ],
    after: "+",
    keys: [
        ("Backspace", "Backspace"),
        ("Enter", "Enter"),
        ("Escape", "Escape"),
        ("Tab", "Tab"),
        ("ArrowUp", "↑"),
        ("ArrowDown", "↓"),
        ("ArrowLeft", "←"),
        ("ArrowRight", "→"),
    ],
};

/// shortcut_text returns the key text of the platform of the one key of the entries of table whose command is name, or an empty
/// text while that key is empty. A name with no key or with more than one key is an error that names it.
pub fn shortcut_text(table: &[Shortcut], name: &str) -> Result<String, String> {
    let mut keys: Vec<&str> = Vec::new();
    for entry in table.iter().filter(|entry| entry.command == name) {
        if !keys.contains(&entry.key.as_str()) {
            keys.push(&entry.key);
        }
    }
    match keys[..] {
        [] => Err(format!("the shortcut {name} has no key in shortcuts.json")),
        [key] => key_text(name, key, MAC_KEYS),
        _ => Err(format!(
            "the shortcut {name} has {} keys in shortcuts.json: {}",
            keys.len(),
            keys.join(", ")
        )),
    }
}

/// shortcut_hint returns the key text of the platform of the shortcut name of the declarations of the workbench. The declarations are
/// part of the build, and a test reads the key text of each name that a page shows, so an error is a defect of the build.
pub fn shortcut_hint(name: &str) -> String {
    // invariant: the built-in shortcuts.json, whose names a test reads.
    shortcut_text(declarations().shortcuts(), name).expect("shortcuts.json")
}

/// shortcut_row returns the one entry of table whose command is name and whose parameters are params, which a key binding of the
/// workbench runs. No such entry or more than one is an error that names the command and the parameters.
pub fn shortcut_row<'a>(
    table: &'a [Shortcut],
    name: &str,
    params: &Value,
) -> Result<&'a Shortcut, String> {
    let rows: Vec<&Shortcut> = table
        .iter()
        .filter(|entry| entry.command == name)
        .filter(|entry| entry.params.clone().map_or(json!({}), Value::Object) == *params)
        .collect();
    match rows[..] {
        [row] => Ok(row),
        _ => Err(format!(
            "the shortcut {name} with the parameters {params} has {} entries in shortcuts.json, not one",
            rows.len()
        )),
    }
}

/// keystroke returns the keystroke of GPUI of shortcut, a key in the form of `shortcuts.json` that name names in errors, as
/// [`gpui_kit::KeyBinding`] reads it: the modifiers and the key joined by `-`. cmd is the Command key on macOS, which mac selects,
/// and the Control key on Linux and Windows, as the key text names it.
pub fn keystroke(name: &str, shortcut: &str, mac: bool) -> Result<String, String> {
    let parts: Vec<&str> = shortcut.split('+').collect();
    // invariant: split gives at least one part.
    let (key, modifiers) = parts.split_last().expect("split gives at least one part");
    if !mac && modifiers.contains(&"cmd") && modifiers.contains(&"ctrl") {
        return Err(format!(
            "the shortcut {name} has cmd and ctrl, which are both the Control key on Linux and Windows"
        ));
    }
    let mut keys = Vec::new();
    for modifier in modifiers {
        keys.push(match *modifier {
            "cmd" if mac => "cmd",
            "cmd" | "ctrl" => "ctrl",
            "opt" => "alt",
            "shift" => "shift",
            unknown => {
                return Err(format!(
                    "the shortcut {name} has the modifier {unknown}, which has no keystroke"
                ));
            }
        });
    }
    let key = match *key {
        "ArrowUp" => "up".to_string(),
        "ArrowDown" => "down".to_string(),
        "ArrowLeft" => "left".to_string(),
        "ArrowRight" => "right".to_string(),
        "Enter" => "enter".to_string(),
        "Escape" => "escape".to_string(),
        "Tab" => "tab".to_string(),
        "Backspace" => "backspace".to_string(),
        " " => "space".to_string(),
        key if key.chars().count() == 1 => key.to_lowercase(),
        key => {
            return Err(format!(
                "the shortcut {name} has the key {key}, which has no keystroke"
            ));
        }
    };
    keys.push(&key);
    Ok(keys.join("-"))
}

/// key_text returns the key text of shortcut, a key in the form of `shortcuts.json` that name names in errors, or an empty text when
/// shortcut is empty. mac selects the key text of macOS, and the key text of Linux and Windows otherwise.
pub fn key_text(name: &str, shortcut: &str, mac: bool) -> Result<String, String> {
    if shortcut.is_empty() {
        return Ok(String::new());
    }
    let table = if mac { &MAC_KEY_TEXT } else { &NAMED_KEY_TEXT };
    let parts: Vec<&str> = shortcut.split('+').collect();
    // invariant: split gives at least one part.
    let (key, modifiers) = parts.split_last().expect("split gives at least one part");
    if let Some(unknown) = modifiers.iter().find(|part| {
        !table
            .modifiers
            .iter()
            .any(|(modifier, _)| modifier == *part)
    }) {
        return Err(format!(
            "the shortcut {name} has the modifier {unknown}, which has no key text"
        ));
    }
    if !mac && modifiers.contains(&"cmd") && modifiers.contains(&"ctrl") {
        return Err(format!(
            "the shortcut {name} has cmd and ctrl, which are both the Control key on Linux and Windows"
        ));
    }
    let mut text = String::new();
    for (modifier, shown) in table.modifiers {
        if modifiers.contains(&modifier) {
            text.push_str(shown);
            text.push_str(table.after);
        }
    }
    if key.chars().count() == 1 {
        text.push_str(&key.to_uppercase());
        return Ok(text);
    }
    let Some((_, shown)) = table.keys.iter().find(|(named, _)| named == key) else {
        return Err(format!(
            "the shortcut {name} has the key {key}, which has no key text"
        ));
    };
    text.push_str(shown);
    Ok(text)
}

// The keys of the window: each workbench row of `shortcuts.json` runs its command with its params while its condition holds. The root
// of the window receives a key after the focused element and its key bindings, so a control, a field and a layer take their keys
// first. A row whose place takes its key with a handler of its own never holds at the root, because that handler runs the command of
// the row: the rename field takes Enter and Escape (`RenameField`), the layer of the picker takes the keys of `core.picker.close` and
// `core.picker.focus` (`card_commands`), and the launcher of the project home binds the keys of `core.home.select`, `core.home.open`
// and `core.home.confirm` (`home_page`). A select of the settings takes Space with its own binding, the window draws no native modal
// menu, and the window has the chrome of the host, so those rows never hold either.

/// When is the condition of a workbench row, read from the text of its `when`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Never is a row whose place takes its key with its own handler, or a place that the window does not have.
    Never,
    /// Home holds while the project home is shown.
    Home,
    /// SettingsShown holds while the settings tab is in front.
    SettingsShown,
    /// QueryHeld holds while the project home is shown and its search field holds a query.
    QueryHeld,
    /// WorkUntyped holds while the work screen is shown and no text input has the keyboard.
    WorkUntyped,
    /// ToastList holds while the list of the toasts is open.
    ToastList,
    /// Notices holds while the notice center is open.
    Notices,
}

/// condition returns the condition of the text when of a workbench row, and an error that names a text of no known condition.
pub fn condition(when: &str) -> Result<When, String> {
    Ok(match when {
        "No host chrome (browser build)"
        | "The project home is shown and a row is selected; the command gets answer ask"
        | "The project home is shown; the command gets step -1"
        | "The project home is shown; the command gets step 1"
        | "The project home is shown and a row is selected"
        | "The tab rename field has focus"
        | "A picker layer is open"
        | "A picker layer is open; the command gets step -1"
        | "A picker layer is open; the command gets step 1"
        | "A settings picker is open and has a highlighted option: Space chooses it and runs the command of the option click, which is core.settings.change for a settings value"
        | "A native modal menu is open and has keyboard focus" => When::Never,
        "The project home is shown" => When::Home,
        "The settings tab is shown" => When::SettingsShown,
        "The project home search field holds a non-empty query; the command gets an empty query" => {
            When::QueryHeld
        }
        "The work screen is shown and no text input has focus; the command gets side left"
        | "The work screen is shown and no text input has focus; the command gets side right"
        | "The work screen is shown and no text input has focus; the command gets side top"
        | "The work screen is shown and no text input has focus; the command gets side bottom" => {
            When::WorkUntyped
        }
        "The toast list is open; the command gets open false" => When::ToastList,
        "The notice center is open" => When::Notices,
        other => return Err(format!("the shortcut condition \"{other}\" is unknown")),
    })
}

/// KeyRow is a workbench row of the window: its keystroke of GPUI, its command with its params and its condition.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRow {
    pub key: Keystroke,
    pub command: String,
    pub params: Value,
    pub when: When,
}

/// Parse reads the text of a keystroke of GPUI, which the window reads for its operating system.
pub type Parse<'a> = &'a dyn Fn(&str) -> Result<Keystroke, String>;

/// key_rows reads the workbench rows of table, in its order, with the keystrokes of the platform that mac selects, each read by parse.
/// A key without a keystroke and a row without a known condition are errors.
pub fn key_rows(table: &[Shortcut], mac: bool, parse: Parse) -> Result<Vec<KeyRow>, String> {
    table
        .iter()
        .filter(|row| row.owner == "workbench")
        .map(|row| {
            let key = keystroke(&row.command, &row.key, mac)?;
            Ok(KeyRow {
                key: parse(&key)?,
                command: row.command.clone(),
                params: row.params.clone().map_or_else(|| json!({}), Value::Object),
                when: condition(&row.when)?,
            })
        })
        .collect()
}

/// window_rows returns the workbench rows of the declarations of the workbench, each keystroke read by parse. The declarations are
/// part of the build, and a test presses each key, so an error is a defect of the build.
pub fn window_rows(parse: Parse) -> &'static [KeyRow] {
    static ROWS: OnceLock<Vec<KeyRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        // invariant: the built-in shortcuts.json, whose keys a test presses.
        key_rows(declarations().shortcuts(), MAC_KEYS, parse).expect("shortcuts.json")
    })
}

impl Model {
    /// holds returns whether the condition when holds in the window, in which typing says whether a text input has the keyboard.
    pub fn holds(&self, when: When, typing: bool) -> bool {
        match when {
            When::Never => false,
            When::Home => self.screen() == Screen::Home,
            When::SettingsShown => self.screen() == Screen::Settings,
            When::QueryHeld => self.screen() == Screen::Home && !self.query.is_empty(),
            When::WorkUntyped => self.screen() == Screen::Work && !typing,
            When::ToastList => self.toast_list,
            When::Notices => self.notices.open,
        }
    }

    /// key_row returns the first row of rows of the keystroke pressed whose condition holds, None when no row takes the key.
    pub fn key_row<'a>(
        &self,
        rows: &'a [KeyRow],
        pressed: &Keystroke,
        typing: bool,
    ) -> Option<&'a KeyRow> {
        rows.iter().find(|row| {
            row.key.modifiers == pressed.modifiers
                && row.key.key == pressed.key
                && self.holds(row.when, typing)
        })
    }
}
