//! The status watches of the views of a window ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): a view
//! follows a status with the view call `runtime.status.watch {name, surface?}` and stops with `runtime.status.unwatch`. A core status
//! is followed in the statuses of the window; a status of the plugin of the view, of a plugin that it depends on or of the plugin that
//! a category setting of its plugin names is followed through the surface that registered it, which the window asks for its values
//! with a forwarded `status.watch` and which sends them with `changed` ([relay](../../../docs/spec/exposure.md#relay)). The window
//! delivers each value that differs from the value it delivered last, the first one included, to the view as the view event `status`
//! `{name, value}`, or `{name, surface, value}` for a watch that names a surface; the value of a status that no surface registers is
//! null.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::{
    placement::{Held, declarations_of},
    settings_plugins::Form,
    shell::Model,
    view_calls::declares,
};

/// WATCH is the view call that starts a status watch, whose refusals the spec words with its name.
const WATCH: &str = "runtime.status.watch";

/// StatusWatch is a watch of a view: the surface, the plugin and the generation of the view document, the name of the status, the
/// surface that the watch names, whether the status is a core status, the value that the window delivered last, None before the
/// first one, the value that the watch holds during a run, and the error of the last read of the status, None while it reads.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusWatch {
    pub surface: String,
    pub plugin: String,
    pub generation: u64,
    pub name: String,
    pub named: Option<String>,
    pub core: bool,
    pub delivered: Option<Value>,
    pub held: Option<Value>,
    pub failed: Option<String>,
}

/// Offered is what a watch does with a value that the window read for it: the argument of the host call `viewEvent` that delivers
/// it, None for a value that the watch holds or that the view has, and whether the value replaced a value that the watch held.
#[derive(Debug, PartialEq)]
pub struct Offered {
    pub event: Option<Value>,
    pub replaced: bool,
}

impl StatusWatch {
    /// event returns the argument of the host call `viewEvent` that delivers value to the view of the watch.
    pub fn event(&self, value: &Value) -> Value {
        let data = match &self.named {
            Some(named) => json!({"name": self.name, "surface": named, "value": value}),
            None => json!({"name": self.name, "value": value}),
        };
        json!({"surface": self.surface, "generation": self.generation, "event": "status", "data": data})
    }

    /// offer takes value, the value of the status that the window read, while run states whether a run of the window continues, such as
    /// the drag of a group header ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). A watch that has delivered a
    /// value holds each value that differs during a run, so the newest is delivered at the end of the run, and a value that replaces a
    /// held value replaces it; outside a run the watch delivers a value that differs from the value it delivered last.
    pub fn offer(&mut self, value: Value, run: bool) -> Offered {
        if run && self.delivered.is_some() {
            let current = self.held.as_ref().or(self.delivered.as_ref());
            if current == Some(&value) {
                return Offered {
                    event: None,
                    replaced: false,
                };
            }
            let replaced = self.held.is_some();
            self.held = (self.delivered.as_ref() != Some(&value)).then_some(value);
            return Offered {
                event: None,
                replaced,
            };
        }
        self.held = None;
        if self.delivered.as_ref() == Some(&value) {
            return Offered {
                event: None,
                replaced: false,
            };
        }
        let event = self.event(&value);
        self.delivered = Some(value);
        Offered {
            event: Some(event),
            replaced: false,
        }
    }

    /// place returns the place of an error of the watch, `surface <surface> status <name>`, the place at which a view records an error
    /// of the status with `runtime.error`.
    pub fn place(&self) -> String {
        format!("surface {} status {}", self.surface, self.name)
    }
}

/// Followed is a status of a surface that the window follows for its views or for a client of the exposure: the surface and the
/// name.
pub type Followed = (String, String);

/// StatusWatches holds the watches of the views of the window, the statuses of surfaces that the window follows for them with the
/// last value and version that each surface sent, and the statuses of surfaces that a client of the exposure watches through the
/// window.
#[derive(Default)]
pub struct StatusWatches {
    pub views: Vec<StatusWatch>,
    pub followed: BTreeMap<Followed, Option<(u64, Value)>>,
    pub clients: BTreeSet<Followed>,
}

