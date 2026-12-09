//! The placeholder of a tab whose plugin the window did not load ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)):
//! the line of its reason and the action button `core.card.placeholder-action`, which runs `core.plugins.install` for a missing
//! plugin that the registry index lists and `core.plugins.enable` for a disabled plugin.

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
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
            "projectOpen" => Ok(json!({"local": true, "staged": false})),
            "pluginsState" => Ok(state()),
            "sidecarsOutdated" => Ok(json!([])),
            "pluginsRun" => Ok(json!({"plugin": argument["plugin"]})),
            _ => Ok(Value::Null),
        }
    });
    let shown = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(shown, model(), calls, window, cx));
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

/// The active tab of a plugin that is not loaded shows the line of its reason; a disabled plugin has the button 사용, which runs
/// `core.plugins.enable {plugin}`, a missing plugin that the index lists has the button 설치, which runs `core.plugins.install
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
