//! The statuses of the workbench that the model of the window answers alone ([exposure](../../../docs/spec/exposure.md)):
//! `core.screen`, the shown screen and the open modal, `core.projects`, each saved project with its pin and its open state,
//! `core.project`, the shown project, `core.settings`, the values of the settings, and `core.window.workbench`, the start of the
//! workbench and its window.

use serde_json::{Map, Value, json};

use crate::{
    declarations::declarations,
    settings_plugins::Form,
    shell::{Model, Project, Screen},
};

/// WindowView is what the window of the last frame showed, which `core.window.workbench` reports: the backing scale of the window,
/// its content size in points, whether the platform presents its frames, and whether it presented a frame of the workbench.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowView {
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub visible: bool,
    pub presented: bool,
}

impl WindowView {
    /// take reads the scale, the content size and the visibility of window; a window that the platform does not present, as when it
    /// is minimized or not shown, is hidden.
    pub fn take(&mut self, window: &gpui_kit::Window) {
        let size = window.viewport_size();
        self.scale = window.scale_factor();
        self.width = f32::from(size.width);
        self.height = f32::from(size.height);
        self.visible = window.is_visible();
    }
}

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
        // A plugin setting without a value has no member in values, and no member in common while the common settings store none
        // ([status](../../../docs/spec/settings.md#status)).
        let choice = |key: &str| {
            self.plugin_settings
                .iter()
                .any(|setting| setting.key == key && matches!(setting.form, Form::Plugin(_)))
        };
        for key in keys {
            let value = self.applied(key).0;
            if !missing.contains(&key.as_str()) && !(value.is_null() && choice(key)) {
                values.insert(key.clone(), value);
            }
            let stored = self
                .common
                .get(key)
                // default: a key that the common settings do not store takes its default.
                .unwrap_or_else(|| self.default(key));
            if !(stored.is_null() && choice(key)) {
                common.insert(key.clone(), stored.clone());
            }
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

    /// workbench_status returns the value of `core.window.workbench`: the start of this build of the workbench and its time, `loading`
    /// until the window presented its first frame and `complete` after it, the visibility of the window, the scheme of the applied
    /// look, whether the debug view or a dialog blurs the workbench, and the backing scale and the content size of the window
    /// ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)). A scheme that the look cannot give yet, before the
    /// host reported the appearance of the system, fails the read.
    pub fn workbench_status(&self) -> Result<Value, String> {
        let scheme = self.look()?.map(|look| look.scheme).ok_or_else(|| {
            "core.window.workbench is read before the host reported the system appearance"
                .to_string()
        })?;
        let view = self.window_view;
        Ok(json!({
            "start": self.start,
            "startedAt": self.started_at,
            "readyState": if view.presented { "complete" } else { "loading" },
            "visibility": if view.visible { "visible" } else { "hidden" },
            "scheme": scheme,
            "background": self.debug.open || !self.modals.is_empty(),
            "scale": view.scale,
            "width": view.width,
            "height": view.height,
        }))
    }
}
