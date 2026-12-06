//! The tab state store of a window: it opens `tab-state.json` of format 1 or no file, refuses another format, keeps the other fields
//! of an entry when it sets its state, and writes each changed entry once ([projects](../../../docs/spec/projects.md#persistence)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::tab_state::TabStates;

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
