//! The common settings, the project settings and the project list store.
//!
//! `projects.json` in the configuration directory is the project list and `settings.json` is the common settings. The
//! project settings are stored in `.soksak/settings.json` of the project directory.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use crate::framework::{AppHandle, Manager};
use crate::roles::{read_roles, write_roles};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::projects::project_folder;
use crate::windows::{emit_window, opened};

/// Creates the configuration directory and returns the canonical path. An empty path is rejected and not replaced with
/// the current directory. create creates a missing directory with permissions for the current user only
/// (`Platform::create_private_directories`).
pub fn prepare_config_directory(
    path: &Path,
    create: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty() {
        return Err("config directory is required".into());
    }
    create(path)?;
    dunce::canonicalize(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The configuration directory that the host opens without `--config-dir`: the user configuration directory of the
/// system joined with the identifier of this build (docs/spec/projects.md#persistence).
pub fn default_config_directory_in(user_config: &Path) -> PathBuf {
    user_config.join(soksak_sok::identity::identity())
}

/// The common settings that a project setting cannot override (docs/spec/projects.md#persistence). The host sets the
/// window title bar from textSize of the common settings before the page starts
/// (docs/spec/native-surfaces.md#title-bar-height), and the memory of the application that the memory saver settings
/// govern is shared by its projects (docs/spec/settings.md#values). The workbench refuses the same keys.
static GLOBAL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let declaration: Value = serde_json::from_str(WORKBENCH_DECLARATION)
        .expect("the embedded workbench.json parses: make check-exposure holds it to its source");
    match global_keys_of(&declaration) {
        Ok(keys) => keys,
        Err(error) => panic!("{error}"),
    }
});

/// The keys of the setting items with scope global in the settingsPages of a declaration, in page order
/// (docs/spec/settings.md#values). A declaration with the list settings.global is refused.
fn global_keys_of(declaration: &Value) -> Result<Vec<String>, String> {
    if declaration["settings"].get("global").is_some() {
        return Err("workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages".to_string());
    }
    // default: the embedded declaration is checked by check-exposure, so a member that is not a list is absent here.
    let list = |value: &Value, member: &str| value[member].as_array().cloned().unwrap_or_default();
    let mut keys = Vec::new();
    for page in list(declaration, "settingsPages") {
        for section in list(&page, "sections") {
            for item in list(&section, "items") {
                if item["scope"] == "global" {
                    let key = item["key"].as_str().ok_or_else(|| {
                        format!(
                            "workbench.json: a setting item with scope global has no key: {item}"
                        )
                    })?;
                    keys.push(key.to_string());
                }
            }
        }
    }
    if keys.is_empty() {
        return Err("workbench.json declares no setting item with scope global".to_string());
    }
    Ok(keys)
}

/// The copy of `packages/workbench/workbench.json`, which `make check-exposure` holds equal to its source.
pub(crate) const WORKBENCH_DECLARATION: &str = include_str!("workbench.json");

/// The declared chrome metric `name` in points, such as `chrome-h` with the value `38px`. The host does not start without it.
pub(crate) fn declared_chrome_metric(name: &str) -> f64 {
    let declaration: Value = serde_json::from_str(WORKBENCH_DECLARATION)
        .expect("the embedded workbench.json parses: make check-exposure holds it to its source");
    let value = declaration["chrome"][name]
        .as_str()
        // silent: the panic message names the missing metric, and the panic hook records the panic.
        .unwrap_or_else(|| panic!("workbench.json declares no chrome metric {name} as a string"));
    value
        .strip_suffix("px")
        // silent: the panic message names the metric and its value, and the panic hook records the panic.
        .and_then(|points| points.parse::<f64>().ok())
        // silent: the panic message names the metric and its value, and the panic hook records the panic.
        .unwrap_or_else(|| panic!("chrome metric {name} is {value:?}, not a length in px"))
}

/// The keys that a project setting cannot hold.
pub fn global_keys() -> &'static [String] {
    &GLOBAL
}

/// The store of one configuration directory. Write requests run in order.
pub struct Workspace {
    directory: PathBuf,
    writing: Mutex<()>,
    /// The state of the role operations of this session beside the stored record (role_state.rs).
    role: Mutex<crate::role_state::RoleState>,
}

