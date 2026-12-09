//! The projects of a window through the host: a folder that the project home adds as a project, with its issued ids, the layout
//! of its first space and its color ([project folder](../../../docs/spec/projects.md#project-folder)), and the open of a stored
//! project, which the host calls `projectOpen` and `projectShown` carry out
//! ([project opening](../../../docs/spec/projects.md#project-opening)), and the removal of a project from the registry
//! ([settings](../../../docs/spec/projects.md#settings)).

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::{host_calls::Calls, shell::Project};

/// NEW_FOLDER_NAME is the folder name that the save panel of `core.home.add` suggests for a new project folder.
pub const NEW_FOLDER_NAME: &str = "my-project";

/// PROJECT_OPEN_COLOR is the color of a project that `core.project.open` opens without one, as the page and mygo give it.
pub const PROJECT_OPEN_COLOR: &str = "#ffb36b";

/// open_color returns the color of the project that `core.project.open {root, color}` opens: a color of the form `#rrggbb`, in
/// either letter case, which every workbench draws, or `PROJECT_OPEN_COLOR` when params give none. Any other color, the empty text
/// too, is refused with the text of invalid params ([project folder](../../../docs/spec/projects.md#project-folder)).
pub fn open_color(params: &Value) -> Result<String, String> {
    match params.get("color") {
        None => Ok(PROJECT_OPEN_COLOR.to_string()),
        Some(Value::String(color))
            if color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            Ok(color.clone())
        }
        Some(_) => Err("color must have the form #rrggbb".to_string()),
    }
}

/// repository_name returns the git address without its surrounding spaces and the name of its repository: the part after its last
/// `/` or `:` once the address has lost its trailing `/` and then its `.git` suffix. An empty address, an address that starts with
/// `-`, which git would read as an option, and an address without a name are refused
/// ([project folder](../../../docs/spec/projects.md#project-folder)).
pub fn repository_name(address: &str) -> Result<(&str, &str), String> {
    let address = address.trim();
    if address.is_empty() {
        return Err("the address is empty".into());
    }
    if address.starts_with('-') {
        return Err("the address starts with -".into());
    }
    let path = address.trim_end_matches('/');
    // default: an address without the suffix .git names the repository by its last part.
    let path = path.strip_suffix(".git").unwrap_or(path);
    // default: an address without a separator is its own name.
    let name = path.rsplit(['/', ':']).next().unwrap_or(path);
    if name.is_empty() {
        return Err("the address has no repository name".into());
    }
    Ok((address, name))
}

/// TINTS are the colors of new projects in the order in which a new project takes them.
pub const TINTS: [&str; 5] = ["#ffb36b", "#7fe3b0", "#7db4ff", "#e08bd8", "#f2d16b"];

/// project_color returns the color of a new project: the first tint that no color of used names, and the first tint when every
/// tint is used.
pub fn project_color<'a>(used: impl IntoIterator<Item = &'a str> + Clone) -> &'static str {
    TINTS
        .into_iter()
        .find(|tint| !used.clone().into_iter().any(|color| color == *tint))
        // default: when every tint is used the next project takes the first tint again.
        .unwrap_or(TINTS[0])
}

/// ALPHABET is the alphabet of the body of an issued id: the letters and the digits 2 to 7, without 0 and 1, which read as o and l.
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Random is the source of the random bytes of new ids, a function that fills its buffer or fails with its error. A source is no
/// part of what a window shows, so every two sources are equal and the comparison of two models compares what they show; the
/// derived comparison of function addresses would not be meaningful, because one function can have several addresses.
#[derive(Clone, Copy)]
pub struct Random(pub fn(&mut [u8]) -> Result<(), String>);

impl PartialEq for Random {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Random {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Random")
    }
}

/// system_random fills bytes from the random source of the system.
pub fn system_random(bytes: &mut [u8]) -> Result<(), String> {
    getrandom::fill(bytes).map_err(|error| format!("the random source of the system: {error}"))
}

/// issue_id returns an id of prefix, `prj-`, `spc-`, `tab-` or `req-`, and six characters of ALPHABET from the random source random,
/// which taken does not hold: random ids of 30 bits can repeat, and an id that another target holds would address both, so a taken
/// id is drawn again.
pub fn issue_id(
    prefix: &str,
    taken: &dyn Fn(&str) -> bool,
    random: Random,
) -> Result<String, String> {
    loop {
        let mut bytes = [0u8; 6];
        (random.0)(&mut bytes)?;
        let id: String = prefix
            .chars()
            .chain(
                bytes
                    .iter()
                    .map(|byte| ALPHABET[usize::from(*byte) % 32] as char),
            )
            .collect();
        if !taken(&id) {
            return Ok(id);
        }
    }
}

