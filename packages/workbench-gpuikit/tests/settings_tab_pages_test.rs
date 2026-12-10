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
    shell::{Model, SettingChange, Shell},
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

/// model returns the model of a window that loaded notes and read plugins_state, whose settings tab is open on the appearance page.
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

/// A search that matches catalog plugins that are not installed shows the card with the browse-find button, the element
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

/// texts returns the text of each element of name in the last frame.
fn texts(binder: &Binder, name: &str) -> Vec<String> {
    named(binder, name)
        .into_iter()
        // default: an element that states no text shows the empty text.
        .map(|element| element.facts.text.unwrap_or_default())
        .collect()
}

/// Browse shows its head, with the search, the sort, the chips of the categories, the segment of the maker and the switch, and one
/// row for each catalog plugin that its filters keep, sorted by the sort select: the name button core.settings-tab.browse-row, the
/// install button of a plugin that is not installed and the installed badge of an installed one. The status lists the rows and their
/// actions in document order and counts the rows that show ([browse](../../../docs/spec/settings.md#browse)).
#[test]
fn browse_draws_the_catalog_rows_that_its_filters_keep() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app);
    perform(&shell, cx, "core.settings-tab.browse", json!({}));
    assert_eq!(named(&binder, "core.settings-tab.browse-search").len(), 1);
    assert_eq!(named(&binder, "core.settings-tab.browse-sort").len(), 1);
    assert_eq!(
        named(&binder, "core.settings-tab.browse-category").len(),
        11,
        "전체 and the ten categories"
    );
    assert_eq!(
        texts(&binder, "core.settings-tab.browse-row"),
        ["Beam Notes", "Notes", "Beacon", "Cargo"],
        "the most installs first, a tie by name"
    );
    let state = status(&shell, &binder, cx);
    assert_eq!(state["listed"], json!(["beam", "notes", "beacon", "cargo"]));
    assert_eq!(state["browse"]["shown"], json!(4));
    assert_eq!(
        state["actions"],
        json!([
            {"plugin": "beam", "action": "install", "disabled": false},
            {"plugin": "beacon", "action": "install", "disabled": false},
            {"plugin": "cargo", "action": "install", "disabled": false},
        ])
    );
    let install = named(&binder, "core.settings-tab.plugins.action")
        .into_iter()
        .find(|element| element.facts.params == Some(json!({"plugin": "beacon"})))
        .expect("the install button of beacon");
    assert_eq!(
        install.command.as_ref().map(|command| command.to_string()),
        Some("core.plugins.install".to_string())
    );
    let open = named(&binder, "core.settings-tab.browse-row")
        .into_iter()
        .find(|element| element.facts.text.as_deref() == Some("Cargo"))
        .expect("the row of cargo");
    assert_eq!(open.facts.params, Some(json!({"plugin": "cargo"})));

    perform(
        &shell,
        cx,
        "core.settings-tab.browse",
        json!({"sort": "name"}),
    );
    assert_eq!(
        status(&shell, &binder, cx)["listed"],
        json!(["beacon", "beam", "cargo", "notes"])
    );
    perform(
        &shell,
        cx,
        "core.settings-tab.browse",
        json!({"hideInstalled": true}),
    );
    assert_eq!(
        status(&shell, &binder, cx)["listed"],
        json!(["beacon", "beam", "cargo"])
    );
    perform(
        &shell,
        cx,
        "core.settings-tab.browse",
        json!({"query": "zzz"}),
    );
    let state = status(&shell, &binder, cx);
    assert_eq!(state["listed"], json!([]));
    assert_eq!(state["browse"]["shown"], json!(0));
    assert!(named(&binder, "core.settings-tab.browse-more").is_empty());
}

/// Installed shows the tool row with the search core.settings-tab.search and the filter, the row of each installed plugin that the
/// filter and the search keep and the card whose browse button opens Browse; the status lists the rows that show
/// ([installed](../../../docs/spec/settings.md#installed)).
#[test]
fn installed_draws_the_rows_that_its_filter_and_search_keep() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app);
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "installed"}),
    );
    assert_eq!(named(&binder, "core.settings-tab.search").len(), 1);
    assert_eq!(
        named(&binder, "core.settings-tab.filter").len(),
        5,
        "전체, 사용 중, 꺼짐, 업데이트 and 문제"
    );
    assert_eq!(named(&binder, "core.settings-tab.plugin-row").len(), 1);
    assert_eq!(status(&shell, &binder, cx)["listed"], json!(["notes"]));
    let browse = named(&binder, "core.settings-tab.nav")
        .into_iter()
        .find(|element| element.facts.params == Some(json!({"page": "browse"})))
        .filter(|element| element.facts.text.as_deref() == Some("찾아보기"));
    assert!(browse.is_some(), "the card that opens Browse");

    perform(
        &shell,
        cx,
        "core.settings-tab.filter",
        json!({"filter": "disabled"}),
    );
    assert_eq!(status(&shell, &binder, cx)["listed"], json!([]));
    perform(
        &shell,
        cx,
        "core.settings-tab.filter",
        json!({"filter": "active"}),
    );
    assert_eq!(status(&shell, &binder, cx)["listed"], json!(["notes"]));
    perform(
        &shell,
        cx,
        "core.settings-tab.search",
        json!({"query": "zzz"}),
    );
    assert_eq!(status(&shell, &binder, cx)["listed"], json!([]));
    assert!(named(&binder, "core.settings-tab.plugin-row").is_empty());
}

