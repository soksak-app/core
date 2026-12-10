//! The search of the settings tab and the filter of Installed ([search](../../../docs/spec/settings.md#search),
//! [installed](../../../docs/spec/settings.md#installed)): `core.settings-tab.find` keeps the typed query and the results are the
//! settings of the core pages and of the plugin pages, the installed plugins and the count of the catalog plugins that match it, and
//! `core.settings-tab.filter` keeps one of the five filters.

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    commands::ModelCommand,
    host_calls::Calls,
    plugin_state::StateRead,
    shell::{Model, Shell},
};

/// notes returns the manifest of the plugin notes in the category edit, with a settings page whose section Sync holds the switch
/// sync.
fn notes() -> Value {
    json!({
        "id": "notes",
        "name": "Notes",
        "description": "Keeps notes beside the work.",
        "categories": ["edit"],
        "settings": [{
            "id": "main",
            "label": "노트",
            "description": "노트 설정.",
            "sections": [{
                "id": "sync",
                "label": "동기화",
                "items": [{"component": "Toggle", "key": "sync", "label": "동기화 켜기", "default": true}]
            }]
        }]
    })
}

/// plugins_state returns the answer of `pluginsState` whose installation holds notes 1.0.0 and whose index lists notes and the
/// catalog plugins beacon, Beam Notes and cargo, each in the category edit.
fn plugins_state() -> Value {
    let entry = |id: &str, name: &str, description: &str| {
        json!({"id": id, "package": format!("@acme/{id}"), "name": name, "description": description, "license": "MIT",
               "repository": format!("https://github.com/acme/{id}"), "maker": "acme", "categories": ["edit"],
               "updated": "2026-01-01", "installs": 0, "versions": [{
                   "version": "1.0.0",
                   "release": {"url": format!("https://example.com/{id}.zip"), "sha256": "0".repeat(64)},
                   "engines": {"soksak": "^1.0.0"}, "sidecars": {}, "plugins": {}}]})
    };
    json!({
        "core": "1.0.0", "registry": "https://example.com/index.json", "folders": 1, "firstRun": false, "starter": null,
        "held": [],
        "installed": {"format": 3, "sidecars": {}, "plugins": {
            "notes": {"version": "1.0.0", "path": "/plugins/notes/1.0.0", "enabled": true, "sidecars": {}}
        }},
        "index": {"format": 1, "sidecars": [], "packs": [], "plugins": [
            entry("notes", "Notes", "Keeps notes beside the work."),
            entry("beacon", "Beacon", "Shows the notes of a build."),
            entry("beam", "Beam Notes", "Draws beams."),
            entry("cargo", "Cargo", "Builds crates."),
        ], "revoked": {"sidecars": [], "plugins": []}},
    })
}

/// model returns the model of a window that loaded notes and read plugins_state.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes()]).expect("the model");
    model.releases.insert(
        "notes".to_string(),
        soksak_workbench_gpuikit::plugin_state::Release {
            package: "@acme/notes".to_string(),
            version: "1.0.0".to_string(),
        },
    );
    model.plugin_state = Some(StateRead::read(&plugins_state(), &json!([])));
    model
}

/// find runs `core.settings-tab.find` with query on model.
fn find(model: &mut Model, query: &str) {
    model
        .run(ModelCommand::SettingsTabFind, &json!({"query": query}))
        .expect("the find");
}

