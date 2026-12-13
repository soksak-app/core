//! The plugin state of a window ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)): the read
//! of the host calls `pluginsState` and `sidecarsOutdated`, the plugin list that the read and the loaded plugins give, and the value of
//! the status `core.plugins`.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde_json::{Value, json};
use soksak_sok::{
    install::{Index, InstalledState, PluginVersion, RegistryPlugin, parse_version},
    plugins::newest_accepted,
    validate_manifest,
};

use crate::{
    plugin_counts::PluginCounts,
    plugins::{LoadedPlugin, is_plugin_id},
};

/// Release is the package and the version of a plugin that the window loaded, as the installed plugins document of the host lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub package: String,
    pub version: String,
}

/// Left is a plugin of the installed plugins document that the window did not load: the version of its entry, None for an entry
/// without a text version, and why the window left it out
/// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub version: Option<String>,
    pub reason: Reason,
}

/// Reason is why the window left a plugin out: it refused the entry or the manifest of the plugin, or no loaded plugin serves the
/// category that the plugin requires.
#[derive(Clone, Debug, PartialEq)]
pub enum Reason {
    Refused,
    Requires(String),
}

/// Accepted is what the window loads of the installed plugins document: the entries `{id, package, version, manifest}` of the
/// plugins that it starts in the order of the document, the release of each of them by its id, the plugins that it leaves out by their id, and each error that it shows for
/// them as `(place, text)` ([serving installed plugins](../../../docs/spec/installation.md#serving-installed-plugins)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accepted {
    pub entries: Vec<Value>,
    pub releases: BTreeMap<String, Release>,
    pub left: BTreeMap<String, Left>,
    pub errors: Vec<(String, String)>,
}

/// accept reads the installed plugins document of the host. The document `{error}` gives no plugin and the error of the place
/// `installed plugins`. Of the document `{plugins}`, an entry without a plugin id is refused without a plugin; an entry without a
/// text package or version, whose manifest names another id, or whose manifest the reader of plugin.json refuses is refused as its
/// plugin, a refused manifest at the place `installed plugin <id> <version> (<package>)`; and a plugin that requires a category that
/// no remaining plugin serves is left out, until each remaining plugin finds its categories
/// ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)). A document of another form and two accepted plugins with
/// one id or package fail the start, as they fail the start of a main page.
pub fn accept(document: &Value) -> Result<Accepted, String> {
    let entries = match document {
        Value::Object(members) if members.len() == 1 && members.contains_key("error") => {
            let error = members["error"].as_str().ok_or_else(|| {
                format!(
                    "installed plugins: the error is {}, not a text",
                    members["error"]
                )
            })?;
            return Ok(Accepted {
                errors: vec![("installed plugins".to_string(), error.to_string())],
                ..Accepted::default()
            });
        }
        Value::Object(members) if members.len() == 1 && members["plugins"].is_array() => {
            members["plugins"].as_array().into_iter().flatten()
        }
        other => {
            return Err(format!(
                "installed plugins: the document is {other}, not {{plugins}} or {{error}}"
            ));
        }
    };
    let mut accepted = Accepted::default();
    let mut loaded: Vec<(String, &Value)> = Vec::new();
    for entry in entries {
        let Some(id) = entry["id"].as_str().filter(|id| is_plugin_id(id)) else {
            accepted.errors.push((
                "installed plugins".to_string(),
                format!("the id of an entry is {}, not a plugin id", entry["id"]),
            ));
            continue;
        };
        match entry_release(id, entry) {
            Ok(release) => {
                if loaded.iter().any(|(held, _)| held == id) {
                    return Err(format!("installed plugins: two plugins have the id {id}"));
                }
                if accepted
                    .releases
                    .values()
                    .any(|held| held.package == release.package)
                {
                    return Err(format!(
                        "installed plugins: two plugins have the package {}",
                        release.package
                    ));
                }
                accepted.releases.insert(id.to_string(), release);
                loaded.push((id.to_string(), entry));
            }
            Err(error) => {
                accepted.errors.push(error);
                accepted.left.insert(
                    id.to_string(),
                    Left {
                        version: entry["version"].as_str().map(str::to_string),
                        reason: Reason::Refused,
                    },
                );
            }
        }
    }
    // A plugin that would serve a category can itself be left out for its own requirement, so the check runs until no plugin leaves.
    let mut requirers = BTreeMap::new();
    loop {
        let served: BTreeSet<&str> = loaded
            .iter()
            .flat_map(|(_, entry)| texts(&entry["manifest"]["categories"]))
            .collect();
        let missing: Vec<(String, String)> = loaded
            .iter()
            .filter_map(|(id, entry)| {
                texts(&entry["manifest"]["requires"])
                    .find(|category| !served.contains(category))
                    .map(|category| (id.clone(), category.to_string()))
            })
            .collect();
        if missing.is_empty() {
            break;
        }
        loaded.retain(|(id, _)| !missing.iter().any(|(left, _)| left == id));
        requirers.extend(missing);
    }
    for (id, category) in requirers {
        let release = accepted.releases.remove(&id);
        accepted.errors.push((
            format!("installed plugin {id}"),
            format!("plugin {id} requires a {category} plugin, and no loaded plugin is one"),
        ));
        accepted.left.insert(
            id,
            Left {
                version: release.map(|release| release.version),
                reason: Reason::Requires(category),
            },
        );
    }
    accepted.entries = loaded.into_iter().map(|(_, entry)| entry.clone()).collect();
    Ok(accepted)
}