/// A store request. kind is one of snapshot, add, patch, remove, move, settings, tabState, tabStatePut, notices, noticesPut,
/// tabSession, tabSessionPut, tabSessions, tabFiles, tabFilesRemove and tabFilesMove.
#[derive(Deserialize)]
pub struct Request {
    kind: String,
    id: Option<String>,
    #[serde(default, deserialize_with = "crate::arguments::optional_object")]
    project: Option<Value>,
    patch: Option<Map<String, Value>>,
    remove: Option<Vec<String>>,
    delta: Option<i64>,
    tab: Option<String>,
    /// to is the surface to which the operation tabFilesMove moves the tab files of tab (docs/spec/projects.md#persistence).
    to: Option<String>,
    entry: Option<Map<String, Value>>,
    /// notices is the list of noticesPut; an absent member and a JSON null are both None and both refused.
    notices: Option<Value>,
    regions: Option<Map<String, Value>>,
    roles: Option<Map<String, Value>>,
    role: Option<Value>,
    fingerprint: Option<String>,
    /// plugin, key, base and default are the members of the operation pluginData (docs/spec/plugins.md#plugin-data); base and
    /// default keep a JSON null as a value, so only an absent member is None.
    plugin: Option<String>,
    key: Option<String>,
    #[serde(default, deserialize_with = "present_value")]
    base: Option<Value>,
    #[serde(default, deserialize_with = "present_value")]
    default: Option<Value>,
}

/// Deserializes a member that is present, also when it holds null, as Some.
fn present_value<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// Reads the projects of projects.json, which holds them under the `projects` member beside the format member of the
/// stored form (docs/spec/installation.md#stored-data-formats).
pub(crate) fn read_projects(path: &Path) -> Result<Vec<Value>, String> {
    let Some(document) = read_projects_document(path)? else {
        return Ok(vec![]);
    };
    let projects = document
        .get("projects")
        .cloned()
        .unwrap_or_else(|| json!([])); // default: a projects.json without the projects member holds no project.
    serde_json::from_value(projects).map_err(|e| format!("{}: {e}", path.display()))
}

/// Returns the projects when every record has an id, a root and an identity of the platform's form, or the error that names
/// projects.json (docs/spec/projects.md#project-identity).
pub(crate) fn check_projects(registry: &Path, projects: Vec<Value>) -> Result<Vec<Value>, String> {
    let current = crate::platform::current()?;
    for project in &projects {
        let valid = project["id"].as_str().is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        }) && project["root"]
            .as_str()
            .is_some_and(|root| !root.is_empty())
            && project["identity"]
                .as_str()
                .is_some_and(|identity| !identity.is_empty());
        if !valid {
            return Err(format!("{}: invalid project record", registry.display()));
        }
        let (Some(identity), Some(root)) = (project["identity"].as_str(), project["root"].as_str())
        else {
            return Err(format!("{}: invalid project record", registry.display()));
        };
        if !current.is_valid_directory_identity(identity) {
            return Err(format!(
                "projects.json: project {root} has the identity {identity}, not {}",
                current.directory_identity_form()
            ));
        }
    }
    Ok(projects)
}

/// The project list with the settings of each project, and the common settings. A refused projects.json is reported as
/// projectsError with no project and a refused settings.json as settingsError with no common setting, so the page starts
/// and shows each error; every write reads the file again and fails with its error without changing it
/// (docs/spec/projects.md#settings).
fn snapshot(directory: &Path, listed: Result<Vec<Value>, String>) -> Result<Value, String> {
    let mut document = Map::new();
    let mut projects = match listed {
        Ok(projects) => projects,
        Err(error) => {
            document.insert("projectsError".into(), error.into());
            vec![]
        }
    };
    let mut common = match common_settings(&directory.join("settings.json")) {
        Ok(common) => common.unwrap_or_default(), // default: a missing settings.json holds no common settings.
        Err(error) => {
            document.insert("settingsError".into(), error.into());
            Map::new()
        }
    };
    for project in &mut projects {
        let path = Path::new(project["root"].as_str().ok_or("invalid project root")?)
            .join(".soksak/settings.json");
        // A project settings file that is refused is reported at its project, which the page does not open, so the other
        // projects and the page start (docs/spec/projects.md#settings).
        match project_settings(&path) {
            Ok(settings) => project["settings"] = settings.into(),
            Err(error) => project["settingsError"] = error.into(),
        }
    }
    common.remove("format");
    match read_plugin_data(&directory.join("plugin-data.json")) {
        Ok(plugins) => document.insert("pluginData".into(), plugins.into()),
        Err(error) => document.insert("pluginDataError".into(), error.into()),
    };
    document.insert("projects".into(), projects.into());
    document.insert("common".into(), common.into());
    Ok(Value::Object(document))
}

/// The format of plugin-data.json (docs/spec/installation.md#stored-data-formats).
const PLUGIN_DATA_FORMAT: u64 = 1;

/// Reads the plugin keys of plugin-data.json: an object of plugin ids, each an object of keys. A missing file holds no keys
/// (docs/spec/plugins.md#plugin-data).
fn read_plugin_data(path: &Path) -> Result<Map<String, Value>, String> {
    let Some(document) = read_stored(path, "plugin-data.json", PLUGIN_DATA_FORMAT)? else {
        return Ok(Map::new());
    };
    let plugins = match document.get("plugins") {
        Some(Value::Object(plugins)) if document.len() == 2 => plugins.clone(),
        _ => {
            return Err(format!(
                "{}: plugin-data.json must hold only format and the object plugins",
                path.display()
            ));
        }
    };
    if let Some((plugin, _)) = plugins.iter().find(|(_, keys)| !keys.is_object()) {
        return Err(format!(
            "{}: plugins.{plugin} must be an object",
            path.display()
        ));
    }
    Ok(plugins)
}

