//! The rename of a project tab, a space tab or a group name in place ([headers](../../../docs/spec/groups.md#headers)): a double press
//! on the tab or the name runs `core.rename.begin`, which puts the rename field in its place with the current name, each typed text runs
//! `core.rename.set`, Enter and the loss of the focus run `core.rename.commit`, which saves the name without the white space at both
//! ends and keeps the old one for an empty name, and Escape runs `core.rename.cancel`. A project stores its title through the host, and
//! a space and a group store theirs with the layout of the project. `core.rename` reports the rename in progress.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{layout::spaces::rename_space, shell::Model};

/// RENAME_COMMANDS are the commands that [Model::rename_command] runs.
pub const RENAME_COMMANDS: [&str; 5] = [
    "core.rename.begin",
    "core.rename.set",
    "core.rename.cancel",
    "core.space.rename",
    "core.group.rename",
];

/// Renaming is the rename in progress: the kind of its target, `project`, `space` or `group`, the id of the target and the value of
/// the field.
#[derive(Clone, Debug, PartialEq)]
pub struct Renaming {
    pub kind: String,
    pub id: String,
    pub value: String,
}

/// Committed is the name that `core.rename.commit` saves: the title of a project, which the host stores, or nothing more to store.
#[derive(Clone, Debug, PartialEq)]
pub enum Committed {
    Project { id: String, title: String },
    Stored,
}

impl Model {
    /// rename_command runs the command command of [RENAME_COMMANDS] with params on the plane of the size plane and returns its answer.
    pub fn rename_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{command}: the parameter {key} is no text"))
        };
        match command {
            "core.rename.begin" => {
                let (kind, id) = (text("kind")?, text("id")?);
                let value = self.rename_target(&kind, &id, plane)?;
                self.renaming = Some(Renaming { kind, id, value });
            }
            "core.rename.set" => {
                let value = text("value")?;
                self.renaming.as_mut().ok_or_else(nothing_renamed)?.value = value;
            }
            "core.rename.cancel" => {
                self.renaming.take().ok_or_else(nothing_renamed)?;
            }
            "core.space.rename" => self.rename_shown_space(&text("id")?, &text("title")?)?,
            "core.group.rename" => {
                let group = text("group")?;
                let name = self.rename_group(&group, &text("name")?, plane)?;
                return Ok(json!({"group": group, "name": name}));
            }
            _ => return Err(format!("{command} is no rename command")),
        }
        Ok(Value::Null)
    }

    /// commit_rename ends the rename in progress and saves its value without the white space at both ends: an empty name keeps the old
    /// one, a space and a group store the name with the layout, and a project answers the title that the host stores.
    pub fn commit_rename(&mut self, plane: Option<Size<Pixels>>) -> Result<Committed, String> {
        let renaming = self.renaming.take().ok_or_else(nothing_renamed)?;
        let title = renaming.value.trim().to_string();
        if title.is_empty() {
            return Ok(Committed::Stored);
        }
        match renaming.kind.as_str() {
            "project" => Ok(Committed::Project {
                id: renaming.id,
                title,
            }),
            "group" => self
                .rename_group(&renaming.id, &title, plane)
                .map(|_| Committed::Stored),
            _ => self
                .rename_shown_space(&renaming.id, &title)
                .map(|_| Committed::Stored),
        }
    }

    /// project_rename returns the project and the title of `core.project.rename {id, title}`, or refuses a project that the workspace
    /// does not hold.
    pub fn project_rename(&self, params: &Value) -> Result<(String, String), String> {
        const COMMAND: &str = "core.project.rename";
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{COMMAND}: the parameter {key} is no text"))
        };
        let id = text("id")?;
        self.project(&id)
            .ok_or_else(|| format!("no project {id}"))?;
        Ok((id, text("title")?))
    }

    /// take_title puts the title title, which the host stored for the project id, into the model.
    pub fn take_title(&mut self, id: &str, title: &str) -> Result<(), String> {
        let project = self
            .projects
            .iter_mut()
            .find(|project| project.id == id)
            .ok_or_else(|| format!("no project {id}"))?;
        project.title = title.to_string();
        project.record["title"] = json!(title);
        Ok(())
    }

    /// rename_status returns the value of `core.rename`: the target and the value of the rename in progress, or null.
    pub fn rename_status(&self) -> Value {
        self.renaming.as_ref().map_or(
            Value::Null,
            |renaming| json!({"kind": renaming.kind, "id": renaming.id, "value": renaming.value}),
        )
    }

    /// rename_target returns the current name of the target kind id of a rename: a project of the workspace, a space of the shown
    /// project or a group card of the shown space.
    fn rename_target(
        &self,
        kind: &str,
        id: &str,
        plane: Option<Size<Pixels>>,
    ) -> Result<String, String> {
        match kind {
            "project" => self
                .project(id)
                .map(|project| project.title.clone())
                .ok_or_else(|| format!("no project {id}")),
            "space" => self
                .opened()
                // silent: an id that names no space of the shown project is refused as no space.
                .and_then(|project| crate::layout::spaces::space_in(&project.record, id).ok())
                .ok_or_else(|| format!("no space {id}"))
                .and_then(|space| {
                    space["title"]
                        .as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("space {id} has no text title"))
                }),
            "group" => {
                let tree = self.plane_tree(plane)?;
                match tree.is_group(id) {
                    // default: a group without a name has the empty name.
                    true => Ok(tree.name(id).unwrap_or_default()),
                    false => Err(format!("no group {id}")),
                }
            }
            _ => Err(format!("unknown rename target {kind}")),
        }
    }

    /// rename_shown_space sets the title of the space id of the shown project, which the layout write of the change stores.
    fn rename_shown_space(&mut self, id: &str, title: &str) -> Result<(), String> {
        let shown = self.shown.clone();
        let project = self
            .projects
            .iter_mut()
            .find(|project| Some(&project.id) == shown.as_ref())
            .ok_or_else(|| "no project is shown".to_string())?;
        rename_space(&mut project.record, id, title)
    }

    /// rename_group sets the name of the group card id of the shown space and stores the layout when the name changes, and returns
    /// the name without the white space at both ends.
    fn rename_group(
        &mut self,
        id: &str,
        name: &str,
        plane: Option<Size<Pixels>>,
    ) -> Result<String, String> {
        let mut tree = self.plane_tree(plane)?;
        if !tree.holds(id) {
            return Err(self.out_of_layout(id));
        }
        let before = tree.name(id);
        let name = tree.rename(id, name)?;
        if before.as_deref() != Some(name.as_str()) {
            self.store_layout(&tree, &[])?;
        }
        Ok(name)
    }
}

/// nothing_renamed is the refusal of a rename command while nothing is renamed.
fn nothing_renamed() -> String {
    "nothing is being renamed".to_string()
}