/// entry_release returns the release of the entry of the plugin id, and refuses an entry without a text package or version, whose
/// manifest names another id, or whose manifest the reader of plugin.json or the reader of the window refuses, with the place and
/// the text of its error.
fn entry_release(id: &str, entry: &Value) -> Result<Release, (String, String)> {
    let place = format!("installed plugin {id}");
    let text = |name: &str| {
        entry[name].as_str().map(str::to_string).ok_or_else(|| {
            (
                place.clone(),
                format!("the {name} is {}, not a text", entry[name]),
            )
        })
    };
    let release = Release {
        package: text("package")?,
        version: text("version")?,
    };
    let manifest = &entry["manifest"];
    if manifest["id"] != id {
        return Err((
            place,
            format!("plugin.json names the id {}", manifest["id"]),
        ));
    }
    let refused = format!(
        "installed plugin {id} {} ({})",
        release.version, release.package
    );
    validate_manifest(manifest).map_err(|reason| (refused.clone(), reason))?;
    LoadedPlugin::read(manifest).map_err(|reason| (refused, reason))?;
    Ok(release)
}

/// texts returns the texts of the list value, and none for another value: the reader of plugin.json checked `categories` and
/// `requires` before.
fn texts(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// StateRead is a read of the plugin state: the answer of `pluginsState` with the version of the running core, the registry index
/// URL, the index (None without a registry, the error of an index that could not be read or checked, or the checked index), the
/// installed state, the held operations and the failures of the update at start, and the answer of `sidecarsOutdated`.
#[derive(Clone, Debug)]
pub struct StateRead {
    answer: Value,
    pub core: String,
    pub registry: Option<String>,
    pub index: Option<Result<Index, String>>,
    /// folders is the number of plugin folders that the host counts.
    pub folders: u64,
    pub installed: InstalledState,
    pub held: Vec<Value>,
    pub start_update: Vec<(String, String)>,
    pub outdated: Vec<Value>,
}

/// Two reads are the same when the host answered the same values.
impl PartialEq for StateRead {
    fn eq(&self, other: &Self) -> bool {
        self.answer == other.answer
    }
}

impl StateRead {
    /// read reads the answers of `pluginsState` and of `sidecarsOutdated`. It refuses a state without the version of the core, without
    /// the installed state, with a `folders` that is no count of plugin folders, with held operations or update failures of another
    /// form, an outdated list that is no list, and an index whose plugin has an update date that is not a day of the form YYYY-MM-DD.
    pub fn read(state: &Value, outdated: &Value) -> Result<Self, String> {
        let core = state["core"]
            .as_str()
            .ok_or_else(|| format!("plugin state: core is {}, not a version", state["core"]))?
            .to_string();
        let folders = state["folders"].as_u64().ok_or_else(|| {
            let value = match state.get("folders") {
                Some(value) => value.to_string(),
                None => "undefined".to_string(),
            };
            format!("plugin state: folders is not a count of plugin folders, it has {value}")
        })?;
        let registry = match &state["registry"] {
            Value::Null => None,
            Value::String(url) => Some(url.clone()),
            other => return Err(format!("plugin state: registry is {other}, not a URL")),
        };
        let installed = serde_json::from_value(state["installed"].clone())
            .map_err(|error| format!("pluginsState answered no installed state: {error}"))?;
        let index = match &state["index"] {
            Value::Null => None,
            Value::Object(failed) if failed.len() == 1 && failed.contains_key("error") => {
                Some(Err(text_of(&state["index"]["error"], "the index error")?))
            }
            index => {
                let index: Index = serde_json::from_value(index.clone()).map_err(|error| {
                    format!("plugin state: the index is no registry index: {error}")
                })?;
                check_days(&index)?;
                Some(Ok(index))
            }
        };
        let held = list_of(&state["held"], "held")?;
        let start_update = match state.get("startUpdate") {
            // default: pluginsState leaves out startUpdate while the update at start kept no failure.
            None => Vec::new(),
            Some(failures) => list_of(failures, "startUpdate")?
                .iter()
                .map(|failure| {
                    Ok((
                        text_of(&failure["where"], "the place of a start update failure")?,
                        text_of(&failure["text"], "the text of a start update failure")?,
                    ))
                })
                .collect::<Result<_, String>>()?,
        };
        Ok(Self {
            answer: json!([state, outdated]),
            core,
            registry,
            index,
            folders,
            installed,
            held,
            start_update,
            outdated: list_of(outdated, "sidecarsOutdated")?,
        })
    }

    /// counts returns the counts of the installed plugins and of the enabled ones among them.
    pub fn counts(&self) -> PluginCounts {
        PluginCounts::of(&self.installed)
    }

    /// checked returns the checked index, None without one.
    fn checked(&self) -> Option<&Index> {
        // silent: an index that could not be read is no checked index, and its error is shown by the page head.
        self.index.as_ref().and_then(|index| index.as_ref().ok())
    }

    /// installs returns the install count of the registry entry of the plugin id, None when the checked index lists no entry of it.
    pub fn installs(&self, id: &str) -> Option<u64> {
        self.checked()?
            .plugins
            .iter()
            .find(|plugin| plugin.id == id)
            .map(|plugin| plugin.installs)
    }

    /// error returns the error of the read for the status: the error of the index, or None.
    pub fn index_error(&self) -> Option<&str> {
        match &self.index {
            Some(Err(error)) => Some(error),
            _ => None,
        }
    }
}

/// text_of returns value as a text, and refuses another value naming what.
fn text_of(value: &Value, what: &str) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("plugin state: {what} is {value}, not a text"))
}

