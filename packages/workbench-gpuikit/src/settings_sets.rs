//! The sidebar sets and links of the settings ([stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)): their
//! defaults from the sidebars of the environment declaration or of the loaded plugins, and the check of their stored form with the
//! rules and the messages of `validateSidebars`, `checkSidebarReferences` and `normalizeSidebarDefaults` of `@soksak/plugin-api`,
//! which the page runs over the same values. No crate of the workbench reads the sidebars of plugin.json, so the check is written
//! here.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::plugins::LoadedPlugin;

/// WINDOW_SIDES are the sides of a window, each of which holds at most one fixed window sidebar.
const WINDOW_SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// LINK_PLACES are the places of a link: the general side choices, the plugin window choices and the internal card sides
/// ([sidebar choices](../../../docs/spec/settings.md#sidebar-choices)).
const LINK_PLACES: [&str; 12] = [
    "left",
    "right",
    "top",
    "bottom",
    "window-left",
    "window-right",
    "window-top",
    "window-bottom",
    "card-left",
    "card-right",
    "card-top",
    "card-bottom",
];

/// RESERVED_SET_IDS are the values that are no set id: off of a choice of a setting and inherit of a choice of a card.
const RESERVED_SET_IDS: [&str; 2] = ["off", "inherit"];

/// SET_TITLE_MAX is the most UTF-16 units of the title of a set, as the page counts the length of a text.
const SET_TITLE_MAX: usize = 40;

/// text returns the text of value when it is a text that is not empty.
fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

/// only refuses the first member of value in the order of the code points of the keys that keys does not name.
fn only(place: &str, value: &Map<String, Value>, keys: &[&str]) -> Result<(), String> {
    let mut members: Vec<&String> = value.keys().collect();
    members.sort();
    match members
        .into_iter()
        .find(|key| !keys.contains(&key.as_str()))
    {
        Some(key) => Err(format!("{place}: unknown field {key}")),
        None => Ok(()),
    }
}

/// is_local_id returns whether id is an id of the form of a plugin id: a lower-case letter, then lower-case letters, digits and `-`.
fn is_local_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '-')
}

/// validate_sidebars checks the sets and the links in their stored form, the error starting with place. When loaded holds the ids of
/// the loaded plugins, a link of a plugin that is not loaded keeps a set that is not known, which the plugin uses again when it is
/// installed again.
pub fn validate_sidebars(
    sets: &Value,
    links: &Value,
    place: &str,
    loaded: Option<&HashSet<&str>>,
) -> Result<(), String> {
    let (Value::Array(sets), Value::Array(links)) = (sets, links) else {
        return Err(format!("{place}: sidebars requires sets and links"));
    };
    let mut known: HashSet<&str> = HashSet::new();
    for set in sets {
        let required = set.as_object().and_then(|members| {
            let id = text(members.get("id")?)?;
            let title = members.get("title")?.as_str()?;
            let sections = members.get("sections")?.as_array()?;
            Some((members, id, title, sections))
        });
        let Some((members, id, title, sections)) = required else {
            return Err(format!(
                "{place}: every set requires id, title, and sections"
            ));
        };
        only(
            &format!("{place} set {id}"),
            members,
            &["id", "title", "sections", "layout"],
        )?;
        let length = title.encode_utf16().count();
        if !(1..=SET_TITLE_MAX).contains(&length) {
            return Err(format!(
                "{place}: set {id} title must be 1 to {SET_TITLE_MAX} characters"
            ));
        }
        if sections.iter().any(|section| text(section).is_none()) {
            return Err(format!("{place}: set {id} sections must be section ids"));
        }
        let mut listed = HashSet::new();
        for section in sections.iter().filter_map(Value::as_str) {
            if !listed.insert(section) {
                return Err(format!("{place}: set {id} lists section {section} twice"));
            }
        }
        if !matches!(
            members.get("layout").and_then(Value::as_str),
            Some("list" | "tabs")
        ) {
            return Err(format!("{place}: set {id} layout must be list or tabs"));
        }
        if RESERVED_SET_IDS.contains(&id) {
            return Err(format!("{place}: set id {id} is reserved"));
        }
        if !known.insert(id) {
            return Err(format!("{place}: duplicate set {id}"));
        }
    }
    let mut seen = HashSet::new();
    for link in links {
        let Some((members, at)) = link.as_object().and_then(|members| {
            let at = members.get("place")?.as_str()?;
            LINK_PLACES.contains(&at).then_some((members, at))
        }) else {
            return Err(format!(
                "{place}: every link requires a place ({}) and a known set",
                LINK_PLACES.join(", ")
            ));
        };
        only(
            &format!("{place} link"),
            members,
            &["place", "plugin", "set"],
        )?;
        let plugin = match members.get("plugin") {
            Some(Value::Null) => None,
            named => Some(
                named
                    .and_then(text)
                    .ok_or_else(|| format!("{place}: a link plugin is null or a plugin id"))?,
            ),
        };
        let general = WINDOW_SIDES.contains(&at);
        if general && plugin.is_some() {
            return Err(format!(
                "{place}: a general window link requires plugin null"
            ));
        }
        if !general && plugin.is_none() {
            return Err(format!("{place}: a {at} link names a plugin"));
        }
        let kept =
            plugin.is_some_and(|plugin| loaded.is_some_and(|loaded| !loaded.contains(plugin)));
        let set = members.get("set").and_then(Value::as_str);
        if !kept && !set.is_some_and(|set| known.contains(set)) {
            return Err(format!("{place}: a {at} link requires a known set"));
        }
        let key = format!("{at} {}", plugin.unwrap_or("general"));
        if seen.contains(&key) {
            return Err(format!("{place}: link {key} appears twice"));
        }
        seen.insert(key);
    }
    Ok(())
}

