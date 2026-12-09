//! The part of the window in `exposure.snapshot`: the items of an element
//! ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).

use gpui_kit::{Bounds, SharedString, point, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Facts},
    window_snapshot::drawn_items,
};

/// An item carries each fact that the component of its element states, in the order of the specification, and leaves out each fact
/// that the component does not state; an element without a box is not drawn and has no item.
#[test]
fn an_item_carries_the_facts_of_its_element() {
    let binder = Binder::default();
    binder.begin();
    let laid = Some(Bounds::new(point(px(1.), px(2.)), size(px(30.), px(10.))));
    let facts = Facts {
        text: Some("열기".to_string()),
        disabled: Some(false),
        font: Some((13., 400)),
        radius: Some([4., 4., 4., 4.]),
        params: Some(json!({"card": "a"})),
        level: None,
        checked: None,
        expanded: None,
    };
    binder.record(
        "core.card.tab".into(),
        SharedString::default(),
        laid,
        Some("tab"),
        None,
        None,
        None,
        false,
        facts,
    );
    binder.record(
        "core.card.tab".into(),
        SharedString::default(),
        None,
        Some("tab"),
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    binder.record(
        "core.card.tab".into(),
        SharedString::default(),
        laid,
        Some("tab"),
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    binder.commit();
    let items = drawn_items(&binder.tree(), "core.card.tab");
    let keys = |item: &Value| -> Vec<String> {
        item.as_object()
            .map(Map::keys)
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    };
    assert_eq!(
        keys(&items[0]),
        [
            "index",
            "role",
            "text",
            "rect",
            "inert",
            "disabled",
            "fontSize",
            "fontWeight",
            "radius",
            "command",
            "params"
        ]
    );
    assert_eq!(
        items[0],
        json!({
            "index": 0, "role": "tab", "text": "열기",
            "rect": {"x": 1.0, "y": 2.0, "width": 30.0, "height": 10.0},
            "inert": false, "disabled": false, "fontSize": 13.0, "fontWeight": 400, "radius": [4.0, 4.0, 4.0, 4.0],
            "command": null, "params": {"card": "a"},
        })
    );
    assert_eq!(items.len(), 2);
    assert_eq!(
        keys(&items[1]),
        ["index", "role", "rect", "inert", "command"]
    );
    assert_eq!(items[1]["index"], json!(2));
}

/// An item carries the level of a heading, whether a radio is checked and whether a button holds its list open, as the binder element
/// records them, and leaves out each state that the component does not state, by the shared cases of
/// `docs/spec/cases/snapshot-item-states.json`, which the page and mygo read too.
#[test]
fn an_item_carries_the_states_of_its_element_by_the_shared_cases() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/snapshot-item-states.json"
    );
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let element = &case["element"];
        let role = match element["role"].as_str().unwrap() {
            "heading" => "heading",
            "radio" => "radio",
            "paragraph" => "paragraph",
            _ => "button",
        };
        let binder = Binder::default();
        binder.begin();
        let facts = Facts {
            text: Some(name.to_string()),
            level: element["level"].as_u64().map(|level| level as u8),
            checked: element["checked"].as_bool(),
            expanded: element["expanded"].as_bool(),
            ..Facts::default()
        };
        binder.record(
            "core.card.tab".into(),
            SharedString::default(),
            Some(Bounds::new(point(px(1.), px(2.)), size(px(30.), px(10.)))),
            Some(role),
            None,
            None,
            None,
            false,
            facts,
        );
        binder.commit();
        let items = drawn_items(&binder.tree(), "core.card.tab");
        let states: Map<String, Value> = ["level", "checked", "expanded"]
            .into_iter()
            .filter_map(|key| {
                items[0]
                    .get(key)
                    .map(|value| (key.to_string(), value.clone()))
            })
            .collect();
        assert_eq!(items[0]["role"], element["role"], "{name}");
        assert_eq!(Value::Object(states), case["item"], "{name}");
    }
}
