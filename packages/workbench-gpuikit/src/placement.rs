//! The placement of the surfaces of a window of the gpuikit workbench ([native views](../../../docs/spec/hosts.md#native-views)): the
//! lines that a frame left ([surfaces](crate::surfaces)) become the request of the preparation `syncSurfaces`, with the declaration
//! of each composition that the host does not hold yet, which the workbench sends before the request, and the start values of each
//! view that the host does not hold ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::{
    declarations::declarations,
    layout::state::read_state,
    plugins::LoadedPlugin,
    shell::{Model, Project},
    surfaces::Placement,
};

/// KINDS are the kinds of the declaration entries of the start values of a view, in the order of their members.
const KINDS: [&str; 3] = ["status", "commands", "element"];

/// Held is what the host of the window holds from the preparations that it took: the surfaces whose composition it holds, the start
/// values of each view as they were sent, the entries of the surfaces of the last preparation and that preparation without its
/// start values, which a request with the same layout and the same start values repeats, and the refusal of each tab whose view
/// did not start, which a later placement of the same refusal does not show again. frames holds the declared frame `{x, y, w, h}`
/// of each surface of the placement in window points, the bounds of its slot, which `core.surfaces` states beside the applied frame
/// of the request.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub declared: HashSet<String>,
    pub starts: HashMap<String, Value>,
    pub surfaces: Vec<Value>,
    pub last: Option<Value>,
    pub refused: HashMap<String, String>,
    pub frames: HashMap<String, Value>,
}

/// Built is the placement of the lines of a frame: the arguments of `compositionDeclare` that precede the request, in the order of
/// the surfaces, the argument of `syncSurfaces`, the refusal of each tab whose view does not start, and what the host holds after
/// it takes the request.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub declares: Vec<Value>,
    pub request: Value,
    pub refusals: Vec<String>,
    pub held: Held,
}

/// declarations_of returns the declarations of the start values of a view of plugin: for each kind, the entries of that kind that a
/// surface document registers, in the order of `exposure.json`, and then the entries of that kind of the `exposes` of the plugin, in
/// the order of plugin.json. An `exposes` member of a kind that is not a list is refused with the plugin and the kind.
pub fn declarations_of(plugin: &LoadedPlugin) -> Result<Value, String> {
    let mut declared = Map::new();
    for kind in KINDS {
        let mut entries = declarations().surface_document(kind).to_vec();
        match plugin.exposes.get(kind) {
            // default: a plugin without entries of a kind adds none.
            None => {}
            Some(Value::Array(own)) => entries.extend(own.iter().cloned()),
            Some(other) => {
                return Err(format!(
                    "plugin {}: exposes.{kind} is {other}, not a list",
                    plugin.id
                ));
            }
        }
        declared.insert(kind.to_string(), Value::Array(entries));
    }
    Ok(Value::Object(declared))
}

/// shown_tab returns the id of the card and the entry of the tab id in the active space of project, or None when no card of that
/// space holds the tab.
fn shown_tab(project: &Project, id: &str) -> Result<Option<(String, Value)>, String> {
    let Some(space) = project.active_space() else {
        return Ok(None);
    };
    let root = read_state(&space["layout"]["state"])
        .map_err(|error| format!("project {}: {error}", project.id))?;
    Ok(root.cards().into_iter().find_map(|card| {
        let tabs = card.data.as_ref()?.get("tabs")?.as_array()?;
        tabs.iter()
            .find(|tab| tab["id"].as_str() == Some(id))
            .map(|tab| (card.id.clone(), tab.clone()))
    }))
}

/// held_tab returns whether a space of a project that the window opened holds the tab id in its layout, which keeps the view of the
/// tab in the window while another space or screen shows.
fn held_tab(model: &Model, id: &str) -> bool {
    model
        .open
        .iter()
        .filter_map(|project| model.project(project))
        .flat_map(|project| project.record["spaces"].as_array().into_iter().flatten())
        .filter_map(|space| read_state(&space["layout"]["state"]).ok())
        .any(|root| {
            root.cards().iter().any(|card| {
                card.data
                    .as_ref()
                    .and_then(|data| data["tabs"].as_array())
                    .is_some_and(|tabs| tabs.iter().any(|tab| tab["id"].as_str() == Some(id)))
            })
        })
}

/// origin_of returns the origin of the view tab tab of the plugin plugin, `{directory}` with an absolute path or null, and refuses
/// a missing origin and one of another form with the tab and its plugin ([tab origin](../../../docs/spec/projects.md#tab-origin)).
fn origin_of(tab: &Value, id: &str, plugin: &str) -> Result<Value, String> {
    let origin = tab.get("origin").unwrap_or(&Value::Null);
    let valid = origin.as_object().is_some_and(|members| {
        members.len() == 1
            && match members.get("directory") {
                Some(Value::Null) => true,
                Some(Value::String(path)) => path.starts_with('/'),
                _ => false,
            }
    });
    match valid {
        true => Ok(origin.clone()),
        false => Err(format!(
            "tab {id} of plugin {plugin}: the origin {origin} is not {{directory}} with an absolute path or null, so its view does not start"
        )),
    }
}