/// list_of returns value as a list, and refuses another value naming the member.
fn list_of(value: &Value, member: &str) -> Result<Vec<Value>, String> {
    value
        .as_array()
        .cloned()
        .ok_or_else(|| format!("plugin state: {member} is {value}, not a list"))
}

/// check_days refuses an index whose plugin has an update date that is not a day of the form YYYY-MM-DD, naming the plugin, the date
/// and the form ([browse](../../../docs/spec/settings.md#browse)).
fn check_days(index: &Index) -> Result<(), String> {
    // A day has the form YYYY-MM-DD, which jiff also reads in other forms of ISO 8601, so the pattern checks the form and jiff the day.
    // invariant: a constant pattern, which the tests of this module compile.
    let form = Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("the day pattern");
    for plugin in &index.plugins {
        if !form.is_match(&plugin.updated) || plugin.updated.parse::<jiff::civil::Date>().is_err() {
            return Err(format!(
                "registry index: plugin {}: updated {} is not a day of the form YYYY-MM-DD",
                plugin.id, plugin.updated
            ));
        }
    }
    Ok(())
}

/// Loaded is what the window loaded: its plugins with the manifest of each, the release of each by its id, and the plugins that it
/// left out by their id.
pub struct Loaded<'a> {
    pub plugins: &'a [LoadedPlugin],
    pub releases: &'a BTreeMap<String, Release>,
    pub left: &'a BTreeMap<String, Left>,
}

