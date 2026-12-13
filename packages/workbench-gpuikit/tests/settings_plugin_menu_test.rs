//! The plugins in the menu and on the page Installed of the settings tab ([menu](../../../docs/spec/settings.md#menu),
//! [installed](../../../docs/spec/settings.md#installed)): the order, the items, the counts and the category of the plugins of a model.

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    plugin_state::{Release, StateRead}, settings_tab_view::menu_groups, shell::Model,
};

/// model returns the model of a window that loaded manifests.
fn model(manifests: &[Value]) -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    Model::declared("main", &environment, manifests).expect("the model")
}

/// installed returns the model of a window that loaded alpha of the category terminal, which declares no setting, beside the disabled
/// plugin beta, with two plugin folders and without a registry.
fn installed() -> Model {
    let mut model =
        model(&[json!({"id": "alpha", "name": "Alpha", "categories": ["terminal"]})]);
    model.releases.insert(
        "alpha".to_string(),
        Release {
            package: "@acme/plugin-alpha".to_string(),
            version: "1.0.0".to_string(),
        },
    );
    let plugin = |id: &str, enabled: bool| {
        json!({"version": "1.0.0", "path": format!("/plugins/{id}/1.0.0"), "enabled": enabled, "sidecars": {}})
    };
    let state = json!({
        "core": "1.0.0", "registry": null, "index": null, "folders": 3, "firstRun": false, "starter": null, "held": [],
        "installed": {"format": 3, "sidecars": {}, "plugins": {"alpha": plugin("alpha", true), "beta": plugin("beta", false)}},
    });
    model.plugin_state = Some(StateRead::read(&state, &json!([])));
    model
}

/// ends returns the identity and the trailing text of each item of the menu of model.
fn ends(model: &Model) -> Vec<(String, Option<String>)> {
    menu_groups(model)
        .iter()
        .flat_map(|group| &group.items)
        .map(|item| (item.id().to_string(), item.trailing().map(str::to_string)))
        .collect()
}

/// The rows of Installed stand in the name order of the shared cases.
// contract: settings.plugins.name-order
#[test]
fn the_plugin_rows_stand_in_the_name_order_of_the_cases() {
    let file: Value =
        serde_json::from_str(include_str!("../../../docs/spec/cases/name-order.json"))
            .expect("the cases");
    for case in file["cases"].as_array().expect("the cases") {
        let names = case["sorted"].as_array().expect("the names");
        // The ids run against the expected order, so an order by id does not pass.
        let manifests: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(at, name)| json!({"id": format!("p{}", names.len() - at), "name": name}))
            .collect();
        let shown: Vec<Value> = model(&manifests)
            .installed_rows()
            .shown
            .iter()
            .map(|row| row["name"].clone())
            .collect();
        assert_eq!(&shown, names, "{}", case["name"]);
    }
}

// contract: settings.menu.lists-every-installed-plugin
#[test]
fn the_menu_lists_every_installed_plugin_with_its_state() {
    let plugins: Vec<_> = ends(&installed())
        .into_iter()
        .filter(|(id, _)| id.starts_with("plugin:"))
        .collect();
    assert_eq!(
        plugins,
        [
            ("plugin:alpha".to_string(), Some("사용 중".to_string())),
            ("plugin:beta".to_string(), Some("꺼짐".to_string())),
        ]
    );
}

// contract: settings.menu.shows-the-plugin-counts
#[test]
fn the_menu_shows_the_folder_count_and_the_catalog_count() {
    let ends = ends(&installed());
    let end = |page: &str| {
        ends.iter()
            .find(|(id, _)| id == page)
            .and_then(|(_, end)| end.as_deref())
    };
    assert_eq!((end("installed"), end("browse")), (Some("3"), Some("2")));
}

/// The badge of Installed counts the plugins with an update while none has a problem, and the badge of the agents page the setup parts
/// that are not ok.
#[test]
fn the_menu_badges_count_the_updates_and_the_setup_parts_that_are_not_ok() {
    let mut model = installed();
    let read = model.plugin_state.take().expect("the state").expect("a state");
    let entry = json!({"id": "alpha", "package": "@acme/alpha", "name": "Alpha", "description": "", "license": "MIT",
        "repository": "https://example.com/alpha", "maker": "acme", "categories": [], "updated": "2026-01-01", "installs": 0,
        "versions": [{"version": "1.1.0", "release": {"url": "https://example.com/alpha.zip", "sha256": "0".repeat(64)},
            "engines": {"soksak": "^1.0.0"}, "sidecars": {}, "plugins": {}}]});
    let index = json!({"format": 1, "sidecars": [], "packs": [], "plugins": [entry], "revoked": {"sidecars": [], "plugins": []}});
    let installed = serde_json::to_value(&read.installed).expect("the installed state");
    let state = json!({"core": "1.0.0", "registry": "https://example.com/index.json", "folders": 3, "firstRun": false,
        "starter": null, "held": [], "installed": installed, "index": index});
    model.plugin_state = Some(StateRead::read(&state, &json!([])));
    model.setup.parts = vec![
        json!({"part": "mcp", "file": "/a", "state": "missing", "reason": "absent"}),
        json!({"part": "skill", "file": "/b", "state": "ok"}),
        json!({"part": "hook", "file": "/c", "state": "error", "error": "refused"}),
    ];
    let ends = ends(&model);
    let end = |page: &str| {
        ends.iter()
            .find(|(id, _)| id == page)
            .and_then(|(_, end)| end.as_deref())
    };
    assert_eq!((end("installed"), end("agents")), (Some("1"), Some("2")));
}

// contract: settings.installed.category-of-a-local-plugin
#[test]
fn the_row_of_a_plugin_outside_the_registry_shows_the_category_of_its_manifest() {
    let model = installed();
    let rows = model.installed_rows().shown;
    let row = rows.iter().find(|row| row["id"] == "alpha").expect("alpha");
    assert_eq!(model.category_label_of(row).as_deref(), Some("터미널"));
}
