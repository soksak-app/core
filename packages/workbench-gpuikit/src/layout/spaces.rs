//! The spaces of a stored project record: the space list, the active space and the space counter `named`
//! ([persistence](../../../../docs/spec/projects.md#persistence)). The record keeps every member that these
//! functions do not read.

use serde_json::{Value, json};

use super::state::{Node, read_state};

fn spaces(project: &Value) -> &[Value] {
    project
        .get("spaces")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn index_of(project: &Value, id: &str) -> Option<usize> {
    spaces(project)
        .iter()
        .position(|space| space.get("id").and_then(Value::as_str) == Some(id))
}

fn unknown(id: &str) -> String {
    format!("Unknown space: {id}")
}

/// The space `id` of the project.
pub fn space_in(project: &Value, id: &str) -> Result<Value, String> {
    index_of(project, id)
        .map(|index| spaces(project)[index].clone())
        .ok_or_else(|| unknown(id))
}

/// Adds the space `id` with `layout` as the last space, named by the next number of the counter, and makes it active.
pub fn append_space(project: &mut Value, id: &str, layout: Value) -> Value {
    let named = project.get("named").and_then(Value::as_u64).unwrap_or(0) + 1;
    let space = json!({"id": id, "title": format!("SPACE{named}"), "layout": layout});
    project["named"] = json!(named);
    match project.get_mut("spaces").and_then(Value::as_array_mut) {
        Some(list) => list.push(space.clone()),
        None => project["spaces"] = json!([space.clone()]),
    }
    project["activeSpaceId"] = json!(id);
    space
}

/// The close of the space `id`: its index and the space that becomes active, which is `None` when the closed space
/// is not the active one. The only space is not closed, so its close is `None`.
pub fn closing_space(project: &Value, id: &str) -> Result<Option<Value>, String> {
    let list = spaces(project);
    if list.len() <= 1 {
        return Ok(None);
    }
    let at = index_of(project, id).ok_or_else(|| unknown(id))?;
    let active = project.get("activeSpaceId").and_then(Value::as_str) == Some(id);
    let next = if active {
        let next = if at + 1 < list.len() { at + 1 } else { at - 1 };
        list[next].clone()
    } else {
        Value::Null
    };
    Ok(Some(json!({"at": at, "next": next})))
}

/// Removes the space `id` and returns it; the space after it, or before the last, becomes active when it was the
/// active space. The only space is not removed, so its removal is `None`.
pub fn remove_space(project: &mut Value, id: &str) -> Result<Option<Value>, String> {
    let Some(closing) = closing_space(project, id)? else {
        return Ok(None);
    };
    let at = closing["at"].as_u64().expect("the index of the space") as usize;
    let next = closing["next"].get("id").cloned();
    let removed = project["spaces"]
        .as_array_mut()
        .expect("the spaces of the project")
        .remove(at);
    if let Some(next) = next {
        project["activeSpaceId"] = next;
    }
    Ok(Some(removed))
}

/// Gives the space `id` the title `title`; its id and layout stay.
pub fn rename_space(project: &mut Value, id: &str, title: &str) -> Result<(), String> {
    let at = index_of(project, id).ok_or_else(|| unknown(id))?;
    project["spaces"][at]["title"] = json!(title);
    Ok(())
}

/// The ids of the tabs of every space of the project, in the order of the spaces, of the cards in their tree and
/// of the tabs of each card.
pub fn space_tab_ids(project: &Value) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for space in spaces(project) {
        let root: Node = read_state(&space["layout"]["state"])?;
        for card in root.cards() {
            let Some(Value::Array(tabs)) = card.data.as_ref().and_then(|data| data.get("tabs"))
            else {
                continue;
            };
            ids.extend(
                tabs.iter()
                    .filter_map(|tab| tab.get("id").and_then(Value::as_str))
                    .map(str::to_string),
            );
        }
    }
    Ok(ids)
}
