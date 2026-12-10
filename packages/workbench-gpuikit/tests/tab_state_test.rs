//! The tab state store of a window: it opens `tab-state.json` of format 1 or no file, refuses another format, keeps the other fields
//! of an entry when it sets its state, and writes each changed entry once ([projects](../../../docs/spec/projects.md#persistence)).

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

use soksak_workbench_gpuikit::{
    shell::Model,
    tab_state::{TabStates, stored_surface_kept},
};

/// model returns a window whose plugin notes declares `surface.unload` with the format 2 and 64 bytes, and whose plugin plain
/// declares none, with the open store stored.
fn model(stored: Value) -> Model {
    let surface = |unload: Option<Value>| {
        let mut surface = json!({"composition": {"kind": "view", "page": "index.html"}});
        if let Some(unload) = unload {
            surface["unload"] = unload;
        }
        surface
    };
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
            "surface": surface(Some(json!({"format": 2, "maxBytes": 64})))}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": "<path d=\"M0 0h16v16H0z\"/>",
            "surface": surface(None)}),
    ];
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.tab_states.open(&stored).expect("the opened store");
    model
}

/// A tab of a plugin with `surface.unload` reads and writes its tab state in the entry of its tab id, within the declared size and
/// format; a plugin without the declaration is refused both calls ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn a_tab_reads_and_writes_its_tab_state_within_its_declaration() {
    let mut window = model(
        json!({"format": 1, "tabs": {"b1": {"state": {"format": 1, "value": 0}, "kept": true}}}),
    );
    let mut call = |surface: &str, plugin: &str, command: &str, params: Value| {
        window.tab_state(surface, plugin, command, &params)
    };
    assert_eq!(
        call("a1", "notes", "tab.state.read", Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(
        call("a1", "notes", "tab.state.write", json!({"page": 3})),
        Ok(Value::Null)
    );
    assert_eq!(
        call("a1", "notes", "tab.state.read", Value::Null),
        Ok(json!({"page": 3}))
    );
    let long = json!({"text": "x".repeat(60)});
    assert_eq!(
        call("a1", "notes", "tab.state.write", long),
        Err("tab a1 state of 71 bytes exceeds 64".to_string())
    );
    assert_eq!(
        call("a1", "notes", "tab.state.read", Value::Null),
        Ok(json!({"page": 3})),
        "a refused write keeps the stored state"
    );
    assert_eq!(
        call("b1", "notes", "tab.state.read", Value::Null),
        Err("tab b1 state format 1 is not 2".to_string())
    );
    for command in ["tab.state.read", "tab.state.write"] {
        assert_eq!(
            call("c1", "plain", command, json!(1)),
            Err(format!(
                "view call {command}: the tab state is not declared"
            ))
        );
    }
    assert_eq!(
        window.tab_states.take_pending(),
        [(
            "a1".to_string(),
            json!({"state": {"format": 2, "value": {"page": 3}}})
        )]
    );
}

/// A `surface.unload` that is not `{format, maxBytes}` with positive integers is refused when the plugin is read.
#[test]
fn a_surface_unload_of_another_form_is_refused() {
    let manifest = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}, "unload": {"format": 0, "maxBytes": 64}}});
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let refused = Model::declared("main", &environment, &[manifest]).map(drop);
    assert!(
        refused.as_ref().is_err_and(|error| error.contains(
            "plugin notes: surface.unload must be {format, maxBytes} with positive integers"
        )),
        "{refused:?}"
    );
}

#[test]
fn the_store_opens_format_1_or_no_file_and_refuses_another_form() {
    let mut store = TabStates::default();
    assert!(!store.is_open());
    assert_eq!(
        store.state("a1"),
        Err("the tab state store is not open".to_string())
    );
    assert_eq!(
        store.set_state("a1", 1, json!(1)),
        Err("the tab state store is not open".to_string())
    );
    assert_eq!(
        store.open(&json!({"format": 2, "tabs": {}})),
        Err("tab-state.json: format must be 1, not 2".to_string())
    );
    assert_eq!(
        store.open(&json!({"format": 1, "tabs": []})),
        Err("tab-state.json: tabs is [], not an object".to_string())
    );
    assert_eq!(
        store.open(&json!(3)),
        Err("tab-state.json is 3, not an object".to_string())
    );
    assert!(
        !store.is_open(),
        "a refused document leaves the store closed"
    );
    assert_eq!(store.open(&Value::Null), Ok(()));
    assert_eq!(store.state("a1"), Ok(None));
}

