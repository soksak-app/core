//! The checks of a stored space layout and of the size records of the fixed window sidebars
//! ([persistence](../../../../docs/spec/projects.md#persistence),
//! [fixed placement](../../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)). A layout is read
//! only in its current form, and an earlier form is refused with what was found.

use serde_json::{Map, Value};

use super::groups::EARLIER_GROUP_LIST;
use super::state::{Card, read_state};
use super::tree::is_place;

/// A loaded plugin and whether it declares a surface.
#[derive(Clone, Debug)]
pub struct LoadedPlugin {
    pub id: String,
    pub surface: bool,
}

/// The members that a stored space layout defines, with `groups`, the group list of the earlier form, which the check
/// refuses with a text of its own.
const LAYOUT_MEMBERS: [&str; 8] = [
    "state",
    "leader",
    "lastCard",
    "focusedId",
    "named",
    "sidebars",
    "windowSidebars",
    "groups",
];

/// Checks the stored space layout `layout` against the loaded plugins: its cards in the order of the tree, its
/// sidebar choices, the members of earlier forms and the members that it does not define.
pub fn check_stored_layout(layout: &Value, plugins: &[LoadedPlugin]) -> Result<(), String> {
    let Value::Object(members) = layout else {
        return Err("invalid stored layout".into());
    };
    // default: a layout without state reads the state null, which read_state refuses.
    let root = read_state(members.get("state").unwrap_or(&Value::Null))?;
    let cards = root.cards();
    for card in &cards {
        check_card(card, plugins)?;
    }
    if let Some(choices) = members.get("sidebars") {
        let Value::Object(choices) = choices else {
            return Err("invalid stored sidebar choices".into());
        };
        for key in key_order(choices) {
            if key.starts_with("rail-") || key.starts_with("window:") {
                return Err(format!("obsolete stored sidebar {key}"));
            }
            if cards
                .iter()
                .any(|card| card.id == key && !is_place(&card.id))
            {
                return Err(format!(
                    "sidebar choice {key} names card {key}, an earlier form of {key}:left"
                ));
            }
        }
    }
    if members.contains_key("railWidth") || members.contains_key("edgeWidth") {
        return Err("obsolete window sidebar state".into());
    }
    let mut unknown: Vec<&str> = members
        .keys()
        .map(String::as_str)
        .filter(|key| !LAYOUT_MEMBERS.contains(key))
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        return Err(format!(
            "layout stores {}, which a space layout does not hold",
            unknown.join(", ")
        ));
    }
    if members.contains_key("groups") {
        return Err(EARLIER_GROUP_LIST.into());
    }
    if let Some(records) = members.get("windowSidebars") {
        window_sidebar_records(records)?;
    }
    Ok(())
}

/// The keys of a stored object in the order of a JSON object of the page: the keys that are array indices first, in
/// ascending order, then the other keys in the order of the file.
fn key_order(members: &Map<String, Value>) -> Vec<&str> {
    let index = |key: &str| -> Option<u32> {
        if key == "0" || (!key.starts_with('0') && key.bytes().all(|digit| digit.is_ascii_digit()))
        {
            // silent: a key of digits above the largest u32 is no array index of the page.
            key.parse::<u32>().ok().filter(|value| *value != u32::MAX)
        } else {
            None
        }
    };
    let mut indices: Vec<(u32, &str)> = members
        .keys()
        .filter_map(|key| index(key).map(|value| (value, key.as_str())))
        .collect();
    indices.sort_unstable();
    let mut keys: Vec<&str> = indices.into_iter().map(|(_, key)| key).collect();
    keys.extend(
        members
            .keys()
            .map(String::as_str)
            .filter(|key| index(key).is_none()),
    );
    keys
}

fn check_card(card: &Card, plugins: &[LoadedPlugin]) -> Result<(), String> {
    let id = card.id.as_str();
    if id.starts_with("window:") {
        return Err(format!("obsolete stored window sidebar {id}"));
    }
    if id.starts_with("rail-") {
        return Err(format!("obsolete stored rail card {id}"));
    }
    if is_place(id) {
        return match card.data {
            None | Some(Value::Null) => Ok(()),
            Some(_) => Err(format!("invalid stored window sidebar data {id}")),
        };
    }
    let Some(Value::Object(data)) = &card.data else {
        return Err(format!("invalid stored content card {id}"));
    };
    for earlier in ["panels", "sidebar"] {
        if data.contains_key(earlier) {
            return Err(format!(
                "card {id} stores {earlier}, an earlier form of sidebars"
            ));
        }
    }
    let Some(Value::Array(tabs)) = data.get("tabs") else {
        return Err(format!("invalid stored content card {id}"));
    };
    for tab in tabs {
        check_tab(tab, plugins)?;
    }
    let active = data.get("activeId");
    let valid = match active {
        Some(Value::Null) => tabs.is_empty(),
        Some(Value::String(active)) => tabs
            .iter()
            .any(|tab| tab.get("id").and_then(Value::as_str) == Some(active)),
        _ => false,
    };
    if !valid {
        return Err(format!("invalid stored active tab {id}"));
    }
    Ok(())
}

