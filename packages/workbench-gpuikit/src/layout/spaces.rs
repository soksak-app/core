//! The spaces of a stored project record: the space list, the active space and the space counter `named`
//! ([persistence](../../../../docs/spec/projects.md#persistence)). The record keeps every member that these
//! functions do not read.

use serde_json::{Map, Value, json};

use super::{
    grid::Grid,
    groups::card_number,
    state::{Node, read_state},
    tree::is_place,
};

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
    // default: a project without the counter named has named no space.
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
    // invariant: closing_space writes at as the index of the space that it found in the same list.
    let at = closing["at"].as_u64().expect("the index of the space") as usize;
    let next = closing["next"].get("id").cloned();
    let removed = project["spaces"]
        .as_array_mut()
        // invariant: closing_space found the space in this list.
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
/// of the tabs of each card, and then of the layers of the space without a home.
pub fn space_tab_ids(project: &Value) -> Result<Vec<String>, String> {
    Ok(space_tabs(project)?
        .iter()
        .filter_map(|tab| tab.get("id").and_then(Value::as_str))
        .map(str::to_string)
        .collect())
}

/// The stored tabs of every space of the project, in the order of the spaces and of the cards of each space, and then the tabs of the
/// layers of each space without a home ([layers](../../../../docs/spec/plugins.md#layers)).
pub fn space_tabs(project: &Value) -> Result<Vec<Value>, String> {
    let mut held = Vec::new();
    for space in spaces(project) {
        let root: Node = read_state(&space["layout"]["state"])?;
        for card in root.cards() {
            let Some(Value::Array(tabs)) = card.data.as_ref().and_then(|data| data.get("tabs"))
            else {
                continue;
            };
            held.extend(tabs.iter().cloned());
        }
        // default: a layout without layers without a home stores no member layers.
        if let Some(Value::Array(layers)) = space["layout"].get("layers") {
            held.extend(layers.iter().cloned());
        }
    }
    Ok(held)
}

/// SpaceSets is a space of a project with the sets that its cards chose: the title of the space and, for each card of its tree, the
/// sets that the sides of the card store in `data.sidebars`, each once.
pub struct SpaceSets {
    pub title: String,
    pub cards: Vec<Vec<String>>,
}

/// The sets that the cards of each space of the project chose, in the order of the spaces
/// ([stored sets and links](../../../../docs/spec/settings.md#stored-sets-and-links)).
pub fn space_card_sets(project: &Value) -> Result<Vec<SpaceSets>, String> {
    let mut held = Vec::new();
    for space in spaces(project) {
        let root: Node = read_state(&space["layout"]["state"])?;
        let mut cards = Vec::new();
        for card in root.cards() {
            let mut sets: Vec<String> = Vec::new();
            let sides = card
                .data
                .as_ref()
                .and_then(|data| data.get("sidebars"))
                .and_then(Value::as_object);
            for side in sides.into_iter().flat_map(|sides| sides.values()) {
                if let Some(set) = side.get("set").and_then(Value::as_str)
                    && !sets.iter().any(|known| known == set)
                {
                    sets.push(set.to_string());
                }
            }
            cards.push(sets);
        }
        let title = space["title"]
            .as_str()
            .ok_or_else(|| format!("space {} has no title", space["id"]))?;
        held.push(SpaceSets {
            title: title.to_string(),
            cards,
        });
    }
    Ok(held)
}