/// Placeholder is what the card of a tab whose plugin the window did not load shows: the reason, its line and the action of its
/// button, the command and the label, when the reason has one
/// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
#[derive(Clone, Debug, PartialEq)]
pub struct Placeholder {
    pub reason: &'static str,
    pub line: String,
    pub action: Option<(&'static str, &'static str)>,
}

/// placeholder returns the placeholder of a tab of plugin, which the window did not load, for the read of the plugin state and the
/// plugins that the window left out: `unread` when the read failed, `missing` when installed.json does not list the plugin, with
/// the install action when the registry index offers a version that the core accepts, `disabled` with the enable action when it lists the plugin disabled,
/// `refused` or `requires` when the window left out the version that it lists enabled, and `reload` when it lists the plugin enabled
/// otherwise. Before the first read no installed plugin is known, so the plugin is `missing` without an action.
pub fn placeholder(
    read: Option<&Result<StateRead, String>>,
    left: &BTreeMap<String, Left>,
    plugin: &str,
) -> Placeholder {
    let read = match read {
        Some(Err(_)) => {
            return Placeholder {
                reason: "unread",
                line: format!("{plugin} 플러그인의 설치 상태를 읽지 못했습니다."),
                action: None,
            };
        }
        Some(Ok(read)) => Some(read),
        None => None,
    };
    let installed = read.and_then(|read| read.installed.plugins.get(plugin));
    match installed {
        None => Placeholder {
            reason: "missing",
            line: format!("{plugin} 플러그인이 설치되어 있지 않습니다."),
            action: read
                .and_then(|read| {
                    read.checked()
                        .and_then(|index| newest_accepted(index, plugin, &read.core))
                })
                .map(|_| ("core.plugins.install", "설치")),
        },
        Some(installed) if !installed.enabled => Placeholder {
            reason: "disabled",
            line: format!("{plugin} 플러그인을 사용하지 않습니다."),
            action: Some(("core.plugins.enable", "사용")),
        },
        // A plugin that the window left out keeps its reason while installed.json lists the version that the window read, because a
        // reload leaves it out again.
        Some(installed) => match left.get(plugin) {
            Some(Left {
                version,
                reason: Reason::Refused,
            }) if version
                .as_ref()
                .is_none_or(|version| *version == installed.version) =>
            {
                Placeholder {
                    reason: "refused",
                    line: format!("{plugin} 플러그인의 설치된 버전을 불러오지 못했습니다."),
                    action: None,
                }
            }
            Some(Left {
                version,
                reason: Reason::Requires(category),
            }) if version
                .as_ref()
                .is_none_or(|version| *version == installed.version) =>
            {
                Placeholder {
                    reason: "requires",
                    line: format!("{plugin} 플러그인에 필요한 {category} 플러그인이 없습니다."),
                    action: None,
                }
            }
            _ => Placeholder {
                reason: "reload",
                line: format!("창을 다시 불러오면 {plugin} 플러그인이 열립니다."),
                action: None,
            },
        },
    }
}

