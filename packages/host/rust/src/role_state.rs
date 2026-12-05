// The role handshake state of a tab (docs/spec/agent-roles.md#tab-role-state): the stored record of the tab in projects.json,
// the role files of its surface, and the answers of the role operations of the workspace store. Every operation of one
// surface runs under the lock of the workspace store, in arrival order, so each is judged against the state at its turn.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::role_file::{prepare_role_file, role_fingerprint};
use crate::roles::{
    check_definition, definition_files, is_role_identifier, path_fault, read_roles, write_roles,
};
use crate::workspace::{check_projects, read_projects, write_projects};

/// The state of the role operations that this session of the host holds beside the stored record: the count of the changes of
/// each tab, the count of the published changes of the role definitions, and the tabs whose role ended with their removal from
/// the layout. The durable state of a role is its stored record, so the status is rebuilt from it after a restart.
#[derive(Default)]
pub struct RoleState {
    seq: HashMap<String, i64>,
    roles_seq: i64,
    removed: HashSet<String>,
}

/// The fingerprint form: 16 lowercase hexadecimal characters.
fn fingerprint_holds(fingerprint: &str) -> bool {
    fingerprint.len() == 16
        && fingerprint
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Returns the path of the role file of a tab.
fn role_path(directory: &Path, tab: &str) -> PathBuf {
    crate::role_file::role_folder(directory, tab).join("role.md")
}

/// States the refusal of a failed write step: `role file <path>: write failed: <os error>`.
fn write_failed(path: &Path, error: &str) -> String {
    format!("role file {}: write failed: {error}", path.display())
}

/// Reads projects.json and answers it checked.
fn checked_projects(registry: &Path) -> Result<Vec<Value>, String> {
    let projects = read_projects(registry).map_err(|e| write_failed(registry, &e))?;
    check_projects(registry, projects).map_err(|e| write_failed(registry, &e))
}

/// The validated record of the role of a tab (docs/spec/agent-roles.md#tab-role-state): a record is never partial, so every
/// member read after the validation holds its form.
struct RoleRecord<'a> {
    id: &'a str,
    generation: i64,
    fingerprint: &'a str,
    confirmed: Option<&'a str>,
}

/// The found tab of a stored layout with the place that names it.
struct FoundTab<'a> {
    root: &'a str,
    space: &'a str,
    entry: &'a Map<String, Value>,
}

/// Validates the member role of a tab and returns its record, or None for the value null. An absent member or a record of
/// another form is refused with the text of the specification, which names the file, the project, the space and the tab.
fn checked_tab_role<'a>(
    registry: &Path,
    root: &str,
    space: &str,
    tab: &str,
    entry: &'a Map<String, Value>,
) -> Result<Option<RoleRecord<'a>>, String> {
    let invalid = || {
        format!(
            "{file}: project {root} space {space}: tab {tab} member role is invalid",
            file = registry.display()
        )
    };
    let Some(role) = entry.get("role") else {
        return Err(format!(
            "{file}: project {root} space {space}: tab {tab} member role is missing",
            file = registry.display()
        ));
    };
    if role.is_null() {
        return Ok(None);
    }
    let Some(record) = role.as_object() else {
        return Err(invalid());
    };
    if record.len() != 4 {
        return Err(invalid());
    }
    let Some(id) = record["id"].as_str() else {
        return Err(invalid());
    };
    let identifier_holds = (1..=64).contains(&id.len())
        && id.starts_with(|first: char| first.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !identifier_holds {
        return Err(invalid());
    }
    let Some(generation) = record["generation"].as_f64() else {
        return Err(invalid());
    };
    if generation < 1.0 || generation.fract() != 0.0 {
        return Err(invalid());
    }
    let Some(fingerprint) = record["fingerprint"].as_str() else {
        return Err(invalid());
    };
    if !fingerprint_holds(fingerprint) {
        return Err(invalid());
    }
    let confirmed = match record["confirmedFingerprint"].as_str() {
        None if record["confirmedFingerprint"].is_null() => None,
        Some(confirmed) if fingerprint_holds(confirmed) => Some(confirmed),
        _ => return Err(invalid()),
    };
    Ok(Some(RoleRecord {
        id,
        generation: generation as i64,
        fingerprint,
        confirmed,
    }))
}