/// Stores one entry of a plugin key in plugin-data.json and leaves the other keys. With base and default it stores the entry only when
/// the stored value, or default for a key that stores no entry, equals base as a JSON value, and answers whether it stored the entry
/// (docs/spec/plugins.md#plugin-data).
fn put_plugin_data(path: &Path, req: Request) -> Result<Value, String> {
    let plugin = req
        .plugin
        .filter(|plugin| !plugin.is_empty())
        .ok_or("pluginData requires plugin")?;
    let key = req
        .key
        .filter(|key| !key.is_empty())
        .ok_or("pluginData requires key")?;
    let entry = req
        .entry
        .filter(is_data_entry)
        .ok_or("pluginData requires entry")?;
    if req.base.is_some() != req.default.is_some() {
        return Err("pluginData requires base and default".into());
    }
    let mut plugins = read_plugin_data(path)?;
    let keys = plugins
        .entry(plugin.clone())
        .or_insert_with(|| Value::Object(Map::new())); // default: a plugin that stores no keys starts from none.
    let Value::Object(keys) = keys else {
        return Err(format!(
            "{}: plugins.{plugin} must be an object",
            path.display()
        ));
    };
    if let (Some(base), Some(default)) = (&req.base, &req.default) {
        let standing = keys
            .get(&key)
            .and_then(|stored| stored.get("value"))
            // default: a key that stores no entry stands at the default of its declaration, which the request carries.
            .unwrap_or(default);
        if !same_value(standing, base) {
            return Ok(false.into());
        }
    }
    keys.insert(key.clone(), Value::Object(entry));
    write(
        path,
        &json!({"format": PLUGIN_DATA_FORMAT, "plugins": plugins}),
    )?;
    crate::event_record::emit_host(
        crate::event_log::Level::Info,
        "host.workspace.plugin-data",
        json!({"plugin": plugin, "key": key}),
    );
    Ok(true.into())
}

/// Tells whether a stored entry has the current form: exactly a positive integer format and a value.
fn is_data_entry(entry: &Map<String, Value>) -> bool {
    entry.len() == 2
        && entry.contains_key("value")
        && entry
            .get("format")
            .and_then(Value::as_f64)
            .is_some_and(|format| format >= 1.0 && format.fract() == 0.0)
}

/// Tells whether two JSON values are the same value: the order of the members of an object makes no difference, and numbers compare as
/// double-precision numbers, as the Go host compares them.
fn same_value(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_value(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| same_value(value, other)))
        }
        _ => one == other,
    }
}

/// Tells whether a store request that succeeded with result sends workspace-changed to every window: each request that changes a project
/// or a setting, and an operation pluginData only when it stored its entry; the tab state store, the tab sessions, the tab files and the
/// reads of the role definitions change no project or setting (docs/spec/plugins.md#plugin-data).
pub fn notifies_windows(kind: &str, result: &Value) -> bool {
    match kind {
        "snapshot" | "tabState" | "tabStatePut" | "notices" | "noticesPut" | "tabSession"
        | "tabSessionPut" | "tabSessions" | "tabFiles" | "tabFilesRemove" | "tabFilesMove"
        | "roles" | "rolesPut" | "rolesStatus" | "role" => false,
        "pluginData" => result == &Value::Bool(true),
        _ => true,
    }
}

/// Accepts an absolute path or a path that starts with ~/, the base folder of new projects, with the text of the workbench
/// (docs/spec/settings.md#values).
fn validate_projects_folder(value: &Value) -> Result<(), String> {
    match value.as_str() {
        Some(text) if Path::new(text).is_absolute() || text.starts_with("~/") => Ok(()),
        _ => Err(format!(
            "Invalid setting projectsFolder: {value} is not an absolute path or a path that starts with ~/"
        )),
    }
}

