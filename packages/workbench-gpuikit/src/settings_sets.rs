//! The sidebar sets and links of the settings ([stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)): their
//! defaults from the sidebars of the environment declaration or of the loaded plugins, and the check of their stored form with the
//! rules and the messages of `validateSidebars`, `checkSidebarReferences` and `normalizeSidebarDefaults` of `@soksak/plugin-api`,
//! which the page runs over the same values. No crate of the workbench reads the sidebars of plugin.json, so the check is written
//! here. The commands of the sets ([set editor](../../../docs/spec/settings.md#set-editor)) change the list of the scope that their
//! parameter names, and the set list of the settings tab reads what uses each set.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::{
    layout::spaces::space_card_sets,
    plugins::{LoadedPlugin, is_plugin_id},
    shell::{Confirm, Model, SettingChange},
};

/// NEW_SET_TITLE is the title of a set that `core.settings.sets.create` adds.
const NEW_SET_TITLE: &str = "새 세트";

/// SIDE_NAMES are the names that the usage line of a set gives the sides of the window.
const SIDE_NAMES: [(&str, &str); 4] = [
    ("left", "왼쪽"),
    ("right", "오른쪽"),
    ("top", "위"),
    ("bottom", "아래"),
];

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

/// SET_TITLE_MAX is the most characters of the title of a set, Unicode scalar values
/// ([stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)).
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
        let length = title.chars().count();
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
        // default: a link without a plugin is the general link of its place.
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
                .is_some_and(|plugin| !plugin.sections.iter().any(|known| known.id == section))
            {
                // The id of a set is a text, which validate_sidebars checked before this check.
                return Err(format!(
                    "{place}: set {} names unknown section {section}",
                    // default: the error names a set without an id by the empty id, which the set check refuses before.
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
    if let Some(local) = ids.iter().find(|local| !is_plugin_id(local)) {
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
        // default: plugin sets passed the manifest check, which requires a text id; the empty id is not reached.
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
                // default: plugin links passed the manifest check, which requires a text set; the empty set is not reached.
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
            // The environment lists are checked for their form before they stand beside the defaults, with the texts of validateSidebars.
            let (Some(Value::Array(own_sets)), Some(Value::Array(own_links))) =
                (declared.get("sets"), declared.get("links"))
            else {
                return Err("environment.json: sidebars requires sets and links".into());
            };
            if let Value::Object(members) = declared {
                only("environment.json sidebars", members, &["sets", "links"])?;
            }
            (
                beside_defaults(own_sets, &sets, |set| set.get("id").cloned()),
                beside_defaults(own_links, &links, |link| {
                    Some(json!([link.get("place"), link.get("plugin")]))
                }),
            )
        }
    };
    validate_sidebars(&sets, &links, "environment.json", None)?;
    check_sidebar_references(&sets, &links, plugins, "environment.json")?;
    Ok((sets, links))
}

/// beside_defaults returns the entries of the environment in their order, then each default whose key no entry of the environment
/// has: a set is keyed by its id and a link by its place and its plugin ([default sidebar sets](../../../docs/spec/plugins.md#default-sidebar-sets)).
fn beside_defaults(
    environment: &[Value],
    defaults: &Value,
    key: impl Fn(&Value) -> Option<Value>,
) -> Value {
    let named: Vec<Option<Value>> = environment.iter().map(&key).collect();
    let kept = defaults
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| !named.contains(&key(entry)));
    Value::Array(environment.iter().chain(kept).cloned().collect())
}

/// side_name returns the name that the usage line of a set gives side, a side of the window.
pub(crate) fn side_name(side: &str) -> Result<&'static str, String> {
    SIDE_NAMES
        .iter()
        .find(|(known, _)| *known == side)
        .map(|(_, name)| *name)
        .ok_or_else(|| format!("unknown window side {side}"))
}

