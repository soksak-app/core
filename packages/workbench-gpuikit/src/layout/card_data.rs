//! The values of a card that the layout reads from its data: the order of its tabs, its active tab, the text of a
//! tab and the text size of the card ([card tabs](../../../../docs/spec/example-model.md#card-tabs)). The data keeps
//! every member that these functions do not read.

use serde_json::{Map, Value, json};

/// The mark of a tab with changes that are not saved, before its name.
pub const MODIFIED_MARK: &str = "\u{25cf}";

fn tabs(data: &Value) -> &[Value] {
    match data.get("tabs") {
        Some(Value::Array(tabs)) => tabs,
        _ => &[],
    }
}

fn tab_id(tab: &Value) -> Option<&str> {
    tab.get("id").and_then(Value::as_str)
}

/// The tabs of the card in their order; a card without data or without tabs has none.
pub fn tabs_of(data: &Value) -> Vec<Value> {
    tabs(data).to_vec()
}

/// The tab that the stored active id names, or `None`.
pub fn active_tab(data: &Value) -> Option<Value> {
    let active = data.get("activeId").and_then(Value::as_str)?;
    tabs(data)
        .iter()
        .find(|tab| tab_id(tab) == Some(active))
        .cloned()
}

/// The text size of the card, 1 when it stores none.
pub fn card_text_size(data: &Value) -> f64 {
    // default: a card that stores no text size draws at the size 1.
    data.get("textSize").and_then(Value::as_f64).unwrap_or(1.0)
}

/// Removes the tab `id` and keeps the order of the others.
pub fn remove_tab(data: &mut Value, id: &str) {
    if let Some(Value::Array(tabs)) = data.get_mut("tabs") {
        tabs.retain(|tab| tab_id(tab) != Some(id));
    }
}

/// Whether the tab is the tab of a layer, which its card holds at its place but neither selects nor draws
/// ([layers](../../../../docs/spec/plugins.md#layers)).
pub fn is_layer_tab(tab: &Value) -> bool {
    tab.get("layer").is_some()
}

/// The tabs that the card draws: its tabs without the tabs of its layers, in their order.
pub fn drawn_tabs(data: &Value) -> Vec<Value> {
    tabs(data)
        .iter()
        .filter(|tab| !is_layer_tab(tab))
        .cloned()
        .collect()
}

/// Selects the first tab that the card draws when the active id names no drawn tab, and no tab when the card draws none.
pub fn settle_active_tab(data: &mut Value) {
    let Some(Value::Array(tabs)) = data.get("tabs") else {
        return;
    };
    let active = data.get("activeId").and_then(Value::as_str);
    if active.is_some_and(|active| {
        tabs.iter()
            .any(|tab| tab_id(tab) == Some(active) && !is_layer_tab(tab))
    }) {
        return;
    }
    let first = tabs
        .iter()
        .find(|tab| !is_layer_tab(tab))
        .and_then(tab_id)
        .map(|id| Value::String(id.to_string()))
        // default: a card without tabs stores the active id null.
        .unwrap_or(Value::Null);
    if let Value::Object(members) = data {
        members.insert("activeId".into(), first);
    }
}

/// Adds `tab` as the last tab and makes it the active tab.
pub fn append_tab(data: &mut Value, tab: Value) {
    if !data.is_object() {
        *data = Value::Object(Map::new());
    }
    let id = tab_id(&tab)
        .map(|id| Value::String(id.to_string()))
        // default: a tab without an id makes the active id null.
        .unwrap_or(Value::Null);
    let Value::Object(members) = data else { return };
    match members.get_mut("tabs") {
        Some(Value::Array(tabs)) => tabs.push(tab),
        _ => {
            members.insert("tabs".into(), Value::Array(vec![tab]));
        }
    }
    members.insert("activeId".into(), id);
}

/// The members of a tab of the layout of a window snapshot: `{tab, plugin, title, active, params}`, where the title
/// that the surface reports takes the place of the stored title.
pub fn tab_description(data: &Value, id: &str, reported: Option<&str>) -> Option<Value> {
    let tab = tabs(data).iter().find(|tab| tab_id(tab) == Some(id))?;
    let title = match reported {
        Some(title) => Value::String(title.to_string()),
        // default: a tab without a stored title reports the title null.
        None => tab.get("title").cloned().unwrap_or(Value::Null),
    };
    let active = data.get("activeId").and_then(Value::as_str) == Some(id);
    Some(json!({
        "tab": id,
        // default: a tab without a plugin reports the plugin null.
        "plugin": tab.get("plugin").cloned().unwrap_or(Value::Null),
        "title": title,
        "active": active,
        // default: a tab without params reports the params null.
        "params": tab.get("params").cloned().unwrap_or(Value::Null),
    }))
}

/// The text of a tab: the reported title, or the stored title without one, after the mark of a modified tab.
pub fn tab_name(tab: &Value, reported: Option<&str>, modified: bool) -> String {
    let name = match reported {
        Some(title) => title.to_string(),
        None => tab
            .get("title")
            .and_then(Value::as_str)
            // default: a tab without a reported or stored title has the empty name.
            .unwrap_or_default()
            .to_string(),
    };
    if modified {
        format!("{MODIFIED_MARK} {name}")
    } else {
        name
    }
}
