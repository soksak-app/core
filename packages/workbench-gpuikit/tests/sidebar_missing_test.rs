//! The warnings of the missing plugins of the sidebars of the gpuikit workbench
//! ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)): each plugin of the missing sections of a drawn sidebar gives
//! one `warning` notice with the sidebar as its source, which the status line of a card sidebar shows; a refused or requires plugin
//! is an error at `sidebar <sidebar> plugin <id>`; a redraw changes nothing, and the notice and the error are withdrawn when the
//! plugin state changes or the sidebar stops drawing the sections.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    plugin_state::{Left, Reason, StateRead},
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// MARKS is the fill section of fixture-parts, the loaded plugin of every set.
const MARKS: &str = "fixture-parts.marks";

/// card returns the stored card node id with a tab of plain for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({"card": id, "data": {
        "activeId": tabs[0],
        "tabs": tabs.iter().map(|tab| json!({"id": tab, "plugin": "plain", "title": format!("tab {tab}"), "origin": {"directory": null}}))
            .collect::<Vec<Value>>(),
    }})
}

/// model returns the model of a window that shows the project p, whose space s1 holds the focused card main and the card side, that
/// loaded plain and fixture-parts, and whose common settings hold the list sets: fixture-list with MARKS only, fixture-missing with
/// MARKS and sections of ghost, beacon and offed, fixture-bad with two sections of bad and fixture-bad-one with one.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "fixture-parts", "name": "fixture-parts",
        "sections": [
            {"id": MARKS, "name": "표시", "composition": {"kind": "view", "page": "ui/marks.html"}, "height": "fill"},
        ]}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let set = |id: &str, sections: &[&str]| json!({"id": id, "title": id, "sections": sections, "layout": "list"});
    model.common.insert(
        "sets".into(),
        json!([
            set("fixture-list", &[MARKS]),
            set(
                "fixture-missing",
                &[
                    MARKS,
                    "ghost.panel",
                    "beacon.view",
                    "ghost.list",
                    "offed.view"
                ]
            ),
            set("fixture-bad", &[MARKS, "bad.view", "bad.more"]),
            set("fixture-bad-one", &[MARKS, "bad.view"]),
        ]),
    );
    model.common.insert("links".into(), json!([]));
    let layout = json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": card("main", &["tab-aaaaa1"])},
            {"share": 0.5, "node": card("side", &["tab-bbbbb1"])},
        ]}},
        "leader": "main", "lastCard": 2, "focusedId": "main",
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

/// plugins_state returns the answer of `pluginsState` whose catalog lists beacon, named Beacon, and whose installed state holds
/// installed, the installed plugins by their id.
fn plugins_state(installed: Value) -> Value {
    json!({
        "core": "1.0.0", "registry": "https://example.com/index.json", "folders": 1, "firstRun": false, "starter": null,
        "held": [],
        "installed": {"format": 3, "sidecars": {}, "plugins": installed},
        "index": {"format": 1, "sidecars": [], "packs": [], "plugins": [
            {"id": "beacon", "package": "@acme/beacon", "name": "Beacon", "description": "Shows the notes of a build.",
             "license": "MIT", "repository": "https://github.com/acme/beacon", "maker": "acme", "categories": ["edit"],
             "updated": "2026-01-01", "installs": 0, "versions": [{
                 "version": "1.0.0",
                 "release": {"url": "https://example.com/beacon.zip", "sha256": "0".repeat(64)},
                 "engines": {"soksak": "^1.0.0"}, "sidecars": {}, "plugins": {}}]},
        ], "revoked": {"sidecars": [], "plugins": []}},
    })
}

/// installed returns the installed entry of id at 1.0.0, enabled or not.
fn installed(id: &str, enabled: bool) -> Value {
    json!({"version": "1.0.0", "path": format!("/plugins/{id}/1.0.0"), "enabled": enabled, "sidecars": {}})
}

