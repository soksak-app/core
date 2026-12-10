//! The part of the window in `exposure.snapshot`: the layout of the shown space, the loaded plugins, the group of core, one group
//! per surface and the declared entries that no owner registered ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).
//! The host adds the window and its own group.

use gpui_kit::{Pixels, Size};
use serde_json::{Map, Value, json};

use crate::{
    binder::{Binder, Element},
    cards::{drawn_plane, space_tree},
    declarations::declarations,
    exposure_list::{Owner, owner_of},
    layout::{
        card_data,
        groups::GroupTree,
        outline::Rect,
        state::{Axis, Node},
        tree::is_place,
    },
    registry::{ENDED, INVALID_PARAMS, Refusal},
    shell::Model,
    view_calls::KINDS,
};

/// surface_param reads the params of `exposure.snapshot`: no member, or `surface`, the text that names the surface whose group the
/// answer holds. Other params are refused with -32602.
pub fn surface_param(params: &Value) -> Result<Option<String>, Refusal> {
    let refused = || Refusal {
        code: INVALID_PARAMS,
        message: format!("exposure.snapshot takes no params or {{surface}}, not {params}"),
    };
    let members = params.as_object().ok_or_else(refused)?;
    match (members.len(), members.get("surface")) {
        (0, _) => Ok(None),
        (1, Some(Value::String(surface))) => Ok(Some(surface.clone())),
        _ => Err(refused()),
    }
}

/// unknown_surface returns the refusal of a request whose `surface` names no surface of the window.
pub fn unknown_surface(surface: &str) -> Refusal {
    Refusal {
        code: INVALID_PARAMS,
        message: format!("surface {surface} is not a surface of this window"),
    }
}

/// layout returns the arrangement of the active space of the window that shows model, whose elements record into binder and whose
/// plane has the size plane: `{space, focused, root, groups}` with frames in window points, or null while the window shows no
/// space, such as while the project home is in front or before a frame drew the plane. `root` is null for a space that holds no
/// content card.
pub fn layout(
    model: &Model,
    binder: &Binder,
    plane: Option<Size<Pixels>>,
) -> Result<Value, String> {
    let (Some(project), Some(applied), Some(size), Some(drawn)) =
        (model.opened(), model.look()?, plane, drawn_plane(binder))
    else {
        return Ok(Value::Null);
    };
    let Some(space) = project.active_space() else {
        return Ok(Value::Null);
    };
    let tree = space_tree(project, applied.gap, size)
        // default: | Err("the shown project has no active space"|a shown project without an active space is the error of the snapshot.
        .unwrap_or_else(|| Err("the shown project has no active space".to_string()))
        .map_err(|error| format!("{}: {error}", project.title))?;
    let origin = (
        f64::from(f32::from(drawn.origin.x)),
        f64::from(f32::from(drawn.origin.y)),
    );
    let shape = Shape {
        tree: &tree,
        origin,
        labels: &model.labels,
    };
    let root = shape
        .node(&tree.root(), None)?
        .map(|mut root| {
            root["size"] = json!(1.0);
            root
        })
        // default: a window without a shown tree has the tree null.
        .unwrap_or(Value::Null);
    let mut groups = Vec::new();
    for id in tree.cards() {
        if !tree.is_group(&id) {
            continue;
        }
        let parent = tree.parent(&id);
        groups.push(json!({
            "card": id,
            // default: a group without a name has the empty name.
            "name": tree.name(&id).unwrap_or_default(),
            "level": tree.level(&id).map(|level| level + 1),
            "leader": tree.leader(Some(&id)),
            "leading": tree.leader(parent.as_deref()).as_deref() == Some(id.as_str()),
            "frame": shape.frame(&id)?,
            "members": tree.members(Some(&id)),
        }));
    }
    Ok(json!({
        "space": space["id"],
        "focused": space["layout"]["focusedId"],
        "root": root,
        "groups": groups,
    }))
}

/// Shape builds the nodes of the layout of a group tree whose plane lies at origin in the window.
struct Shape<'a> {
    tree: &'a GroupTree,
    origin: (f64, f64),
    /// labels are the titles that the views of the tabs reported, which each tab reports in place of its name.
    labels: &'a std::collections::HashMap<String, String>,
}