/// Refuses a projects.json whose form the role operations cannot read, naming the file and what they found.
fn invalid_stored_layout(registry: &Path, what: &str) -> String {
    format!("{}: {what}", registry.display())
}

/// Visits every tab record of the layout of a space, in the order of the stored tree, and refuses a stored layout whose form is
/// not the tree of docs/spec/groups.md#storage with the file and what it found: a layout object without a state, a node that is
/// not an object, a content card without a tab list, a tab without an identifier, a box without an inner cut and a cut without
/// a kid list. A fixed window sidebar card holds no tabs and stores no data (docs/spec/projects.md), so the walk skips it.
fn walk_tabs<'a>(
    registry: &Path,
    layout: &'a Value,
    visit: &mut dyn FnMut(&'a str, &'a Map<String, Value>),
) -> Result<(), String> {
    let Some(held) = layout.as_object() else {
        return Err(invalid_stored_layout(
            registry,
            "a space record whose layout is not an object",
        ));
    };
    let Some(state) = held.get("state").and_then(Value::as_object) else {
        return Err(invalid_stored_layout(
            registry,
            "a space layout without a state object",
        ));
    };
    // default: a state without a root reads as null, which walk_node refuses as a layout node that is not an object, as the Go walk
    // reads a missing key.
    walk_node(registry, state.get("root").unwrap_or(&Value::Null), visit)
}

/// Visits the tab records of one node of a stored layout tree with the rules of walk_tabs.
fn walk_node<'a>(
    registry: &Path,
    node: &'a Value,
    visit: &mut dyn FnMut(&'a str, &'a Map<String, Value>),
) -> Result<(), String> {
    let Some(holder) = node.as_object() else {
        return Err(invalid_stored_layout(
            registry,
            "a layout node that is not an object",
        ));
    };
    let card = holder.get("card").is_some_and(|card| !card.is_null());
    if card && holder.get("fixed") == Some(&Value::Bool(true)) {
        return Ok(());
    }
    if card {
        let Some(data) = holder.get("data").and_then(Value::as_object) else {
            return Err(invalid_stored_layout(
                registry,
                "a content card without a data object",
            ));
        };
        let Some(entries) = data.get("tabs").and_then(Value::as_array) else {
            return Err(invalid_stored_layout(
                registry,
                "a content card without a tab list",
            ));
        };
        for entry in entries {
            let Some(tab) = entry.as_object() else {
                return Err(invalid_stored_layout(
                    registry,
                    "a tab record that is not an object",
                ));
            };
            let Some(id) = tab.get("id").and_then(Value::as_str) else {
                return Err(invalid_stored_layout(
                    registry,
                    "a tab record without an identifier",
                ));
            };
            visit(id, tab);
        }
        return Ok(());
    }
    if holder.get("box").is_some_and(|held| !held.is_null()) {
        // default: a box without an inner cut reads as null, which walk_node refuses as a layout node that is not an object, as the
        // Go walk reads a missing key.
        return walk_node(registry, holder.get("inner").unwrap_or(&Value::Null), visit);
    }
    let Some(kids) = holder.get("kids").and_then(Value::as_array) else {
        return Err(invalid_stored_layout(registry, "a cut without a kid list"));
    };
    for kid in kids {
        let Some(pair) = kid.as_object() else {
            return Err(invalid_stored_layout(
                registry,
                "a kid of a cut that is not an object",
            ));
        };
        let Some(child) = pair.get("node") else {
            return Err(invalid_stored_layout(
                registry,
                "a kid of a cut without a node",
            ));
        };
        walk_node(registry, child, visit)?;
    }
    Ok(())
}

