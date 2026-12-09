//! The statuses of the workbench that the model of the window answers alone ([exposure](../../../docs/spec/exposure.md)):
//! `core.screen`, the shown screen and the open modal, `core.projects`, each saved project with its pin and its open state,
//! `core.project`, the shown project, and `core.settings`, the values of the settings.

use serde_json::{Map, Value, json};

use crate::{
    declarations::declarations,
    shell::{Model, Project, Screen},
};

impl Model {
    /// screen_status returns the value of `core.screen`: `home` while the window shows the project home and `workspace` while it
    /// shows a project or the settings tab in front, which is a tab and no modal
    /// ([opening and closing](../../../docs/spec/settings.md#opening-and-closing)), and the open modal: `debug` while the debug view
    /// is open ([debug](../../../docs/spec/debug.md)), `picker` while the selection layer is open, else null.
    pub fn screen_status(&self) -> Value {
        let screen = match self.screen() {
            Screen::Home => "home",
            Screen::Work | Screen::Settings => "workspace",
        };
        let modal = if self.debug.open {
            json!("debug")
        } else if self.picker.is_some() {
            json!("picker")
        } else {
            Value::Null
        };
        json!({"screen": screen, "modal": modal})
    }

    /// projects_status returns the value of `core.projects`: each saved project in the saved order.
    pub fn projects_status(&self) -> Value {
        Value::Array(
            self.projects
                .iter()
                .map(|project| self.project_entry(project))
                .collect(),
        )
    }

    /// project_status returns the value of `core.project`: the project that the window shows, and null on the project home.
    pub fn project_status(&self) -> Value {
        match self.opened() {
            Some(project) if !self.browsing => self.project_entry(project),
            _ => Value::Null,
        }
    }

    /// project_entry returns the entry of project in `core.projects` and `core.project`: its stored record with its pin, false for a
    /// record without one, the form that an unpin stores ([project home](../../../docs/spec/projects.md#project-home)), and whether
    /// it is open.
    fn project_entry(&self, project: &Project) -> Value {
        let mut entry = project.record.clone();
        if let Value::Object(members) = &mut entry {
            members.insert("pinned".into(), json!(project.pinned));
            members.insert("open".into(), json!(self.open.contains(&project.id)));
        }
        entry
    }

    /// settings_status returns the value of `core.settings`: `values`, the applied value of each setting of the declaration and of
    /// the loaded plugins, without a missing plugin setting, which has no value
    /// ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)); `common`, the common value or the default of each;
    /// `project`, the selected project whose values the window applies, or null; `overridden`, the keys that it overrides in their
    /// order; and `saving`, whether a write of the settings is still being saved
    /// ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
    pub fn settings_status(&self) -> Value {
        let missing: Vec<&str> = self.missing().map(|(key, _)| key).collect();
        let mut values = Map::new();
        let mut common = Map::new();
        let keys = declarations().defaults().keys().chain(
            self.defaults
                .keys()
                .filter(|key| !declarations().defaults().contains_key(*key)),
        );
        for key in keys {
            if !missing.contains(&key.as_str()) {
                values.insert(key.clone(), self.applied(key).0);
            }
            let stored = self
                .common
                .get(key)
                // default: a key that the common settings do not store takes its default.
                .unwrap_or_else(|| self.default(key));
            common.insert(key.clone(), stored.clone());
        }
        let project = self.settings_project();
        json!({
            "values": values,
            "common": common,
            "project": project.map(|project| project.id.clone()),
            "overridden": project.map_or_else(Vec::<String>::new, |project| project.settings.keys().cloned().collect()),
            "saving": self.settings_saving > 0,
        })
    }
}
