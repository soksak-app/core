//! The start of a window of the gpuikit workbench as the start of a main page ([workbench](../../../docs/spec/hosts.md#workbench)):
//! the window reports ready with `windowReady` after the registry read that it started, `core.projects.flush` saves the layout, the
//! settings and the geometry of the shown project, `workbench.placement.last` answers the end of the last placement
//! ([host statuses](../../../docs/spec/exposure.md#host-entries)), and the event `window-responder` is read as
//! [keyboard focus](../../../docs/spec/exposure.md#keyboard-focus) states it.

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// GEOMETRY is the normal geometry of the window that the host answers to `windowState`.
fn geometry() -> Value {
    json!({"x": 10, "y": 20, "width": 900, "height": 700})
}

/// card returns the stored card node id with a tab of notes for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({
        "card": id,
        "data": {
            "activeId": tabs[0],
            "tabs": tabs
                .iter()
                .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "origin": {"directory": null}}))
                .collect::<Vec<Value>>(),
        },
    })
}

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with the tabs tab-aaaaaa
/// and tab-bbbbbb, with the tabs modified reported as modified.
fn model(modified: &[&str]) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": card("main", &["tab-aaaaaa", "tab-bbbbbb"])},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    for tab in modified {
        model.set_modified(tab, true);
    }
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call but the reads of the role status and of the
/// tab state store into the returned record, and draws a frame.
/// The host answers `windowState` with [geometry], a preparation with an empty placement, a `workspace tabStatePut` with the size
/// 120, and every other call with null.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        // The role status that the shell reads when the window opens is that of a host without roles.
        if roles::is_read(name, &argument) {
            return Ok(roles::status());
        }
        // The tab state store that the window reads when it opens is empty, and the record leaves that read out.
        if name == "workspace" && argument["kind"] == "tabState" {
            return Ok(Value::Null);
        }
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "windowState" => Ok(geometry()),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "workspace" if argument["kind"] == "tabStatePut" => Ok(json!(120)),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
}

/// settle draws frames until the questions and the calls of the window have run.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
}

/// run runs command with params as a press of the window does and draws the frames that follow it.
fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    if let Err(error) = answered {
        panic!("{command} {params}: {error}");
    }
    settle(cx);
}

/// called returns the arguments of the host calls name in their order.
fn called(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(called, _)| called == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

#[test]
fn a_flush_saves_the_geometry_once_until_it_changes() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&[]));
    run(&shell, cx, "core.projects.flush", json!({}));
    assert_eq!(
        called(&record, "workspace"),
        [json!({"kind": "patch", "id": "p", "patch": {"geometry": geometry()}})]
    );
    // The stored geometry is the geometry of the window, so the next flush stores nothing.
    run(&shell, cx, "core.projects.flush", json!({}));
    assert_eq!(called(&record, "workspace").len(), 1);
    assert_eq!(called(&record, "windowState").len(), 2);
}

/// A flush, which a reload of the page runs, writes the entries of the tab state store that changed at once, without the delay
/// that spaces the writes of an entry ([tab state](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn a_flush_writes_the_pending_tab_state() {
    let mut app = TestAppContext::single();
    let mut pending = model(&[]);
    pending
        .tab_states
        .open(&Value::Null)
        .expect("an empty tab state store");
    pending
        .tab_states
        .set_state("tab-aaaaaa", 1, json!("draft"))
        .expect("the state of tab-aaaaaa");
    let (shell, cx, record) = open(&mut app, pending);
    assert!(called(&record, "workspace").is_empty());
    run(&shell, cx, "core.projects.flush", json!({}));
    let put = json!({"kind": "tabStatePut", "tab": "tab-aaaaaa", "entry": {"state": {"format": 1, "value": "draft"}}});
    assert!(
        called(&record, "workspace").contains(&put),
        "{:?}",
        called(&record, "workspace")
    );
}

#[test]
fn the_last_placement_answers_when_the_placement_ended() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&[]));
    assert!(!called(&record, "syncSurfaces").is_empty());
    let request = json!({"id": 7, "method": "workbench.placement.last", "params": {}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    settle(cx);
    assert_eq!(
        called(&record, "exposureReply"),
        [json!(json!({"id": 7, "result": null}).to_string())]
    );
}

#[test]
fn a_window_responder_event_of_another_form_shows_its_error() {
    let mut app = TestAppContext::single();
    let (shell, cx, _) = open(&mut app, model(&[]));
    let responder = |shell: &Entity<Shell>, cx: &mut VisualTestContext, payload: Value| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_responder(&payload, cx)));
        settle(cx);
    };
    let errors = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| format!("{}: {}", failure.place, failure.text))
                .collect::<Vec<String>>()
        })
    };
    let mut shown = errors(&shell, cx);
    responder(
        &shell,
        cx,
        json!({"owner": "workbench", "surface": null, "document": null}),
    );
    assert_eq!(errors(&shell, cx), shown);
    let kept = cx.update(|_, cx| shell.read(cx).model().responder.clone());
    assert_eq!(
        kept,
        Some(json!({"owner": "workbench", "surface": null, "document": null}))
    );
    responder(&shell, cx, json!({"owner": 3}));
    shown.push(r#"window responder: invalid window-responder event {"owner":3}"#.to_string());
    assert_eq!(errors(&shell, cx), shown);
}

#[test]
fn the_window_reports_ready_after_the_registry_read_that_it_started() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&[]));
    record.lock().expect("the record of the calls").clear();
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.read_workspace(cx);
            shell.window_ready(cx);
        })
    });
    settle(cx);
    let calls: Vec<(String, Value)> = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| name == "workspace" || name == "windowReady")
        .cloned()
        .collect();
    assert_eq!(
        calls,
        [
            ("workspace".to_string(), json!({"kind": "snapshot"})),
            ("windowReady".to_string(), Value::Null),
        ]
    );
}
