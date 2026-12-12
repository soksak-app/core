//! The project data of the plugins: the comparison of a base with the stored value, the value that a read answers for a stored
//! entry and the refusals of the params of a call ([project data](../../../docs/spec/plugins.md#project-data)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    project_data::{Request, request, same},
    shell::{Model, Project},
};

/// rows returns the rows of docs/spec/cases/project-data/values.json, each a stored text, a base text and whether they are the same
/// value.
fn rows() -> Vec<(String, String, bool)> {
    let path = format!(
        "{}/../../docs/spec/cases/project-data/values.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let rows: Vec<Value> = serde_json::from_str(&text).expect("values.json is JSON");
    rows.iter()
        .map(|row| {
            (
                row["stored"].as_str().expect("a stored text").to_string(),
                row["base"].as_str().expect("a base text").to_string(),
                row["same"].as_bool().expect("an answer"),
            )
        })
        .collect()
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

// contract: project-data.replace.compares-json-values
#[test]
fn each_row_of_the_values_gives_its_answer() {
    let rows = rows();
    assert!(!rows.is_empty(), "values.json holds no row");
    for (stored, base, answer) in rows {
        assert_eq!(
            same(&parse(&stored), &parse(&base)),
            answer,
            "{stored} and {base}"
        );
    }
}

/// model returns a window that shows the project p, whose record stores value as the key note of the plugin notes, which declares
/// note as an object.
fn model(value: Value) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "data": {"note": {"schema": {"type": "object"}, "default": {}}},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({"plugins": {"notes": {"note": {"format": 1, "value": value}}}}),
    }];
    model
}

/// snapshot returns a workspace snapshot whose project p stores value as the key note of the plugin notes.
fn snapshot(value: Value) -> Value {
    json!({
        "projects": [{"id": "p", "title": "p", "root": "/projects/p", "settings": {},
            "plugins": {"notes": {"note": {"format": 1, "value": value}}}}],
        "common": {},
        "pluginData": {},
    })
}

/// A read of the store that a write of the window outran keeps the write in the record that the window holds until the store answers
/// the write, and once the store answered it, a read takes the stored value
/// ([project data](../../../docs/spec/plugins.md#project-data)).
// contract: project-data.write.outran-read-keeps-the-write
#[test]
fn a_read_that_a_write_outran_keeps_the_write() {
    let mut model = model(json!({"a": 0}));
    let read = |model: &Model| model.data_value("runtime.data.get", "p", "notes", "note");
    let write = model
        .data_write("runtime.data.set", "p", "notes", "note", json!({"a": 1}))
        .expect("the write");
    model
        .take_snapshot(&snapshot(json!({"a": 0})))
        .expect("the snapshot");
    assert_eq!(
        read(&model),
        Ok(json!({"a": 1})),
        "a read that the write outran keeps the write"
    );
    model.data_answered(&write);
    model
        .take_snapshot(&snapshot(json!({"a": 2})))
        .expect("the snapshot");
    assert_eq!(
        read(&model),
        Ok(json!({"a": 2})),
        "a read after the answer takes the stored value"
    );
}

/// A snapshot that holds a value of a key that another window wrote reports that key once, so the window sends the event `data` to
/// the views that follow it, and a snapshot that holds the values that the window holds reports nothing
/// ([project data](../../../docs/spec/plugins.md#project-data)).
#[test]
fn a_value_that_another_window_wrote_is_reported_once() {
    let mut model = model(json!({"a": 0}));
    model
        .take_snapshot(&snapshot(json!({"a": 5})))
        .expect("the snapshot");
    assert_eq!(
        model.data_stored,
        [("p".to_string(), "notes".to_string(), "note".to_string())]
    );
    model.data_stored.clear();
    model
        .take_snapshot(&snapshot(json!({"a": 5})))
        .expect("the snapshot");
    assert_eq!(
        model.data_stored,
        [],
        "a snapshot of the values that the window holds reports no key"
    );
}

// contract: project-data.replace.read-value-is-its-base
#[test]
fn the_value_that_a_read_answers_is_its_own_base() {
    for (stored, _, _) in rows() {
        let stored = parse(&stored);
        let model = model(stored.clone());
        let read = model
            .data_value("runtime.data.get", "p", "notes", "note")
            .expect("the read");
        assert!(same(&read, &stored), "{read} read from {stored}");
    }
}

#[test]
fn a_stored_entry_of_another_form_or_format_or_schema_is_refused_with_its_place() {
    let entry = |entry: Value| {
        let mut model = model(json!({}));
        model.projects[0].record["plugins"]["notes"]["note"] = entry;
        model.data_value("runtime.data.get", "p", "notes", "note")
    };
    assert_eq!(
        entry(json!({"format": 2, "value": {}})),
        Err("project p plugin notes key note: the stored entry has format 2, and the plugin declares format 1".to_string())
    );
    assert_eq!(
        entry(json!({"x": 1})),
        Err("project p plugin notes key note: the stored entry {\"x\":1} is not {format, value} with a positive integer format".to_string())
    );
    assert_eq!(
        entry(json!({"format": 1, "value": 3})),
        Err("project p plugin notes key note: the stored value 3 does not match the schema of the key".to_string())
    );
}

