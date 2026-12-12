//! The project data of the plugins ([project data](../../../docs/spec/plugins.md#project-data)): the keys that a plugin declares in
//! `data`, which the views of the plugin read and write for the project of their start values through the view calls
//! `runtime.data.get`, `runtime.data.set` and `runtime.data.replace`. The window stores each value as `{format, value}` in the
//! member `plugins.<plugin>.<key>` of the record of the project, and writes the member `plugins` of the record through the workspace
//! operation `patch`.

use serde_json::{Map, Value, json};

use crate::shell::Model;

/// DataKey is the declaration of a key of the project data of a plugin: the schema of its value, its default and the format of its
/// stored form.
#[derive(Clone, Debug, PartialEq)]
pub struct DataKey {
    pub schema: Map<String, Value>,
    pub default: Value,
    pub format: u64,
    /// plugin is whether the key has `"scope": "plugin"`: it belongs to the plugin, in `plugin-data.json`, and not to a project
    /// ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
    pub plugin: bool,
}

/// declared reads the declaration `data` of manifest, the keys of the project data of the plugin. The validator of
/// `@soksak/plugin-api` refuses a manifest of another form before the window loads it, so a form that differs here fails the plugin
/// with its member.
pub fn declared(manifest: &Value) -> Result<Map<String, Value>, String> {
    // default: the error names a manifest without an id by the empty id; the plugin reader refuses such a manifest.
    let id = manifest["id"].as_str().unwrap_or_default();
    match manifest.get("data") {
        // default: a plugin without `data` declares no key.
        None => Ok(Map::new()),
        Some(Value::Object(keys)) => {
            for (key, declaration) in keys {
                data_key(id, key, declaration)?;
            }
            Ok(keys.clone())
        }
        Some(other) => Err(format!("plugin {id}: data is {other}, not an object")),
    }
}

/// data_key reads the declaration of key of the plugin id: `schema`, `default` and `format`, a positive integer that is 1 when
/// omitted.
fn data_key(id: &str, key: &str, declaration: &Value) -> Result<DataKey, String> {
    let refuse = |what: &str| format!("plugin {id}: data.{key} {what}");
    let schema = declaration
        .get("schema")
        .and_then(Value::as_object)
        .ok_or_else(|| refuse("declares no schema object"))?;
    let default = declaration
        .get("default")
        .ok_or_else(|| refuse("declares no default"))?;
    let format = match declaration.get("format") {
        // default: a key without `format` stores format 1.
        None => 1,
        Some(format) => format
            .as_u64()
            .filter(|format| *format > 0)
            .ok_or_else(|| refuse("format must be a positive integer"))?,
    };
    let plugin = match declaration.get("scope") {
        // default: a key without `scope` is a key of the project data.
        None => false,
        Some(scope) if scope == "project" => false,
        Some(scope) if scope == "plugin" => true,
        Some(_) => return Err(format!("data {key} scope must be project or plugin")),
    };
    Ok(DataKey {
        schema: schema.clone(),
        default: default.clone(),
        format,
        plugin,
    })
}

/// same returns whether a and b are the same JSON value: the order of the members of an object makes no difference, and numbers
/// compare as double-precision numbers, so the form of a number makes none either; the escapes of a text are gone once it is read
/// ([project data](../../../docs/spec/plugins.md#project-data)).
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        (a, b) => a == b,
    }
}

/// Request is a call of a view on the project data of its plugin; a read names the dependency that it reads in plugin, None for the
/// project data of the plugin of the view.
#[derive(Debug, PartialEq)]
pub enum Request {
    Get {
        key: String,
        plugin: Option<String>,
    },
    Set {
        key: String,
        value: Value,
    },
    Replace {
        key: String,
        base: Value,
        value: Value,
    },
}