/// Visits the stored spaces of the projects in order with the root of their project, and refuses a project or space record of
/// another form with the file and what it found.
fn walk_spaces<'a>(
    registry: &Path,
    projects: &'a [Value],
    visit: &mut dyn FnMut(&'a str, &'a str, &'a Value) -> Result<(), String>,
) -> Result<(), String> {
    for project in projects {
        let Some(root) = project.get("root").and_then(Value::as_str) else {
            return Err(invalid_stored_layout(
                registry,
                "a project record without a root",
            ));
        };
        let Some(spaces) = project.get("spaces").and_then(Value::as_array) else {
            return Err(invalid_stored_layout(
                registry,
                "a project record without a spaces list",
            ));
        };
        for item in spaces {
            let Some(space) = item.as_object() else {
                return Err(invalid_stored_layout(
                    registry,
                    "a space record that is not an object",
                ));
            };
            let Some(id) = space.get("id").and_then(Value::as_str) else {
                return Err(invalid_stored_layout(
                    registry,
                    "a space record without an id",
                ));
            };
            // default: a space without a layout reads as null, which walk_tabs refuses as a layout that is not an object, as the Go
            // walk reads a missing key.
            visit(root, id, space.get("layout").unwrap_or(&Value::Null))?;
        }
    }
    Ok(())
}

/// Finds the tab in the projects and returns its place. No place is returned for a tab that no stored layout holds, and a stored
/// form that the walk cannot read is refused.
fn find_tab_role<'a>(
    registry: &Path,
    projects: &'a [Value],
    tab: &str,
) -> Result<Option<FoundTab<'a>>, String> {
    let mut found = None;
    walk_spaces(registry, projects, &mut |root, space, layout| {
        if found.is_some() {
            return Ok(());
        }
        let mut held = None;
        walk_tabs(registry, layout, &mut |id, entry| {
            if id == tab && held.is_none() {
                held = Some(entry);
            }
        })?;
        if let Some(entry) = held {
            found = Some(FoundTab { root, space, entry });
        }
        Ok(())
    })?;
    Ok(found)
}

/// Answers the status of the role of a tab: the record of the tab in projects.json decides every member, and a tab without a
/// record answers the null members. A tab that no stored layout holds answers null itself.
pub fn role_get(directory: &Path, state: &mut RoleState, tab: &str) -> Result<Value, String> {
    let registry = directory.join("projects.json");
    let projects = checked_projects(&registry)?;
    match find_tab_role(&registry, &projects, tab)? {
        None => Ok(Value::Null),
        Some(found) => {
            let record = checked_tab_role(&registry, found.root, found.space, tab, found.entry)?;
            Ok(answer_of(directory, state, tab, record.as_ref()))
        }
    }
}

/// Builds the answer of the state of the stored record of a tab. A record is never partial
/// (docs/spec/agent-roles.md#tab-role-state), so a present record holds every member.
fn answer_of(
    directory: &Path,
    state: &RoleState,
    tab: &str,
    record: Option<&RoleRecord<'_>>,
) -> Value {
    // A tab without a change in this session holds the count zero.
    let seq = match state.seq.get(tab) {
        Some(held) => *held,
        None => 0,
    };
    let Some(record) = record else {
        return json!({"role": null, "generation": null, "state": null, "seq": seq, "fingerprint": null, "path": null});
    };
    json!({"role": record.id, "generation": record.generation,
        "state": if record.confirmed == Some(record.fingerprint) { "ready" } else { "pending" }, "seq": seq,
        "fingerprint": record.fingerprint, "path": role_path(directory, tab).display().to_string()})
}

/// Assigns, changes and clears the role of a tab, in the order that docs/spec/agent-roles.md#tab-role-state states: the role
/// files are written under their temporary names first, the record is stored in projects.json second and the temporary files
/// are renamed third. A failure of a step removes what the step wrote and leaves the earlier state, and a failure of the
/// rename restores the earlier record. Setting the role that the tab already has, with the same definition, changes nothing.
pub fn role_put(
    directory: &Path,
    state: &mut RoleState,
    tab: &str,
    role: &Value,
) -> Result<Value, String> {
    if state.removed.contains(tab) {
        return Err(format!("tab {tab} was removed; its role cannot change"));
    }
    match role.as_str() {
        Some(id) => role_change(directory, state, tab, id),
        None if role.is_null() => role_clear(directory, state, tab),
        None => Err(format!("role {role} is not an agent role identifier")),
    }
}