impl Model {
    /// link_change checks the parameters of `core.settings.link {place, plugin, set, scope}` and returns the change of the links of the
    /// scope that they ask for, which changes nothing yet: a set id of the sets of the scope stores the link of the place and the plugin,
    /// in place of the one that stands, and `off` removes it. The refusals are those of the page, in its order: a set that the scope
    /// does not hold, a place that no link has, a plugin on a general side or none on another place, and `inherit`, which no default
    /// link takes ([sidebar choices](../../../docs/spec/settings.md#sidebar-choices)).
    pub fn link_change(&self, params: &Value) -> Result<SettingChange, String> {
        const COMMAND: &str = "core.settings.link";
        let shown = |value: &Value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let choice = params["set"]
            .as_str()
            .ok_or_else(|| format!("unknown set {}", shown(&params["set"])))?;
        let plugin = match &params["plugin"] {
            Value::Null => None,
            Value::String(plugin) => Some(plugin.as_str()),
            other => {
                return Err(format!(
                    "{COMMAND}: the plugin {other} is not a text or null"
                ));
            }
        };
        let project = self.scope_project(COMMAND, params)?;
        let sets = self.scope_value(project.as_deref(), "sets");
        let known = sets
            .as_array()
            .is_some_and(|sets| sets.iter().any(|set| set["id"] == choice));
        if choice != "off" && choice != "inherit" && !known {
            return Err(format!("unknown set {choice}"));
        }
        let place = params["place"]
            .as_str()
            .filter(|place| LINK_PLACES.contains(place))
            .ok_or_else(|| format!("unknown place {}", shown(&params["place"])))?;
        if WINDOW_SIDES.contains(&place) != plugin.is_none() {
            return Err(format!("invalid plugin for {place}"));
        }
        if choice == "inherit" {
            return Err(format!("{place} has no inherit choice"));
        }
        let mut links: Vec<Value> = self
            .scope_value(project.as_deref(), "links")
            .as_array()
            .into_iter()
            .flatten()
            .filter(|link| !(link["place"] == place && link["plugin"].as_str() == plugin))
            .cloned()
            .collect();
        if choice != "off" {
            links.push(json!({"place": place, "plugin": plugin, "set": choice}));
        }
        self.patch_change(
            COMMAND,
            &Map::from_iter([("links".to_string(), Value::Array(links))]),
            params,
        )
    }

    /// scope_value returns the value of the setting key in the scope of project, the project whose overrides a change writes or None
    /// for the common scope: the value of the project where it overrides the key, and else the common value or the default.
    pub(crate) fn scope_value(&self, project: Option<&str>, key: &str) -> Value {
        project
            .and_then(|id| self.project(id))
            .and_then(|project| project.settings.get(key))
            .or_else(|| self.common.get(key))
            // default: | self.default(key))|a key that neither the project nor the common settings store takes its declared default.
            .unwrap_or_else(|| self.default(key))
            .clone()
    }

    /// sets_change checks the parameters of command, one of core.settings.sets.create, update, row and delete, and returns the change of the sets of the scope that
    /// they ask for, which changes nothing yet, with the id of the set that `core.settings.sets.create` adds. Each change writes the
    /// whole list of the scope, and a delete also the links of the scope without the links to the set, in one write; the sets and the
    /// links after the change pass the check of every change ([set editor](../../../docs/spec/settings.md#set-editor),
    /// [stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)).
    pub fn sets_change(
        &self,
        command: &str,
        params: &Value,
    ) -> Result<(SettingChange, Option<String>), String> {
        let project = self.scope_project(command, params)?;
        let scope = json!({"scope": if project.is_some() { "project" } else { "common" }});
        let stored = self.scope_value(project.as_deref(), "sets");
        let Value::Array(mut sets) = stored else {
            return Err(format!(
                "{command}: the stored sets are {stored}, not a list"
            ));
        };
        let id = params["id"].as_str();
        let at = |sets: &[Value]| -> Result<usize, String> {
            let id = id.ok_or_else(|| format!("{command}: the parameter id is no text"))?;
            sets.iter()
                .position(|set| set["id"] == id)
                .ok_or_else(|| format!("{command}: no set {id}"))
        };
        let mut created = None;
        let mut patch = Map::new();
        match command {
            "core.settings.sets.create" => {
                let chosen = self.card_sets()?;
                // The ids are counted from 1 and the lists are finite, so a free id is found.
                let id = (1..)
                    .map(|n| format!("set-{n}"))
                    .find(|id| {
                        !sets.iter().any(|set| set["id"] == id.as_str())
                            && !chosen.iter().any(|set| set == id)
                    })
                    .ok_or_else(|| format!("{command}: no set id is free"))?;
                sets.push(
                    json!({"id": id, "title": NEW_SET_TITLE, "sections": [], "layout": "list"}),
                );
                created = Some(id);
            }
            "core.settings.sets.update" => {
                let at = at(&sets)?;
                let (title, layout) = (params.get("title"), params.get("layout"));
                if title.is_none() && layout.is_none() {
                    return Err(format!("{command} names no title or layout"));
                }
                for (member, value) in [("title", title), ("layout", layout)] {
                    if let Some(value) = value {
                        sets[at][member] = value.clone();
                    }
                }
            }
            "core.settings.sets.row" => {
                let at = at(&sets)?;
                // default: sets passed the set check, which requires a text id; the empty id is not reached.
                let set = sets[at]["id"].as_str().unwrap_or_default().to_string();
                let Value::Array(sections) = &mut sets[at]["sections"] else {
                    return Err(format!("{command}: the sections of set {set} are no list"));
                };
                match params["action"].as_str() {
                    Some("remove") => {
                        let index = params["index"]
                            .as_u64()
                            .filter(|index| *index < sections.len() as u64)
                            .ok_or_else(|| {
                                format!("{command}: set {set} has no row {}", params["index"])
                            })?;
                        sections.remove(index as usize);
                    }
                    Some("add") => {
                        let section = params["section"].as_str().ok_or_else(|| {
                            format!("{command}: the parameter section is no text")
                        })?;
                        let registered = self
                            .plugins
                            .iter()
                            .flat_map(|plugin| &plugin.sections)
                            .any(|known| known.id == section);
                        if !registered {
                            return Err(format!("unknown section {section}"));
                        }
                        if sections.iter().any(|known| known == section) {
                            return Err(format!("section {section} is already in set {set}"));
                        }
                        sections.push(json!(section));
                    }
                    _ => {
                        return Err(format!(
                            "{command}: the action {} is not remove or add",
                            params["action"]
                        ));
                    }
                }
            }
            "core.settings.sets.delete" => {
                let at = at(&sets)?;
                let removed = sets.remove(at);
                let stored = self.scope_value(project.as_deref(), "links");
                let Value::Array(links) = stored else {
                    return Err(format!(
                        "{command}: the stored links are {stored}, not a list"
                    ));
                };
                let links: Vec<Value> = links
                    .into_iter()
                    .filter(|link| link["set"] != removed["id"])
                    .collect();
                patch.insert("links".to_string(), Value::Array(links));
            }
            _ => return Err(format!("{command} is no command of the sidebar sets")),
        }
        patch.insert("sets".to_string(), Value::Array(sets));
        Ok((self.patch_change(command, &patch, &scope)?, created))
    }