/// check_sidebar_references checks the sections of the sets and the plugins of the links, which validate_sidebars accepted, against
/// the loaded plugins: a section that a loaded plugin does not declare and a card link of a loaded plugin without a surface fail, and
/// a reference to a plugin that is not loaded is kept.
pub fn check_sidebar_references(
    sets: &Value,
    links: &Value,
    plugins: &[LoadedPlugin],
    place: &str,
) -> Result<(), String> {
    let loaded = |id: &str| plugins.iter().find(|plugin| plugin.id == id);
    for set in sets.as_array().into_iter().flatten() {
        for section in set["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            // A section id is `<plugin id>.<name>`; an id without a dot names the plugin of the empty id, which no plugin is.
            let owner = section.split_once('.').map_or("", |(plugin, _)| plugin);
            if loaded(owner)
                .is_some_and(|plugin| !plugin.sections.iter().any(|known| known == section))
            {
                // The id of a set is a text, which validate_sidebars checked before this check.
                return Err(format!(
                    "{place}: set {} names unknown section {section}",
                    set["id"].as_str().unwrap_or_default()
                ));
            }
        }
    }
    for link in links.as_array().into_iter().flatten() {
        let (Some(plugin), Some(at)) = (link["plugin"].as_str(), link["place"].as_str()) else {
            continue;
        };
        if loaded(plugin).is_some_and(|plugin| !plugin.surface) && !at.starts_with("window-") {
            return Err(format!(
                "{place}: link names plugin {plugin} without a surface"
            ));
        }
    }
    Ok(())
}

/// check checks the sets and the links of the settings against the loaded plugins, with the place `settings`.
pub fn check(sets: &Value, links: &Value, plugins: &[LoadedPlugin]) -> Result<(), String> {
    let loaded: HashSet<&str> = plugins.iter().map(|plugin| plugin.id.as_str()).collect();
    validate_sidebars(sets, links, "settings", Some(&loaded))?;
    check_sidebar_references(sets, links, plugins, "settings")
}