/// Assigns or changes the role of a tab to the role id, with the ordered steps and the idempotency of the spec.
fn role_change(
    directory: &Path,
    state: &mut RoleState,
    tab: &str,
    id: &str,
) -> Result<Value, String> {
    let definitions = read_roles(&directory.join("roles.json"))?;
    let Some(definition) = definitions.get(id) else {
        return Err(format!("unknown agent role {id}"));
    };
    role_assign(directory, state, tab, id, definition)
}

/// Assigns the role id with the definition to a tab, with the ordered steps and the idempotency of the specification. The
/// definition is the stored definition of roles.json or the one that core.role.define stores.
fn role_assign(
    directory: &Path,
    state: &mut RoleState,
    tab: &str,
    id: &str,
    definition: &Value,
) -> Result<Value, String> {
    // The definitions are checked when they are stored, so the reads state the members they need and refuse a missing one.
    let (Some(text), Some(ko)) = (definition["text"].as_str(), definition["ko"].as_str()) else {
        return Err(format!("role {id} holds no text or ko"));
    };
    let files = definition_files(definition).ok_or_else(|| format!("role {id} holds no files"))?;
    let fingerprint = role_fingerprint(id, text, &files);
    let registry = directory.join("projects.json");
    let projects = checked_projects(&registry)?;
    let Some(found) = find_tab_role(&registry, &projects, tab)? else {
        return Err(format!("surface {tab:?} has no tab"));
    };
    let earlier = checked_tab_role(&registry, found.root, found.space, tab, found.entry)?;
    if let Some(record) = &earlier
        && record.id == id
        && record.fingerprint == fingerprint
    {
        // The same role and definition keep the files and generation and send no message.
        return Ok(answer_of(directory, state, tab, Some(record)));
    }
    // Step 1: both role files are written under their temporary names and their modes are checked.
    let prepared = prepare_role_file(directory, tab, id, text, ko, &files)?;
    let generation = match &earlier {
        Some(record) if record.generation >= 1 => record.generation + 1,
        _ => 1,
    };
    let record = json!({"id": id, "generation": generation, "fingerprint": fingerprint, "confirmedFingerprint": null});
    // Step 2: the record is stored in projects.json; a failure removes the temporary files and stores nothing.
    store_tab_role(&registry, tab, Some(&record))?;
    // Step 3: the temporary files are renamed; a failure restores the earlier record, and a restore that also fails reports
    // both errors.
    if let Err(e) = prepared.commit() {
        let earlier_value = match &earlier {
            Some(_) => Value::Object(earlier_record(found.entry)),
            None => Value::Null,
        };
        if let Err(restore) = store_tab_role(&registry, tab, Some(&earlier_value)) {
            return Err(format!(
                "{e}; projects.json {}: restore failed: {restore}",
                registry.display()
            ));
        }
        return Err(e);
    }
    *state.seq.entry(tab.to_string()).or_insert(0) += 1;
    Ok(answer_of(
        directory,
        state,
        tab,
        Some(&RoleRecord {
            id,
            generation,
            fingerprint: &fingerprint,
            confirmed: None,
        }),
    ))
}

/// Answers the stored record of the member role of a tab entry as a JSON object, unchanged.
fn earlier_record(entry: &Map<String, Value>) -> Map<String, Value> {
    match entry.get("role").and_then(Value::as_object) {
        Some(record) => record.clone(),
        None => Map::new(),
    }
}

/// Removes the role of a tab: the record is stored as null first, then the folder of the role files of the surface is
/// removed, so a tab whose record is null holds no role file.
fn role_clear(directory: &Path, state: &mut RoleState, tab: &str) -> Result<Value, String> {
    let registry = directory.join("projects.json");
    let projects = checked_projects(&registry)?;
    let Some(found) = find_tab_role(&registry, &projects, tab)? else {
        return Err(format!("surface {tab:?} has no tab"));
    };
    checked_tab_role(&registry, found.root, found.space, tab, found.entry)?;
    store_tab_role(&registry, tab, None)?;
    let folder = crate::role_file::role_folder(directory, tab);
    std::fs::remove_dir_all(&folder).map_err(|e| write_failed(&folder, &e.to_string()))?;
    *state.seq.entry(tab.to_string()).or_insert(0) += 1;
    Ok(answer_of(directory, state, tab, None))
}