    /// sets_stored puts what the stored change of command did into the settings tab: a created set opens its editor while the settings
    /// are open, and a deleted set closes its editor ([set editor](../../../docs/spec/settings.md#set-editor)).
    pub fn sets_stored(&mut self, command: &str, set: &str) {
        match command {
            "core.settings.sets.create" if self.settings.open => {
                self.settings.editing = Some(set.to_string())
            }
            "core.settings.sets.delete" if self.settings.editing.as_deref() == Some(set) => {
                self.settings.editing = None
            }
            _ => {}
        }
    }

    /// edit_set runs `core.settings-tab.edit {set}`: a set of the list that the settings tab shows opens its editor, and null closes
    /// the editor. A set that the list does not hold fails ([set editor](../../../docs/spec/settings.md#set-editor)).
    pub(crate) fn edit_set(&mut self, params: &Value) -> Result<(), String> {
        const COMMAND: &str = "core.settings-tab.edit";
        self.settings.editing = match &params["set"] {
            Value::Null => None,
            Value::String(set) => {
                self.shown_set(set)
                    .ok_or_else(|| format!("{COMMAND}: no set {set}"))?;
                Some(set.clone())
            }
            set => return Err(format!("{COMMAND}: the set {set} is not a text or null")),
        };
        Ok(())
    }