/// NewProject is the record of a folder that the project home adds as a project before the folder is known: its issued project
/// and space ids, its color and the layout of its first space.
#[derive(Clone, Debug, PartialEq)]
pub struct NewProject {
    pub id: String,
    pub space: String,
    pub color: String,
    pub layout: Value,
}

impl NewProject {
    /// record returns the project record of folder, the answer `{root, identity}` of the host: its title is the last element of
    /// the root, and it has one space SPACE1, which is active, the space counter 1 and no settings.
    pub fn record(&self, folder: &Value) -> Result<Value, String> {
        let text = |key: &str| {
            folder[key]
                .as_str()
                .ok_or_else(|| format!("the folder {folder} has no text {key}"))
        };
        let (root, identity) = (text("root")?, text("identity")?);
        let title = root
            .rsplit(['/', '\\'])
            .find(|element| !element.is_empty())
            .ok_or_else(|| format!("the folder {root} has no name"))?;
        Ok(json!({
            "id": self.id,
            "root": root,
            "identity": identity,
            "title": title,
            "color": self.color,
            "named": 1,
            "spaces": [{"id": self.space, "title": "SPACE1", "layout": self.layout}],
            "activeSpaceId": self.space,
            "settings": {},
        }))
    }
}

/// read_project returns the project of a record of the workspace snapshot: its id, title and root, its pin, which a record
/// without one reports false ([project home](../../../docs/spec/projects.md#project-home)), and the settings of its folder.
pub fn read_project(record: &Value) -> Result<Project, String> {
    let text = |key: &str| {
        record[key]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("the project record {record} has no text {key}"))
    };
    let pinned = match record.get("pinned") {
        None => false,
        Some(pinned) => pinned
            .as_bool()
            .ok_or_else(|| format!("the project record {record} has the pin {pinned}"))?,
    };
    // A project whose settings file the host refused has settingsError in place of settings (docs/spec/projects.md#persistence).
    let settings = match (record.get("settings"), record.get("settingsError")) {
        (Some(Value::Object(settings)), None) => settings.clone(),
        (None, Some(_)) => Map::new(),
        _ => {
            return Err(format!(
                "the project record {record} has neither settings nor settingsError"
            ));
        }
    };
    Ok(Project {
        id: text("id")?,
        title: text("title")?,
        root: text("root")?,
        pinned,
        record: record.clone(),
        settings,
    })
}

/// Added is the answer of an add: the stored project and its open.
#[derive(Clone, Debug, PartialEq)]
pub struct Added {
    pub project: Project,
    pub opened: Result<Opened, String>,
}

/// add_through adds folder, the answer `{root, identity}` of the host, as the project new through calls: `workspace add` stores the
/// record, or answers the stored project of the same root or identity, which opens again; the snapshot of the workspace gives the
/// stored project with the settings of its folder; and the project opens as open_through opens it, in a separate window when
/// separate holds.
pub fn add_through(
    calls: &Calls,
    folder: &Value,
    new: &NewProject,
    separate: bool,
    before: &Before,
) -> Result<Added, String> {
    let record = new.record(folder)?;
    let stored = calls("workspace", json!({"kind": "add", "project": record}))?;
    let id = stored["id"]
        .as_str()
        .ok_or_else(|| format!("workspace add answered {stored}, which has no id"))?;
    let snapshot = calls("workspace", json!({"kind": "snapshot"}))?;
    let record = snapshot["projects"]
        .as_array()
        .and_then(|projects| projects.iter().find(|project| project["id"] == id))
        .ok_or_else(|| format!("Unknown project: {id}"))?;
    let project = read_project(record)?;
    let opened = Opening::of(&project, separate)
        .and_then(|opening| open_through(calls, &opening.after(before)));
    Ok(Added { project, opened })
}

/// Before is what an open does with the project that the window shows: `kept` names that project and its stored geometry, `None`
/// on the project home, and `replaced` names it in the opening mode `replace`
/// ([project opening](../../../docs/spec/projects.md#project-opening), [settings](../../../docs/spec/projects.md#settings)).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Before {
    pub kept: Option<(String, Option<Value>)>,
    pub replaced: Option<String>,
}

/// Opening is the open of one stored project: its id, its root and stored identity, the arguments of the host calls `projectOpen`
/// and `projectShown`, and what the open does with the project that the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub id: String,
    pub root: String,
    pub identity: String,
    pub open: Value,
    pub shown: Value,
    pub before: Before,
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
        let identity = project.record["identity"]
            .as_str()
            .ok_or_else(|| format!("project {root} has no stored identity"))?;
        // default: a project that no window has shown yet has no stored geometry, and the host places its window.
        let geometry = project
            .record
            .get("geometry")
            .cloned()
            // default: a project that stores no geometry has the geometry null.
            .unwrap_or(Value::Null);
        Ok(Self {
            open: json!({"id": id, "root": root, "separate": separate, "geometry": geometry}),
            shown: json!({"project": {"id": id, "root": root, "title": title}}),
            id: id.clone(),
            root: root.clone(),
            identity: identity.to_string(),
            before: Before::default(),
        })
    }

    /// after returns the open that does before with the project that the window shows; the open of the shown project itself
    /// replaces nothing.
    pub fn after(mut self, before: &Before) -> Self {
        self.before = Before {
            kept: before.kept.clone(),
            replaced: before
                .replaced
                .clone()
                .filter(|replaced| *replaced != self.id),
        };
        self
    }
}