/// request reads params, the params of the view call command of a view of plugin, and refuses the forms that
/// [project data](../../../docs/spec/plugins.md#project-data) refuses: a missing or empty key, a set or a replace that names a
/// plugin, a read that names the plugin of the view or an empty plugin, and a replace without base. A read that names another plugin
/// is a read of that plugin, which the window checks as a dependency of plugin ([data_dependency](Model::data_dependency)).
pub fn request(command: &str, plugin: &str, params: &Value) -> Result<Request, String> {
    let key = params
        .get("key")
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty())
        .ok_or_else(|| format!("view call {command} requires a non-empty key"))?
        .to_string();
    if let Some(named) = params.get("plugin") {
        // default: a plugin member that is no text names no plugin and is refused below.
        let named = named.as_str().unwrap_or_default();
        if command != "runtime.data.get" {
            return Err(format!(
                "view call {command} {named} is read-only for {plugin}: a view changes only the project data of its own plugin"
            ));
        }
        if named.is_empty() {
            return Err(format!("view call {command} requires a non-empty plugin"));
        }
        if named == plugin {
            return Err(format!(
                "view call {command} {named} is not a dependency of {plugin}"
            ));
        }
        return Ok(Request::Get {
            key,
            plugin: Some(named.to_string()),
        });
    }
    // default: a write without value writes null, which removes the key.
    let value = || params.get("value").cloned().unwrap_or(Value::Null);
    match command {
        "runtime.data.get" => Ok(Request::Get { key, plugin: None }),
        "runtime.data.set" => Ok(Request::Set {
            key,
            value: value(),
        }),
        _ => {
            let base = params
                .get("base")
                .cloned()
                .ok_or_else(|| format!("view call {command} requires base"))?;
            Ok(Request::Replace {
                key,
                base,
                value: value(),
            })
        }
    }
}

/// Write is a write of the project data of a project that the window holds before the store confirms it: the argument of the
/// workspace operation `patch` that stores it, the entry that it wrote and the entry that it replaced, which a refused write puts back.
#[derive(Clone, Debug, PartialEq)]
pub struct Write {
    pub request: Value,
    pub project: String,
    pub plugin: String,
    pub key: String,
    pub entry: Value,
    pub before: Option<Value>,
}

