//! The gpuikit replay of the shared cases of the events of a spec surface (docs/spec/cases/spec-events.json, F2190): a press reads the
//! drafts that its params name at the press, the drawn tree holds none of them, and a select gives its value under its valueName.

use serde_json::{Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::spec_surface::{SpecDrawn, SpecSurface};

fn cases() -> Value {
    serde_json::from_str(include_str!("../../../docs/spec/cases/spec-events.json")).unwrap()
}

fn events_of(nodes: &[SpecDrawn]) -> String {
    nodes
        .iter()
        .map(|node| format!("{:?}{}", node.events, events_of(&node.children)))
        .collect()
}

#[test]
fn each_spec_event_case_gives_its_call() {
    for each in cases()["cases"].as_array().unwrap() {
        let name = &each["name"];
        let mut surface =
            SpecSurface::new("probe", "tab-1", &each["spec"].to_string(), DEFAULT_UI_CAPS).unwrap();
        surface.offer(
            "ui.state",
            json!({"surface": "tab-1", "revision": 1, "state": each["state"], "lists": {}}),
            Box::new(|reply| {
                reply.unwrap();
            }),
        );
        surface.frame();
        let drafts = each["drafts"].as_array().unwrap();
        for draft in drafts {
            let text = |key: &str| draft[key].as_str().unwrap();
            surface.set_draft(text("name"), text("item"), text("value"));
        }
        let held = events_of(&surface.tree());
        for draft in drafts {
            let value = draft["value"].as_str().unwrap();
            assert!(
                !held.contains(value),
                "{name}: the tree holds the draft {value}"
            );
        }
        let event = |key: &str| each["event"][key].as_str();
        let call = surface
            .press(
                event("name").unwrap(),
                event("item").unwrap(),
                event("event").unwrap(),
                event("value"),
            )
            .unwrap_or_else(|| panic!("{name}: the event runs nothing"));
        assert_eq!(
            json!({"command": call.command, "params": call.params}),
            each["call"],
            "{name}"
        );
    }
}

#[test]
fn each_spec_event_refusal_gives_its_error() {
    for each in cases()["refusals"].as_array().unwrap() {
        let refused =
            SpecSurface::new("probe", "tab-1", &each["spec"].to_string(), DEFAULT_UI_CAPS);
        assert_eq!(
            refused.err().as_deref(),
            each["error"].as_str(),
            "{}",
            each["name"]
        );
    }
}

#[test]
fn each_spec_field_case_shows_its_text() {
    for each in cases()["fields"].as_array().unwrap() {
        let name = &each["name"];
        let mut surface =
            SpecSurface::new("probe", "tab-1", &each["spec"].to_string(), DEFAULT_UI_CAPS).unwrap();
        let expose = each["spec"]["expose"].as_str().unwrap();
        let mut revision = 0;
        for (i, step) in each["steps"].as_array().unwrap().iter().enumerate() {
            if step["state"].is_object() {
                revision += 1;
                surface.offer(
                    "ui.state",
                    json!({"surface": "tab-1", "revision": revision, "state": step["state"], "lists": {}}),
                    Box::new(|reply| {
                        reply.unwrap();
                    }),
                );
                surface.frame();
            }
            if let Some(text) = step["type"].as_str() {
                surface.set_draft(expose, "", text);
            }
            if let Some(trigger) = step["commit"].as_str() {
                let call = surface.commit(expose, "", trigger, false);
                let params = call.map_or(Value::Null, |call| Value::Object(call.params));
                assert_eq!(params, step["call"], "{name}: step {i}");
                if params.is_object() && trigger == "enter" {
                    surface.committed(expose, "");
                }
            }
            assert_eq!(
                surface.tree()[0].draft.as_str(),
                step["text"].as_str().unwrap(),
                "{name}: step {i}"
            );
        }
    }
}