/// Opened is the answer of an open: the geometry that it stored for the project that the window showed, whether this window
/// shows the project, the project that it released in the opening mode `replace`, the time of the open, and the outcome of the
/// write of that time as the last-opened time of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub kept: Option<(String, Value)>,
    pub local: bool,
    pub released: Option<String>,
    pub at: u64,
    pub stamped: Result<(), String>,
}

/// keep_geometry stores the size and position of the window, `windowState`, as the geometry of the project that kept names, unless
/// the window state is null or the stored geometry of that project, and returns the geometry that it stored
/// ([project opening](../../../docs/spec/projects.md#project-opening)).
fn keep_geometry(
    calls: &Calls,
    kept: &Option<(String, Option<Value>)>,
) -> Result<Option<(String, Value)>, String> {
    let Some((id, last)) = kept else {
        return Ok(None);
    };
    let geometry = calls("windowState", Value::Null)?;
    if geometry.is_null() || last.as_ref() == Some(&geometry) {
        return Ok(None);
    }
    let patch = json!({"kind": "patch", "id": id, "patch": {"geometry": geometry}});
    calls("workspace", patch)?;
    Ok(Some((id.clone(), geometry)))
}

/// open_through opens opening through calls: it checks the identity of the folder of the project through `projectFolder`, then
/// stores the geometry of the project that the window shows, then `projectOpen` records the ownership of the project, and for a
/// project that this window owns `projectRelease` releases the project that the open replaces and `projectShown` commits the
/// project as the shown project. A failed commit releases the owner that the open staged. The open then stores its time as the
/// last-opened time of the project, also when another window shows it.
pub fn open_through(calls: &Calls, opening: &Opening) -> Result<Opened, String> {
    // A folder of another identity is another directory at the stored root, so the open fails before the window changes
    // (docs/spec/projects.md#project-opening).
    let folder = calls("projectFolder", json!(opening.root))?;
    if folder["identity"].as_str() != Some(opening.identity.as_str()) {
        return Err(format!("Project directory has changed: {}", opening.root));
    }
    let kept = keep_geometry(calls, &opening.before.kept)?;
    let answer = calls("projectOpen", opening.open.clone())?;
    let flag = |key: &str| {
        answer[key]
            .as_bool()
            .ok_or_else(|| format!("projectOpen answered {answer}, which has no boolean {key}"))
    };
    let (local, staged) = (flag("local")?, flag("staged")?);
    // The replaced project leaves this window and stays in the registry with its saved state
    // (docs/spec/projects.md#settings).
    let released = opening.before.replaced.clone().filter(|_| local);
    if let Some(replaced) = &released {
        calls("projectRelease", json!(replaced))?;
    }
    if local && let Err(error) = calls("projectShown", opening.shown.clone()) {
        if staged {
            calls("projectRelease", json!(opening.id))
                .map_err(|release| format!("{error}; projectRelease: {release}"))?;
        }
        return Err(error);
    }
    // The time in whole milliseconds since the epoch, an integer, which JSON carries exactly.
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("the system clock is before 1970: {error}"))?
        .as_millis();
    let at = u64::try_from(at)
        .map_err(|_| format!("the system clock is {at} ms after 1970, past what a u64 holds"))?;
    let patch = json!({"kind": "patch", "id": opening.id, "patch": {"lastOpened": at}});
    let stamped = calls("workspace", patch).map(|_| ());
    Ok(Opened {
        kept,
        local,
        released,
        at,
        stamped,
    })
}

/// remove_through removes the project id from the registry through calls, as the project home and the close of a project tab
/// remove it ([settings](../../../docs/spec/projects.md#settings)): `projectRemoveAsk` asks the window that shows the project, which
/// answers false when a kept tab keeps the project; `projectRelease` ends the ownership of the project; and `workspace remove`
/// deletes the record and its spaces and leaves the folder. It answers whether the project was removed.
pub fn remove_through(calls: &Calls, id: &str) -> Result<bool, String> {
    match calls("projectRemoveAsk", json!(id))? {
        Value::Bool(false) => return Ok(false),
        Value::Bool(true) => {}
        answer => {
            return Err(format!(
                "projectRemoveAsk answered {answer}, which is no boolean"
            ));
        }
    }
    calls("projectRelease", json!(id))?;
    calls("workspace", json!({"kind": "remove", "id": id}))?;
    Ok(true)
}