fn check_tab(tab: &Value, plugins: &[LoadedPlugin]) -> Result<(), String> {
    // default: the error names a tab without an id by the empty id.
    let id = tab.get("id").and_then(Value::as_str).unwrap_or_default();
    match tab.get("role") {
        None => return Err(format!("tab {id} member role is missing")),
        Some(Value::Null) => {}
        Some(role) if valid_role(role) => {}
        Some(_) => return Err(format!("tab {id} member role is invalid")),
    }
    if let Some(plugin) = tab.get("plugin").and_then(Value::as_str)
        && plugins
            .iter()
            .any(|loaded| loaded.id == plugin && !loaded.surface)
    {
        return Err(format!("stored tab plugin {plugin} has no surface"));
    }
    check_tab_overlay(tab, id)?;
    check_tab_owned(tab, id)
}

/// Checks the members of a tab of an owned group ([owned members](../../../../docs/spec/projects.md#owned-members)):
/// `closable`, only `true`, and `home`, the identifier of a card as a text of one or more characters, which may name a
/// card that the layout no longer holds.
fn check_tab_owned(tab: &Value, id: &str) -> Result<(), String> {
    if tab
        .get("closable")
        .is_some_and(|closable| *closable != Value::Bool(true))
    {
        return Err(format!("tab {id} member closable is invalid"));
    }
    if tab
        .get("home")
        .is_some_and(|home| !home.as_str().is_some_and(|home| !home.is_empty()))
    {
        return Err(format!("tab {id} member home is invalid"));
    }
    Ok(())
}

/// Whether `frame` is `{x, y, width, height}` of finite numbers with a width and a height above 0.
fn layer_frame(frame: &Value) -> bool {
    let Some(fields) = frame.as_object() else {
        return false;
    };
    let mut keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let number = |key: &str| {
        fields
            .get(key)
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())
    };
    keys == ["height", "width", "x", "y"]
        && number("x").is_some()
        && number("y").is_some()
        && number("width").is_some_and(|width| width > 0.0)
        && number("height").is_some_and(|height| height > 0.0)
}

