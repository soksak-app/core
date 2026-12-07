//! The window background of the stored theme, which a new window takes before it is created (docs/spec/host-contract.md#contract-cases).

use crate::framework::Color;
use crate::workspace::WORKBENCH_DECLARATION;
use serde_json::Value;

/// The background of a window of the stored theme and mode, from the embedded declaration: the bg1 token of the theme. A stored
/// setting that is absent takes its declared default (settings.defaults). A stored theme that the declaration does not hold, a mode
/// other than dark or light, and a theme without bg1 are errors, and no colour is substituted for them.
pub fn window_background(snapshot: &Value) -> Result<Option<Color>, String> {
    let common = snapshot
        .get("common")
        .and_then(Value::as_object)
        .ok_or_else(|| "the workspace snapshot has no common settings".to_string())?;
    let declaration: Value = serde_json::from_str(WORKBENCH_DECLARATION)
        .map_err(|error| format!("workbench.json: {error}"))?;
    let defaults = &declaration["settings"]["defaults"];
    let name = stored_setting(common, defaults, "theme")?;
    let mode = stored_setting(common, defaults, "mode")?;
    let themes = declaration["themes"]
        .as_array()
        .ok_or_else(|| "workbench.json declares no themes".to_string())?;
    let theme = themes
        .iter()
        .find(|theme| theme["name"].as_str() == Some(name.as_str()))
        .ok_or_else(|| format!("common setting theme {name:?} is not a theme of workbench.json"))?;
    let palette = match mode.as_str() {
        "dark" => &theme["dark"],
        "light" => &theme["light"],
        other => {
            return Err(format!(
                "common setting mode {other:?} is neither dark nor light"
            ));
        }
    };
    let background = palette["bg1"]
        .as_str()
        .ok_or_else(|| format!("workbench.json theme {name} declares no bg1 for mode {mode}"))?;
    parse_hex(background).map(Some)
}

/// Returns the string value of a common setting, or its declared default when the setting is absent.
pub(crate) fn stored_setting(
    common: &serde_json::Map<String, Value>,
    defaults: &Value,
    key: &str,
) -> Result<String, String> {
    let value = match common.get(key) {
        Some(value) => value,
        None => defaults
            .get(key)
            .ok_or_else(|| format!("workbench.json declares no default for {key}"))?,
    };
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("common setting {key} must be a string, not {value}"))
}

/// Parses a colour of the form #rrggbb into an opaque colour.
fn parse_hex(text: &str) -> Result<Color, String> {
    let digits = text
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6)
        .ok_or_else(|| format!("colour {text:?} is not of the form #rrggbb"))?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("colour {text:?}: invalid digit found in string"));
    }
    let channel = |at: usize| {
        u8::from_str_radix(&digits[at..at + 2], 16)
            .map_err(|error| format!("colour {text:?}: {error}"))
    };
    Ok(Color(channel(0)?, channel(2)?, channel(4)?, 255))
}

#[cfg(test)]
#[path = "window_background_test.rs"]
mod window_background_tests;

/// Takes the workspace snapshot that a window read before its creation, for its first start. The window's entry is removed, so a
/// later start reads the snapshot again. It is a stub until the Red test is observed.
pub(crate) fn take_first_start(
    first_starts: &std::sync::Mutex<std::collections::HashMap<String, Result<Value, String>>>,
    label: &str,
) -> Option<Result<Value, String>> {
    first_starts
        .lock()
        // default: a lock that a panicking thread poisoned still holds the entries, and the snapshot of the window is taken from them.
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(label)
}
