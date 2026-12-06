//! The read of the workspace snapshot of the host ([persistence](../../../docs/spec/projects.md#persistence)): the window reads
//! `workspace {kind: snapshot}` at its start and at each `workspace-changed`, which the host sends after every write of the registry,
//! the settings or the plugin keys, also after a write of this window. The snapshot is `{projects, common, pluginData}`, with
//! `projectsError` and `settingsError` when the host refused `projects.json` or `settings.json`, and `pluginDataError` in place of
//! `pluginData` when it refused `plugin-data.json` ([plugin data](../../../docs/spec/plugins.md#plugin-data)).

use serde_json::Value;

use crate::{
    project_data::Write,
    projects::read_project,
    shell::{Model, Project},
};

/// The members of a project record that the window writes for a project that it holds: its layout is the one that the window draws,
/// and a stored record that a write of the window has not reached yet must not take it back.
const HELD: [&str; 3] = ["spaces", "activeSpaceId", "named"];

impl Model {
    /// take_snapshot takes the workspace snapshot snapshot: the projects of the registry in its order, the common settings and the
    /// plugin keys. A project that the window holds keeps the spaces, the active space and the named counter that the window holds;
    /// a project that the registry no longer holds leaves the project tabs, and the window shows the project home when it was the
    /// shown one, and a retain is due. Each error of the snapshot shows once, until a snapshot without it. A snapshot of another
    /// form changes nothing. It returns whether the snapshot changed what the window holds, so that a snapshot that changes nothing
    /// draws nothing. From the first snapshot on, the window tells the host the diagnostic settings that it holds. A write of the
    /// project data that the store has not answered stays in the record of its project, since the read can stand before it, and the
    /// host answers the write with `workspace-changed` again ([project data](../../../docs/spec/plugins.md#project-data)).
    pub fn take_snapshot(&mut self, snapshot: &Value) -> Result<bool, String> {
        let form = || format!("the workspace snapshot has another form: {snapshot}");
        let records = snapshot["projects"].as_array().ok_or_else(form)?;
        let common = snapshot["common"].as_object().ok_or_else(form)?.clone();
        let plugin_data = match (snapshot.get("pluginData"), snapshot.get("pluginDataError")) {
            (Some(Value::Object(data)), None) => Ok(data.clone()),
            (None, Some(Value::String(error))) => Err(error.clone()),
            (None, None) => {
                return Err(format!(
                    "the workspace snapshot has neither pluginData nor pluginDataError: {snapshot}"
                ));
            }
            _ => return Err(form()),
        };
        let mut errors = Vec::new();
        for key in ["projectsError", "settingsError"] {
            match snapshot.get(key) {
                None => {}
                Some(Value::String(error)) => errors.push(error.clone()),
                Some(_) => return Err(form()),
            }
        }
        if let Err(error) = &plugin_data {
            errors.push(error.clone());
        }
        let mut projects = records
            .iter()
            .map(read_project)
            .collect::<Result<Vec<Project>, String>>()?;
        for project in &mut projects {
            let held = self.open.contains(&project.id);
            let Some(old) = self.projects.iter().find(|old| old.id == project.id) else {
                continue;
            };
            if !held {
                continue;
            }
            for key in HELD {
                match old.record.get(key) {
                    Some(value) => project.record[key] = value.clone(),
                    None => {
                        if let Some(record) = project.record.as_object_mut() {
                            record.remove(key);
                        }
                    }
                }
            }
        }
        for write in &self.data_held {
            if let Some(project) = projects
                .iter_mut()
                .find(|project| project.id == write.project)
            {
                hold_write(project, write)?;
            }
        }
        let stored = |id: &String| projects.iter().any(|project| &project.id == id);
        let held = self.open.len();
        self.open.retain(stored);
        let mut changed = self.open.len() != held;
        if self.shown.as_ref().is_some_and(|shown| !stored(shown)) {
            self.shown = None;
            changed = true;
        }
        changed |=
            self.projects != projects || self.common != common || self.plugin_data != plugin_data;
        let held: Vec<String> = self
            .projects
            .iter()
            .map(|project| project.id.clone())
            .collect();
        self.projects = projects;
        self.leave_projects(&held);
        self.common = common;
        self.plugin_data = plugin_data;
        for error in &errors {
            if !self.snapshot_errors.contains(error) {
                self.fail("workspace", error.clone());
                changed = true;
            }
        }
        self.snapshot_errors = errors;
        self.settings_read();
        Ok(changed)
    }
}

/// hold_write puts the entry of write, which the store has not answered, as its key of the project data of its plugin into the stored
/// record of project, and refuses a record whose `plugins` or plugin member is no object.
fn hold_write(project: &mut Project, write: &Write) -> Result<(), String> {
    let place = format!("the stored project {}", project.id);
    let plugins = project
        .record
        .as_object_mut()
        .ok_or_else(|| format!("{place} is no object"))?
        .entry("plugins")
        .or_insert_with(|| Value::Object(Default::default()));
    let own = plugins
        .as_object_mut()
        .ok_or_else(|| format!("{place}: plugins is no object"))?
        .entry(write.plugin.as_str())
        .or_insert_with(|| Value::Object(Default::default()));
    own.as_object_mut()
        .ok_or_else(|| format!("{place}: plugins.{} is no object", write.plugin))?
        .insert(write.key.clone(), write.entry.clone());
    Ok(())
}
