//! The gpuikit replay of the trees of the official resolver of A2UI (docs/spec/cases/a2ui-trees.json, F2190): each spec with its state
//! draws the wanted tree, and a typed text stays with its field.

use std::cell::Cell;
use std::rc::Rc;

use serde_json::{Map, Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::components_spec::spec_text;
use soksak_workbench_gpuikit::spec_surface::{SpecDrawn, SpecSurface};

/// shown are the nodes as their components draw them.
fn shown(nodes: &[SpecDrawn], roles: &Value) -> Value {
    nodes.iter().map(|node| {
        let mut props = Map::new();
        for (name, value) in &node.props {
            let value = match roles[format!("{}.{name}", node.kind)].as_str() {
                Some("DynamicString") => json!(spec_text(node, name)),
                Some("DynamicBoolean") => json!(*value == json!(true)),
                _ => value.clone(),
            };
            if value != json!(null) && value != json!("") && value != json!(false) {
                props.insert(name.clone(), value);
            }
        }
        let mut out = json!({"kind": node.kind, "props": props, "children": shown(&node.children, roles)});
        if !node.expose.is_empty() {
            out["name"] = json!(node.expose);
        }
        if let Some(press) = node.events.get("press") {
            let params: Map<String, Value> =
                press.params.clone().into_iter().filter(|(_, value)| !value.is_null()).collect();
            out["events"] = json!({"press": {"command": press.command, "params": params}});
        }
        out
    }).collect()
}

/// same compares two values with their numbers as doubles; flags tells whether the props of the role DynamicBoolean count.
fn same(a: &Value, b: &Value, roles: &Value, flags: bool) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b, roles, flags))
        }
        (Value::Object(a), Value::Object(b)) => {
            let kind = a.get("kind").and_then(Value::as_str);
            a.keys().chain(b.keys()).all(|name| {
                let (Some(one), Some(two)) = (
                    a.get(name).or(Some(&Value::Null)),
                    b.get(name).or(Some(&Value::Null)),
                ) else {
                    return false;
                };
                let (Some(kind), "props", false) = (kind, name.as_str(), flags) else {
                    return same(one, two, roles, flags);
                };
                let kept = |props: &Value| -> Value {
                    let props = props.as_object().cloned().unwrap_or_default();
                    Value::Object(
                        props
                            .into_iter()
                            .filter(|(prop, _)| {
                                roles[format!("{kind}.{prop}")] != json!("DynamicBoolean")
                            })
                            .collect(),
                    )
                };
                same(&kept(one), &kept(two), roles, flags)
            })
        }
        (a, b) => a == b,
    }
}

fn fields(nodes: &[SpecDrawn], out: &mut Vec<(String, String, String)>) {
    for node in nodes {
        if node.kind == "TextArea" {
            out.push((node.expose.clone(), node.item.clone(), node.draft.clone()));
        }
        fields(&node.children, out);
    }
}

#[test]
fn the_trees_of_the_official_a2ui_resolver_are_drawn() {
    let file: Value =
        serde_json::from_str(include_str!("../../../docs/spec/cases/a2ui-trees.json")).unwrap();
    let roles = &file["roles"];
    let (mut trees, mut differ, mut flagged, mut right, mut lost, mut moved) = (0, 0, 0, 0, 0, 0);
    let refused = Rc::new(Cell::new(0));
    let mut first = Vec::new();
    for each in file["cases"].as_array().unwrap() {
        let mut surface: Option<SpecSurface> = None;
        let (mut last, mut revision) = (Value::Null, 0);
        for (i, step) in each["steps"].as_array().unwrap().iter().enumerate() {
            if step["spec"].is_null() {
                (surface, last) = (None, Value::Null);
                continue;
            }
            if step["spec"] != last {
                (last, revision) = (step["spec"].clone(), 0);
                surface = Some(
                    SpecSurface::new("probe", "tab-1", &last.to_string(), DEFAULT_UI_CAPS).unwrap(),
                );
            }
            let surface = surface.as_mut().unwrap();
            revision += 1;
            let count = refused.clone();
            surface.offer(
                "ui.state",
                json!({"surface": "tab-1", "revision": revision, "state": step["state"]}),
                Box::new(move |reply| {
                    if reply.is_err() {
                        count.set(count.get() + 1)
                    }
                }),
            );
            surface.frame();
            let texts = step["texts"].as_array().unwrap();
            if i == 0 {
                let mut typed = Vec::new();
                fields(&surface.tree(), &mut typed);
                for (j, (expose, item, _)) in typed.iter().enumerate() {
                    surface.set_draft(expose, item, texts[j].as_str().unwrap());
                }
            }
            trees += 1;
            let tree = surface.tree();
            let got = shown(&tree, roles);
            if !same(&got, &step["want"], roles, false) {
                differ += 1;
                if first.len() < 3 {
                    first.push(format!(
                        "{} step {i}\n  got  {got}\n  want {}",
                        each["name"], step["want"]
                    ));
                }
            } else if !same(&got, &step["want"], roles, true) {
                flagged += 1;
            }
            let mut now = Vec::new();
            fields(&tree, &mut now);
            for ((_, _, draft), want) in now.iter().zip(texts) {
                if json!(draft) == *want {
                    right += 1;
                } else if draft.is_empty() {
                    lost += 1;
                } else {
                    moved += 1;
                }
            }
        }
    }
    assert!(
        differ + flagged + refused.get() + lost + moved == 0,
        "{trees} trees: {differ} differ, {flagged} differ only in a flag, {} refused; texts: {right} right, {lost} lost, {moved} in another row or back\n{}",
        refused.get(),
        first.join("\n")
    );
}