/// Judges a confirmed fingerprint against the state of the tab at its turn: the current fingerprint in state pending stores
/// the confirmation and gives ready, in state ready it changes nothing, and an earlier fingerprint is refused as stale with
/// the path of the current role file (docs/spec/agent-roles.md#confirmation).
pub fn role_confirm(
    directory: &Path,
    state: &mut RoleState,
    tab: &str,
    fingerprint: &str,
) -> Result<Value, String> {
    if !fingerprint_holds(fingerprint) {
        return Err(format!(
            "fingerprint {fingerprint} is not 16 lowercase hexadecimal characters"
        ));
    }
    if state.removed.contains(tab) {
        return Err(format!("tab {tab} has no role"));
    }
    let registry = directory.join("projects.json");
    let projects = checked_projects(&registry)?;
    let Some(found) = find_tab_role(&registry, &projects, tab)? else {
        return Err(format!("surface {tab:?} has no tab"));
    };
    let Some(record) = checked_tab_role(&registry, found.root, found.space, tab, found.entry)?
    else {
        return Err(format!("tab {tab} has no role"));
    };
    if record.confirmed == Some(fingerprint) {
        return Ok(answer_of(directory, state, tab, Some(&record)));
    }
    if fingerprint != record.fingerprint {
        return Err(format!(
            "stale fingerprint: read the role file again at {}",
            role_path(directory, tab).display()
        ));
    }
    let stored = json!({"id": record.id, "generation": record.generation,
        "fingerprint": record.fingerprint, "confirmedFingerprint": fingerprint});
    store_tab_role(&registry, tab, Some(&stored))?;
    *state.seq.entry(tab.to_string()).or_insert(0) += 1;
    Ok(answer_of(
        directory,
        state,
        tab,
        Some(&RoleRecord {
            id: record.id,
            generation: record.generation,
            fingerprint: record.fingerprint,
            confirmed: Some(fingerprint),
        }),
    ))
}

/// Ends the role of a tab that left the layout: the folder of its role files is removed and every later role operation of
/// that tab is refused (docs/spec/agent-roles.md#role-file, lifecycle).
pub fn role_remove(directory: &Path, state: &mut RoleState, tab: &str) -> Result<(), String> {
    state.removed.insert(tab.to_string());
    state.seq.remove(tab);
    let folder = crate::role_file::role_folder(directory, tab);
    std::fs::remove_dir_all(&folder).map_err(|e| write_failed(&folder, &e.to_string()))?;
    Ok(())
}

/// Stores the member role of the tab, as the whole record or null, and writes projects.json. The file is read again, so a
/// change of another writer between the read and this write is kept.
fn store_tab_role(registry: &Path, tab: &str, role: Option<&Value>) -> Result<(), String> {
    let mut projects = checked_projects(registry)?;
    let entry = projects
        .iter_mut()
        .filter_map(|project| project["spaces"].as_array_mut())
        .flatten()
        .filter_map(|held| held["layout"]["state"].as_object_mut())
        .find_map(|state| tab_entry_mut(&mut state["root"], tab))
        .ok_or_else(|| write_failed(registry, &format!("tab {tab} is gone")))?;
    let stored = match role {
        Some(held) => held.clone(),
        None => Value::Null,
    };
    entry.insert("role".to_string(), stored);
    write_projects(registry, &projects).map_err(|e| write_failed(registry, &e))
}

