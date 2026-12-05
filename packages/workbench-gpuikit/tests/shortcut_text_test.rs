//! The key text of a shortcut is the key of its one entry of `shortcuts.json` in the key text of the platform
//! ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts), [controls](../../../docs/spec/settings.md#controls)).

use serde_json::json;
use soksak_workbench_gpuikit::{
    declarations::{Shortcut, declarations},
    platform::MAC_KEYS,
    shortcuts::{key_text, keystroke, shortcut_row, shortcut_text},
};

/// platform_key returns mac on macOS and other on Linux and Windows.
fn platform_key<'a>(mac: &'a str, other: &'a str) -> &'a str {
    if MAC_KEYS { mac } else { other }
}

fn entry(key: &str, command: &str) -> Shortcut {
    Shortcut {
        key: key.into(),
        owner: "workbench".into(),
        command: command.into(),
        menu: None,
        when: String::new(),
        params: None,
    }
}

/// The key text of a name is the key of the one entry whose command is the name, in the key text of the platform: on macOS the
/// modifiers in the order ⌃⌥⇧⌘ and then the key.
#[test]
fn the_shortcut_text_is_the_key_text_of_the_entry_with_the_name() {
    let table = [
        entry("cmd+f", "core.settings-tab.find.focus"),
        entry("shift+opt+cmd+k", "modes.toggle"),
        entry("ctrl+opt+shift+cmd+x", "all.modifiers"),
        entry("cmd+Backspace", "named.backspace"),
        entry("ArrowUp", "named.up"),
        entry(",", "comma"),
        entry("cmd+f", "duplicate.entry"),
        entry("cmd+h", "duplicate.entry"),
    ];
    let mut cases = vec![
        ("core.settings-tab.find.focus", platform_key("⌘F", "Ctrl+F")),
        ("modes.toggle", platform_key("⌥⇧⌘K", "Ctrl+Alt+Shift+K")),
        ("named.backspace", platform_key("⌘⌫", "Ctrl+Backspace")),
        ("named.up", "↑"),
        ("comma", ","),
    ];
    if MAC_KEYS {
        cases.push(("all.modifiers", "⌃⌥⇧⌘X"));
    }
    for (name, want) in cases {
        assert_eq!(shortcut_text(&table, name).as_deref(), Ok(want), "{name}");
    }
}

/// A name with no key, with several keys, with an unknown modifier or with a key that has no key text is an error that names the
/// command; a name whose key is empty has no text and no error.
#[test]
fn a_shortcut_text_that_has_no_single_key_is_an_error_naming_the_command() {
    let table = [
        entry("cmd+a", "two.keys"),
        entry("cmd+b", "two.keys"),
        entry("fn+f", "unknown.modifier"),
        entry("cmd+F13", "unknown.key"),
        entry("", "empty.key"),
    ];
    for (name, fragment) in [
        ("missing.name", "the shortcut missing.name has no key"),
        ("two.keys", "the shortcut two.keys has 2 keys"),
        ("unknown.modifier", "the modifier fn"),
        ("unknown.key", "the key F13"),
    ] {
        let error = shortcut_text(&table, name).expect_err(name);
        assert!(
            error.contains(fragment) && error.contains(name),
            "the error {error:?} of {name} does not name the command and {fragment:?}"
        );
    }
    assert_eq!(shortcut_text(&table, "empty.key"), Ok(String::new()));
}

