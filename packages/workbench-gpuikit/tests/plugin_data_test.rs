//! The plugin keys of the plugins: a key of `data` with `"scope": "plugin"` belongs to the plugin instead of a project, so the window
//! reads it from `pluginData` of the workspace snapshot, writes it through the workspace operation `pluginData`, takes a stored entry
//! into the keys that it holds and reports each changed key ([plugin data](../../../docs/spec/plugins.md#plugin-data)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    project_data::{PluginWrite, Request, request},
    shell::{Model, Project},
};

/// model returns a window that shows the project p, whose plugin notes declares the plugin key theme, a text in format 2 with the
/// default `light`, and the project key note; data is the plugin keys of the snapshot by plugin id.
fn model(data: Value) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "data": {
            "theme": {"schema": {"type": "string"}, "default": "light", "format": 2, "scope": "plugin"},
            "note": {"schema": {"type": "string"}, "default": "none"},
        },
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
        record: json!({"plugins": {}}),
    }];
    model.plugin_data = Ok(data.as_object().expect("the plugin keys").clone());
    model
}

/// snapshot returns the workspace snapshot of the project p and of the plugin keys data.
fn snapshot(data: Value) -> Value {
    json!({
        "projects": [{"id": "p", "title": "p", "root": "/projects/p", "settings": {}, "plugins": {}}],
        "common": {},
        "pluginData": data,
    })
}

#[test]
fn a_plugin_key_is_read_from_the_plugin_keys_and_not_from_the_project() {
    let empty = model(json!({}));
    let stored = model(json!({"notes": {"theme": {"format": 2, "value": "dark"}}}));
    assert_eq!(
        (
            empty.data_scope("runtime.data.get", "notes", "theme"),
            empty.data_scope("runtime.data.get", "notes", "note"),
            empty.plugin_value("runtime.data.get", "notes", "theme"),
            stored.plugin_value("runtime.data.get", "notes", "theme"),
            stored.plugin_entry("runtime.data.get", "notes", "theme"),
            empty.plugin_entry("runtime.data.get", "notes", "theme"),
        ),
        (
            Ok(true),
            Ok(false),
            Ok(json!("light")),
            Ok(json!("dark")),
            Ok(json!({"format": 2, "declared": 2, "value": "dark"})),
            Ok(Value::Null),
        )
    );
}

#[test]
fn a_stored_plugin_key_of_another_form_or_format_or_schema_is_refused_with_its_place() {
    let read = |entry: Value| {
        model(json!({"notes": {"theme": entry}})).plugin_value("runtime.data.get", "notes", "theme")
    };
    assert_eq!(
        (
            read(json!({"format": 3, "value": "dark"})),
            read(json!("dark")),
            read(json!({"format": 2, "value": 3})),
        ),
        (
            Err("plugin notes data theme: stored format 3 is not declared format 2".to_string()),
            Err(
                "plugin notes data theme: stored without a format is not declared format 2"
                    .to_string()
            ),
            Err(
                "plugin notes data theme: the stored value 3 does not match the schema of the key"
                    .to_string()
            ),
        )
    );
    let mut refused = model(json!({}));
    refused.plugin_data = Err("plugin-data.json: format must be 1".to_string());
    assert_eq!(
        (
            refused.plugin_value("runtime.data.get", "notes", "theme"),
            refused.plugin_write("runtime.data.set", "notes", "theme", json!("dark"), None),
        ),
        (
            Err("plugin-data.json: format must be 1".to_string()),
            Err("plugin-data.json: format must be 1".to_string()),
        )
    );
}

#[test]
fn a_plugin_key_is_written_through_the_store_and_a_replace_carries_the_default() {
    let window = model(json!({}));
    let write = |request: Request| match request {
        Request::Set { key, value } => {
            window.plugin_write("runtime.data.set", "notes", &key, value, None)
        }
        Request::Replace { key, base, value } => {
            window.plugin_write("runtime.data.replace", "notes", &key, value, Some(base))
        }
        other => panic!("a write is the request {other:?}"),
    };
    let entry = json!({"format": 2, "value": "dark"});
    assert_eq!(
        (
            request("runtime.data.set", "notes", &json!({"key": "theme", "value": "dark"})).and_then(write),
            request("runtime.data.replace", "notes", &json!({"key": "theme", "base": "light", "value": "dark"}))
                .and_then(write),
            request("runtime.data.set", "notes", &json!({"key": "theme", "value": 3})).and_then(write),
        ),
        (
            Ok(PluginWrite {
                request: json!({"kind": "pluginData", "plugin": "notes", "key": "theme", "entry": entry}),
                plugin: "notes".to_string(),
                key: "theme".to_string(),
                entry: entry.clone(),
            }),
            Ok(PluginWrite {
                request: json!({"kind": "pluginData", "plugin": "notes", "key": "theme", "entry": entry,
                    "base": "light", "default": "light"}),
                plugin: "notes".to_string(),
                key: "theme".to_string(),
                entry: entry.clone(),
            }),
            Err("view call runtime.data.set theme: the value 3 does not match the schema of the key".to_string()),
        )
    );
}

#[test]
fn a_stored_plugin_write_is_taken_and_reported_and_a_refused_one_is_not() {
    let mut window = model(json!({}));
    let write = window
        .plugin_write("runtime.data.set", "notes", "theme", json!("dark"), None)
        .expect("the write");
    window.plugin_answered(&write, false);
    let refused = (
        window.plugin_value("runtime.data.get", "notes", "theme"),
        window.plugin_stored.clone(),
    );
    window.plugin_answered(&write, true);
    assert_eq!(
        (
            refused,
            window.plugin_value("runtime.data.get", "notes", "theme"),
            window.plugin_stored.clone()
        ),
        (
            (Ok(json!("light")), vec![]),
            Ok(json!("dark")),
            vec![("notes".to_string(), "theme".to_string())],
        )
    );
}

#[test]
fn a_snapshot_reports_each_plugin_key_that_another_window_changed_unless_a_write_is_out() {
    let mut window = model(json!({"notes": {"theme": {"format": 2, "value": "dark"}}}));
    window
        .take_snapshot(&snapshot(
            json!({"notes": {"theme": {"format": 2, "value": "dim"}}}),
        ))
        .expect("the snapshot");
    let changed = (
        window.plugin_value("runtime.data.get", "notes", "theme"),
        std::mem::take(&mut window.plugin_stored),
    );
    window
        .take_snapshot(&snapshot(
            json!({"notes": {"theme": {"format": 2, "value": "dim"}}}),
        ))
        .expect("the snapshot");
    let same = std::mem::take(&mut window.plugin_stored);
    window.plugin_writes = 1;
    window
        .take_snapshot(&snapshot(
            json!({"notes": {"theme": {"format": 2, "value": "old"}}}),
        ))
        .expect("the snapshot");
    assert_eq!(
        (
            changed,
            same,
            window.plugin_value("runtime.data.get", "notes", "theme"),
            window.plugin_stored.clone()
        ),
        (
            (
                Ok(json!("dim")),
                vec![("notes".to_string(), "theme".to_string())]
            ),
            vec![],
            Ok(json!("dim")),
            vec![],
        ),
        "a snapshot read while a write is out leaves the plugin keys"
    );
}
