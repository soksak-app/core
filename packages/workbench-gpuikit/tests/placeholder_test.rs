//! The placeholder of a tab whose plugin the window did not load ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)):
//! the line of its reason and the action button `core.card.placeholder-action`, which runs `core.plugins.install` for a missing
//! plugin that the registry index lists and `core.plugins.enable` for a disabled plugin.

#[path = "support/roles.rs"]
mod roles;
#[path = "support/window.rs"]
mod window;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, base::test_support, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    plugin_state::Release,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// card returns the stored content card id with the tab tab of plugin.
fn card(id: &str, tab: &str, plugin: &str) -> Value {
    json!({"card": id, "data": {"activeId": tab, "tabs": [
        {"id": tab, "plugin": plugin, "title": format!("tab {tab}"), "origin": {"directory": null}},
    ]}})
}

/// model returns the window main without plugins that shows the project p, whose active space holds the cards a, b and c side by
/// side with a tab of the plugins gone, absent and lost.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[]).expect("the declared model");
    let layout = json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.34, "node": card("a", "a1", "gone")},
            {"share": 0.33, "node": card("b", "b1", "absent")},
            {"share": 0.33, "node": card("c", "c1", "lost")},
        ]}},
        "leader": "a", "lastCard": 3, "focusedId": "a",
    });
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": layout}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// state returns the answer of `pluginsState` for core 1.0.0: installed.json lists gone 1.0.0 disabled, and the registry index lists
/// absent 1.0.0 and not lost.
fn state() -> Value {
    let absent = json!({"id": "absent", "package": "@x/absent", "name": "absent", "description": "absent", "license": "MIT",
        "repository": "https://example.com/x", "maker": "soksak", "categories": [], "updated": "2026-12-01", "installs": 1,
        "versions": [{"version": "1.0.0", "release": {"url": "https://example.com/x.tgz", "sha256": "0".repeat(64)},
                      "engines": {"soksak": "^1.0.0"}, "sidecars": {}, "plugins": {}}]});
    json!({"core": "1.0.0", "registry": "https://example.com/index.json", "folders": 1, "firstRun": false, "starter": null,
           "held": [], "installed": {"format": 3, "sidecars": {}, "plugins": {
               "gone": {"version": "1.0.0", "path": "/plugins/gone/1.0.0", "enabled": false, "sidecars": {}},
           }},
           "index": {"format": 4, "plugins": [absent], "sidecars": [], "packs": [],
                     "revoked": {"plugins": [], "sidecars": []}}})
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record and draws a frame.
fn open(app: &mut TestAppContext) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext, Record) {
    open_with(app, model(), Ok(state()))
}

/// open_with opens a window of 1200 by 800 whose shell shows shown and answers `pluginsState` with read, records each host call into
/// the returned record and draws a frame.
fn open_with(
    app: &mut TestAppContext,
    shown: Model,
    read: Result<Value, String>,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            // The window reads the role status when it opens; this host holds no role.
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
            "projectOpen" => Ok(json!({"local": true, "staged": false})),
            "pluginsState" => read.clone(),
            "sidecarsOutdated" => Ok(json!([])),
            // A window with no tab-files folder lists no surface with files
            // ([workspace](../../../docs/spec/host-contract.md), workspace.tab-files.list-and-remove).
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "pluginsRun" => Ok(json!({"plugin": argument["plugin"]})),
            _ => Ok(Value::Null),
        }
    });
    let bound = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(bound, shown, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    for _ in 0..4 {
        window::redraw(cx);
    }
    (binder, shell, cx, record)
}

/// lines returns the visible texts of the last frame that end a placeholder line.
fn lines(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        let mut lines: Vec<String> = test_support::texts(window)
            .into_iter()
            .filter(|text| text.visible())
            .map(|text| text.text().trim().to_string())
            .filter(|text| text.ends_with("않습니다."))
            .collect();
        lines.sort();
        lines.dedup();
        lines
    })
}