/// A setup part in state error shows its error through the error display path at the place `setup:<part>:<file>`, and a part that is
/// absent writes the missing-part record (`<part name>` followed by the absent label) of that place once, without a shown error; the status lists both lines, and a part that
/// is in place again withdraws its line ([agents](../../../docs/spec/settings.md#agents)).
#[test]
fn the_setup_parts_show_their_error_lines() {
    let mut model = model();
    model.setup.parts = vec![
        json!({"part": "skill", "file": "/skill", "state": "error", "error": "broken"}),
        json!({"part": "mcp", "file": "/mcp", "state": "missing", "reason": "absent"}),
        json!({"part": "hook", "file": "/hook", "state": "ok"}),
    ];
    model.show_part_errors();
    let records = |model: &Model| -> Vec<(Value, Value)> {
        model
            .events
            .iter()
            .filter(|event| event.event == "workbench.record.error")
            .map(|event| (event.fields["where"].clone(), event.fields["text"].clone()))
            .collect()
    };
    assert_eq!(
        records(&model),
        [
            (json!("setup:skill:/skill"), json!("broken")),
            (json!("setup:mcp:/mcp"), json!("MCP 등록 없음")),
        ]
    );
    let shown: Vec<&str> = model
        .failures
        .iter()
        .map(|failure| failure.place.as_str())
        .collect();
    assert_eq!(
        shown,
        ["setup:skill:/skill"],
        "an absent part shows no error"
    );
    assert_eq!(
        model.settings_tab_status(&Binder::default())["errors"],
        json!([
            {"key": "setup:skill:/skill", "text": "broken"},
            {"key": "setup:mcp:/mcp", "text": "MCP 등록 없음"},
        ])
    );

    model.events.clear();
    model.show_part_errors();
    assert!(
        records(&model).is_empty(),
        "a line that stands is recorded once"
    );
    assert_eq!(model.failures.len(), 1);

    model.setup.parts = vec![
        json!({"part": "skill", "file": "/skill", "state": "ok"}),
        json!({"part": "mcp", "file": "/mcp", "state": "ok"}),
    ];
    model.show_part_errors();
    assert!(model.failures.is_empty());
    assert_eq!(
        model.settings_tab_status(&Binder::default())["errors"],
        json!([])
    );
}

/// open_held opens a window like open whose host lists the core release 1.1.0 above the running 1.0.0, holds the update of notes
/// for the two sessions of its sidecar notes-db, and reports notes-db outdated and the sidecar old no longer declared.
fn open_held(app: &mut TestAppContext) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let mut state = plugins_state();
    state["held"] = json!([{"plugin": "notes", "action": "update", "error": "notes-db is in use",
        "sidecars": [{"sidecar": "notes-db", "sessions": 2}]}]);
    let outdated = json!([
        {"sidecar": "notes-db", "installed": "1.1.0", "running": "1.0.0", "sessions": 2},
        {"sidecar": "old", "installed": null, "running": null, "sessions": 1}
    ]);
    let calls: Calls = Arc::new({
        let (state, outdated) = (state.clone(), outdated.clone());
        move |name, argument| match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": {"version": "1.1.0",
                "release": {"url": "https://github.com/acme/core/releases/download/v1.1.0/core.zip"}}})),
            "pluginsState" => Ok(state.clone()),
            "sidecarsOutdated" => Ok(outdated.clone()),
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            _ => Ok(Value::Null),
        }
    });
    let mut model = model();
    model.plugin_state = Some(StateRead::read(&state, &outdated));
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(1600.)));
    redraw(cx);
    (shell, binder, cx)
}