/// open opens a window of 1200 by 800 that shows model, whose host answers `pluginsState` with offed installed and disabled, and
/// returns its binder.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Binder>) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let bound = binder.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
        "projectOpen" => Ok(json!({"local": true, "staged": false})),
        "pluginsState" => Ok(plugins_state(json!({"offed": installed("offed", false)}))),
        "sidecarsOutdated" => Ok(json!([])),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(bound, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, binder)
}

/// settle draws frames until the calls of the window have run.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..6 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
}

/// run runs command with params as a press of the window does and draws the frames that follow it.
fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) -> Value {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    settle(cx);
    answered.unwrap_or_else(|error| panic!("{command} {params}: {error}"))
}

/// sidebar_entries returns `{title, text, kind, source, actions, count}` of each entry of `core.notices` whose source is a sidebar,
/// sorted by title.
fn sidebar_entries(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Value> {
    let changed: Changed = Rc::new(|_, _| {});
    let notices = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.notices"}), &changed)
            })
        })
        .unwrap_or_else(|refusal| panic!("the status core.notices: {refusal:?}"));
    let mut entries: Vec<Value> = notices["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["source"]["kind"] == "sidebar")
        .map(|entry| {
            json!({"title": entry["title"], "text": entry["text"], "kind": entry["kind"], "source": entry["source"],
                   "actions": entry["actions"], "count": entry["count"]})
        })
        .collect();
    entries.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
    entries
}

/// statuses returns the texts of the status lines of the card sidebars that the last frame drew.
fn statuses(binder: &Binder) -> Vec<Option<String>> {
    binder
        .tree()
        .into_iter()
        .filter(|element: &Element| {
            element.name == "core.card.sidebar.status" && element.bounds.is_some()
        })
        .map(|element| element.facts.text)
        .collect()
}

/// warning returns the expected entry of the warning of a missing plugin of main:left.
fn warning(title: &str, plugin: &str, text: &str, actions: Value) -> Value {
    json!({"title": title, "text": text, "kind": "warning",
           "source": {"kind": "sidebar", "sidebar": "main:left", "card": "main", "plugin": plugin},
           "actions": actions, "count": 1})
}

/// Each plugin of the missing sections of a drawn card sidebar gives one warning notice with the sidebar as its source: ghost, which
/// neither the catalog nor the installed plugins list, is absent and named by its id; beacon is available in the catalog and offers
/// its install; offed is disabled and offers 켜기. The status line shows the newest warning, a redraw neither adds nor counts a
/// notice, and a set without the missing sections withdraws every warning from the status line and keeps the entries.
#[test]
fn each_missing_plugin_of_a_card_sidebar_gives_one_warning_that_its_status_line_shows() {
    let mut app = TestAppContext::single();
    let (shell, cx, binder) = open(&mut app);
    run(
        &shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": "fixture-missing"}),
    );
    settle(cx);
    let offed = "플러그인이 꺼져 있어 섹션 1개를 못 보여 준다.";
    assert_eq!(
        sidebar_entries(&shell, cx),
        [
            warning(
                "Beacon(beacon)",
                "beacon",
                "플러그인이 없어 섹션 1개를 못 보여 준다.",
                json!([{"label": "Beacon 설치", "command": "core.plugins.install", "params": {"plugin": "beacon"}}]),
            ),
            warning(
                "ghost(ghost)",
                "ghost",
                "플러그인이 없어 섹션 2개를 못 보여 준다.",
                json!([]),
            ),
            warning(
                "offed(offed)",
                "offed",
                offed,
                json!([{"label": "켜기", "command": "core.plugins.enable", "params": {"plugin": "offed"}}]),
            ),
        ],
    );
    assert_eq!(
        statuses(&binder),
        [Some(format!("offed(offed) · {offed}"))],
        "the status line shows the newest warning, of the last missing plugin in the set"
    );
    run(
        &shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": "fixture-list"}),
    );
    assert_eq!(
        statuses(&binder),
        [None],
        "a sidebar that no longer draws the missing sections withdraws their warnings"
    );
    assert_eq!(
        sidebar_entries(&shell, cx).len(),
        3,
        "a withdrawal keeps the entries"
    );
}