/// Taken is what the window does with a value `changed` of a surface: deliver it to the views that follow it, and pass it to the
/// host for a client of the exposure.
#[derive(Debug, PartialEq)]
pub struct Taken {
    pub views: bool,
    pub client: bool,
}

impl StatusWatches {
    /// add adds watch and returns whether it is new: a watch of the same view, name and named surface registers nothing.
    pub fn add(&mut self, watch: StatusWatch) -> bool {
        let known = self.views.iter().any(|held| {
            held.surface == watch.surface
                && held.generation == watch.generation
                && held.name == watch.name
                && held.named == watch.named
        });
        if !known {
            self.views.push(watch);
        }
        !known
    }

    /// remove ends the watch of the view of surface at generation of name and named, and changes nothing for a watch that the view
    /// does not hold.
    pub fn remove(&mut self, surface: &str, generation: u64, name: &str, named: Option<&str>) {
        self.views.retain(|held| {
            held.surface != surface
                || held.generation != generation
                || held.name != name
                || held.named.as_deref() != named
        });
    }

    /// take takes the value `changed` with version that surface sent for name, and returns where it goes; a value whose version is
    /// not newer than the last one of the status goes to no view, and a value of a status that the window does not follow or that a
    /// client of the exposure watches goes to the host.
    pub fn take(&mut self, surface: &str, name: &str, value: &Value, version: u64) -> Taken {
        let key = (surface.to_string(), name.to_string());
        let client = self.clients.contains(&key) || !self.followed.contains_key(&key);
        let views = match self.followed.get_mut(&key) {
            Some(Some((held, _))) if *held >= version => false,
            Some(last) => {
                *last = Some((version, value.clone()));
                true
            }
            None => false,
        };
        Taken { views, client }
    }

    /// value returns the last value that surface sent for name while the window follows it, None before the first one.
    pub fn value(&self, surface: &str, name: &str) -> Option<&Value> {
        self.followed
            .get(&(surface.to_string(), name.to_string()))
            .and_then(|last| last.as_ref())
            .map(|(_, value)| value)
    }

    /// view_ended ends the watches of the documents of the view of surface up to generation, and the follows and the client watches
    /// of the statuses of surface, which the document of the view held.
    pub fn view_ended(&mut self, surface: &str, generation: u64) {
        self.views
            .retain(|held| held.surface != surface || held.generation > generation);
        self.followed.retain(|(held, _), _| held != surface);
        self.clients.retain(|(held, _)| held != surface);
    }

    /// keep keeps the watches of the views, the follows and the client watches of the surfaces that placed holds.
    pub fn keep(&mut self, placed: impl Fn(&str) -> bool) {
        self.views.retain(|held| placed(&held.surface));
        self.followed.retain(|(held, _), _| placed(held));
        self.clients.retain(|(held, _)| placed(held));
    }
}

/// Owner is the owner of a status that a view follows: the core, or the loaded plugin that declares it, the plugin of the view or
/// a plugin that the view treats as a dependency.
#[derive(Clone, Debug, PartialEq)]
pub enum Owner {
    Core,
    Plugin(String),
}

/// name returns the name of the params of the view call command, a status watch or unwatch, and refuses a name that is empty or no
/// text.
pub fn name<'a>(command: &str, params: &'a Value) -> Result<&'a str, String> {
    params["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("view call {command} requires a non-empty name"))
}

impl Model {
    /// status_owner returns the owner of the status name that the view call command of a view of plugin follows, a core status, a
    /// status of plugin, or a status of a plugin that plugin treats as a dependency, and refuses a name of another owner
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    pub fn status_owner(&self, command: &str, plugin: &str, name: &str) -> Result<Owner, String> {
        self.declared_status(command, plugin, name)
            .map(|(owner, _)| owner)
    }