/// Reads the common settings file at path; a missing file holds no setting, and a projectsFolder of another form refuses
/// the file with its path.
pub(crate) fn common_settings(path: &Path) -> Result<Option<Map<String, Value>>, String> {
    let settings = read_stored(path, "settings.json", SETTINGS_FORMAT)?;
    if let Some(value) = settings
        .as_ref()
        .and_then(|settings| settings.get("projectsFolder"))
    {
        validate_projects_folder(value).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(settings)
}

/// Reads the overrides of the project settings file at path; a missing file holds no override.
fn project_settings(path: &Path) -> Result<Map<String, Value>, String> {
    let mut settings = read_stored(path, "settings.json", SETTINGS_FORMAT)?.unwrap_or_default(); // default: a missing project settings file holds no overrides.
    if let Some(key) = GLOBAL.iter().find(|key| settings.contains_key(*key)) {
        return Err(format!("{}: {key} is global", path.display()));
    }
    // The format member is the carrier of the stored form, not a setting, so the snapshot does not show it
    // (docs/spec/installation.md#stored-data-formats).
    settings.remove("format");
    Ok(settings)
}

/// The current format numbers of the stored files that the host writes (docs/spec/installation.md#stored-data-formats).
pub(crate) const PROJECTS_FORMAT: u64 = 5;
pub(crate) const SETTINGS_FORMAT: u64 = 1;

/// Writes the projects under the `projects` member with the format member of the current form.
pub(crate) fn write_projects(path: &Path, projects: &[Value]) -> Result<(), String> {
    let format = PROJECTS_FORMAT;
    let document = serde_json::json!({
        "format": format,
        "projects": projects,
    });
    write(path, &document)
}

/// Reads a stored file that carries its format in the member format. A missing file reads as None. A file that is not an
/// object, or whose format member is absent or another number, is refused with the file and the number it requires
/// (docs/spec/installation.md#stored-data-formats).
fn read_stored(path: &Path, name: &str, format: u64) -> Result<Option<Map<String, Value>>, String> {
    let Some(value) = read_stored_value(path)? else {
        return Ok(None);
    };
    let refusal = || format!("{}: {name}: format must be {format}", path.display());
    let document = value.as_object().ok_or_else(refusal)?;
    if !format_holds(document, format) {
        return Err(refusal());
    }
    Ok(Some(document.clone()))
}

/// Reads a stored file as JSON. A missing file reads as None.
fn read_stored_value(path: &Path) -> Result<Option<Value>, String> {
    let data = match soksak_sok::platform::read_shared_file(path) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    serde_json::from_slice(&data)
        .map(Some)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Reports whether the format member of a stored object is the number that the contract requires.
fn format_holds(document: &Map<String, Value>, format: u64) -> bool {
    document.get("format").and_then(Value::as_f64) == Some(format as f64)
}

/// Reads projects.json. A file of another format is refused with the format it holds: the compact JSON text of its format member,
/// or null when the member is absent or the file is not an object (docs/spec/agent-roles.md#tab-role-state).
fn read_projects_document(path: &Path) -> Result<Option<Map<String, Value>>, String> {
    let Some(value) = read_stored_value(path)? else {
        return Ok(None);
    };
    // Format 4 holds the members of format 5 without its optional members, so it reads as format 5 with the same members and the
    // next write stores format 5: the single exception of the rule (docs/spec/installation.md#stored-data-formats).
    if let Some(document) = value.as_object()
        && (format_holds(document, PROJECTS_FORMAT) || format_holds(document, PROJECTS_FORMAT - 1))
    {
        let mut document = document.clone();
        document.insert("format".into(), Value::from(PROJECTS_FORMAT));
        return Ok(Some(document));
    }
    let found = value.as_object().map_or(Value::Null, |document| {
        document.get("format").cloned().unwrap_or(Value::Null) // default: a format member that is absent is reported as null, as docs/spec/agent-roles.md#tab-role-state states.
    });
    Err(format!(
        "{}: projects: format must be {PROJECTS_FORMAT}, found {found}",
        path.display()
    ))
}

/// whole_numbers returns value with each double that is a whole number of at most 2^53 as an integer, which serde_json writes
/// without the fraction part that it writes for a double; -0 becomes 0, as JSON.stringify writes it.
fn whole_numbers(value: Value) -> Value {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(double) if number.is_f64() && double.fract() == 0.0 && double.abs() <= EXACT => {
                Value::from(double as i64)
            }
            _ => Value::Number(number),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(whole_numbers).collect()),
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(key, member)| (key, whole_numbers(member)))
                .collect(),
        ),
        other => other,
    }
}

/// stored_text returns the text of a stored file that holds value, without the line end that [write] adds: two spaces of indent,
/// each whole number without a fraction part, as JSON.stringify writes it, and the members of every object in the order of their
/// names, which the host sorts itself, because serde_json keeps the order of arrival in a build that enables `preserve_order`
/// ([stored data formats](../../../../docs/spec/installation.md#stored-data-formats)).
pub fn stored_text(value: &impl serde::Serialize) -> Result<String, String> {
    // A number that JSON cannot carry is refused with its path before the file is written ([json_write](crate::json_write)).
    let mut value = whole_numbers(crate::json_write::json_value(value)?);
    value.sort_all_objects();
    String::from_utf8(crate::json_write::write_json_pretty(&value)?).map_err(|e| e.to_string())
}

