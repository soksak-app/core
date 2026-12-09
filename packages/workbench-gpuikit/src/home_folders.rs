//! The checks of the rows of the project home ([project home](../../../docs/spec/projects.md#project-home)): the folder of each
//! project, which the host checks through `projectFolder` each time the home is shown and each time the projects change, and the
//! stored layout of the active space of each project, which the home validates as opening that space does. A folder that the host
//! cannot read marks its row, shows the reason of its message as an error of the place `home project <root>`, and refuses the open
//! of its project with the message. A stored layout that fails marks its row and shows its error once as an error of the place
//! `home layout <root>` ([persistence](../../../docs/spec/projects.md#persistence)); `core.home` reports both checks.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::{
    layout::stored::{LoadedPlugin, check_stored_layers, check_stored_layout},
    plugin_counts::plugins_status,
    shell::{Model, Project},
};

/// FOLDER_REASONS are the prefixes of the folder messages of the host (`workspace.folder.messages` of
/// [host contract](../../../docs/spec/host-contract.md)) with the reason that the error of the row shows; the row shows the path, so a
/// reason holds no path.
const FOLDER_REASONS: [(&str, &str); 3] = [
    ("project directory does not exist: ", "폴더가 없습니다."),
    (
        "project directory is not readable: ",
        "폴더를 읽을 권한이 없습니다.",
    ),
    ("not a project directory: ", "폴더가 아니라 파일입니다."),
];

/// folder_reason returns the reason of the folder message message: the reason of its declared prefix, or the message itself after
/// the line that the folder cannot be checked.
pub fn folder_reason(message: &str) -> String {
    FOLDER_REASONS
        .iter()
        .find(|(prefix, _)| message.starts_with(prefix))
        .map_or_else(
            || format!("폴더를 확인할 수 없습니다: {message}"),
            |(_, reason)| reason.to_string(),
        )
}

/// folder_place returns the place of the error of the folder root.
fn folder_place(root: &str) -> String {
    format!("home project {root}")
}

/// layout_place returns the place of the error of the stored layout of the project of root.
fn layout_place(root: &str) -> String {
    format!("home layout {root}")
}

/// HomeFolders holds the folder checks of the project home: the answer of the latest settled check of each folder, None for a
/// readable folder and the message of the host otherwise, the number of the latest check of each folder, whose answer alone settles
/// it, the count of the checks, and the folders of the round of checks that the home asked last, None until the home is shown again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeFolders {
    pub settled: HashMap<String, Option<String>>,
    latest: HashMap<String, u64>,
    count: u64,
    asked: Option<Vec<String>>,
    /// shown holds the error of the stored layout that the window shows for each project root.
    shown: HashMap<String, String>,
}

impl Model {
    /// folder_round returns the folders that the home checks now, each with the number of its check, or None when the home asked for
    /// these folders already since it was shown. A folder that no project holds any more leaves the checks with its error.
    pub fn folder_round(&mut self) -> Option<Vec<(String, u64)>> {
        let roots: Vec<String> = self
            .projects
            .iter()
            .map(|project| project.root.clone())
            .collect();
        if self.folders.asked.as_ref() == Some(&roots) {
            return None;
        }
        let gone: Vec<String> = self
            .folders
            .latest
            .keys()
            .filter(|root| !roots.contains(root))
            .cloned()
            .collect();
        for root in gone {
            self.folders.latest.remove(&root);
            self.folders.settled.remove(&root);
            self.withdraw(|failure| failure.place == folder_place(&root));
        }
        let round = roots
            .iter()
            .map(|root| {
                self.folders.count += 1;
                self.folders.latest.insert(root.clone(), self.folders.count);
                (root.clone(), self.folders.count)
            })
            .collect();
        self.folders.asked = Some(roots);
        Some(round)
    }

    /// folders_hidden ends the round of the folder checks when the project home is not shown, so the home checks its folders again
    /// the next time it is shown.
    pub fn folders_hidden(&mut self) {
        self.folders.asked = None;
    }

    /// settle_folder takes the answer of the check number check of the folder root, the message of the host or None for a readable
    /// folder, when it is the latest check of the folder, and shows its reason as the error of the folder in place of the earlier one.
    pub fn settle_folder(&mut self, root: &str, check: u64, error: Option<String>) {
        if self.folders.latest.get(root) != Some(&check) {
            return;
        }
        let place = folder_place(root);
        self.withdraw(|failure| failure.place == place);
        if let Some(message) = &error {
            self.fail(&place, folder_reason(message));
        }
        self.folders.settled.insert(root.to_string(), error);
    }

    /// preview_error returns the error of the stored layout of the active space of project, None while it passes the check that
    /// opening that space makes.
    pub fn preview_error(&self, project: &Project) -> Option<String> {
        let plugins: Vec<LoadedPlugin> = self
            .plugins
            .iter()
            .map(|plugin| LoadedPlugin {
                id: plugin.id.clone(),
                surface: plugin.surface,
            })
            .collect();
        // The layers of a space are an owned member of format 5 (docs/spec/projects.md#owned-members).
        project.active_space().and_then(|space| {
            check_stored_layout(&space["layout"], &plugins)
                .and_then(|()| match space.get("layers") {
                    Some(layers) => check_stored_layers(layers, &space["layout"], &plugins),
                    None => Ok(()),
                })
                .err()
        })
    }

    /// show_previews shows the error of the stored layout of each project once, as the error of the place `home layout <root>`, in
    /// place of an earlier error of that project, and removes the error of a project whose layout passes or that left the registry.
    pub fn show_previews(&mut self) {
        let errors: HashMap<String, String> = self
            .projects
            .iter()
            .filter_map(|project| Some((project.root.clone(), self.preview_error(project)?)))
            .collect();
        if errors == self.folders.shown {
            return;
        }
        let shown = std::mem::take(&mut self.folders.shown);
        for (root, error) in &shown {
            if errors.get(root) != Some(error) {
                let place = layout_place(root);
                self.withdraw(|failure| failure.place == place);
            }
        }
        for (root, error) in &errors {
            if shown.get(root) != Some(error) {
                self.fail(&layout_place(root), error.clone());
            }
        }
        self.folders.shown = errors;
    }

    /// folder_error returns the message of the host for the folder root, None while its folder is readable or not checked yet.
    pub fn folder_error(&self, root: &str) -> Option<&str> {
        self.folders.settled.get(root).and_then(Option::as_deref)
    }

    /// home_status returns the value of `core.home`: the search text, the project id of the selected row or null, the project ids of
    /// the rows in the order shown, the error of the stored layout of the active space and the folder message of each project by id,
    /// the numbers of the projects and of the projects that a window has open, and the plugin counts.
    pub fn home_status(&self) -> Value {
        let mut preview = Map::new();
        let mut folders = Map::new();
        for project in &self.projects {
            if let Some(error) = self.preview_error(project) {
                preview.insert(project.id.clone(), json!(error));
            }
            if let Some(message) = self.folder_error(&project.root) {
                folders.insert(project.id.clone(), json!(message));
            }
        }
        json!({
            "query": self.query,
            "selected": self.selected_row().map(|project| project.id.clone()),
            "rows": self.matching().iter().map(|project| project.id.clone()).collect::<Vec<_>>(),
            "previewErrors": preview,
            "folderErrors": folders,
            "projects": self.projects.len(),
            "open": self.open.len(),
            "plugins": plugins_status(self.plugin_counts()),
        })
    }
}