/// rows returns the plugin list of read, one entry `{id, name, description, state, composition, installed, latest, incompatible,
/// sidecars, dependencies, needs, package, maker, categories, updated}` per plugin, sorted by id. Before the first read each loaded
/// plugin is listed `loaded` with the fields that need the state null, and a failed read lists no plugin. A loaded plugin whose
/// release the window does not hold is refused, because its state compares the loaded version.
pub fn rows(
    read: Option<&Result<StateRead, String>>,
    loaded: &Loaded,
) -> Result<Vec<Value>, String> {
    let packages: BTreeSet<&str> = loaded
        .releases
        .values()
        .map(|release| release.package.as_str())
        .chain(
            // default: read| read.as_ref().ok())|silent: a plugin state that could not be read names no package, and its error is shown by the page head.
            read.and_then(|read| read.as_ref().ok())
                .and_then(StateRead::checked)
                .into_iter()
                .flat_map(|index| &index.plugins)
                .map(|plugin| plugin.package.as_str()),
        )
        .collect();
    let read = match read {
        None => {
            let mut rows: Vec<Value> = loaded
                .plugins
                .iter()
                .map(|plugin| {
                    json!({
                        "id": plugin.id, "name": plugin.name, "description": plugin.description, "state": "loaded",
                        "composition": composition(plugin), "installed": null, "latest": null, "incompatible": false,
                        "sidecars": manifest_sidecars(plugin, &packages), "dependencies": null, "needs": null, "package": null,
                        "maker": null, "categories": null, "updated": null,
                    })
                })
                .collect();
            rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
            return Ok(rows);
        }
        Some(Err(_)) => return Ok(Vec::new()),
        Some(Ok(read)) => read,
    };
    let index = read.checked();
    let revoked = |id: &str, version: &str| {
        index.is_some_and(|index| {
            index
                .revoked
                .plugins
                .iter()
                .any(|revoked| revoked.id == id && revoked.version == version)
        })
    };
    let entry =
        |id: &str| index.and_then(|index| index.plugins.iter().find(|plugin| plugin.id == id));
    let listed = |plugin: &RegistryPlugin| {
        plugin
            .versions
            .iter()
            .any(|version| !revoked(&plugin.id, &version.version))
    };
    let ids: BTreeSet<&str> = loaded
        .plugins
        .iter()
        .map(|plugin| plugin.id.as_str())
        .chain(read.installed.plugins.keys().map(String::as_str))
        .chain(
            index
                .into_iter()
                .flat_map(|index| &index.plugins)
                .filter(|plugin| listed(plugin))
                .map(|plugin| plugin.id.as_str()),
        )
        .collect();
    ids.into_iter()
        .map(|id| {
            let plugin = loaded.plugins.iter().find(|plugin| plugin.id == id);
            let installed = read.installed.plugins.get(id);
            let registered = entry(id);
            let state = match (plugin, installed) {
                (Some(plugin), Some(installed)) => {
                    let release = loaded.releases.get(id).ok_or_else(|| {
                        format!("plugin {}: the window holds no release of the loaded plugin", plugin.id)
                    })?;
                    match installed.enabled && installed.version == release.version {
                        true => "loaded",
                        false => "reload",
                    }
                }
                (Some(_), None) => "reload",
                // A plugin that the window left out keeps its state while installed.json lists the version that the window read,
                // because a reload leaves it out again.
                (None, Some(installed)) if installed.enabled => match loaded.left.get(id) {
                    Some(left)
                        if left
                            .version
                            .as_ref()
                            .is_none_or(|version| *version == installed.version) =>
                    {
                        match left.reason {
                            Reason::Refused => "refused",
                            Reason::Requires(_) => "requires",
                        }
                    }
                    _ => "reload",
                },
                (None, Some(_)) => "disabled",
                (None, None) => "available",
            };
            let latest = index.and_then(|index| newest_accepted(index, id, &read.core));
            let incompatible = latest.is_none() && registered.is_some_and(listed);
            let selected = registered.and_then(|registered| {
                registered
                    .versions
                    .iter()
                    .find(|version| Some(&version.version) == latest.as_ref())
            });
            let sidecars = match (installed, selected, plugin) {
                (Some(installed), _, _) => sidecar_rows(&installed.sidecars, read),
                (None, Some(selected), _) => sidecar_rows(&selected.sidecars, read),
                (None, None, Some(plugin)) => manifest_sidecars(plugin, &packages),
                (None, None, None) => Value::Null,
            };
            let dependencies = match (index, selected) {
                (Some(index), Some(selected)) => Some(plugin_dependencies(index, id, selected)?),
                _ => None,
            };
            let needs = dependencies.as_ref().map(|dependencies| {
                dependencies
                    .iter()
                    .filter(|dependency| !read.installed.plugins.contains_key(*dependency))
                    .cloned()
                    .collect::<Vec<String>>()
            });
            Ok(json!({
                "id": id,
                "name": plugin.map(|plugin| plugin.name.clone())
                    .or_else(|| registered.map(|registered| registered.name.clone()))
                    // default: | id.to_string()),|a plugin that is neither loaded nor registered is named by its id.
                    .unwrap_or_else(|| id.to_string()),
                "description": plugin.and_then(|plugin| plugin.description.clone())
                    .or_else(|| registered.map(|registered| registered.description.clone())),
                "state": state,
                "composition": plugin.map_or(Value::Null, composition),
                "installed": installed.map(|installed| json!({"version": installed.version, "enabled": installed.enabled})),
                "latest": latest,
                "incompatible": incompatible,
                "sidecars": sidecars,
                "dependencies": dependencies,
                "needs": needs,
                "package": registered.map(|registered| registered.package.clone()),
                "maker": registered.map(|registered| registered.maker.clone()),
                "categories": registered.map(|registered| registered.categories.clone()),
                "updated": registered.map(|registered| registered.updated.clone()),
            }))
        })
        .collect()
}