/// Defines the role id with the definition of core.role.define (docs/spec/agent-roles.md#commands). The definition is checked
/// first, then roles.json is written when it differs from the stored one, and then each tab of the layout whose role is id is
/// assigned the definition in layout order. A failure of one tab is logged as that tab's error and the next tabs continue. The
/// status core.roles gets its next seq when roles.json changed. The answer is the stored definition.
pub fn role_define(
    directory: &Path,
    state: &mut RoleState,
    id: &str,
    definition: &Value,
) -> Result<Value, String> {
    let path = directory.join("roles.json");
    if !is_role_identifier(id) {
        return Err(format!(
            "{}: roles: invalid role identifier {id}",
            path.display()
        ));
    }
    let files =
        check_definition(id, definition).map_err(|e| format!("{}: roles: {e}", path.display()))?;
    for file in &files {
        if let Some(fault) = path_fault(file) {
            return Err(format!("role {id}: file {file} {}", fault.reason()));
        }
        if !Path::new(file).exists() {
            return Err(format!("role {id}: file {file} does not exist"));
        }
    }
    let mut roles = stored_roles(&path)?;
    let changed = roles.get(id) != Some(definition);
    if changed {
        roles.insert(id.to_string(), definition.clone());
        write_roles(&path, Some(roles))?;
    }
    let registry = directory.join("projects.json");
    let projects = checked_projects(&registry)?;
    let mut tab_errors = Vec::new();
    for tab in tab_ids(&registry, &projects)? {
        let Some(found) = find_tab_role(&registry, &projects, &tab)? else {
            tab_errors.push(format!("tab {tab} is not in the layout"));
            continue;
        };
        let record = checked_tab_role(&registry, found.root, found.space, &tab, found.entry);
        match record {
            Ok(record) if record.as_ref().is_some_and(|record| record.id == id) => {
                if let Err(e) = role_assign(directory, state, &tab, id, definition) {
                    tab_errors.push(e);
                }
            }
            Ok(_) => {}
            Err(e) => tab_errors.push(e),
        }
    }
    if changed {
        state.roles_seq += 1;
    }
    // The roles.json write is kept when a tab fails; the answer names every tab error in layout order.
    if !tab_errors.is_empty() {
        return Err(tab_errors.join("; "));
    }
    Ok(json!({
        "id": id,
        "text": definition["text"],
        "ko": definition["ko"],
        "files": definition["files"],
    }))
}

/// Removes the role id from roles.json (docs/spec/agent-roles.md#commands). A role that roles.json does not define, or that a tab
/// uses, is refused and nothing is written. Otherwise roles.json is written without the role and the status core.roles gets its
/// next seq.
pub fn role_undefine(directory: &Path, state: &mut RoleState, id: &str) -> Result<Value, String> {
    let path = directory.join("roles.json");
    let mut roles = stored_roles(&path)?;
    if roles.remove(id).is_none() {
        return Err(format!("role {id} is not defined"));
    }
    let registry = directory.join("projects.json");
    let projects = checked_projects(&registry)?;
    for tab in tab_ids(&registry, &projects)? {
        let found = find_tab_role(&registry, &projects, &tab)?
            .ok_or_else(|| format!("tab {tab} is not in the layout"))?;
        let record = checked_tab_role(&registry, found.root, found.space, &tab, found.entry)?;
        if record.is_some_and(|record| record.id == id) {
            return Err(format!("role {id} is used by tab {tab}"));
        }
    }
    write_roles(&path, Some(roles))?;
    state.roles_seq += 1;
    Ok(Value::Bool(true))
}

/// Answers the status core.roles: every stored definition in the order of its identifiers as {id, text, ko, files}, and the
/// count of the published changes of the session. It names no tab.
pub fn roles_status(directory: &Path, state: &RoleState) -> Result<Value, String> {
    let roles = stored_roles(&directory.join("roles.json"))?;
    let list: Vec<Value> = roles
        .iter()
        .map(|(id, definition)| {
            json!({"id": id, "text": definition["text"], "ko": definition["ko"], "files": definition["files"]})
        })
        .collect();
    Ok(json!({"seq": state.roles_seq, "roles": list}))
}

/// Reads the role definitions of roles.json as their object, which is empty when the file does not exist.
fn stored_roles(path: &Path) -> Result<Map<String, Value>, String> {
    match read_roles(path)? {
        Value::Object(roles) => Ok(roles),
        _ => Err(format!(
            "{}: roles: roles must be an object",
            path.display()
        )),
    }
}