impl Shape<'_> {
    /// frame returns the frame of the card or the group card id in window points.
    fn frame(&self, id: &str) -> Result<Value, String> {
        let rect = self
            .tree
            .rect(id)
            .ok_or_else(|| format!("card {id} has no rectangle in the layout"))?;
        Ok(frame_of(Rect {
            x: rect.x + self.origin.0,
            y: rect.y + self.origin.1,
            ..rect
        }))
    }

    /// node returns the layout node of node, a member of the level of the group card parent or of the root level for None, without
    /// its size, or None for a node that holds no content card: a window sidebar is left out, and a cut left with one kid is that
    /// kid.
    fn node(&self, node: &Node, parent: Option<&str>) -> Result<Option<Value>, String> {
        let leads = |id: &str| self.tree.leader(parent).as_deref() == Some(id);
        match node {
            Node::Card(card) if is_place(&card.id) => Ok(None),
            Node::Card(card) => {
                let data = self
                    .tree
                    .grid()
                    .card(&card.id)
                    .and_then(|cell| cell.data.clone())
                    // default: a card without data reports the data null.
                    .unwrap_or(Value::Null);
                let tabs: Vec<Value> = card_data::tabs_of(&data)
                    .iter()
                    .filter_map(|tab| tab["id"].as_str())
                    .filter_map(|tab| {
                        card_data::tab_description(
                            &data,
                            tab,
                            self.labels.get(tab).map(String::as_str),
                        )
                    })
                    .collect();
                let mut entry =
                    json!({"card": card.id, "frame": self.frame(&card.id)?, "tabs": tabs});
                if let Some(parent) = parent {
                    entry["parent"] = json!(parent);
                }
                if leads(&card.id) {
                    entry["leader"] = json!(true);
                }
                Ok(Some(entry))
            }
            Node::Box { id, inner, .. } => {
                let root = self.node(inner, Some(id))?.map(|mut root| {
                    root["size"] = json!(1.0);
                    root
                });
                Ok(Some(json!({
                    "card": id,
                    "frame": self.frame(id)?,
                    "leader": leads(id),
                    "group": {
                        // default: a group without a name has the empty name.
                        "name": self.tree.name(id).unwrap_or_default(),
                        "level": self.tree.level(id).map(|level| level + 1),
                        "leader": self.tree.leader(Some(id)),
                        "root": root,
                    },
                })))
            }
            Node::Cut { axis, kids } => {
                let mut kept = Vec::new();
                for (share, kid) in kids {
                    if let Some(tree) = self.node(kid, parent)? {
                        kept.push((*share, tree));
                    }
                }
                if kept.len() <= 1 {
                    return Ok(kept.into_iter().next().map(|(_, tree)| tree));
                }
                let total: f64 = kept.iter().map(|(share, _)| share).sum();
                let frames: Vec<Rect> = kept
                    .iter()
                    .map(|(_, tree)| rect_of(&tree["frame"]))
                    .collect::<Result<_, _>>()?;
                let children: Vec<Value> = kept
                    .into_iter()
                    .map(|(share, mut tree)| {
                        tree["size"] = json!(share / total);
                        tree
                    })
                    .collect();
                let direction = match axis {
                    Axis::X => "row",
                    Axis::Y => "column",
                };
                Ok(Some(json!({
                    "direction": direction,
                    "frame": frame_of(union(&frames)),
                    "children": children,
                })))
            }
        }
    }
}

/// frame_of returns rect as a frame `{x, y, width, height}`.
fn frame_of(rect: Rect) -> Value {
    json!({"x": rect.x, "y": rect.y, "width": rect.w, "height": rect.h})
}

/// rect_of reads a frame that [frame_of] wrote.
fn rect_of(frame: &Value) -> Result<Rect, String> {
    let number = |member: &str| {
        frame[member]
            .as_f64()
            .ok_or_else(|| format!("the frame {frame} has no {member}"))
    };
    Ok(Rect {
        x: number("x")?,
        y: number("y")?,
        w: number("width")?,
        h: number("height")?,
    })
}

