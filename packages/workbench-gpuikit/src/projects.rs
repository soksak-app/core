//! The projects of a window through the host: the open of a stored project, which the host calls `projectOpen` and
//! `projectShown` carry out ([project opening](../../../docs/spec/projects.md#project-opening)).

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::{host_calls::Calls, shell::Project};

/// Opening is the open of one stored project: its id and the arguments of the host calls `projectOpen` and `projectShown`.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub id: String,
    pub open: Value,
    pub shown: Value,
}

impl Opening {
    /// of returns the open of project, which a separate open asks the host to show in a window of its own when this window
    /// owns another project ([settings](../../../docs/spec/projects.md#settings)). A project whose settings file the host
    /// refused is not opened, and its open fails with that error.
    pub fn of(project: &Project, separate: bool) -> Result<Self, String> {
        if let Some(refused) = project.record.get("settingsError") {
            return Err(refused
                .as_str()
                .map_or_else(|| refused.to_string(), str::to_string));
        }
        let Project {
            id, root, title, ..
        } = project;
        // default: a project that no window has shown yet has no stored geometry, and the host places its window.
        let geometry = project
            .record
            .get("geometry")
            .cloned()
            .unwrap_or(Value::Null);
        Ok(Self {
            open: json!({"request": {"id": id, "root": root, "separate": separate, "geometry": geometry}}),
            shown: json!({"request": {"project": {"id": id, "root": root, "title": title}}}),
            id: id.clone(),
        })
    }
}

/// Opened is the answer of an open: whether this window shows the project, the time of the open, and the outcome of the
/// write of that time as the last-opened time of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub local: bool,
    pub at: f64,
    pub stamped: Result<(), String>,
}

/// open_through opens opening through calls: `projectOpen` records the ownership of the project, and for a project that this
/// window owns `projectShown` commits it as the shown project. A failed commit releases the owner that the open staged. The
/// open then stores its time as the last-opened time of the project, also when another window shows it.
pub fn open_through(calls: &Calls, opening: &Opening) -> Result<Opened, String> {
    let answer = calls("projectOpen", opening.open.clone())?;
    let flag = |key: &str| {
        answer[key]
            .as_bool()
            .ok_or_else(|| format!("projectOpen answered {answer}, which has no boolean {key}"))
    };
    let (local, staged) = (flag("local")?, flag("staged")?);
    if local && let Err(error) = calls("projectShown", opening.shown.clone()) {
        if staged {
            calls("projectRelease", json!({"id": opening.id}))
                .map_err(|release| format!("{error}; projectRelease: {release}"))?;
        }
        return Err(error);
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("the system clock is before 1970: {error}"))?
        .as_millis() as f64;
    let patch =
        json!({"request": {"kind": "patch", "id": opening.id, "patch": {"lastOpened": at}}});
    let stamped = calls("workspace", patch).map(|_| ());
    Ok(Opened { local, at, stamped })
}