    /// watched_status returns the owner of the status name that a watch of a view of plugin follows, as status_owner does, and also
    /// refuses a name that its owner does not declare: a name of the core that the workbench does not declare, of plugin that the
    /// declarations of its views do not hold, or of a dependency that its `exposes.status` does not declare.
    pub fn watched_status(&self, plugin: &str, name: &str) -> Result<Owner, String> {
        match self.declared_status(WATCH, plugin, name)? {
            (owner, true) => Ok(owner),
            (_, false) => Err(format!("view call {WATCH} {name} is not a declared status")),
        }
    }

    /// declared_status returns the owner of the status name that the view call command of a view of plugin follows and whether
    /// the owner declares it, and refuses a name whose owner is neither the core, plugin nor a plugin that plugin treats as a
    /// dependency.
    fn declared_status(
        &self,
        command: &str,
        plugin: &str,
        name: &str,
    ) -> Result<(Owner, bool), String> {
        if name.starts_with("core.") {
            let declared = crate::declarations::declarations().is_status(name);
            return Ok((Owner::Core, declared));
        }
        let owner = self
            .plugins
            .iter()
            .filter(|loaded| {
                name.strip_prefix(loaded.id.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
            })
            .max_by_key(|loaded| loaded.id.len());
        let neither = || {
            format!(
                "view call {command} {name} is neither a core status nor a status of {plugin} or of its dependencies"
            )
        };
        let Some(owner) = owner else {
            return Err(neither());
        };
        let declared = if owner.id == plugin {
            declares(&declarations_of(owner)?, "status", name)
        } else if self.dependency_plugins(plugin).contains(&owner.id) {
            owner
                .exposes
                .get("status")
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().any(|entry| entry["name"] == name))
        } else {
            return Err(neither());
        };
        Ok((Owner::Plugin(owner.id.clone()), declared))
    }

    /// dependency_plugins returns the loaded plugins that the view of plugin treats as dependencies: each loaded plugin other than
    /// plugin whose package the `dependencies` of plugin name, and the plugin that the applied value of each category setting of
    /// plugin names ([plugin.json](../../../docs/spec/plugins.md#pluginjson),
    /// [plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    pub fn dependency_plugins(&self, plugin: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let Some(loaded) = self.plugins.iter().find(|loaded| loaded.id == plugin) else {
            return found;
        };
        for (id, package) in &self.packages {
            if id != plugin && loaded.dependencies.contains_key(package) {
                found.insert(id.clone());
            }
        }
        let prefix = format!("{plugin}.");
        for setting in &self.plugin_settings {
            if !setting.key.starts_with(&prefix) || !matches!(setting.form, Form::Plugin(_)) {
                continue;
            }
            if let Value::String(id) = self.applied(&setting.key).0
                && id != plugin
            {
                found.insert(id);
            }
        }
        found
    }
}

/// named_surface returns the surface that the params of the watch of a view of plugin name for a status of owner, None for params
/// without surface, and refuses a surface that is not a surface of the plugin of the view for a core status, or of owner for a
/// status of a plugin, in the placement held.
pub fn named_surface(
    params: &Value,
    plugin: &str,
    owner: &Owner,
    held: &Held,
    is_spec_surface: impl Fn(&str, &str) -> bool,
) -> Result<Option<String>, String> {
    let Some(named) = params.get("surface") else {
        return Ok(None);
    };
    let expected = match owner {
        Owner::Core => plugin,
        Owner::Plugin(owner) => owner.as_str(),
    };
    let placed = named.as_str().filter(|named| {
        held.surfaces.iter().any(|placed| {
            placed["id"].as_str() == Some(*named) && placed["plugin"].as_str() == Some(expected)
        // A spec tab of the plugin of the view is a surface of the window from the frame that mounts it: the service hears ui.mounted
        // then, before a placement answered with the start values that held keeps, so the tab that the window holds decides.
        }) || (expected == plugin && is_spec_surface(plugin, named))
    });
    match placed {
        Some(named) => Ok(Some(named.to_string())),
        None => {
            let shown = named
                .as_str()
                .map_or_else(|| named.to_string(), str::to_string);
            Err(format!(
                "view call {WATCH} surface {shown} is not a surface of {expected}"
            ))
        }
    }
}