/// union returns the smallest rectangle that holds each of rects, which are at least one.
fn union(rects: &[Rect]) -> Rect {
    let left = rects
        .iter()
        .map(|rect| rect.x)
        .fold(f64::INFINITY, f64::min);
    let top = rects
        .iter()
        .map(|rect| rect.y)
        .fold(f64::INFINITY, f64::min);
    let right = rects
        .iter()
        .map(|rect| rect.x + rect.w)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = rects
        .iter()
        .map(|rect| rect.y + rect.h)
        .fold(f64::NEG_INFINITY, f64::max);
    Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

/// plugins returns each loaded plugin of the window as `{plugin, name, description, surface}`, where `surface` is null for a plugin
/// without a tab surface and otherwise `{params, opens}`.
pub fn plugins(model: &Model) -> Value {
    model
        .plugins
        .iter()
        .map(|plugin| {
            let surface = match plugin.surface {
                false => Value::Null,
                true => json!({
                    "params": plugin.params.clone().map_or(Value::Null, Value::Object),
                    "opens": plugin.opens,
                }),
            };
            json!({
                "plugin": plugin.id,
                "name": plugin.name,
                "description": plugin.description,
                "surface": surface,
            })
        })
        .collect()
}

/// drawn_items returns the items of the element name in tree, the elements of the last frame: each element of the name that the
/// window draws, with a non-empty box, in document order, as `{index, role, text, rect, inert, disabled, fontSize, fontWeight,
/// radius, command, params}` in window points, where each fact that the component of the element does not state is left out.
pub fn drawn_items(tree: &[Element], name: &str) -> Vec<Value> {
    tree.iter()
        .filter(|element| element.name == name)
        .filter_map(|element| {
            let bounds = element.bounds?;
            let (width, height) = (
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            );
            (width > 0. && height > 0.).then(|| {
                let facts = &element.facts;
                let mut item = Map::new();
                item.insert("index".into(), json!(element.index));
                item.insert("role".into(), json!(element.role));
                if let Some(text) = &facts.text {
                    item.insert("text".into(), json!(text));
                }
                item.insert(
                    "rect".into(),
                    json!({"x": f32::from(bounds.origin.x), "y": f32::from(bounds.origin.y), "width": width, "height": height}),
                );
                item.insert("inert".into(), json!(element.inert));
                if let Some(disabled) = facts.disabled {
                    item.insert("disabled".into(), json!(disabled));
                }
                if let Some((size, weight)) = facts.font {
                    item.insert("fontSize".into(), json!(size));
                    item.insert("fontWeight".into(), json!(weight));
                }
                if let Some(radius) = facts.radius {
                    item.insert("radius".into(), json!(radius));
                }
                item.insert(
                    "command".into(),
                    json!(element.command.as_ref().map(|command| command.to_string())),
                );
                if let Some(params) = &facts.params {
                    item.insert("params".into(), params.clone());
                }
                // The states that the component states: the level of a heading, the checked state of a radio and the expanded
                // state of a button that opens a list.
                if let Some(level) = facts.level {
                    item.insert("level".into(), json!(level));
                }
                if let Some(checked) = facts.checked {
                    item.insert("checked".into(), json!(checked));
                }
                if let Some(expanded) = facts.expanded {
                    item.insert("expanded".into(), json!(expanded));
                }
                Value::Object(item)
            })
        })
        .collect()
}

/// core_group returns the group of core from listed, the answer of `exposure.list` of the window: each core entry that core
/// registered, a status with `value` or `error` from read, an element with its items in tree, the elements of the last frame.
pub fn core_group(
    listed: &Value,
    read: &dyn Fn(&str) -> Result<Value, String>,
    tree: &[Element],
) -> Result<Value, String> {
    let mut group = Map::new();
    group.insert("owner".into(), json!("core"));
    for (kind, member) in KINDS {
        let declared = declarations().entries(member).len();
        let entries = listed[member]
            .as_array()
            .ok_or_else(|| format!("exposure.list holds no list {member}"))?;
        let mut kept = Vec::new();
        for entry in entries.iter().take(declared) {
            // default: exposure.json is part of the build and each entry names itself; the empty name is not reached.
            let name = entry["name"].as_str().unwrap_or_default();
            if entry["registered"] != true || owner_of(kind, name) != Owner::Core {
                continue;
            }
            let mut entry = entry.clone();
            if let Some(fields) = entry.as_object_mut() {
                fields.remove("registered");
            }
            match kind {
                "status" => match read(name) {
                    Ok(value) => entry["value"] = value,
                    Err(error) => entry["error"] = json!(error),
                },
                "element" => entry["items"] = Value::Array(drawn_items(tree, name)),
                _ => {}
            }
            kept.push(entry);
        }
        group.insert(member.into(), Value::Array(kept));
    }
    Ok(Value::Object(group))
}

/// unregistered returns the entries of listed, the answer of `exposure.list` of the window, that no owner registered, as
/// `{kind, name}`.
pub fn unregistered(listed: &Value) -> Vec<Value> {
    KINDS
        .iter()
        .flat_map(|(kind, member)| {
            listed[*member]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|entry| entry["registered"] == false)
                .map(move |entry| json!({"kind": kind, "name": entry["name"]}))
        })
        .collect()
}