/// Returns the ids of the tabs of the stored layouts in layout order: the projects in order, the spaces of each in order, and
/// the tabs of each layout by its tree, with the rules of walk_tabs.
fn tab_ids(registry: &Path, projects: &[Value]) -> Result<Vec<String>, String> {
    let mut ids = vec![];
    walk_spaces(registry, projects, &mut |_, _, layout| {
        walk_tabs(registry, layout, &mut |id, _| ids.push(id.to_string()))
    })?;
    Ok(ids)
}

/// Returns the tab record of the tab id in the tree of a layout state as a mutable reference.
fn tab_entry_mut<'a>(node: &'a mut Value, tab: &str) -> Option<&'a mut Map<String, Value>> {
    let holder = node.as_object_mut()?;
    if holder.contains_key("card") {
        let tabs = holder.get_mut("data")?.get_mut("tabs")?.as_array_mut()?;
        return tabs
            .iter_mut()
            .find(|entry| entry["id"].as_str() == Some(tab))
            .and_then(Value::as_object_mut);
    }
    if holder.contains_key("box") {
        let inner = holder.get_mut("inner")?;
        return tab_entry_mut(inner, tab);
    }
    let kids = holder.get_mut("kids")?.as_array_mut()?;
    for kid in kids {
        if let Some(found) = tab_entry_mut(kid.get_mut("node")?, tab) {
            return Some(found);
        }
    }
    None
}

/// Gives each tab of `spaces`, the spaces that a window writes, the member role that projects.json holds for a tab with its
/// identifier, in any project and space. The role operations are the only writers of the member, so a layout write of a window,
/// whose layout holds the member as the tab was created, never replaces the record of a role; a tab that projects.json does not
/// hold yet keeps the member that the window gives it (docs/spec/agent-roles.md#tab-role-state).
pub fn keep_stored_roles(projects: &[Value], spaces: &mut Value) {
    let mut stored = HashMap::new();
    for project in projects {
        layout_tabs(&project["spaces"], &mut |tab| {
            if let (Some(id), Some(role)) = (tab.get("id").and_then(Value::as_str), tab.get("role"))
            {
                stored.insert(id.to_owned(), role.clone());
            }
        });
    }
    layout_tabs_mut(spaces, &mut |tab| {
        let held = tab
            .get("id")
            .and_then(Value::as_str)
            .and_then(|id| stored.get(id))
            .cloned();
        if let Some(role) = held {
            tab.insert("role".to_owned(), role);
        }
    });
}

/// Visits every tab record with a text identifier in the spaces of a project, at any depth of their layouts: a tab is an object of
/// the tab list of the data of a card. Another form visits nothing, because the reader and walk_tabs judge the form.
fn layout_tabs(node: &Value, visit: &mut dyn FnMut(&Map<String, Value>)) {
    match node {
        Value::Array(items) => items.iter().for_each(|item| layout_tabs(item, visit)),
        Value::Object(held) => {
            if let Some(tabs) = held
                .get("data")
                .and_then(|data| data.get("tabs"))
                .and_then(Value::as_array)
            {
                for tab in tabs.iter().filter_map(Value::as_object) {
                    if tab.get("id").is_some_and(Value::is_string) {
                        visit(tab);
                    }
                }
            }
            for (key, value) in held {
                if key != "data" {
                    layout_tabs(value, visit);
                }
            }
        }
        _ => {}
    }
}

/// layout_tabs for a change of each visited tab record.
fn layout_tabs_mut(node: &mut Value, visit: &mut dyn FnMut(&mut Map<String, Value>)) {
    match node {
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| layout_tabs_mut(item, visit)),
        Value::Object(held) => {
            if let Some(tabs) = held
                .get_mut("data")
                .and_then(|data| data.get_mut("tabs"))
                .and_then(Value::as_array_mut)
            {
                for tab in tabs.iter_mut().filter_map(Value::as_object_mut) {
                    if tab.get("id").is_some_and(Value::is_string) {
                        visit(tab);
                    }
                }
            }
            for (key, value) in held.iter_mut() {
                if key != "data" {
                    layout_tabs_mut(value, visit);
                }
            }
        }
        _ => {}
    }
}
