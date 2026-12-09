//! The older stored formats of the gpuikit workbench ([older stored formats](../../../docs/spec/plugins.md#older-stored-formats)): a
//! read that asks for the stored entry answers an entry of a lower format as `{format, declared, value}`, and `runtime.data.migrate`
//! stores the migrated value only over the entry that the plugin read. Each row of `docs/spec/cases/stored-format/entries.json` runs
//! through the reads of the model and the data requests of the view calls; a migration of a plugin key is compared by the store, so
//! its rows check the operation that the window sends.

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    project_data::{Request, request},
    shell::{Model, Project},
};

/// case returns docs/spec/cases/stored-format/entries.json.
fn case() -> Value {
    let path = format!(
        "{}/../../docs/spec/cases/stored-format/entries.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).expect("entries.json is JSON")
}

/// model returns a window that shows the project p, whose plugin aged declares `surface.unload`, the project key note of the schema
/// of the case and the tab overlay gui with an overlay state, all of the declared format of the case; tab is the stored entry of the
/// tab state of the tab a1 and of the overlay state of its overlay gui, and note the stored entry of the key note, None for none.
fn model(case: &Value, tab: Option<&Value>, note: Option<&Value>) -> Model {
    let declared = &case["declared"];
    let aged = json!({
        "id": "aged", "name": "Aged", "mark": "A", "icon": "<path d=\"M0 0h16v16H0z\"/>", "categories": ["terminal"],
        "surface": {"unload": {"format": declared, "maxBytes": 4096}, "composition": {"kind": "view", "page": "index.html"}},
        "data": {
            "note": {"schema": case["schema"], "default": "none", "format": declared},
            "theme": {"schema": case["schema"], "default": "none", "format": declared, "scope": "plugin"},
        },
        "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "state": {"format": declared, "maxBytes": 4096},
            "composition": {"kind": "view", "page": "gui.html"}}],
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[aged]).expect("the declared model");
    let mut tabs = Map::new();
    if let Some(stored) = tab {
        tabs.insert("a1".into(), json!({"state": stored}));
        tabs.insert("overlay/a1/aged.gui".into(), json!({"state": stored}));
    }
    model
        .tab_states
        .open(&json!({"format": 1, "tabs": tabs}))
        .expect("the opened store");
    let mut keys = Map::new();
    if let Some(stored) = note {
        keys.insert("note".into(), stored.clone());
    }
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({"plugins": {"aged": keys}}),
    }];
    model
}

/// themed returns model with stored, the stored entry of a row or null, as the plugin key theme of aged.
fn themed(mut model: Model, stored: &Value) -> Model {
    let mut keys = Map::new();
    if !stored.is_null() {
        keys.insert("theme".into(), stored.clone());
    }
    model.plugin_data = Ok(Map::from_iter([("aged".to_string(), Value::Object(keys))]));
    model
}

/// placed returns the stored entry of a row, None for null.
fn placed(stored: &Value) -> Option<&Value> {
    (!stored.is_null()).then_some(stored)
}

/// read_params returns the params of a read with or without entry, beside members.
fn read_params(entry: bool, mut members: Value) -> Value {
    if entry {
        members["entry"] = json!(true);
    }
    if members.as_object().is_some_and(Map::is_empty) {
        Value::Null
    } else {
        members
    }
}

/// data_read reads the key note of aged through the data request of a view call.
fn data_read(model: &Model, params: &Value) -> Result<Value, String> {
    match request("runtime.data.get", "aged", params)? {
        Request::Get {
            key, entry: true, ..
        } => model.data_entry("runtime.data.get", "p", "aged", &key),
        Request::Get { key, .. } => model.data_value("runtime.data.get", "p", "aged", &key),
        other => panic!("a read is the request {other:?}"),
    }
}

// contract: stored-format.passes-lower-entries
#[test]
fn a_read_with_entry_answers_the_stored_entry_up_to_the_declared_format() {
    let case = case();
    let declared = &case["declared"];
    for (index, row) in case["reads"]
        .as_array()
        .expect("the reads")
        .iter()
        .enumerate()
    {
        let entry = row["entry"].as_bool().expect("entry");
        let want = |refusal: String| match row.get("refused") {
            Some(format) => Err(refusal.replace("<found>", &format.to_string())),
            None => Ok(row["answer"].clone()),
        };
        let mut tab = model(&case, placed(&row["stored"]), None);
        assert_eq!(
            tab.tab_state(
                "a1",
                "aged",
                "tab.state.read",
                &read_params(entry, json!({}))
            ),
            want(format!("tab a1 state format <found> is not {declared}")),
            "tab row {index}"
        );
        assert_eq!(
            tab.overlay_state(
                "overlay/a1/aged.gui",
                "overlay.state.read",
                &read_params(entry, json!({}))
            ),
            want(format!(
                "tab overlay overlay/a1/aged.gui state format <found> is not {declared}"
            )),
            "overlay row {index}"
        );
        let note = model(&case, None, placed(&row["stored"]));
        assert_eq!(
            data_read(&note, &read_params(entry, json!({"key": "note"}))),
            want(format!(
                "project p plugin aged data note: stored format <found> is not declared format {declared}"
            )),
            "note row {index}"
        );
    }
}