/// build returns the placement of the lines of placement in the window that model shows, with what held states that the host holds,
/// or None when the request would repeat the last request with the same start values, which is not sent. Each slot is the surface of
/// a tab of the shown space: a view tab whose origin is refused stays out of the request, with its refusal when held holds no
/// refusal of the same text for it; each other surface that
/// the host holds and whose tab a space of the window still holds stays in the request as invisible, so the host keeps its view. A
/// slot of no tab of the shown space, a plugin without a view composition and a `viewProcess` that is not `plugin` or `view` fail
/// the placement.
pub fn build(model: &Model, placement: &Placement, held: &Held) -> Result<Option<Built>, String> {
    let mut table: Vec<Value> = Vec::new();
    let mut surfaces = Vec::new();
    let mut declares = Vec::new();
    let mut refusals = Vec::new();
    let mut next = Held::default();
    let mut sent = false;
    let process = match model.applied("viewProcess").0 {
        Value::String(process) if process == "plugin" || process == "view" => process,
        other => {
            return Err(format!(
                "the setting viewProcess is {other}, not plugin or view"
            ));
        }
    };
    let dim = model.applied("dim").0 == Value::Bool(true);
    for slot in &placement.slots {
        let id = slot.surface.to_string();
        let project = model
            .opened()
            .ok_or_else(|| format!("surface {id} is drawn while the window shows no project"))?;
        let (card, tab) = shown_tab(project, &id)?.ok_or_else(|| {
            format!(
                "surface {id} is no tab of the shown space of {}",
                project.id
            )
        })?;
        let plugin_id = tab["plugin"].as_str().unwrap_or_default();
        let plugin = model
            .plugins
            .iter()
            .find(|plugin| plugin.surface && plugin.id == plugin_id)
            .ok_or_else(|| format!("surface {id}: plugin {plugin_id} has no surface"))?;
        let composition = plugin
            .composition
            .as_ref()
            .filter(|composition| composition["kind"] == "view")
            .ok_or_else(|| {
                format!(
                    "plugin {plugin_id}: surface.composition is {}, not a view composition",
                    plugin.composition.clone().unwrap_or(Value::Null)
                )
            })?;
        let origin = match origin_of(&tab, &id, plugin_id) {
            Ok(origin) => origin,
            Err(refusal) => {
                if held.refused.get(&id) != Some(&refusal) {
                    refusals.push(refusal.clone());
                }
                next.refused.insert(id, refusal);
                continue;
            }
        };
        let focused = project
            .active_space()
            .and_then(|space| space["layout"]["focusedId"].as_str());
        let applied = slot.applied();
        let mut entry = json!({
            "id": id,
            "x": f64::from(f32::from(applied.origin.x)),
            "y": f64::from(f32::from(applied.origin.y)),
            "w": f64::from(f32::from(applied.size.width)),
            "h": f64::from(f32::from(applied.size.height)),
            "visible": slot.visible(),
            "dim": dim && focused != Some(card.as_str()),
            "plugin": plugin_id,
            "composition": composition,
            "programs": plugin.programs,
        });
        next.surfaces.push(entry.clone());
        let bounds = slot.bounds;
        next.frames.insert(
            id.clone(),
            json!({
                "x": f64::from(f32::from(bounds.origin.x)),
                "y": f64::from(f32::from(bounds.origin.y)),
                "w": f64::from(f32::from(bounds.size.width)),
                "h": f64::from(f32::from(bounds.size.height)),
            }),
        );
        let start = json!({
            "params": tab.get("params").cloned().unwrap_or(Value::Null),
            "origin": origin,
            "project": {"id": project.id, "root": project.root},
            "declarations": declarations_of(plugin)?,
            "diagnostics": null,
            "section": null,
            "dialog": null,
            "process": process,
        });
        if held.starts.get(&id) != Some(&start) {
            let mut wire = start.clone();
            let index = match table
                .iter()
                .position(|entry| *entry == start["declarations"])
            {
                Some(index) => index,
                None => {
                    table.push(start["declarations"].clone());
                    table.len() - 1
                }
            };
            wire["declarations"] = json!(index);
            entry["start"] = wire;
            sent = true;
        }
        next.starts.insert(id.clone(), start);
        if !held.declared.contains(&id) {
            declares.push(json!({"surface": id, "plugin": plugin_id, "composition": composition}));
        }
        next.declared.insert(id);
        surfaces.push(entry);
    }
    for retained in &held.surfaces {
        let id = retained["id"].as_str().unwrap_or_default();
        if next.declared.contains(id) || !held_tab(model, id) {
            continue;
        }
        let mut entry = retained.clone();
        entry["visible"] = json!(false);
        next.surfaces.push(entry.clone());
        if let Some(start) = held.starts.get(id) {
            next.starts.insert(id.to_string(), start.clone());
        }
        if let Some(frame) = held.frames.get(id) {
            next.frames.insert(id.to_string(), frame.clone());
        }
        next.declared.insert(id.to_string());
        surfaces.push(entry);
    }
    let layout = json!({
        "settled": true,
        "overlays": [],
        "surfaces": next.surfaces,
        "titlebar": f64::from(f32::from(placement.row)),
        "viewport": {
            "width": f64::from(f32::from(placement.viewport.width)),
            "height": f64::from(f32::from(placement.viewport.height)),
        },
    });
    if !sent && declares.is_empty() && held.last.as_ref() == Some(&layout) {
        return Ok(None);
    }
    let mut request = layout.clone();
    request["declarations"] = Value::Array(table);
    request["surfaces"] = Value::Array(surfaces);
    next.last = Some(layout);
    Ok(Some(Built {
        declares,
        request,
        refusals,
        held: next,
    }))
}