#[test]
fn a_state_keeps_the_other_fields_of_its_entry_and_is_written_once() {
    let mut store = TabStates::default();
    store
        .open(&json!({"format": 1, "tabs": {"a1": {"kept": true, "state": {"format": 1, "value": 0}}, "b1": {"label": "b"}}}))
        .expect("the opened store");
    assert_eq!(
        store.state("a1"),
        Ok(Some(&json!({"format": 1, "value": 0})))
    );
    assert!(!store.has_pending());
    store.set_state("a1", 1, json!(1)).expect("the first write");
    store
        .set_state("a1", 1, json!(2))
        .expect("the second write");
    store.set_state("c1", 4, json!("c")).expect("a new entry");
    assert!(store.has_pending());
    assert_eq!(
        store.take_pending(),
        [
            (
                "a1".to_string(),
                json!({"kept": true, "state": {"format": 1, "value": 2}})
            ),
            (
                "c1".to_string(),
                json!({"state": {"format": 4, "value": "c"}})
            ),
        ],
        "each changed entry once, with its last state and its other fields"
    );
    assert!(!store.has_pending());
    assert_eq!(store.take_pending(), []);
}

/// The reconciliation at a load keeps the stored entries of the cases of `docs/spec/cases/stored-surface-kept.json`, which the page
/// runs too: the entries of the tabs of the layouts, of the tab overlays of those tabs, and of the sections of a space whose sidebar is
/// one of the four window sidebars or a card sidebar of a card of that space ([persistence](../../../docs/spec/projects.md#persistence)).
#[test]
fn the_reconcile_keeps_the_entries_of_the_shared_cases() {
    let path = format!(
        "{}/../../docs/spec/cases/stored-surface-kept.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("stored-surface-kept.json");
    let file: Value = serde_json::from_str(&text).expect("the cases");
    let texts = |value: &Value| -> HashSet<String> {
        value
            .as_array()
            .expect("a list of ids")
            .iter()
            .map(|id| id.as_str().expect("a text id").to_string())
            .collect()
    };
    let tabs = texts(&file["tabs"]);
    let spaces: HashMap<String, HashSet<String>> = file["spaces"]
        .as_object()
        .expect("the spaces")
        .iter()
        .map(|(space, cards)| (space.clone(), texts(cards)))
        .collect();
    let cases = file["cases"].as_array().expect("the cases");
    assert!(
        cases.iter().any(|case| {
            let id = case["id"].as_str().expect("a text id");
            (id.contains("/top/") || id.contains("/bottom/")) && case["kept"] == true
        }),
        "a case keeps a section of the top or bottom window sidebar"
    );
    for case in cases {
        let id = case["id"].as_str().expect("a text id");
        assert_eq!(
            Value::Bool(stored_surface_kept(&tabs, &spaces, id)),
            case["kept"],
            "{id}: {}",
            case["reason"]
        );
    }
}

/// The title that a tab of a plugin with `surface.unload` reports is kept as the `label` of its entry, which the tab shows while no
/// report replaces it, as a tab that is not mounted does; null removes both, and a plugin without the declaration keeps no label
/// ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn the_title_of_a_tab_of_a_plugin_with_surface_unload_is_kept_as_its_label() {
    let mut window = model(json!({"format": 1, "tabs": {"b1": {"label": "Saved", "kept": true}}}));
    // The stored label of b1 shows before its view reports a title.
    assert_eq!(window.tab_label("b1"), Some("Saved"));
    assert_eq!(
        window.report_tab_title("a1", "notes", Some("Build".into())),
        Ok(Value::Null)
    );
    assert_eq!(
        window.report_tab_title("c1", "plain", Some("Plain".into())),
        Ok(Value::Null)
    );
    assert_eq!(
        (window.tab_label("a1"), window.tab_states.label("a1")),
        (Some("Build"), Some("Build"))
    );
    assert_eq!(
        (window.tab_label("c1"), window.tab_states.label("c1")),
        (Some("Plain"), None)
    );
    assert_eq!(
        window.report_tab_title("b1", "notes", Some("Fresh".into())),
        Ok(Value::Null)
    );
    assert_eq!(window.tab_states.label("b1"), Some("Fresh"));
    assert_eq!(
        window.report_tab_title("b1", "notes", None),
        Ok(Value::Null)
    );
    assert_eq!(
        (window.tab_label("b1"), window.tab_states.label("b1")),
        (None, None)
    );
    assert_eq!(
        window.tab_states.take_pending(),
        [
            ("a1".to_string(), json!({"label": "Build"})),
            ("b1".to_string(), json!({"kept": true})),
        ],
        "each changed entry once, with its last label and its other fields"
    );
    // A store that is not open refuses the label, and the title is not shown either.
    let mut closed = model(Value::Null);
    closed.tab_states = Default::default();
    assert_eq!(
        closed.report_tab_title("a1", "notes", Some("Build".into())),
        Err("the tab state store is not open".to_string())
    );
    assert_eq!(closed.tab_label("a1"), None);
}