// contract: project-data.dependency.refusals
#[test]
fn the_params_of_a_call_are_read_or_refused_with_the_texts_of_the_contract() {
    assert_eq!(
        request(
            "runtime.data.set",
            "notes",
            &json!({"key": "a", "value": 1})
        ),
        Ok(Request::Set {
            key: "a".to_string(),
            value: json!(1)
        })
    );
    assert_eq!(
        request(
            "runtime.data.replace",
            "notes",
            &json!({"key": "a", "base": null, "value": 1})
        ),
        Ok(Request::Replace {
            key: "a".to_string(),
            base: Value::Null,
            value: json!(1)
        })
    );
    for (command, params, error) in [
        (
            "runtime.data.get",
            json!({}),
            "view call runtime.data.get requires a non-empty key",
        ),
        (
            "runtime.data.get",
            json!({"key": "a", "plugin": ""}),
            "view call runtime.data.get requires a non-empty plugin",
        ),
        (
            "runtime.data.get",
            json!({"key": "a", "plugin": "notes"}),
            "view call runtime.data.get notes is not a dependency of notes",
        ),
        (
            "runtime.data.replace",
            json!({"key": "a", "base": 1, "value": 2, "plugin": "other"}),
            "view call runtime.data.replace other is read-only for notes: a view changes only the project data of its own plugin",
        ),
        (
            "runtime.data.replace",
            json!({"key": "a", "value": 2}),
            "view call runtime.data.replace requires base",
        ),
    ] {
        assert_eq!(
            request(command, "notes", &params),
            Err(error.to_string()),
            "{command} {params}"
        );
    }
}

/// A key with `"scope": "plugin"` belongs to the plugin, not to a project: a read answers the entry that `plugin-data.json` holds, the
/// workspace snapshot member `pluginData`, in every project, and the default while it holds none; the project record never holds it
/// ([plugin data](../../../docs/spec/plugins.md#plugin-data), F2175). The agents plugin keeps its accounts so, and a read of the project
/// record answered no account, so `agents.definition.define` refused the account that core.accounts.add stored.
#[test]
fn a_plugin_key_is_read_from_the_plugin_data_in_every_project() {
    let agents = json!({
        "id": "agents", "name": "Agents", "mark": "A", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "data": {"accounts": {"schema": {"type": "array"}, "default": [], "scope": "plugin"}},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[agents]).expect("the declared model");
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({"plugins": {"agents": {"accounts": {"format": 1, "value": [{"id": "in-project", "kind": "claude"}]}}}}),
    }];
    assert_eq!(model.data_value("runtime.data.get", "p", "agents", "accounts"), Ok(json!([])));
    let accounts = json!([{"id": "shared-claude", "kind": "claude"}]);
    model.plugin_data = Ok(json!({"agents": {"accounts": {"format": 1, "value": accounts}}}).as_object().unwrap().clone());
    assert_eq!(model.data_value("runtime.data.get", "p", "agents", "accounts"), Ok(accounts));
    model.plugin_data = Err("plugin-data.json: refused".to_string());
    assert_eq!(
        model.data_value("runtime.data.get", "p", "agents", "accounts"),
        Err("plugin-data.json: refused".to_string())
    );
}

/// A write of a plugin key is the workspace operation `pluginData {plugin, key, entry}` of `plugin-data.json`, not a patch of the
/// project record, and the window holds the entry with its plugin keys until the store answers
/// ([plugin data](../../../docs/spec/plugins.md#plugin-data), F2175).
#[test]
fn a_write_of_a_plugin_key_stores_the_plugin_data() {
    let agents = json!({
        "id": "agents", "name": "Agents", "mark": "A", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "data": {"account-folder": {"schema": {"type": ["string", "null"]}, "default": null, "scope": "plugin"}},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[agents]).expect("the declared model");
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({}),
    }];
    model.plugin_data = Ok(Map::new());
    let write = model
        .data_write("runtime.data.set", "p", "agents", "account-folder", json!("/homes"))
        .expect("the write of a plugin key");
    assert_eq!(
        write.request,
        json!({"kind": "pluginData", "plugin": "agents", "key": "account-folder", "entry": {"format": 1, "value": "/homes"}})
    );
    assert_eq!(model.projects[0].record, json!({}), "the write of a plugin key changed the project record");
    assert_eq!(model.data_value("runtime.data.get", "p", "agents", "account-folder"), Ok(json!("/homes")));
}