/// calls returns the arguments of the host calls name in their order.
fn calls(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(call, _)| call == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// The active tab of a plugin that is not loaded shows the line of its reason; a disabled plugin has the enable button, which runs
/// `core.plugins.enable {plugin}`, a missing plugin that the index lists has the install button, which runs `core.plugins.install
/// {plugin}`, and a missing plugin that the index does not list has no button
/// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
#[test]
fn a_placeholder_shows_its_reason_and_the_action_of_its_plugin() {
    let mut app = TestAppContext::single();
    let (binder, _shell, cx, record) = open(&mut app);
    assert_eq!(
        lines(cx),
        [
            "absent 플러그인이 설치되어 있지 않습니다.",
            "gone 플러그인을 사용하지 않습니다.",
            "lost 플러그인이 설치되어 있지 않습니다.",
        ],
        "each card draws the line of the reason of its tab"
    );
    let buttons = window::named(&binder, "core.card.placeholder-action");
    let labels: Vec<Option<String>> = buttons
        .iter()
        .map(|button| button.facts.text.clone())
        .collect();
    assert_eq!(
        labels,
        [Some("사용".to_string()), Some("설치".to_string())],
        "the cards a and b draw the action buttons, the card c none"
    );
    // One plugin operation runs at a time, so each press waits for the operation of the one before.
    for button in &buttons {
        window::press(cx, button);
        cx.run_until_parked();
    }
    assert_eq!(
        calls(&record, "pluginsRun"),
        [
            json!({"action": "enable", "plugin": "gone"}),
            json!({"action": "install", "plugin": "absent"}),
        ]
    );
}

/// texts returns the visible texts of the last frame, trimmed.
fn texts(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
            .into_iter()
            .filter(|text| text.visible())
            .map(|text| text.text().trim().to_string())
            .collect()
    })
}

/// toast_titles returns the titles of the shown toasts of `core.toasts`.
fn toast_titles(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    let changed: Changed = Rc::new(|_, _| {});
    let toasts = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.toasts"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.toasts");
    toasts["toasts"]
        .as_array()
        .expect("the toasts of core.toasts")
        .iter()
        .map(|toast| {
            toast["title"]
                .as_str()
                .expect("the title of a toast")
                .to_string()
        })
        .collect()
}

/// close closes the tab through `core.layout.close` and draws the next frames.
fn close(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: &str) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.layout.close", &json!({"tab": tab}), cx)
        })
    })
    .expect("the close of the tab");
    cx.run_until_parked();
    for _ in 0..4 {
        window::redraw(cx);
    }
}

/// params_model returns the window main with the plugin notes 1.0.0, which declares the tab params {path: string}, that shows the
/// project p, whose active space holds the card a with the tab a1 of notes whose stored params {path: 5} do not match.
fn params_model() -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "params": {"type": "object", "properties": {"path": {"type": "string"}}},
        },
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    model.releases.insert(
        "notes".into(),
        Release {
            package: "@x/notes".into(),
            version: "1.0.0".into(),
        },
    );
    let mut stored = card("a", "a1", "notes");
    stored["data"]["tabs"][0]["params"] = json!({"path": 5});
    let layout = json!({"state": {"root": stored}, "leader": "a", "lastCard": 1, "focusedId": "a"});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": layout}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// A stored tab whose params do not match the declaration of its loaded plugin opens as the placeholder `params`: the card shows
/// the unopenable state label without an action and no view of the tab, the error display shows the line of the plugin, its version and the mismatch
/// once at `surface a1 placeholder`, and closing the tab withdraws it
/// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
// contract: placeholder.params-is-an-error
#[test]
fn a_stored_tab_whose_params_do_not_match_its_plugin_is_an_error_placeholder() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, record) = open_with(&mut app, params_model(), Ok(state()));
    let title = "notes 1.0.0 탭의 인자가 선언과 맞지 않습니다";
    assert_eq!(
        toast_titles(&shell, cx),
        [title],
        "the error display shows the line once"
    );
    let shown = texts(cx);
    assert!(
        shown.iter().any(|text| text == "열 수 없음"),
        "the card shows the state label: {shown:?}"
    );
    assert!(
        window::named(&binder, "core.card.placeholder-action").is_empty(),
        "the placeholder has no action"
    );
    assert!(
        calls(&record, "syncSurfaces")
            .iter()
            .all(|placement| !placement.to_string().contains("\"a1\"")),
        "no placement holds a view of the tab"
    );
    close(&shell, cx, "a1");
    assert!(
        toast_titles(&shell, cx).is_empty(),
        "closing the tab withdraws the error"
    );
}