/// Installed draws before the plugin rows the core update row with its badge, its release link and its button Update, and a row for
/// each outdated sidecar whose button ends its sessions and applies the installed version or ends a sidecar that is no longer
/// declared; the row of a plugin whose operation the host holds has the button that ends the sessions and runs the held action with
/// `end` ([installed](../../../docs/spec/settings.md#installed)).
#[test]
fn installed_draws_the_core_update_the_outdated_sidecars_and_the_held_operation() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open_held(&mut app);
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "installed"}),
    );
    assert_eq!(named(&binder, "core.settings-tab.plugins.app").len(), 1);
    assert_eq!(
        named(&binder, "core.settings-tab.plugins.app-release").len(),
        1
    );
    let update = named(&binder, "core.settings-tab.plugins.app-update");
    assert_eq!(update.len(), 1);
    assert_eq!(update[0].facts.text.as_deref(), Some("업데이트"));
    assert_eq!(
        named(&binder, "core.settings-tab.plugins.outdated").len(),
        2
    );
    let replace: Vec<String> = named(&binder, "core.settings-tab.plugins.replace")
        .into_iter()
        .map(|element| element.facts.text.unwrap_or_default())
        .collect();
    assert_eq!(
        replace,
        ["세션 2개를 끝내고 적용", "세션 1개를 끝내고 종료"]
    );
    let end = named(&binder, "core.settings-tab.plugins.end");
    assert_eq!(end.len(), 1, "the held update of notes");
    assert_eq!(
        end[0].facts.text.as_deref(),
        Some("세션 2개를 끝내고 업데이트")
    );
    assert!(end[0].press.is_some());
    // The error of the held operation is an error line of the tab under the row of its plugin, as mygo lists it.
    assert!(
        status(&shell, &binder, cx)["errors"]
            .as_array()
            .expect("the errors of the tab")
            .contains(&json!({"key": "settings plugin notes", "text": "notes-db is in use"})),
        "the held error of notes is listed"
    );
}

/// While the tab stands behind the project home, `shown` of `browse` counts the rows that Browse shows when the tab comes to the
/// front, as it does in front ([status](../../../docs/spec/settings.md#status)).
#[test]
fn the_shown_rows_of_browse_are_reported_while_the_tab_is_behind() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open(&mut app);
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "browse"}),
    );
    let front = status(&shell, &binder, cx)["browse"]["shown"].clone();
    assert_eq!(
        front,
        json!(named(&binder, "core.settings-tab.browse-row").len())
    );
    assert_ne!(front, json!(0), "Browse shows rows in front");
    perform(&shell, cx, "core.projects.browse", json!({}));
    assert!(named(&binder, "core.settings-tab.browse-row").is_empty());
    assert_eq!(
        status(&shell, &binder, cx)["browse"]["shown"],
        front,
        "the tab behind reports the rows of its state"
    );
}

/// open_widths opens the settings tab on the workspace page of a window whose common settings hold the sidebar widths widths.
fn open_widths(
    app: &mut TestAppContext,
    widths: Value,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "pluginsState" => Ok(plugins_state()),
        "sidecarsOutdated" => Ok(json!([])),
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        _ => Ok(Value::Null),
    });
    let mut model = model();
    model
        .apply_setting(SettingChange {
            project: None,
            patch: widths.as_object().expect("the widths").clone(),
            remove: Vec::new(),
            quiet: true,
        })
        .expect("the widths");
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(1600.)));
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "workspace"}),
    );
    (shell, binder, cx)
}

/// A first width outside the range of the minimum and the maximum shows the line of the rule as an error of the tab and the button
/// the fit-to-range button, core.settings-tab.fix, which writes the width cut to the range in the common scope
/// ([layout values](../../../docs/spec/settings.md#layout-values)).
#[test]
fn a_first_width_outside_the_range_shows_its_line_and_the_fix() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open_widths(
        &mut app,
        json!({"sidebarMinWidth": 300, "sidebarMaxWidth": 400, "sidebarWidth": 190}),
    );
    assert!(
        status(&shell, &binder, cx)["errors"]
            .as_array()
            .expect("the errors")
            .contains(&json!({"key": "settings sidebar-size",
                "text": "처음 폭 190pt가 범위 300–400pt 밖이다."})),
        "the line of the range"
    );
    let fix = named(&binder, "core.settings-tab.fix");
    assert_eq!(fix.len(), 1);
    assert_eq!(fix[0].facts.text.as_deref(), Some("범위 안으로 맞추기"));
    assert!(fix[0].press.is_some());
}

/// A minimum that is not below the maximum shows its line and no fix button, and widths that hold every rule show no line
/// ([layout values](../../../docs/spec/settings.md#layout-values)).
#[test]
fn a_minimum_not_below_the_maximum_shows_its_line_without_a_fix() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open_widths(
        &mut app,
        json!({"sidebarMinWidth": 300, "sidebarMaxWidth": 250}),
    );
    assert!(
        status(&shell, &binder, cx)["errors"]
            .as_array()
            .expect("the errors")
            .contains(&json!({"key": "settings sidebar-size",
                "text": "최소 폭(300pt)이 최대 폭(250pt)보다 작아야 한다."})),
        "the line of the minimum"
    );
    assert!(named(&binder, "core.settings-tab.fix").is_empty());
}

/// Widths that hold every rule show no line of the rules and no fix button.
#[test]
fn valid_widths_show_no_rule_line() {
    let mut app = TestAppContext::single();
    let (shell, binder, cx) = open_widths(&mut app, json!({}));
    assert!(
        !status(&shell, &binder, cx)["errors"]
            .as_array()
            .expect("the errors")
            .iter()
            .any(|error| error["key"] == "settings sidebar-size")
    );
    assert!(named(&binder, "core.settings-tab.fix").is_empty());
}