/// Writes value to the stored file path, each whole number without a fraction part, as JSON.stringify writes it, so the file holds
/// the text that the Go host writes for the same value also when a native workbench hands a double
/// ([stored data formats](../../../../docs/spec/installation.md#stored-data-formats)).
pub(crate) fn write(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let dir = path.parent().ok_or("settings file has no parent")?;
    crate::platform::current()?.create_private_directories(dir)?;
    let text = stored_text(value)?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    file.write_all(b"\n").map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    soksak_sok::platform::persist_file(file, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// The format of tab-state.json, the tab state store of the memory saver (docs/spec/projects.md#persistence).
const TAB_STATE_FORMAT: u64 = 1;

/// Returns the document of tab-state.json as stored, or null when the file does not exist; a document of another format
/// is refused with the path of the file.
fn read_tab_state(path: &Path) -> Result<Value, String> {
    Ok(read_stored(path, "tab-state.json", TAB_STATE_FORMAT)?.map_or(Value::Null, Value::Object))
}

/// The format of notices.json, the notice center store (docs/spec/notifications.md#notice-center).
const NOTICES_FORMAT: u64 = 2;

/// Returns the document of notices.json as stored, or null when the file does not exist; a document of another format is
/// refused with the path of the file.
fn read_notices(path: &Path) -> Result<Value, String> {
    Ok(read_stored(path, "notices.json", NOTICES_FORMAT)?.map_or(Value::Null, Value::Object))
}

/// Replaces the list of notices in notices.json and returns the size of the written file. A value that is not a list is refused
/// before the file is read, so a refused put leaves the file unchanged.
fn put_notices(path: &Path, notices: Option<Value>) -> Result<Value, String> {
    let Some(Value::Array(list)) = notices else {
        return Err("notices put requires a list of notices".into());
    };
    read_stored(path, "notices.json", NOTICES_FORMAT)?;
    write(path, &json!({"format": NOTICES_FORMAT, "notices": list}))?;
    let size = fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    Ok(size.into())
}

/// Sets the entry of tab, or removes it when entry is None, in tab-state.json and returns the size of the written
/// file. Each put changes one entry, so windows that write different tabs keep each other's entries.
fn put_tab_state(
    path: &Path,
    tab: &str,
    entry: Option<Map<String, Value>>,
) -> Result<Value, String> {
    if tab.is_empty() {
        return Err("tab state put requires a tab".into());
    }
    if let Some(entry) = &entry {
        check_tab_state_entry(tab, entry)?;
    }
    let mut tabs = Map::new();
    if let Some(document) = read_stored(path, "tab-state.json", TAB_STATE_FORMAT)? {
        tabs = document
            .get("tabs")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("{}: tab state tabs is not an object", path.display()))?
            .clone();
    }
    match entry {
        Some(entry) => {
            tabs.insert(tab.into(), Value::Object(entry));
        }
        None => {
            tabs.remove(tab);
        }
    }
    write(path, &json!({"format": TAB_STATE_FORMAT, "tabs": tabs}))?;
    let size = fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    Ok(size.into())
}

/// The longest label of a tab state entry in characters, Unicode scalar values
/// ([native host](../../../../docs/spec/native-host.md)).
const TAB_LABEL_MAX: usize = 256;

/// Refuses an entry that is empty or holds a field other than state {format, value}, kept true and a label of 1 to
/// `TAB_LABEL_MAX` characters; the first invalid field in name order is named.
pub fn check_tab_state_entry(tab: &str, entry: &Map<String, Value>) -> Result<(), String> {
    if entry.is_empty() {
        return Err(format!("invalid tab state entry of {tab}: empty"));
    }
    let mut keys: Vec<&String> = entry.keys().collect();
    keys.sort();
    for key in keys {
        let value = &entry[key];
        let valid = match key.as_str() {
            "kept" => value == &Value::Bool(true),
            "label" => value
                .as_str()
                .is_some_and(|text| !text.is_empty() && text.chars().count() <= TAB_LABEL_MAX),
            "state" => value.as_object().is_some_and(|state| {
                state.len() == 2
                    && state.contains_key("value")
                    && state
                        .get("format")
                        .and_then(Value::as_f64)
                        .is_some_and(|format| format >= 1.0 && format.fract() == 0.0)
            }),
            _ => false,
        };
        if !valid {
            return Err(format!("invalid tab state entry of {tab}: {key}"));
        }
    }
    Ok(())
}

/// The format of tab-sessions/<name>.json, the session history of the document regions of one tab or section surface
/// (docs/spec/projects.md#persistence).
const TAB_SESSION_FORMAT: u64 = 1;

/// The largest file name `<name>.json` of a session file, in bytes: one file name of the file systems of the hosts.
const TAB_SESSION_NAME_LIMIT: usize = 255;

/// The file name of the session of tab: its RFC 3986 percent-encoding, which keeps the unreserved characters (letters, digits,
/// `-`, `.`, `_` and `~`).
fn tab_session_name(tab: &str) -> String {
    const SESSION_NAME: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    utf8_percent_encode(tab, SESSION_NAME).to_string()
}

/// The surface id whose file name is name (without .json), or None when name is not the percent-encoding of the id that it decodes
/// to.
fn tab_session_id(name: &str) -> Option<String> {
    // default: a name that does not decode to UTF-8 is not the encoding of a surface id, and the listing reports its file.
    let tab = percent_decode_str(name).decode_utf8().ok()?.into_owned();
    (!tab.is_empty() && tab_session_name(&tab) == name).then_some(tab)
}

/// The session file of tab in directory. The store takes any non-empty surface id and reads no form of it
/// (docs/spec/exposure.md#surface-ids); the encoding holds no `/`, so the file stands in the folder. An empty id and an id whose
/// file name exceeds TAB_SESSION_NAME_LIMIT are refused.
fn tab_session_path(directory: &Path, tab: &str) -> Result<PathBuf, String> {
    if tab.is_empty() {
        return Err("tab session requires a tab".into());
    }
    let file = format!("{}.json", tab_session_name(tab));
    if file.len() > TAB_SESSION_NAME_LIMIT {
        return Err(format!(
            "tab session file name of {tab} exceeds {TAB_SESSION_NAME_LIMIT} bytes"
        ));
    }
    Ok(directory.join("tab-sessions").join(file))
}

/// Returns the document of the session file of tab, or null when the file does not exist; a document of another
/// format or without a regions object is refused with the path of the file.
fn read_tab_session(directory: &Path, tab: &str) -> Result<Value, String> {
    let path = tab_session_path(directory, tab)?;
    if !path.exists() {
        return Ok(Value::Null);
    }
    let Some(document) = read_stored(
        &path,
        &format!("tab-sessions/{}.json", tab_session_name(tab)),
        TAB_SESSION_FORMAT,
    )?
    else {
        return Ok(Value::Null);
    };
    if !document.get("regions").is_some_and(Value::is_object) {
        return Err(format!(
            "{}: tab session regions is not an object",
            path.display()
        ));
    }
    Ok(Value::Object(document))
}

/// Replaces the session file of tab with regions and returns the size of the written file, or removes the file and
/// returns null when regions is None. Each tab has its own file, so a put rewrites no other tab.
fn put_tab_session(
    directory: &Path,
    tab: &str,
    regions: Option<Map<String, Value>>,
) -> Result<Value, String> {
    let path = tab_session_path(directory, tab)?;
    let Some(regions) = regions else {
        return match fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {e}", path.display()))
            }
            _ => Ok(Value::Null),
        };
    };
    if regions.is_empty() {
        return Err(format!("invalid tab session of {tab}: empty"));
    }
    let mut names: Vec<&String> = regions.keys().collect();
    names.sort();
    for name in names {
        let valid = regions[name].as_object().is_some_and(|region| {
            region.len() == 1
                && region
                    .get("session")
                    .and_then(Value::as_str)
                    .is_some_and(|session| !session.is_empty())
        });
        if !valid {
            return Err(format!("invalid tab session region of {tab}: {name}"));
        }
    }
    write(
        &path,
        &json!({"format": TAB_SESSION_FORMAT, "regions": regions}),
    )?;
    let size = fs::metadata(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    Ok(size.into())
}

