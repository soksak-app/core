//! The note of a tab in the model of a window ([note](../../../docs/spec/activity.md#note)): the window takes the value of each status
//! that declares note on the surface of a tab as it takes the statuses that declare activity, gives the note of each tab, shows the
//! error of a refused note value with the source `note <tab>`, and `core.layers` lists the note of the tab of each layer.

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::shell::{Model, Project};

/// model returns the model of the window main that shows the project p, whose active space s1 holds the card a with the tab a1 of
/// board, which declares the presentation layer and the note statuses board.step and board.role, and the tab a2 of plain.
fn model() -> Model {
    let manifests = vec![
        json!({"id": "board", "name": "Board", "mark": "B", "icon": r#"<path d="M2 2h12"/>"#, "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "presentations": ["tab", "layer"],
        }, "exposes": {"status": [
            {"name": "board.step", "note": true},
            {"name": "board.state", "activity": true},
            {"name": "board.role", "note": true},
        ]}}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str, plugin: &str| json!({"id": id, "plugin": plugin, "title": id, "role": null, "origin": {"directory": null}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1", "board"), tab("a2", "plain")]}}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// errors returns the text of each shown error with the source `note <tab>`.
fn errors(model: &Model) -> Vec<(String, String)> {
    model
        .failures
        .iter()
        .filter(|failure| failure.place.starts_with("note "))
        .map(|failure| (failure.place.clone(), failure.text.clone()))
        .collect()
}

#[test]
fn the_note_of_a_tab_is_the_first_note_status_with_a_value_and_a_refused_value_shows_its_error() {
    let mut model = model();
    assert_eq!(model.tab_note_of("a1"), None, "no surface sent a value");
    model.note_status("a1", "board.role", &json!("리더"));
    assert_eq!(model.tab_note_of("a1").as_deref(), Some("리더"));
    model.note_status("a1", "board.step", &json!("2/4"));
    assert_eq!(
        model.tab_note_of("a1").as_deref(),
        Some("2/4"),
        "the first status in the order of the declaration gives the note"
    );
    model.note_status("a1", "board.step", &json!(3));
    assert_eq!(model.tab_note_of("a1"), None);
    assert_eq!(
        errors(&model),
        vec![(
            "note a1".to_string(),
            "board exposes board.step on tab a1: note value 3 is not a text of 1 to 16 characters"
                .to_string()
        )]
    );
    model.note_status("a1", "board.step", &Value::Null);
    assert_eq!(model.tab_note_of("a1").as_deref(), Some("리더"));
    assert_eq!(errors(&model), vec![], "a valid value withdraws the error");
}

#[test]
fn core_layers_lists_the_note_of_the_tab_of_each_layer() {
    let mut model = model();
    model
        .layer_command("core.layer.place", &json!({"tab": "a1"}), None)
        .expect("the place");
    assert_eq!(model.layers_status()[0]["note"], Value::Null);
    model.note_status("a1", "board.step", &json!("2/4"));
    assert_eq!(model.layers_status()[0]["note"], json!("2/4"));
}
