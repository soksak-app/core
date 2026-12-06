//! The plugin state of a window ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)): the read
//! of the host calls `pluginsState` and `sidecarsOutdated`, the plugin list that the read and the loaded plugins give, and the value of
//! the status `core.plugins`.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde_json::{Value, json};
use soksak_sok::{
    install::{Index, InstalledState, PluginVersion, RegistryPlugin, parse_version},
    plugins::newest_accepted,
};

use crate::{plugin_counts::PluginCounts, plugins::LoadedPlugin};

/// Release is the package and the version of a plugin that the window loaded, as the installed plugins document of the host lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub package: String,
    pub version: String,
}

/// releases reads the release of each entry `{id, package, version, manifest}` of the installed plugins document by its id, and
/// refuses an entry without a text id, package or version, naming the entry.
pub fn releases(entries: &[Value]) -> Result<BTreeMap<String, Release>, String> {
    entries
        .iter()
        .map(|entry| {
            let text = |name: &str| {
                entry[name].as_str().map(str::to_string).ok_or_else(|| {
                    format!(
                        "installed plugins: the {name} of the entry {} is {}, not a text",
                        entry["id"], entry[name]
                    )
                })
            };
            Ok((
                text("id")?,
                Release {
                    package: text("package")?,
                    version: text("version")?,
                },
            ))
        })
        .collect()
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
        if !state["folders"].is_u64() {
            let value = match state.get("folders") {
                Some(value) => value.to_string(),
                None => "undefined".to_string(),
            };
            return Err(format!(
                "plugin state: folders is not a count of plugin folders, it has {value}"
            ));
        }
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
        self.index.as_ref().and_then(|index| index.as_ref().ok())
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
    let form = Regex::new(r"^\d{4}-\d{2}-\d{2}$")
        .unwrap_or_else(|error| panic!("the day pattern: {error}"));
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

/// Loaded is what the window loaded: its plugins with the manifest of each, and the release of each by its id.
pub struct Loaded<'a> {
    pub plugins: &'a [LoadedPlugin],
    pub releases: &'a BTreeMap<String, Release>,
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
                (None, Some(installed)) if installed.enabled => "reload",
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
fn newer(a: &str, b: &str) -> Result<bool, String> {
    Ok(parse_version(a)? > parse_version(b)?)
}
