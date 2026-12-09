//! The project data of the plugins ([project data](../../../docs/spec/plugins.md#project-data)): the keys that a plugin declares in
//! `data`, which the views of the plugin read and write for the project of their start values through the view calls
//! `runtime.data.get`, `runtime.data.set` and `runtime.data.replace`. The window stores each value as `{format, value}` in the
//! member `plugins.<plugin>.<key>` of the record of the project, and writes the member `plugins` of the record through the workspace
//! operation `patch`.

use serde_json::{Map, Value, json};

use crate::shell::Model;

/// DataKey is the declaration of a key of the project data of a plugin: the schema of its value, its default, the format of its
/// stored form, and whether its scope is the plugin instead of a project ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
#[derive(Clone, Debug, PartialEq)]
pub struct DataKey {
    pub schema: Map<String, Value>,
    pub default: Value,
    pub format: u64,
    pub plugin_scope: bool,
}

/// PluginWrite is a write of a plugin key through the store: the workspace operation `pluginData` that stores it and the entry that
/// the window takes into the plugin keys that it holds when the store answers true
/// ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
#[derive(Clone, Debug, PartialEq)]
pub struct PluginWrite {
    pub request: Value,
    pub plugin: String,
    pub key: String,
    pub entry: Value,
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
    let plugin_scope = match declaration.get("scope").and_then(Value::as_str) {
        // default: a key without `scope` is a project key.
        None | Some("project") => false,
        Some("plugin") => true,
        Some(_) => return Err(refuse("scope must be project or plugin")),
    };
    Ok(DataKey {
        schema: schema.clone(),
        default: default.clone(),
        format,
        plugin_scope,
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
    /// entry asks for the stored entry `{format, value}`, which passes an entry of a lower format to the plugin
    /// ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
    Get {
        key: String,
        plugin: Option<String>,
        entry: bool,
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
    /// Migrate stores the value of migration, which the plugin migrated from the stored entry that it read
    /// ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
    Migrate {
        key: String,
        migration: Migration,
    },
}

/// Migration is the migration of a stored entry: the format from and the value base of the entry that the plugin read, and the value
/// that it migrated ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
#[derive(Clone, Debug, PartialEq)]
pub struct Migration {
    pub from: Value,
    pub base: Value,
    pub value: Value,
}

/// entry_option reads the member entry of the params of a read of a stored state or data key: true asks for the stored entry
/// `{format, value}` ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)). Params that are not an object, and an
/// object without entry, ask for the value of the declared format; an entry that is not a boolean is refused.
pub fn entry_option(command: &str, params: &Value) -> Result<bool, String> {
    match params.get("entry") {
        // default: a read whose params name no entry asks for the value of the declared format.
        None => Ok(false),
        Some(Value::Bool(entry)) => Ok(*entry),
        Some(_) => Err(format!("view call {command} entry must be a boolean")),
    }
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
            entry: entry_option(command, params)?,
        });
    }
    // default: a write without value writes null, which removes the key.
    let value = || params.get("value").cloned().unwrap_or(Value::Null);
    match command {
        "runtime.data.get" => Ok(Request::Get {
            key,
            plugin: None,
            entry: entry_option(command, params)?,
        }),
        "runtime.data.migrate" => {
            let base = params
                .get("base")
                .cloned()
                .ok_or_else(|| format!("view call {command} requires base"))?;
            Ok(Request::Migrate {
                key,
                migration: Migration {
                    // default: a migration without from names no format, which the window refuses.
                    from: params.get("from").cloned().unwrap_or(Value::Null),
                    base,
                    value: value(),
                },
            })
        }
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

/// checked_value returns the value of entry, the stored entry of a key of declared at place, and refuses an entry of another form, of
/// another format or with a value that does not match the schema, naming place.
fn checked_value(place: &str, declared: &DataKey, entry: &Value) -> Result<Value, String> {
    let Some((format, value)) = stored_entry(entry) else {
        return Err(format!(
            "{place}: stored without a format is not declared format {}",
            declared.format
        ));
    };
    if format != declared.format {
        return Err(format!(
            "{place}: stored format {format} is not declared format {}",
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

/// lower_entry returns entry, the stored entry of a key of declared at place, as `{format, declared, value}` of a format up to the
/// declared one; a higher format and a value stored without an entry are refused as checked_value refuses them, and the schema, which
/// states the declared form, is checked on an entry of the declared format only
/// ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
fn lower_entry(place: &str, declared: &DataKey, entry: &Value) -> Result<Value, String> {
    match stored_entry(entry) {
        Some((format, value)) if format < declared.format => {
            Ok(json!({"format": format, "declared": declared.format, "value": value}))
        }
        _ => checked_value(place, declared, entry).map(
            |value| json!({"format": declared.format, "declared": declared.format, "value": value}),
        ),
    }
}

/// migration_from returns the format from of migration, a positive integer below the declared format of the key, and refuses another
/// from and a migrated value that does not match the schema of the key
/// ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
fn migration_from(
    (plugin, key): (&str, &str),
    declared: &DataKey,
    migration: &Migration,
) -> Result<u64, String> {
    let from = migration
        .from
        .as_f64()
        .filter(|from| *from >= 1.0 && from.fract() == 0.0 && (*from as u64) < declared.format)
        .ok_or_else(|| {
            format!(
                "view call runtime.data.migrate from must be a format below {}",
                declared.format
            )
        })? as u64;
    if !soksak_sok::matches_schema(&declared.schema, &migration.value) {
        return Err(format!("{plugin} data {key} does not match its schema"));
    }
    Ok(from)
}

/// stored_entry reads a stored entry of the current form, `{format, value}` with a positive integer format, and None for another form.
fn stored_entry(entry: &Value) -> Option<(u64, &Value)> {
    entry
        .as_object()
        .filter(|members| members.len() == 2 && members.contains_key("value"))
        .and_then(|members| Some((members.get("format")?.as_u64()?, &members["value"])))
        .filter(|(format, _)| *format > 0)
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

    /// data_scope returns whether key of the loaded plugin plugin is a plugin key, whose value belongs to the plugin instead of a
    /// project, and refuses a key that the plugin does not declare ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
    pub fn data_scope(&self, command: &str, plugin: &str, key: &str) -> Result<bool, String> {
        self.data_key(command, plugin, key)
            .map(|declared| declared.plugin_scope)
    }

    /// plugin_value returns the value of the plugin key key of plugin, the stored value or the default, and refuses an entry of
    /// another form, of another format or with a value that does not match the schema, naming the plugin and the key, and the error
    /// of a refused `plugin-data.json` ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
    pub fn plugin_value(&self, command: &str, plugin: &str, key: &str) -> Result<Value, String> {
        let declared = self.data_key(command, plugin, key)?;
        match self.stored_plugin_key(plugin, key)? {
            None => Ok(declared.default),
            Some(entry) => checked_value(&format!("plugin {plugin} data {key}"), &declared, entry),
        }
    }

    /// plugin_entry returns the stored entry `{format, declared, value}` of the plugin key key of plugin, of a format up to the
    /// declared one, or null when the key stores none ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
    pub fn plugin_entry(&self, command: &str, plugin: &str, key: &str) -> Result<Value, String> {
        let declared = self.data_key(command, plugin, key)?;
        let Some(entry) = self.stored_plugin_key(plugin, key)? else {
            return Ok(Value::Null);
        };
        lower_entry(&format!("plugin {plugin} data {key}"), &declared, entry)
    }

    /// stored_plugin_key returns the stored entry of the plugin key key of plugin, None when the key stores none, and the error of a
    /// refused `plugin-data.json`.
    fn stored_plugin_key(&self, plugin: &str, key: &str) -> Result<Option<&Value>, String> {
        let data = self.plugin_data.as_ref().map_err(Clone::clone)?;
        Ok(data.get(plugin).and_then(|keys| keys.get(key)))
    }

    /// plugin_write returns the write that stores value as the plugin key key of plugin through the store: without base the store
    /// stores it, and with base it stores it only when the stored value, or the default, equals base. A value that does not match the
    /// schema of the key is refused ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
    pub fn plugin_write(
        &self,
        command: &str,
        plugin: &str,
        key: &str,
        value: Value,
        base: Option<Value>,
    ) -> Result<PluginWrite, String> {
        let declared = self.data_key(command, plugin, key)?;
        if !soksak_sok::matches_schema(&declared.schema, &value) {
            return Err(format!(
                "view call {command} {key}: the value {value} does not match the schema of the key"
            ));
        }
        self.plugin_data.as_ref().map_err(Clone::clone)?;
        let entry = json!({"format": declared.format, "value": value});
        let mut request =
            json!({"kind": "pluginData", "plugin": plugin, "key": key, "entry": entry});
        if let Some(base) = base {
            request["base"] = base;
            request["default"] = declared.default;
        }
        Ok(PluginWrite {
            request,
            plugin: plugin.to_string(),
            key: key.to_string(),
            entry,
        })
    }

    /// plugin_migrate returns the write that stores the value of migration as the plugin key key of plugin through the store, which
    /// stores it only when the key stores an entry of the format from whose value equals base
    /// ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)).
    pub fn plugin_migrate(
        &self,
        command: &str,
        plugin: &str,
        key: &str,
        migration: Migration,
    ) -> Result<PluginWrite, String> {
        let declared = self.data_key(command, plugin, key)?;
        let from = migration_from((plugin, key), &declared, &migration)?;
        self.plugin_data.as_ref().map_err(Clone::clone)?;
        let entry = json!({"format": declared.format, "value": migration.value});
        Ok(PluginWrite {
            request: json!({"kind": "pluginData", "plugin": plugin, "key": key, "entry": entry,
                "base": migration.base, "from": from}),
            plugin: plugin.to_string(),
            key: key.to_string(),
            entry,
        })
    }

    /// plugin_answered takes the entry of write into the plugin keys that the window holds when the store stored it, and reports the
    /// key ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
    pub fn plugin_answered(&mut self, write: &PluginWrite, stored: bool) {
        if !stored {
            return;
        }
        if let Ok(data) = &mut self.plugin_data {
            let keys = data
                .entry(write.plugin.clone())
                .or_insert_with(|| json!({}));
            if let Some(keys) = keys.as_object_mut() {
                keys.insert(write.key.clone(), write.entry.clone());
            }
        }
        self.plugin_stored
            .push((write.plugin.clone(), write.key.clone()));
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
        let record = &self
            .project(project)
            .ok_or_else(|| format!("unknown project {project}"))?
            .record;
        let Some(entry) = record
            .get("plugins")
            .and_then(|plugins| plugins.get(plugin)?.get(key))
        else {
            return Ok(declared.default);
        };
        checked_value(
            &format!("project {project} plugin {plugin} data {key}"),
            &declared,
            entry,
        )
    }

    /// data_entry returns the stored entry `{format, declared, value}` of key of the project data of plugin for project, of a format
    /// up to the declared one, or null when the key stores none
    /// ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)). A higher format and a value stored without an
    /// entry are refused as data_value refuses them; the schema states the declared form, so it is checked on an entry of the declared
    /// format only.
    pub fn data_entry(
        &self,
        command: &str,
        project: &str,
        plugin: &str,
        key: &str,
    ) -> Result<Value, String> {
        let declared = self.data_key(command, plugin, key)?;
        let Some(entry) = self.stored_data(project, plugin, key)? else {
            return Ok(Value::Null);
        };
        lower_entry(
            &format!("project {project} plugin {plugin} data {key}"),
            &declared,
            entry,
        )
    }

    /// stored_data returns the stored entry of key of the project data of plugin for project, None when the key stores none.
    fn stored_data(
        &self,
        project: &str,
        plugin: &str,
        key: &str,
    ) -> Result<Option<&Value>, String> {
        let record = &self
            .project(project)
            .ok_or_else(|| format!("unknown project {project}"))?
            .record;
        Ok(record
            .get("plugins")
            .and_then(|plugins| plugins.get(plugin)?.get(key)))
    }

    /// data_migrate stores value, which the plugin migrated from the stored entry of the format from and the value base, as key of
    /// the project data of plugin for project, only while the key still stores that entry, and returns the write, or None when the
    /// key stores another entry ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)). A from that is not a
    /// positive integer below the declared format and a value that does not match the schema of the key are refused and write nothing.
    pub fn data_migrate(
        &mut self,
        command: &str,
        project: &str,
        plugin: &str,
        key: &str,
        migration: Migration,
    ) -> Result<Option<Write>, String> {
        let declared = self.data_key(command, plugin, key)?;
        let from = migration_from((plugin, key), &declared, &migration)?;
        let read = self
            .stored_data(project, plugin, key)?
            .and_then(stored_entry);
        if !read.is_some_and(|(format, value)| format == from && same(value, &migration.base)) {
            return Ok(None);
        }
        self.data_write(command, project, plugin, key, migration.value)
            .map(Some)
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
