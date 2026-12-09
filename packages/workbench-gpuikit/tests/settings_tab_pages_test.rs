//! The plugin pages of the settings tab that the window draws from the status `core.plugins` ([search](../../../docs/spec/settings.md#search),
//! [installed](../../../docs/spec/settings.md#installed), [browse](../../../docs/spec/settings.md#browse)): the card of a search that
//! names the catalog plugins that are not installed and opens Browse on the query, the page Browse with its head, its rows and the
//! button of the next rows, and the page Installed with its tool row, its rows and the card that opens Browse.

#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    commands::ModelCommand,
    host_calls::Calls,
    plugin_state::StateRead,
    shell::{Model, Shell},
};

/// notes returns the manifest of the plugin notes in the category edit.
fn notes() -> Value {
    json!({
        "id": "notes",
        "name": "Notes",
        "description": "Keeps notes beside the work.",
        "categories": ["edit"],
    })
}

/// plugins_state returns the answer of `pluginsState` whose installation holds notes 1.0.0 and whose index lists notes and the
/// catalog plugins beacon, Beam Notes and cargo, each in the category edit and each by the maker acme, with the installs count.
fn plugins_state() -> Value {
    let entry = |id: &str, name: &str, description: &str, installs: u64| {
        json!({"id": id, "package": format!("@acme/{id}"), "name": name, "description": description, "license": "MIT",
               "repository": format!("https://github.com/acme/{id}"), "maker": "acme", "categories": ["edit"],
               "updated": "2026-01-01", "installs": installs, "versions": [{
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
            entry("notes", "Notes", "Keeps notes beside the work.", 5),
            entry("beacon", "Beacon", "Shows the notes of a build.", 0),
            entry("beam", "Beam Notes", "Draws beams.", 1200),
            entry("cargo", "Cargo", "Builds crates.", 0),
        ], "revoked": {"sidecars": [], "plugins": []}},
    })
}

/// model returns the model of a window that loaded notes and read plugins_state, whose settings tab is open on the page 모양.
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
        .run(ModelCommand::SettingsOpen, &json!({"page": "look"}))
        .expect("the settings tab");
    model
}

/// open opens a window of 1200 by 1600 that shows the settings tab of model and draws a frame.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "pluginsState" => Ok(plugins_state()),
        "sidecarsOutdated" => Ok(json!([])),
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        _ => Ok(Value::Null),
    });
    let model = model();
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(1600.)));
    redraw(cx);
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

/// perform runs command with params on the shell as a press does and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
    redraw(cx);
}

/// named returns the elements of name in the last frame.
fn named(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect()
}

/// press presses the element and draws the next frame.
fn press(cx: &mut VisualTestContext, element: &Element) {
    let Some(press) = element.press.clone() else {
        panic!("the element {} has no press", element.name);
    };
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
}

/// status returns the status `core.settings-tab` of the last frame.
fn status(shell: &Entity<Shell>, binder: &Binder, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().settings_tab_status(binder))
}

/// A search that matches catalog plugins that are not installed shows the card with the button 찾아보기에서 보기, the element
/// core.settings-tab.browse-find, which runs `core.settings-tab.browse {query}` and opens Browse on the query
/// ([search](../../../docs/spec/settings.md#search)).
#[test]
fn the_card_of_the_catalog_plugins_of_a_search_opens_browse_on_the_query() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app);
    perform(
        &shell,
        cx,
        "core.settings-tab.find",
        json!({"query": "notes"}),
    );
    let found = named(&binder, "core.settings-tab.browse-find");
    assert_eq!(
        found.len(),
        1,
        "one card for the catalog plugins beacon and beam"
    );
    assert_eq!(found[0].facts.text.as_deref(), Some("찾아보기에서 보기"));
    assert_eq!(
        found[0].command.as_ref().map(|command| command.to_string()),
        Some("core.settings-tab.browse".to_string())
    );
    assert_eq!(found[0].facts.params, Some(json!({"query": "notes"})));
    assert_eq!(status(&shell, &binder, cx)["results"]["catalog"], json!(2));

    press(cx, &found[0]);
    let state = status(&shell, &binder, cx);
    assert_eq!(state["page"], "browse");
    assert_eq!(state["find"], "");
    assert_eq!(state["browse"]["query"], "notes");

    perform(
        &shell,
        cx,
        "core.settings-tab.find",
        json!({"query": "crates"}),
    );
    assert_eq!(
        named(&binder, "core.settings-tab.browse-find").len(),
        1,
        "cargo matches by its description"
    );
    perform(
        &shell,
        cx,
        "core.settings-tab.find",
        json!({"query": "beside"}),
    );
    assert!(
        named(&binder, "core.settings-tab.browse-find").is_empty(),
        "only the installed notes matches, so no card shows"
    );
}