/// Returns the session ids that have a session file, in name order; an absent directory has none. A file whose name is not the
/// session name of its id is not a session file and is not listed.
fn list_tab_sessions(directory: &Path) -> Result<Value, String> {
    let folder = directory.join("tab-sessions");
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!([])),
        Err(e) => return Err(format!("{}: {e}", folder.display())),
    };
    let mut tabs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", folder.display()))?;
        let is_file = entry
            .file_type()
            .map_err(|e| format!("{}: {e}", folder.display()))?
            .is_file();
        let name = entry.file_name();
        // A file without the .json extension is a write in progress of write, which removes it.
        let Some(stem) = name.to_str().and_then(|name| name.strip_suffix(".json")) else {
            continue;
        };
        if !is_file {
            continue;
        }
        let Some(tab) = tab_session_id(stem) else {
            return Err(format!(
                "tab-sessions/{} does not name a surface id",
                name.to_string_lossy()
            ));
        };
        tabs.push(tab);
    }
    tabs.sort();
    Ok(json!(tabs))
}

impl Workspace {
    /// Creates a store that uses directory as the configuration directory.
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            writing: Mutex::new(()),
            role: Mutex::new(Default::default()),
        }
    }

    /// The configuration directory.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Runs a request and returns the result.
    ///
    /// snapshot returns the project list (including the settings of each project) and the common settings. add adds a
    /// project or returns the existing project with the same root or identity. settings returns null, patch of a
    /// missing project returns false, move out of range returns null, and the others return true. When a file cannot be
    /// read, it returns an error without changing the file.
    pub fn apply(&self, req: Request) -> Result<Value, String> {
        // default: a lock that a panicking thread poisoned still holds nothing, and each file write of the workspace
        // is atomic beside it; the panic hook records the panic.
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        match req.kind.as_str() {
            "tabState" => return read_tab_state(&self.directory.join("tab-state.json")),
            "tabStatePut" => {
                return put_tab_state(
                    &self.directory.join("tab-state.json"),
                    // default: a request without a tab is refused by put_tab_state with its own error.
                    req.tab.as_deref().unwrap_or_default(),
                    req.entry,
                );
            }
            "notices" => return read_notices(&self.directory.join("notices.json")),
            "noticesPut" => {
                return put_notices(&self.directory.join("notices.json"), req.notices);
            }
            "tabSession" => {
                // default: a request without a tab is refused by tab_session_path with its own error.
                return read_tab_session(&self.directory, req.tab.as_deref().unwrap_or_default());
            }
            "tabSessionPut" => {
                return put_tab_session(
                    &self.directory,
                    // default: a request without a tab is refused by tab_session_path with its own error.
                    req.tab.as_deref().unwrap_or_default(),
                    req.regions,
                );
            }
            "tabSessions" => return list_tab_sessions(&self.directory),
            // The folders of the tab files of the surfaces (docs/spec/projects.md#persistence).
            "tabFiles" => return crate::tab_file::list(&self.directory),
            "tabFilesRemove" => {
                let tab = req.tab.as_deref().unwrap_or_default(); // default: empty reaches remove_folder, which returns the required-tab error.
                return crate::tab_file::remove_folder(&self.directory, tab).map(|()| Value::Null);
            }
            "tabFilesMove" => {
                let (tab, to) = (
                    req.tab.as_deref().unwrap_or_default(), // default: empty reaches move_folder, which returns the required-tab error.
                    req.to.as_deref().unwrap_or_default(), // default: empty reaches move_folder, which returns the required-target error.
                );
                return crate::tab_file::move_folder(&self.directory, tab, to)
                    .map(|()| Value::Null);
            }
            "pluginData" => return put_plugin_data(&self.directory.join("plugin-data.json"), req),
            "roles" => return read_roles(&self.directory.join("roles.json")),
            "rolesPut" => {
                return write_roles(&self.directory.join("roles.json"), req.roles);
            }
            "rolesStatus" => {
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::roles_status(&self.directory, &state);
            }
            "roleDefine" => {
                // default: a request without an identifier reaches the operation, which refuses the empty identifier with its own text.
                let id = req.id.clone().unwrap_or_default();
                // default: a request without an entry reaches the operation, which refuses the null definition with its own text.
                let definition = req.entry.clone().map_or(Value::Null, Value::Object);
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let mut state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::role_define(
                    &self.directory,
                    &mut state,
                    &id,
                    &definition,
                );
            }
            "roleDefinitionRemove" => {
                // default: a request without an identifier reaches the operation, which refuses it as not defined.
                let id = req.id.clone().unwrap_or_default();
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let mut state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::role_undefine(&self.directory, &mut state, &id);
            }
            "role" => {
                // default: a request without a tab reaches the operation, which refuses the empty tab with its own text.
                let tab = req.tab.clone().unwrap_or_default();
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let mut state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::role_get(&self.directory, &mut state, &tab);
            }
            "rolePut" => {
                // default: a request without a tab reaches the operation, which refuses the empty tab with its own text.
                let tab = req.tab.clone().unwrap_or_default();
                // default: a request without a role clears the role of the tab.
                let role = req.role.clone().unwrap_or(Value::Null);
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let mut state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::role_put(&self.directory, &mut state, &tab, &role);
            }
            "roleConfirm" => {
                // default: a request without a tab reaches the operation, which refuses the empty tab with its own text.
                let tab = req.tab.clone().unwrap_or_default();
                // default: a request without a fingerprint reaches the operation, which refuses a value of another form.
                let fingerprint = req.fingerprint.clone().unwrap_or_default();
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let mut state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::role_confirm(
                    &self.directory,
                    &mut state,
                    &tab,
                    &fingerprint,
                );
            }
            "roleRemove" => {
                // default: a request without a tab reaches the operation, which removes nothing and reports the removal.
                let tab = req.tab.clone().unwrap_or_default();
                // default: a panicking thread poisoned no state, the lock still holds the last consistent one.
                let mut state = self.role.lock().unwrap_or_else(PoisonError::into_inner);
                return crate::role_state::role_remove(&self.directory, &mut state, &tab)
                    .map(|()| Value::Bool(true));
            }
            _ => {}
        }
        let registry = self.directory.join("projects.json");
        let listed =
            read_projects(&registry).and_then(|projects| check_projects(&registry, projects));
        if req.kind == "snapshot" {
            return snapshot(&self.directory, listed);
        }
        let mut projects = listed?;
        let at = projects
            .iter()
            .position(|p| p["id"].as_str() == req.id.as_deref());
        match req.kind.as_str() {
            "add" => {
                let mut project = req.project.ok_or("project is missing")?;
                if let Some(found) = projects
                    .iter()
                    .find(|p| p["root"] == project["root"] || p["identity"] == project["identity"])
                {
                    return Ok(found.clone());
                }
                project
                    .as_object_mut()
                    .ok_or("invalid project")?
                    .remove("settings");
                projects.push(project.clone());
                write_projects(&registry, &projects)?;
                return Ok(project);
            }
            "patch" => {
                let Some(at) = at else {
                    return Ok(false.into());
                };
                // default: patch of a request is an optional argument, and when it is absent there is no value to
                // change.
                for (key, value) in req.patch.unwrap_or_default() {
                    if ![
                        "title",
                        "color",
                        "spaces",
                        "activeSpaceId",
                        "named",
                        "geometry",
                        "pinned",
                        "lastOpened",
                        "plugins",
                    ]
                    .contains(&key.as_str())
                    {
                        return Err(format!("invalid project field: {key}"));
                    }
                    let mut value = value;
                    if key == "spaces" {
                        crate::role_state::keep_stored_roles(&projects, &mut value);
                    }
                    projects[at][key] = value;
                }
            }
            "remove" => {
                if let Some(at) = at {
                    projects.remove(at);
                }
            }
            "move" => {
                let Some(at) = at else { return Ok(Value::Null) };
                let to = at as i64 + req.delta.ok_or("move delta is missing")?;
                if to < 0 || to >= projects.len() as i64 {
                    return Ok(Value::Null);
                }
                let project = projects.remove(at);
                projects.insert(to as usize, project);
            }
            "settings" => {
                // default: patch of a request is an optional argument, and when it is absent there is no value to
                // change.
                let patch = req.patch.unwrap_or_default();
                let path = if let Some(id) = req.id.as_deref() {
                    let at = at.ok_or_else(|| format!("unknown project: {id}"))?;
                    if let Some(key) = GLOBAL.iter().find(|key| patch.contains_key(*key)) {
                        return Err(format!("{key} is global"));
                    }
                    Path::new(
                        projects[at]["root"]
                            .as_str()
                            .ok_or("invalid project root")?,
                    )
                    .join(".soksak/settings.json")
                } else {
                    self.directory.join("settings.json")
                };
                if let Some(value) = patch.get("projectsFolder") {
                    validate_projects_folder(value)?;
                }
                let stored = if req.id.is_some() {
                    read_stored(&path, "settings.json", SETTINGS_FORMAT)?
                } else {
                    common_settings(&path)?
                };
                let mut settings = stored.unwrap_or_default(); // default: a missing settings file holds no setting.
                let mut set: Vec<String> = patch.keys().cloned().collect();
                settings.extend(patch);
                let mut removed = vec![];
                // default: the member remove of the request is optional, and without it there is no key to remove.
                for key in req.remove.unwrap_or_default() {
                    if settings.remove(&key).is_some() {
                        removed.push(key);
                    }
                }
                settings.insert("format".into(), json!(SETTINGS_FORMAT));
                write(&path, &settings)?;
                set.sort();
                removed.sort();
                crate::event_record::emit_host(
                    crate::event_log::Level::Info,
                    "host.workspace.settings",
                    json!({
                        // default: a request without a project id changes the common settings.
                        "scope": req.id.as_deref().unwrap_or("common"),
                        "set": set.join(","),
                        "removed": removed.join(","),
                    }),
                );
                return Ok(Value::Null);
            }
            _ => return Err(format!("unknown workspace operation: {}", req.kind)),
        }
        write_projects(&registry, &projects)?;
        Ok(true.into())
    }
}