/// The key text names the keys of the platform: on macOS the symbols ⌃⌥⇧⌘ and then the key, and on Linux and Windows Ctrl, Alt and
/// Shift, each followed by +, and then the key, where cmd and ctrl are both the Control key.
#[test]
fn the_key_text_is_the_macos_text_on_macos_and_the_named_text_on_linux_and_windows() {
    for (shortcut, mac, other) in [
        ("cmd+f", "⌘F", "Ctrl+F"),
        ("cmd+,", "⌘,", "Ctrl+,"),
        ("cmd+Backspace", "⌘⌫", "Ctrl+Backspace"),
        ("opt+cmd+b", "⌥⌘B", "Ctrl+Alt+B"),
        ("shift+cmd+j", "⇧⌘J", "Ctrl+Shift+J"),
        ("shift+opt+cmd+k", "⌥⇧⌘K", "Ctrl+Alt+Shift+K"),
        ("ctrl+opt+shift+x", "⌃⌥⇧X", "Ctrl+Alt+Shift+X"),
        ("Enter", "↩", "Enter"),
        ("Escape", "⎋", "Escape"),
        ("ArrowUp", "↑", "↑"),
    ] {
        assert_eq!(
            key_text("probe", shortcut, true).as_deref(),
            Ok(mac),
            "{shortcut}"
        );
        assert_eq!(
            key_text("probe", shortcut, false).as_deref(),
            Ok(other),
            "{shortcut}"
        );
    }
    assert_eq!(key_text("probe", "ctrl+cmd+f", true).as_deref(), Ok("⌃⌘F"));
    for (shortcut, error) in [
        (
            "ctrl+cmd+f",
            "the shortcut probe has cmd and ctrl, which are both the Control key on Linux and Windows",
        ),
        (
            "fn+f",
            "the shortcut probe has the modifier fn, which has no key text",
        ),
        (
            "cmd+F13",
            "the shortcut probe has the key F13, which has no key text",
        ),
    ] {
        assert_eq!(
            key_text("probe", shortcut, false),
            Err(error.to_string()),
            "{shortcut}"
        );
    }
}

/// Each key that the project home shows has a key text in the shipped declarations.
#[test]
fn the_keys_of_the_project_home_have_a_key_text_in_the_declarations() {
    for (name, want) in [
        ("core.home.search.focus", platform_key("⌘O", "Ctrl+O")),
        ("core.home.confirm", platform_key("⌘⌫", "Ctrl+Backspace")),
        ("core.settings.open", platform_key("⌘,", "Ctrl+,")),
    ] {
        assert_eq!(
            shortcut_text(declarations().shortcuts(), name).as_deref(),
            Ok(want),
            "{name}"
        );
    }
}

/// The keystroke of GPUI of a key of `shortcuts.json` joins its modifiers and its key with `-`: cmd is the Command key on macOS and
/// the Control key on Linux and Windows, and a named key takes the name that GPUI reads.
#[test]
fn the_keystroke_of_a_shortcut_is_the_gpui_form_of_its_key() {
    for (shortcut, mac, other) in [
        ("ArrowUp", "up", "up"),
        ("ArrowDown", "down", "down"),
        ("Enter", "enter", "enter"),
        ("cmd+o", "cmd-o", "ctrl-o"),
        ("shift+cmd+n", "shift-cmd-n", "shift-ctrl-n"),
        ("opt+cmd+b", "alt-cmd-b", "alt-ctrl-b"),
        ("cmd+Backspace", "cmd-backspace", "ctrl-backspace"),
        (" ", "space", "space"),
    ] {
        assert_eq!(keystroke("probe", shortcut, true), Ok(mac.to_string()));
        assert_eq!(keystroke("probe", shortcut, false), Ok(other.to_string()));
    }
    assert_eq!(
        keystroke("probe", "cmd+F13", true),
        Err("the shortcut probe has the key F13, which has no keystroke".to_string())
    );
    assert_eq!(
        keystroke("probe", "fn+a", true),
        Err("the shortcut probe has the modifier fn, which has no keystroke".to_string())
    );
}

/// The row of a command with its parameters is the one entry of the table with that command and those parameters.
#[test]
fn the_row_of_a_command_is_its_one_entry_with_the_parameters() {
    let table = declarations().shortcuts();
    let row = shortcut_row(table, "core.home.select", &json!({"step": 1}));
    assert_eq!(row.map(|row| row.key.as_str()), Ok("ArrowDown"));
    let row = shortcut_row(table, "core.home.open", &json!({}));
    assert_eq!(row.map(|row| row.key.as_str()), Ok("Enter"));
    assert_eq!(
        shortcut_row(table, "core.home.select", &json!({"step": 2})).map(drop),
        Err(
            "the shortcut core.home.select with the parameters {\"step\":2} has 0 entries in shortcuts.json, not one"
                .to_string()
        )
    );
}