// contract: stored-format.passes-lower-entries
#[test]
fn a_data_migration_stores_only_over_the_entry_that_the_plugin_read() {
    let case = case();
    for (index, row) in case["migrations"]
        .as_array()
        .expect("the migrations")
        .iter()
        .enumerate()
    {
        let mut window = model(&case, None, placed(&row["standing"]));
        let mut params = json!({"key": "note", "from": row["from"], "value": row["value"]});
        if let Some(base) = row.get("base") {
            params["base"] = base.clone();
        }
        let answer = request("runtime.data.migrate", "aged", &params).and_then(|read| match read {
            Request::Migrate { key, migration } => window
                .data_migrate("runtime.data.migrate", "p", "aged", &key, migration)
                .map(|write| json!(write.is_some())),
            other => panic!("a migration is the request {other:?}"),
        });
        let want = match row.get("error") {
            Some(error) => Err(error
                .as_str()
                .expect("an error text")
                .replace("<plugin>", "aged")
                .replace("<key>", "note")),
            None => Ok(row["answer"].clone()),
        };
        assert_eq!(answer, want, "row {index}");
        let stored = window.projects[0].record["plugins"]["aged"]
            .get("note")
            .cloned()
            .unwrap_or(Value::Null);
        assert_eq!(stored, row["stored"], "row {index}");
    }
}

#[test]
fn a_read_refuses_an_entry_that_is_not_a_boolean() {
    let case = case();
    let mut window = model(&case, None, None);
    assert_eq!(
        window.tab_state("a1", "aged", "tab.state.read", &json!({"entry": "yes"})),
        Err("view call tab.state.read entry must be a boolean".to_string())
    );
    assert_eq!(
        request(
            "runtime.data.get",
            "aged",
            &json!({"key": "note", "entry": 1})
        ),
        Err("view call runtime.data.get entry must be a boolean".to_string())
    );
}

// contract: stored-format.passes-lower-entries
#[test]
fn a_plugin_key_read_with_entry_answers_the_stored_entry_up_to_the_declared_format() {
    let case = case();
    let declared = &case["declared"];
    for (index, row) in case["reads"]
        .as_array()
        .expect("the reads")
        .iter()
        .enumerate()
    {
        let window = themed(model(&case, None, None), &row["stored"]);
        let read = match request(
            "runtime.data.get",
            "aged",
            &read_params(
                row["entry"].as_bool().expect("entry"),
                json!({"key": "theme"}),
            ),
        ) {
            Ok(Request::Get {
                key, entry: true, ..
            }) => window.plugin_entry("runtime.data.get", "aged", &key),
            Ok(Request::Get { key, .. }) => window.plugin_value("runtime.data.get", "aged", &key),
            other => panic!("a read is the request {other:?}"),
        };
        let want = match row.get("refused") {
            Some(format) => Err(format!(
                "plugin aged data theme: stored format {format} is not declared format {declared}"
            )),
            None => Ok(row["answer"].clone()),
        };
        assert_eq!(read, want, "theme row {index}");
    }
}

// contract: stored-format.passes-lower-entries
#[test]
fn a_plugin_key_migration_sends_the_format_and_the_base_that_the_plugin_read() {
    let case = case();
    for (index, row) in case["migrations"]
        .as_array()
        .expect("the migrations")
        .iter()
        .enumerate()
    {
        let window = themed(model(&case, None, None), &row["standing"]);
        let mut params = json!({"key": "theme", "from": row["from"], "value": row["value"]});
        if let Some(base) = row.get("base") {
            params["base"] = base.clone();
        }
        let sent = request("runtime.data.migrate", "aged", &params).and_then(|read| match read {
            Request::Migrate { key, migration } => window
                .plugin_migrate("runtime.data.migrate", "aged", &key, migration)
                .map(|write| write.request),
            other => panic!("a migration is the request {other:?}"),
        });
        let want = match row.get("error") {
            Some(error) => Err(error
                .as_str()
                .expect("an error text")
                .replace("<plugin>", "aged")
                .replace("<key>", "theme")),
            None => Ok(
                json!({"kind": "pluginData", "plugin": "aged", "key": "theme",
                "entry": {"format": case["declared"], "value": row["value"]}, "base": row["base"], "from": row["from"]}),
            ),
        };
        assert_eq!(sent, want, "theme row {index}");
    }
}