/// composition returns the composition kind of the surface of plugin, or null for a plugin without a surface declaration.
fn composition(plugin: &LoadedPlugin) -> Value {
    plugin
        .composition
        .as_ref()
        .map_or(Value::Null, |composition| composition["kind"].clone())
}

/// sidecar_rows returns `{name, range, version}` for each sidecar of ranges, sorted by name, with the version that `installed.json`
/// records for it, or null.
fn sidecar_rows(ranges: &BTreeMap<String, String>, read: &StateRead) -> Value {
    Value::from(
        ranges
            .iter()
            .map(|(name, range)| {
                json!({"name": name, "range": range,
                       "version": read.installed.sidecars.get(name).map(|sidecar| sidecar.version.clone())})
            })
            .collect::<Vec<_>>(),
    )
}

/// manifest_sidecars returns the sidecars of the `dependencies` of the loaded manifest of plugin, the dependencies whose package is
/// none of packages, the packages of the plugins, sorted by name, each without a version: a dependency names a plugin when a plugin of the registry index
/// or a plugin that the window loaded has that package ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
fn manifest_sidecars(plugin: &LoadedPlugin, packages: &BTreeSet<&str>) -> Value {
    Value::from(
        plugin
            .dependencies
            .iter()
            .filter(|(name, _)| !packages.contains(name.as_str()))
            .map(|(name, range)| json!({"name": name, "range": range, "version": null}))
            .collect::<Vec<_>>(),
    )
}