/// plugin_defaults checks the sidebars of the plugin.json manifest, the sets of the plugin and its default links of the card and
/// the window sides, and returns its sets with the plugin id before each set id and its links to them.
fn plugin_defaults(
    plugin: &LoadedPlugin,
    manifest: &Value,
    sets: &mut Vec<Value>,
    links: &mut Vec<Value>,
) -> Result<(), String> {
    let id = plugin.id.as_str();
    let place = format!("plugin {id}");
    let Some(sidebars) = manifest.get("sidebars") else {
        return Ok(());
    };
    let Value::Object(sidebars) = sidebars else {
        return Err(format!("{place}: sidebars must be an object"));
    };
    only(
        &format!("{place} sidebars"),
        sidebars,
        &["sets", "card", "window"],
    )?;
    // default: a declaration without sets is refused by validate_sidebars, which reads the missing member as no list.
    let declared = sidebars.get("sets").unwrap_or(&Value::Null);
    validate_sidebars(declared, &json!([]), &place, None)?;
    let declared = declared.as_array().into_iter().flatten();
    let ids: Vec<&str> = declared
        .clone()
        .filter_map(|set| set["id"].as_str())
        .collect();
    if let Some(local) = ids.iter().find(|local| !is_local_id(local)) {
        return Err(format!("{place}: invalid local set id {local}"));
    }
    for (kind, sides) in [
        ("card", ["top", "bottom", "left", "right"]),
        ("window", WINDOW_SIDES),
    ] {
        let Some(mapping) = sidebars.get(kind) else {
            continue;
        };
        if kind == "card" && manifest.get("surface").is_none() {
            return Err(format!("{place}: card defaults require a surface"));
        }
        let Value::Object(mapping) = mapping else {
            return Err(format!(
                "{place}: sidebar {kind} defaults must be an object"
            ));
        };
        only(&format!("{place} sidebar {kind}"), mapping, &sides)?;
        let mut entries: Vec<(&String, &Value)> = mapping.iter().collect();
        entries.sort_by(|one, other| one.0.cmp(other.0));
        for (side, set) in entries {
            if !set.as_str().is_some_and(|set| ids.contains(&set)) {
                let named = set.as_str().map_or_else(|| set.to_string(), str::to_string);
                return Err(format!("{place}: {kind} {side} names unknown set {named}"));
            }
        }
    }
    // The ids of the sets and the sets of the mappings are texts, which the checks above accepted.
    for set in declared {
        let mut set = set.clone();
        set["id"] = json!(format!("{id}.{}", set["id"].as_str().unwrap_or_default()));
        sets.push(set);
    }
    for kind in ["card", "window"] {
        for (side, set) in sidebars
            .get(kind)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            links.push(json!({
                "place": format!("{kind}-{side}"),
                "plugin": id,
                "set": format!("{id}.{}", set.as_str().unwrap_or_default()),
            }));
        }
    }
    Ok(())
}

/// defaults returns the default sets and links of the settings: the sidebars of the environment declaration when it declares them,
/// else the sidebars that the plugin.json manifests of the loaded plugins declare, each checked as `normalizeSidebarDefaults` of
/// `@soksak/plugin-api` checks them ([default sidebar sets](../../../docs/spec/plugins.md#default-sidebar-sets)).
pub fn defaults(
    environment: &Value,
    manifests: &[Value],
    plugins: &[LoadedPlugin],
) -> Result<(Value, Value), String> {
    let mut sets = Vec::new();
    let mut links = Vec::new();
    for (plugin, manifest) in plugins.iter().zip(manifests) {
        plugin_defaults(plugin, manifest, &mut sets, &mut links)?;
    }
    let (sets, links) = (Value::Array(sets), Value::Array(links));
    validate_sidebars(&sets, &links, "plugin defaults", None)?;
    check_sidebar_references(&sets, &links, plugins, "plugin defaults")?;
    let (sets, links) = match environment.get("sidebars") {
        None => (sets, links),
        Some(declared) => {
            let Value::Object(members) = declared else {
                return Err("environment.json: sidebars requires sets and links".into());
            };
            // default: a member that the declaration lacks is no list, which validate_sidebars refuses.
            let member = |key: &str| members.get(key).cloned().unwrap_or(Value::Null);
            (member("sets"), member("links"))
        }
    };
    validate_sidebars(&sets, &links, "environment.json", None)?;
    if let Some(Value::Object(members)) = environment.get("sidebars") {
        only("environment.json sidebars", members, &["sets", "links"])?;
    }
    check_sidebar_references(&sets, &links, plugins, "environment.json")?;
    Ok((sets, links))
}