/// While the plugin state cannot be read, the tab of a plugin that the window did not load opens as the placeholder `unread`: the
/// card shows the unopenable state label without an action, the error display shows its line once at `surface a1 placeholder`, and closing the tab
/// withdraws it ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
// contract: placeholder.unread-is-an-error
#[test]
fn a_placeholder_whose_install_state_cannot_be_read_is_an_error() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, _) = open_with(
        &mut app,
        model(),
        Err("installed.json is not valid JSON".to_string()),
    );
    let line = "gone 플러그인의 설치 상태를 읽지 못했습니다.";
    let titles = toast_titles(&shell, cx);
    assert_eq!(
        titles.iter().filter(|title| *title == line).count(),
        1,
        "the error display shows the line of the card a once: {titles:?}"
    );
    let shown = texts(cx);
    assert!(
        shown.iter().any(|text| text == "열 수 없음"),
        "the card shows the state label: {shown:?}"
    );
    // The error display draws the line once; the card draws no line of its own.
    assert_eq!(
        shown.iter().filter(|text| *text == line).count(),
        1,
        "the line is drawn once, by the error display: {shown:?}"
    );
    assert!(
        window::named(&binder, "core.card.placeholder-action").is_empty(),
        "the placeholder has no action"
    );
    close(&shell, cx, "a1");
    assert!(
        !toast_titles(&shell, cx).iter().any(|title| title == line),
        "closing the tab withdraws the error"
    );
}

/// placeholder_rows returns the rows of `core.surfaces` that report a placeholder.
fn placeholder_rows(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Value> {
    let changed: Changed = Rc::new(|_, _| {});
    let listed = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.surfaces"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.surfaces");
    listed
        .as_array()
        .expect("the rows of core.surfaces")
        .iter()
        .filter(|row| !row["placeholder"].is_null())
        .cloned()
        .collect()
}

/// `core.surfaces` lists the active tab of each drawn card that shows a placeholder after the surfaces of the placement, in the order
/// of the cards, as `{surface, plugin, visible, placeholder, composition, kind, sidebar}` with its reason, also a tab of a loaded plugin
/// whose stored params do not match ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
#[test]
fn the_surfaces_status_lists_the_placeholder_tabs_with_their_reasons() {
    let row = |surface: &str, plugin: &str, reason: &str| {
        json!({"surface": surface, "plugin": plugin, "visible": true, "placeholder": reason, "composition": null,
            "kind": "tab", "sidebar": null})
    };
    let mut app = TestAppContext::single();
    let (_, shell, cx, _) = open(&mut app);
    assert_eq!(
        placeholder_rows(&shell, cx),
        [
            row("a1", "gone", "disabled"),
            row("b1", "absent", "missing"),
            row("c1", "lost", "missing"),
        ]
    );
    let mut app = TestAppContext::single();
    let (_, shell, cx, _) = open_with(&mut app, params_model(), Ok(state()));
    assert_eq!(placeholder_rows(&shell, cx), [row("a1", "notes", "params")]);
}

/// `core.surfaces` is a status of the layout that the window holds, not of what a frame drew: the window lists the placeholder rows of
/// its layout before any frame drew the plane, the active tab of a plugin that the window did not load, which is `missing` before the
/// first read of the plugin state, and a tab of a loaded plugin whose stored params do not match
/// ([plugin processes](../../../docs/spec/exposure.md#plugin-processes)).
// contract: surfaces.placeholder-rows-before-the-first-frame
#[test]
fn the_surfaces_status_lists_the_placeholder_tabs_before_the_first_frame() {
    let row = |surface: &str, plugin: &str, reason: &str| {
        json!({"surface": surface, "plugin": plugin, "visible": true, "placeholder": reason, "composition": null,
            "kind": "tab", "sidebar": null})
    };
    assert_eq!(
        model().placeholder_rows(),
        [
            row("a1", "gone", "missing"),
            row("b1", "absent", "missing"),
            row("c1", "lost", "missing"),
        ],
        "a window that drew no frame lists the placeholders of its layout"
    );
    assert_eq!(
        params_model().placeholder_rows(),
        [row("a1", "notes", "params")],
        "a window that drew no frame lists the placeholder params of its layout"
    );
}