/// plugin_dependencies returns the ids of the plugins of index whose package a key of `plugins` of selected names, in id order, and
/// refuses a key that no plugin of the index has.
fn plugin_dependencies(
    index: &Index,
    id: &str,
    selected: &PluginVersion,
) -> Result<Vec<String>, String> {
    let mut ids = selected
        .plugins
        .keys()
        .map(|package| {
            index
                .plugins
                .iter()
                .find(|plugin| plugin.package == *package)
                .map(|plugin| plugin.id.clone())
                .ok_or_else(|| {
                    format!(
                        "registry index: plugin {id} {}: plugins names {package}, which no plugin of the index has",
                        selected.version
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    ids.sort();
    Ok(ids)
}

/// RUNNING is the error of a plugin operation while another one runs, the error with which the host refuses it.
pub const RUNNING: &str = "another plugin operation is running";

/// Operation is a plugin operation that a command of the window runs: its action, its plugin, its state `running`, `done` or
/// `failed`, and the error of a failed operation.
#[derive(Clone, Debug, PartialEq)]
pub struct Operation {
    pub action: String,
    pub plugin: String,
    pub state: &'static str,
    pub error: Option<String>,
}

/// begin records the operation action of plugin as running in operation, and refuses it with RUNNING while another one runs, as the
/// host runs one operation at a time ([plugin operations](../../../docs/spec/installation.md#plugin-operations-in-the-application)).
pub fn begin(operation: &mut Option<Operation>, action: &str, plugin: &str) -> Result<(), String> {
    if running(operation.as_ref()) {
        return Err(RUNNING.to_string());
    }
    *operation = Some(Operation {
        action: action.to_string(),
        plugin: plugin.to_string(),
        state: "running",
        error: None,
    });
    Ok(())
}

/// end records the result of the running operation and returns it.
pub fn end(operation: &mut Option<Operation>, result: Result<(), String>) -> Result<(), String> {
    if let Some(operation) = operation.as_mut() {
        (operation.state, operation.error) = match &result {
            Ok(()) => ("done", None),
            Err(error) => ("failed", Some(error.clone())),
        };
    }
    result
}

/// running returns whether operation runs.
pub fn running(operation: Option<&Operation>) -> bool {
    operation.is_some_and(|operation| operation.state == "running")
}

/// check_params refuses the params of a plugin command whose plugin, sidecar or index is not a non-empty text, or whose `end` is
/// present and not true ([plugin commands](../../../docs/spec/settings.md#plugin-commands)).
pub fn check_params(command: &str, params: &Value) -> Result<(), String> {
    let member = match command {
        "core.plugins.install"
        | "core.plugins.update"
        | "core.plugins.remove"
        | "core.plugins.enable"
        | "core.plugins.disable" => "plugin",
        "core.plugins.replace" => "sidecar",
        "core.plugins.registry" => "index",
        _ => return Ok(()),
    };
    if !params[member].as_str().is_some_and(|text| !text.is_empty()) {
        return Err(format!("{member} must be a non-empty string"));
    }
    match params.get("end") {
        None | Some(Value::Bool(true)) => Ok(()),
        Some(_) => Err("end must be true".to_string()),
    }
}

/// status returns the value of the status `core.plugins` for read and loaded: `{core, registry, error, plugins, operation, reload,
/// updates, held, outdated}` with operation, the latest operation ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)).
pub fn status(
    read: Option<&Result<StateRead, String>>,
    loaded: &Loaded,
    operation: Option<&Operation>,
) -> Result<Value, String> {
    let plugins = rows(read, loaded)?;
    let state = match read {
        Some(Ok(read)) => Some(read),
        _ => None,
    };
    let error = match read {
        Some(Err(error)) => Some(error.as_str()),
        Some(Ok(read)) => read.index_error(),
        None => None,
    };
    let updates = plugins
        .iter()
        .filter_map(|plugin| {
            let (installed, latest) = (
                plugin["installed"]["version"].as_str()?,
                plugin["latest"].as_str()?,
            );
            Some(newer(latest, installed).map(|newer| {
                newer.then(|| json!({"id": plugin["id"], "installed": installed, "latest": latest}))
            }))
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    Ok(json!({
        "core": state.map(|read| read.core.clone()),
        "registry": state.and_then(|read| read.registry.clone()),
        "error": error,
        "plugins": plugins,
        "operation": operation.map(|operation| json!({
            "action": operation.action, "plugin": operation.plugin, "state": operation.state, "error": operation.error,
        })),
        "reload": plugins.iter().any(|plugin| plugin["state"] == "reload"),
        "updates": updates,
        "held": state.map_or_else(Vec::new, |read| read.held.clone()),
        "outdated": state.map_or_else(Vec::new, |read| read.outdated.clone()),
    }))
}

/// newer returns whether the version a is newer than the version b, and refuses a version that is not x.y.z.
pub(crate) fn newer(a: &str, b: &str) -> Result<bool, String> {
    Ok(parse_version(a)? > parse_version(b)?)
}