impl Model {
    /// data_dependency refuses named unless it is a loaded plugin whose package a key of `dependencies` of the loaded plugin plugin
    /// names; the release that the window loaded gives the package of each plugin ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub fn data_dependency(&self, command: &str, plugin: &str, named: &str) -> Result<(), String> {
        let listed = self.plugins.iter().any(|loaded| loaded.id == named)
            && self.plugins.iter().any(|loaded| {
                loaded.id == plugin
                    && self
                        .releases
                        .get(named)
                        .is_some_and(|release| loaded.dependencies.contains_key(&release.package))
            });
        if listed {
            Ok(())
        } else {
            Err(format!(
                "view call {command} {named} is not a dependency of {plugin}"
            ))
        }
    }

    /// data_key returns the declaration of key of the loaded plugin plugin, and refuses a key that the plugin does not declare.
    fn data_key(&self, command: &str, plugin: &str, key: &str) -> Result<DataKey, String> {
        let loaded = self
            .plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .ok_or_else(|| format!("unknown plugin {plugin}"))?;
        let declaration = loaded
            .data
            .get(key)
            .ok_or_else(|| format!("view call {command} {key} is not a data key of {plugin}"))?;
        data_key(plugin, key, declaration)
    }

    /// data_value returns the value of key of the project data of plugin for project, the stored value or the default, and refuses
    /// an entry of another form, of another format or with a value that does not match the schema, naming the project, the plugin and
    /// the key.
    pub fn data_value(
        &self,
        command: &str,
        project: &str,
        plugin: &str,
        key: &str,
    ) -> Result<Value, String> {
        let declared = self.data_key(command, plugin, key)?;
        // A plugin key is read from the plugin keys of the snapshot, the same in every project ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
        let (entry, place) = if declared.plugin {
            let data = self.plugin_data.as_ref().map_err(Clone::clone)?;
            (data.get(plugin).and_then(|keys| keys.get(key)), format!("plugin {plugin} data {key}"))
        } else {
            let record = &self
                .project(project)
                .ok_or_else(|| format!("unknown project {project}"))?
                .record;
            (
                record.get("plugins").and_then(|plugins| plugins.get(plugin)?.get(key)),
                format!("project {project} plugin {plugin} key {key}"),
            )
        };
        let Some(entry) = entry else {
            return Ok(declared.default);
        };
        let stored = entry
            .as_object()
            .filter(|members| members.len() == 2 && members.contains_key("value"))
            .and_then(|members| Some((members.get("format")?.as_u64()?, &members["value"])))
            .filter(|(format, _)| *format > 0);
        let Some((format, value)) = stored else {
            return Err(format!(
                "{place}: the stored entry {entry} is not {{format, value}} with a positive integer format"
            ));
        };
        if format != declared.format {
            return Err(format!(
                "{place}: the stored entry has format {format}, and the plugin declares format {}",
                declared.format
            ));
        }
        if !soksak_sok::matches_schema(&declared.schema, value) {
            return Err(format!(
                "{place}: the stored value {value} does not match the schema of the key"
            ));
        }
        Ok(value.clone())
    }

    /// data_write stores value as key of the project data of plugin for project in the record that the window holds, holds the write
    /// until the store answers it, and returns the write that stores the member `plugins` of the record, which carries the writes
    /// before it. A value that does not match the schema of the key is refused and writes nothing.
    pub fn data_write(
        &mut self,
        command: &str,
        project: &str,
        plugin: &str,
        key: &str,
        value: Value,
    ) -> Result<Write, String> {
        let declared = self.data_key(command, plugin, key)?;
        if !soksak_sok::matches_schema(&declared.schema, &value) {
            return Err(format!(
                "view call {command} {key}: the value {value} does not match the schema of the key"
            ));
        }
        let entry = json!({"format": declared.format, "value": value});
        // A plugin key is stored in plugin-data.json with the operation pluginData, and the window holds the entry with its plugin keys
        // ([plugin data](../../../docs/spec/plugins.md#plugin-data)); its write names no project.
        if declared.plugin {
            let data = self.plugin_data.as_mut().map_err(|error| error.clone())?;
            let own = data
                .entry(plugin)
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| format!("plugin {plugin} data is no object"))?;
            let before = own.insert(key.to_string(), entry.clone());
            let write = Write {
                request: json!({"kind": "pluginData", "plugin": plugin, "key": key, "entry": entry}),
                project: String::new(),
                plugin: plugin.to_string(),
                key: key.to_string(),
                entry,
                before,
            };
            self.data_held.push(write.clone());
            return Ok(write);
        }
        let record = &mut self
            .projects
            .iter_mut()
            .find(|known| known.id == project)
            .ok_or_else(|| format!("unknown project {project}"))?
            .record;
        let plugins = record
            .as_object_mut()
            .ok_or_else(|| format!("project {project}: the record is no object"))?
            .entry("plugins")
            .or_insert_with(|| json!({}));
        let own = plugins
            .as_object_mut()
            .ok_or_else(|| format!("project {project}: plugins is no object"))?
            .entry(plugin)
            .or_insert_with(|| json!({}));
        let before = own
            .as_object_mut()
            .ok_or_else(|| format!("project {project}: plugins.{plugin} is no object"))?
            .insert(key.to_string(), entry.clone());
        let write = Write {
            request: json!({"kind": "patch", "id": project, "patch": {"plugins": plugins.clone()}}),
            project: project.to_string(),
            plugin: plugin.to_string(),
            key: key.to_string(),
            entry,
            before,
        };
        self.data_held.push(write.clone());
        Ok(write)
    }

    /// data_answered ends the hold of write, which the store answered. The store answers the writes in their order, so the first held
    /// write that equals write is the one it answered.
    pub fn data_answered(&mut self, write: &Write) {
        if let Some(index) = self.data_held.iter().position(|held| held == write) {
            self.data_held.remove(index);
        }
    }

    /// data_refused takes back write, which the store refused, while the record still holds the entry that it wrote: a later write
    /// that stands on it keeps its own entry.
    pub fn data_refused(&mut self, write: &Write) {
        if write.project.is_empty() {
            if let Ok(data) = self.plugin_data.as_mut()
                && let Some(own) = data.get_mut(&write.plugin).and_then(Value::as_object_mut)
                && own.get(&write.key) == Some(&write.entry)
            {
                match &write.before {
                    Some(before) => own.insert(write.key.clone(), before.clone()),
                    None => own.remove(&write.key),
                };
            }
            return;
        }
        let Some(own) = self
            .projects
            .iter_mut()
            .find(|known| known.id == write.project)
            .and_then(|project| {
                project
                    .record
                    .get_mut("plugins")?
                    .get_mut(&write.plugin)?
                    .as_object_mut()
            })
        else {
            return;
        };
        if own.get(&write.key) != Some(&write.entry) {
            return;
        }
        match &write.before {
            Some(before) => own.insert(write.key.clone(), before.clone()),
            None => own.remove(&write.key),
        };
    }
}