/// Runs a store request of the page.
///
/// add replaces the project path with the checked canonical path and identifier. snapshot adds the project ids open in
/// the window to open. After a request that changes data, workspace-changed is sent to all windows.
pub fn handle(app: &AppHandle, mut request: Request) -> Result<Value, String> {
    if request.kind == "add" {
        let project = request.project.as_mut().ok_or("project is missing")?;
        let folder = project_folder(
            app,
            project["root"]
                .as_str()
                .ok_or("project directory is missing")?
                .into(),
        )?;
        let folder = crate::json_write::json_value(folder).map_err(|e| e.to_string())?;
        project["root"] = folder["root"].clone();
        project["identity"] = folder["identity"].clone();
    }
    let kind = request.kind.clone();
    let snapshot = request.kind == "snapshot";
    let define = request.kind == "roleDefine";
    let applied = app.state::<Workspace>().apply(request);
    // A define that wrote roles.json and failed for a tab still changed the role definitions, so the windows are notified
    // before its error is returned, as the Go host does.
    if define && applied.is_err() {
        for window in app.windows().values() {
            emit_window(window, "workspace-changed", ()).map_err(|e| e.to_string())?;
        }
    }
    let mut result = applied?;
    if snapshot {
        result["open"] = crate::json_write::json_value(opened(app)?).map_err(|e| e.to_string())?;
    }
    if notifies_windows(&kind, &result) {
        for window in app.windows().values() {
            emit_window(window, "workspace-changed", ()).map_err(|e| e.to_string())?;
        }
    }
    Ok(result)
}

#[cfg(test)]
#[path = "workspace_lock_test.rs"]
mod lock_test;

#[cfg(test)]
#[path = "workspace_global_test.rs"]
mod global_test;

#[cfg(test)]
#[path = "plugin_data_notice_test.rs"]
mod plugin_data_notice_test;