/// A refused plugin is an error at `sidebar <sidebar> plugin <id>` and gives no warning, and a redraw shows it once. When the plugin
/// becomes disabled the error is withdrawn and a warning stands; a set with fewer of its sections renews the text of the same
/// notice without counting it again, and a set without them withdraws it and keeps its entry.
#[test]
fn a_refused_plugin_is_an_error_until_its_state_changes_and_a_warning_follows_its_sidebar() {
    let plane = Some(size(px(1200.), px(800.)));
    let mut model = model();
    let state = |enabled: bool| {
        StateRead::read(
            &plugins_state(json!({"bad": installed("bad", enabled)})),
            &json!([]),
        )
    };
    model.plugin_state = Some(state(true));
    model.left.insert(
        "bad".to_string(),
        Left {
            version: Some("1.0.0".to_string()),
            reason: Reason::Refused,
        },
    );
    let set = |model: &mut Model, set: &str| {
        model
            .sidebar_command(
                "core.card.sidebar.set",
                &json!({"card": "main", "side": "left", "set": set}),
                plane,
            )
            .unwrap_or_else(|error| panic!("the set {set}: {error}"));
        model.reconcile_missing(plane).expect("the reconcile");
        model
            .reconcile_missing(plane)
            .expect("the reconcile of a redraw");
    };
    let failures = |model: &Model| -> Vec<(String, String)> {
        model
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    };
    let sidebar_notices = |model: &Model| -> Vec<(String, String, u64)> {
        model
            .notices
            .entries
            .iter()
            .filter(|entry| entry.source["kind"] == "sidebar")
            .map(|entry| (entry.title.clone(), entry.text.clone(), entry.count))
            .collect()
    };
    set(&mut model, "fixture-bad");
    assert_eq!(
        failures(&model),
        [(
            "sidebar main:left plugin bad".to_string(),
            "플러그인을 불러오지 못해 섹션 2개를 못 보여 준다.".to_string()
        )],
        "a refused plugin shows one error however often the sidebar is drawn"
    );
    assert_eq!(
        sidebar_notices(&model),
        [],
        "a refused plugin gives no warning"
    );

    model.plugin_state = Some(state(false));
    model.left.clear();
    set(&mut model, "fixture-bad");
    assert_eq!(
        failures(&model),
        [],
        "the error is withdrawn when the state changes"
    );
    let line = |model: &Model| {
        model
            .sidebar_line("main:left")
            .map(|(_, entry)| (entry.title.clone(), entry.text.clone(), entry.count))
    };
    let disabled = |n: usize| {
        (
            "bad(bad)".to_string(),
            format!("플러그인이 꺼져 있어 섹션 {n}개를 못 보여 준다."),
            1,
        )
    };
    assert_eq!(line(&model), Some(disabled(2)));

    set(&mut model, "fixture-bad-one");
    assert_eq!(
        sidebar_notices(&model),
        [disabled(1)],
        "a changed count renews the text of the same notice and counts it once"
    );
    assert_eq!(line(&model), Some(disabled(1)));

    set(&mut model, "fixture-list");
    assert_eq!(
        line(&model),
        None,
        "a sidebar that no longer draws the sections withdraws the warning"
    );
    assert_eq!(sidebar_notices(&model), [disabled(1)], "the entry is kept");
}

/// The chip of a missing section names its plugin by the name of the plugin row, which the catalog gives, and by its id when no row
/// lists the plugin ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
#[test]
fn the_chip_of_a_missing_section_names_its_plugin_by_its_catalog_name() {
    let mut model = model();
    model.plugin_state = Some(StateRead::read(&plugins_state(json!({})), &json!([])));
    assert_eq!(
        (model.missing_tip("beacon"), model.missing_tip("ghost")),
        (
            "Beacon(beacon) 플러그인 필요".to_string(),
            "ghost(ghost) 플러그인 필요".to_string()
        )
    );
}