/// Checks the layers of a space against its stored layout ([owned members](../../../../docs/spec/projects.md#owned-members)):
/// a list of `{tab, frame}`, each tab read as a tab of a content card, each frame a rectangle of a positive size, and each
/// tab identifier once in the space.
pub fn check_stored_layers(
    layers: &Value,
    layout: &Value,
    plugins: &[LoadedPlugin],
) -> Result<(), String> {
    let Some(items) = layers.as_array() else {
        return Err(format!("layers {layers} is not a list of layers"));
    };
    // default: a layout without state reads the state null, which read_state refuses.
    let root = read_state(layout.get("state").unwrap_or(&Value::Null))?;
    let mut seen: Vec<String> = root
        .cards()
        .iter()
        .filter_map(|card| {
            card.data
                .as_ref()
                .and_then(|data| data.get("tabs"))
                .and_then(Value::as_array)
        })
        .flatten()
        .filter_map(|tab| tab.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    for (index, layer) in items.iter().enumerate() {
        let shaped = layer.as_object().filter(|fields| {
            fields.len() == 2 && fields.contains_key("tab") && fields.contains_key("frame")
        });
        let Some((tab, id)) = shaped.and_then(|fields| {
            let tab = fields.get("tab")?;
            Some((tab, tab.as_object()?.get("id")?.as_str()?))
        }) else {
            return Err(format!("layer {index} is not {{tab, frame}}"));
        };
        let frame = &layer["frame"];
        if !layer_frame(frame) {
            // The members of a frame are named in the order of their names, so the text is the same in the three workbenches.
            let text = match frame.as_object() {
                Some(fields) => {
                    let mut sorted: Vec<(&String, &Value)> = fields.iter().collect();
                    sorted.sort_by(|a, b| a.0.cmp(b.0));
                    Value::Object(
                        sorted
                            .into_iter()
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect(),
                    )
                }
                None => frame.clone(),
            };
            return Err(format!(
                "layer {id} stores the frame {text}, which is not {{x, y, width, height}} with a width and a height above 0"
            ));
        }
        if seen.iter().any(|held| held == id) {
            return Err(format!("tab {id} is stored twice"));
        }
        seen.push(id.to_string());
        check_tab(tab, plugins)?;
    }
    Ok(())
}

/// Checks the members `overlay` and `overlays` of a stored tab ([tab overlays](../../../../docs/spec/plugins.md#tab-overlays)):
/// `overlay`, the overlay that the tab shows, is absent while the tab shows its own content or is an overlay name, and
/// `overlays`, the overlays that matched the tab, is absent or a list of one or more different overlay names. A stored
/// name of an overlay that no loaded plugin declares opens, and the tab shows itself.
fn check_tab_overlay(tab: &Value, id: &str) -> Result<(), String> {
    if tab
        .get("overlay")
        .is_some_and(|overlay| !is_overlay_name(overlay))
    {
        return Err(format!("tab {id} member overlay is invalid"));
    }
    if let Some(overlays) = tab.get("overlays") {
        let valid = overlays.as_array().is_some_and(|names| {
            !names.is_empty()
                && names
                    .iter()
                    .enumerate()
                    .all(|(index, name)| is_overlay_name(name) && !names[..index].contains(name))
        });
        if !valid {
            return Err(format!("tab {id} member overlays is invalid"));
        }
    }
    Ok(())
}

/// Whether `value` is an overlay name `<plugin id>.<overlay id>`, each part a lowercase letter followed by lowercase
/// letters, digits and `-`.
fn is_overlay_name(value: &Value) -> bool {
    let part = |text: &str| {
        let bytes = text.as_bytes();
        !bytes.is_empty()
            && bytes[0].is_ascii_lowercase()
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
    };
    value
        .as_str()
        .and_then(|text| text.split_once('.'))
        .is_some_and(|(plugin, overlay)| part(plugin) && part(overlay))
}

/// A role record of [tab role state](../../../../docs/spec/agent-roles.md#tab-role-state): exactly `id`,
/// `generation`, `fingerprint` and `confirmedFingerprint` in their forms.
fn valid_role(role: &Value) -> bool {
    let Value::Object(members) = role else {
        return false;
    };
    let fingerprint = |value: &Value| {
        value.as_str().is_some_and(|text| {
            text.len() == 16
                && text
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
    };
    let identifier = |value: &Value| {
        value.as_str().is_some_and(|text| {
            let bytes = text.as_bytes();
            !bytes.is_empty()
                && bytes.len() <= 64
                && bytes[0].is_ascii_lowercase()
                && bytes
                    .iter()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        })
    };
    members.len() == 4
        && members.get("id").is_some_and(identifier)
        && members
            .get("generation")
            .and_then(Value::as_u64)
            .is_some_and(|generation| generation >= 1)
        && members.get("fingerprint").is_some_and(fingerprint)
        && members
            .get("confirmedFingerprint")
            .is_some_and(|value| value.is_null() || fingerprint(value))
}

/// Checks the size records of the fixed window sidebars and returns them: `left` and `right` hold `{width}`, `top`
/// and `bottom` hold `{height}`, each finite and positive.
pub fn window_sidebar_records(records: &Value) -> Result<Value, String> {
    let Value::Object(members) = records else {
        return Err("invalid window sidebar records".into());
    };
    for (side, record) in members {
        let (own, other) = match side.as_str() {
            "left" | "right" => ("width", "height"),
            "top" | "bottom" => ("height", "width"),
            _ => return Err(format!("unknown window sidebar {side}")),
        };
        let invalid = || format!("invalid window sidebar {side}");
        let Value::Object(record) = record else {
            return Err(invalid());
        };
        if record.len() == 1 && record.contains_key(other) {
            return Err(format!("window sidebar {side} saves {own}, not {other}"));
        }
        if record.len() != 1 {
            return Err(invalid());
        }
        match record.get(own).and_then(Value::as_f64) {
            Some(size) if size.is_finite() && size > 0.0 => {}
            _ => return Err(invalid()),
        }
    }
    Ok(records.clone())
}