/// The layout of a new space from `grid`, the `workspace.grid` of the environment declaration
/// ([environment.json](../../../../docs/spec/plugins.md#environmentjson)): its slicing tree as the stored state, each
/// content card with the tabs that it declares, the leader of the root level, `lastCard` and the space counter `named`
/// 0. `issue_tab` issues the id of each tab. A tab of a new space has no source tab, so its origin is null, and it has no
/// agent role, so its role is null ([tab origin](../../../../docs/spec/projects.md#tab-origin)); a content card that
/// declares no tab is an empty card with the active id null. The leader is the first card of the root level in reading
/// order that is not a window sidebar, and `lastCard` the largest card number of the cards, at least 1
/// ([leader](../../../../docs/spec/groups.md#leader)). `focus`, the `workspace.focus` of the environment declaration, is the
/// focused card of the new space, `windowSidebars` holds the size record of each fixed window sidebar, its declared size or
/// else `sidebar_width`, the setting `sidebarWidth`, and `sidebars` is empty, since a new space has no stored section choice
/// ([project folder](../../../../docs/spec/projects.md#project-folder)).
pub fn new_space_layout(
    grid: &Value,
    focus: &Value,
    sidebar_width: &Value,
    issue_tab: &mut dyn FnMut() -> Result<String, String>,
) -> Result<Value, String> {
    let root = grid
        .get("root")
        .ok_or("environment.json: workspace.grid has no root")?;
    let mut last = 1;
    let state = json!({"root": new_node(root, issue_tab, &mut last)?});
    let cells = Grid::new(Some(&state), &Value::Null)
        .map_err(|error| format!("environment.json: workspace.grid: {error}"))?;
    let mut cards: Vec<_> = cells
        .cards()
        .iter()
        .filter(|card| !is_place(&card.id))
        .collect();
    cards.sort_by_key(|card| (card.r0, card.c0));
    let leader = cards.first().map_or(Value::Null, |card| json!(card.id));
    let mut window_sidebars = Map::new();
    sidebar_sizes(&state["root"], sidebar_width, &mut window_sidebars);
    Ok(json!({
        "state": state,
        "leader": leader,
        "lastCard": last,
        "focusedId": focus,
        "windowSidebars": window_sidebars,
        "sidebars": {},
        "named": 0,
    }))
}

/// sidebar_sizes notes in `sizes` the size record of each window sidebar of `node`: its member `width` for the left and the right
/// sidebar and `height` for the top and the bottom one, the declared size or else `default`
/// ([external window sidebars](../../../../docs/spec/external-sidebars.md)).
fn sidebar_sizes(node: &Value, default: &Value, sizes: &mut Map<String, Value>) {
    for kid in node["kids"].as_array().into_iter().flatten() {
        sidebar_sizes(&kid["node"], default, sizes);
    }
    if let Some(id) = node["card"].as_str().filter(|id| is_place(id)) {
        let key = if matches!(id, "left" | "right") {
            "width"
        } else {
            "height"
        };
        // default: a window sidebar without a declared size takes the default size.
        let size = node.get(key).unwrap_or(default);
        sizes.insert(id.to_string(), json!({ key: size }));
    }
}

/// The stored node of the declared node `node` of the grid, which notes the largest card number in `last`.
fn new_node(
    node: &Value,
    issue_tab: &mut dyn FnMut() -> Result<String, String>,
    last: &mut u64,
) -> Result<Value, String> {
    let declared = |what: String| format!("environment.json: workspace.grid declares {what}");
    let mut made = node
        .as_object()
        .cloned()
        .ok_or_else(|| declared(format!("the node {node}, which is no object")))?;
    if let Some(kids) = node.get("kids") {
        let kids = kids
            .as_array()
            .ok_or_else(|| declared(format!("the kids {kids}, which are no list")))?;
        let mut stored = Vec::with_capacity(kids.len());
        for kid in kids {
            let (Some(share), Some(inner)) = (kid.get("share"), kid.get("node")) else {
                return Err(declared(format!(
                    "the kid {kid} without a share and a node"
                )));
            };
            let inner = new_node(inner, issue_tab, last)?;
            stored.push(json!({"share": share, "node": inner}));
        }
        made.insert("kids".into(), Value::Array(stored));
        return Ok(Value::Object(made));
    }
    let id = node
        .get("card")
        .and_then(Value::as_str)
        .ok_or_else(|| declared(format!("the node {node}, which is no cut and no card")))?;
    if let Some(number) = card_number(id) {
        *last = (*last).max(number);
    }
    // A window sidebar declares no tabs and has no data.
    let Some(tabs) = made.remove("tabs") else {
        return Ok(Value::Object(made));
    };
    let tabs = tabs
        .as_array()
        .ok_or_else(|| declared(format!("the tabs of {id}, which are no list")))?;
    let mut opened = Vec::with_capacity(tabs.len());
    for tab in tabs {
        let (Some(plugin), Some(title)) = (
            tab.get("plugin").and_then(Value::as_str),
            tab.get("title").and_then(Value::as_str),
        ) else {
            return Err(declared(format!(
                "the tab {tab} of {id} without a plugin and a title"
            )));
        };
        opened.push(json!({
            "id": issue_tab()?,
            "plugin": plugin,
            "title": title,
            "role": null,
            "origin": {"directory": null},
        }));
    }
    let active = opened.first().map_or(Value::Null, |tab| tab["id"].clone());
    made.insert("data".into(), json!({"tabs": opened, "activeId": active}));
    Ok(Value::Object(made))
}