/// surface_group returns the head of the group of a surface from its entry of `core.surfaces`, with no entries.
pub fn surface_group(surface: &Value) -> Value {
    json!({
        "owner": "surface",
        "surface": surface["surface"],
        "plugin": surface["plugin"],
        "kind": surface["kind"],
        "state": surface["state"],
        "visible": surface["visible"],
        "status": [],
        "commands": [],
        "element": [],
    })
}

/// spec_group fills group, the head of the group of a spec surface, with the elements that the window registered from its drawn tree:
/// `{name, items}` for each name of drawn, its items as [drawn_items] gives them, each item `inert` while the surface is inert, as its
/// service is not running ([window snapshot](../../../docs/spec/exposure.md#window-snapshot),
/// [service end](../../../docs/spec/plugin-ui.md#service-end)).
pub fn spec_group(mut group: Value, drawn: Vec<(String, Vec<Value>)>, inert: bool) -> Value {
    let entries = drawn
        .into_iter()
        .map(|(name, mut items)| {
            if inert {
                for item in &mut items {
                    item["inert"] = json!(true);
                }
            }
            json!({"name": name, "items": items})
        })
        .collect();
    group["element"] = Value::Array(entries);
    group
}

/// view_part fills group, the head of the group of a surface, from answer, the group that the view of the surface answered to the
/// forwarded `exposure.snapshot`: `{status, commands, element}`, whose items carry `rect` in the coordinates of the document of the
/// view. origin, the applied origin of the view, moves each rect into the window, and each item takes inert, whether the window
/// shows an open dialog over the view. A view that ended before it answered gives the group `error` with its code and message and
/// no entries; another refusal or an answer of another form fails the request.
pub fn view_part(
    mut group: Value,
    answer: Result<Value, Refusal>,
    origin: (f64, f64),
    inert: bool,
) -> Result<Value, Refusal> {
    let surface = group["surface"].clone();
    let failed = |message: String| Refusal {
        code: crate::registry::FAILED,
        message: format!("surface {surface}: {message}"),
    };
    let answer = match answer {
        Ok(answer) => answer,
        Err(refusal) if refusal.code == ENDED => {
            group["error"] = json!({"code": refusal.code, "message": refusal.message});
            return Ok(group);
        }
        Err(refusal) => {
            return Err(Refusal {
                code: refusal.code,
                message: format!("surface {surface}: {}", refusal.message),
            });
        }
    };
    for (kind, member) in KINDS {
        let entries = answer[member].as_array().ok_or_else(|| {
            failed(format!(
                "exposure.snapshot answered {member} {}, not a list",
                answer[member]
            ))
        })?;
        let mut kept = Vec::new();
        for entry in entries {
            let mut entry = entry.clone();
            if kind == "element" {
                let name = entry["name"].clone();
                let items = entry["items"].as_array_mut().ok_or_else(|| {
                    failed(format!(
                        "exposure.snapshot answered element {name} without items"
                    ))
                })?;
                for item in items {
                    let rect = &mut item["rect"];
                    let (Some(x), Some(y)) = (rect["x"].as_f64(), rect["y"].as_f64()) else {
                        return Err(failed(format!(
                            "exposure.snapshot answered an item of element {name} without a rect origin"
                        )));
                    };
                    rect["x"] = json!(x + origin.0);
                    rect["y"] = json!(y + origin.1);
                    if let Some(rect) = rect.as_object_mut() {
                        rect.remove("document");
                    }
                    item["inert"] = json!(inert);
                }
            }
            kept.push(entry);
        }
        group[member] = Value::Array(kept);
    }
    Ok(group)
}