    /// confirm_removal runs `core.settings-tab.confirm {kind, id, answer}` and returns the removal that a yes answer confirms: ask
    /// shows the confirmation of the removal of a set of the list that the settings tab shows, or of an installed plugin, no ends it,
    /// and yes ends it and returns it. The settings tab holds one confirmation, so an ask replaces the open one. An answer to a
    /// confirmation that is not open fails ([set editor](../../../docs/spec/settings.md#set-editor),
    /// [plugin page](../../../docs/spec/settings.md#plugin-page)).
    pub fn confirm_removal(&mut self, params: &Value) -> Result<Option<Confirm>, String> {
        const COMMAND: &str = "core.settings-tab.confirm";
        let id = params["id"]
            .as_str()
            .ok_or_else(|| format!("{COMMAND}: the parameter id is no text"))?;
        let removal = match params["kind"].as_str() {
            Some("set") => Confirm::Set(id.to_string()),
            Some("plugin") => Confirm::Plugin(id.to_string()),
            _ => {
                return Err(format!(
                    "{COMMAND}: the kind {} is not set or plugin",
                    params["kind"]
                ));
            }
        };
        let answer = params["answer"].as_str();
        if answer == Some("ask") {
            match &removal {
                Confirm::Set(_) => {
                    self.shown_set(id)
                        .ok_or_else(|| format!("{COMMAND}: no set {id}"))?;
                }
                Confirm::Plugin(_) => {
                    if !self
                        .installed_plugins()
                        .iter()
                        .any(|installed| installed.id == id)
                    {
                        return Err(format!("{COMMAND}: no installed plugin {id}"));
                    }
                }
            }
            self.settings.confirm = Some(removal);
            return Ok(None);
        }
        if self.settings.confirm.as_ref() != Some(&removal) {
            let kind = match removal {
                Confirm::Set(_) => "set",
                Confirm::Plugin(_) => "plugin",
            };
            return Err(format!("{COMMAND}: {kind} {id} has no open confirmation"));
        }
        match answer {
            Some("no") => {
                self.settings.confirm = None;
                Ok(None)
            }
            Some("yes") => {
                self.settings.confirm = None;
                Ok(Some(removal))
            }
            _ => Err(format!(
                "{COMMAND}: the answer {} is not ask, no or yes",
                params["answer"]
            )),
        }
    }

    /// shown_set returns the set id of the list that the settings tab shows in its scope.
    pub fn shown_set(&self, id: &str) -> Option<Value> {
        self.shown_setting("sets")
            .as_array()?
            .iter()
            .find(|set| set["id"] == id)
            .cloned()
    }

    /// card_sets returns each set that a card of a space of a project of the workspace chose, which a new set does not take as its id
    /// ([stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)). A project whose stored layout does not read
    /// fails the read, because a card of it may name any set.
    fn card_sets(&self) -> Result<Vec<String>, String> {
        let mut chosen = Vec::new();
        for project in &self.projects {
            let spaces = space_card_sets(&project.record)
                .map_err(|error| format!("project {}: {error}", project.id))?;
            chosen.extend(spaces.into_iter().flat_map(|space| space.cards).flatten());
        }
        Ok(chosen)
    }

    /// set_users returns what uses the set id in the scope that the settings tab shows, joined by `, `, or None when nothing uses it:
    /// the sides of the window and the plugin windows whose links of that scope name it, in link order, then the cards that chose it,
    /// by space of the projects that the scope covers, every project without its own sets in the common scope and the selected
    /// project in the project scope, each space as `<space>`: `<n>` cards with `<project> · ` before it in the common scope
    /// ([set editor](../../../docs/spec/settings.md#set-editor)).
    pub fn set_users(&self, id: &str) -> Option<String> {
        let mut users = Vec::new();
        let links = self.shown_setting("links");
        for link in links.as_array().into_iter().flatten() {
            let (Some(place), true) = (link["place"].as_str(), link["set"] == id) else {
                continue;
            };
            // The links passed the check of their stored form, so each place names a side and each plugin link a plugin.
            let side = |side: &str| match side_name(side) {
                Ok(side) => side,
                // invariant: the links passed the check of their stored form before they reach here.
                Err(error) => panic!("link {link}: {error}"),
            };
            match place.strip_prefix("window-") {
                Some(at) => {
                    // default: a window link without a plugin is the general link.
                    let plugin = link["plugin"].as_str().unwrap_or_default();
                    let name = self
                        .plugins
                        .iter()
                        .find(|loaded| loaded.id == plugin)
                        .map_or(plugin, |loaded| loaded.name.as_str());
                    users.push(format!("{name} 창 {}", side(at)));
                }
                None if !place.starts_with("card-") => users.push(side(place).to_string()),
                None => {}
            }
        }
        let common = self.settings_scope() == "common";
        let covered: Vec<_> = match common {
            true => self
                .projects
                .iter()
                .filter(|project| !project.settings.contains_key("sets"))
                .collect(),
            false => self.settings_project().into_iter().collect(),
        };
        for project in covered {
            // silent: a project whose stored layout the window cannot read shows that error on its row of the project home, and the
            // window shows none of its cards.
            let Ok(spaces) = space_card_sets(&project.record) else {
                continue;
            };
            for space in spaces {
                let count = space
                    .cards
                    .iter()
                    .filter(|sets| sets.iter().any(|set| set == id))
                    .count();
                if count > 0 {
                    users.push(match common {
                        true => format!("{} · {} 카드 {count}개", project.title, space.title),
                        false => format!("{} 카드 {count}개", space.title),
                    });
                }
            }
        }
        (!users.is_empty()).then(|| users.join(", "))
    }
}