/// A query is trimmed and matched without case: a core setting matches by its label, description, group name or key, a plugin
/// setting also by its plugin name, an installed plugin by its name, id, description or category name, and a catalog plugin that
/// is not installed by its name, id or description; a blank query shows no result.
#[test]
fn the_find_matches_settings_and_plugins() {
    let mut model = model();
    find(&mut model, "   ");
    assert_eq!(model.settings.find, "   ");
    assert!(
        model.search_results().is_none(),
        "a blank query is no search"
    );

    find(&mut model, "  테마 ");
    let results = model.search_results().expect("the results");
    assert_eq!(results.query, "테마");
    let headings: Vec<&str> = results
        .groups
        .iter()
        .map(|group| group.heading.as_str())
        .collect();
    assert_eq!(headings, ["모양"]);
    let keys: Vec<&str> = results.groups[0]
        .rows
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    assert!(keys.contains(&"theme"), "{keys:?}");
    assert!(results.plugins.is_empty() && results.catalog.is_empty());

    find(&mut model, "PROJECTSFOLDER");
    let results = model.search_results().expect("the results");
    assert_eq!(results.groups.len(), 1, "the key matches");
    assert_eq!(results.groups[0].rows[0].key, "projectsFolder");
    assert_eq!(results.groups[0].rows[0].group, "프로젝트 폴더");

    find(&mut model, "core.settings.debug");
    let results = model.search_results().expect("the results");
    assert_eq!(results.groups[0].heading, "진단");
    assert_eq!(results.groups[0].rows[0].key, "core.settings.debug");

    find(&mut model, "notes");
    let results = model.search_results().expect("the results");
    assert_eq!(results.groups.len(), 1);
    assert_eq!(results.groups[0].heading, "플러그인 › Notes");
    assert_eq!(results.groups[0].plugin.as_deref(), Some("notes"));
    assert_eq!(results.groups[0].rows[0].key, "notes.sync");
    assert_eq!(results.groups[0].rows[0].group, "동기화");
    let installed: Vec<&str> = results
        .plugins
        .iter()
        .map(|plugin| plugin["id"].as_str().expect("an id"))
        .collect();
    assert_eq!(installed, ["notes"]);
    assert_eq!(
        results.catalog,
        ["Beacon", "Beam Notes"],
        "beacon matches by its description and beam by its name"
    );

    find(&mut model, "편집");
    let results = model.search_results().expect("the results");
    assert!(results.groups.is_empty());
    let installed: Vec<&str> = results
        .plugins
        .iter()
        .map(|plugin| plugin["id"].as_str().expect("an id"))
        .collect();
    assert_eq!(
        installed,
        ["notes"],
        "an installed plugin matches by the label of its category"
    );
    assert!(
        results.catalog.is_empty(),
        "a catalog plugin does not match by its category"
    );

    find(&mut model, "사이드바 세트");
    assert!(
        model
            .search_results()
            .expect("the results")
            .groups
            .is_empty(),
        "a search does not match the content of the set list"
    );
}

/// `core.settings-tab.filter` keeps all, active, disabled, updates or problems and refuses another value.
#[test]
fn the_filter_keeps_one_of_five() {
    let mut model = model();
    assert_eq!(model.settings.filter, "all");
    for filter in ["active", "disabled", "updates", "problems", "all"] {
        model
            .run(ModelCommand::SettingsTabFilter, &json!({"filter": filter}))
            .expect("the filter");
        assert_eq!(model.settings.filter, filter);
    }
    assert_eq!(
        model.run(ModelCommand::SettingsTabFilter, &json!({"filter": "new"})),
        Err(
            "core.settings-tab.filter: the filter new is not all, active, disabled, updates or problems"
                .to_string()
        )
    );
    assert_eq!(model.settings.filter, "all");
}

/// open opens a window of 1200 by 1600 that shows the settings tab of model.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let failures = Arc::new(Mutex::new(Vec::<String>::new()));
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "pluginsState" => Ok(plugins_state()),
        "sidecarsOutdated" => Ok(json!([])),
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        _ => {
            failures
                .lock()
                .expect("the failures")
                .push(name.to_string());
            Ok(Value::Null)
        }
    });
    let mut model = model();
    model
        .run(ModelCommand::SettingsOpen, &json!({"page": "look"}))
        .expect("the settings tab");
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(1600.)));
    cx.run_until_parked();
    (shell, binder, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// named returns the elements of name in the last frame.
fn named(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect()
}

/// A search shows its results in place of the page: the rows of the matching settings with their
/// controls and the installed plugin rows that open their plugin page; clearing the query shows
/// the last page again.
#[test]
fn the_results_replace_the_page_until_the_query_is_cleared() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app);
    redraw(cx);
    let page_rows = named(&binder, "core.settings-tab.choice").len();
    assert!(page_rows > 0, "the page 모양 shows its choices");

    let perform = |shell: &Entity<Shell>, cx: &mut VisualTestContext, query: &str| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.perform("core.settings-tab.find", &json!({"query": query}), cx)
            })
        });
        redraw(cx);
    };
    perform(&shell, cx, "notes");
    assert_eq!(
        named(&binder, "core.settings-tab.set").len(),
        1,
        "the switch of notes.sync"
    );
    assert_eq!(named(&binder, "core.settings-tab.plugin-row").len(), 1);
    assert_eq!(
        named(&binder, "core.settings-tab.plugins.switch").len(),
        1,
        "the row of notes holds the switch that enables or disables it"
    );
    assert!(
        named(&binder, "core.settings-tab.choice").is_empty(),
        "the rows of the page 모양 are gone"
    );

    perform(&shell, cx, "");
    assert_eq!(
        named(&binder, "core.settings-tab.choice").len(),
        page_rows,
        "the cleared query shows the last page"
    );
    assert!(named(&binder, "core.settings-tab.plugin-row").is_empty());
    let failures = cx.update(|_, cx| shell.read(cx).model().failures.clone());
    assert!(failures.is_empty(), "{failures:?}");
}
