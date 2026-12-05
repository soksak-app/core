//! The key text of the shortcuts of `shortcuts.json` ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)):
//! the text of a key on the platform, such as ⌘F on macOS and Ctrl+F on Linux and Windows, which a hint of a control shows
//! ([controls](../../../docs/spec/settings.md#controls)).

use crate::declarations::{Shortcut, declarations};
use crate::platform::MAC_KEYS;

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
    shortcut_text(declarations().shortcuts(), name)
        .unwrap_or_else(|error| panic!("shortcuts.json: {error}"))
}

/// key_text returns the key text of shortcut, a key in the form of `shortcuts.json` that name names in errors, or an empty text when
/// shortcut is empty. mac selects the key text of macOS, and the key text of Linux and Windows otherwise.
pub fn key_text(name: &str, shortcut: &str, mac: bool) -> Result<String, String> {
    if shortcut.is_empty() {
        return Ok(String::new());
    }
    let table = if mac { &MAC_KEY_TEXT } else { &NAMED_KEY_TEXT };
    let parts: Vec<&str> = shortcut.split('+').collect();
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
