//! The close of a window of the gpuikit workbench ([exposure](../../../docs/spec/exposure.md#workbench-statuses)): the host asks the
//! ready window with the event `project-close-request`, the window waits for the registry reads that it started, asks about each
//! modified tab, saves the layout, the settings and the geometry of the shown project, and answers `windowClose`, or
//! `windowCloseKept` when a tab was kept ([process lifecycle](../../../docs/spec/hosts.md#process-lifecycle)). `core.window.close`
//! reports the step that the close waits for.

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
    registry::Changed,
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

/// status reads the status name of the window.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
}

/// close sends the event `project-close-request` of the host to the window and draws the frames that follow it.
fn close(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.close_request(cx)));
    settle(cx);
}

/// names returns the names of the recorded host calls that are among wanted, in their order.
fn names(record: &Record, wanted: &[&str]) -> Vec<String> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| wanted.contains(&name.as_str()))
        .map(|(name, _)| name.clone())
        .collect()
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

/// CLOSE_CALLS are the host calls of a close, in the order of the steps that make them.
const CLOSE_CALLS: [&str; 4] = ["windowState", "workspace", "windowClose", "windowCloseKept"];

#[test]
fn a_close_request_asks_the_modified_tabs_saves_and_closes_the_window() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&["tab-bbbbbb"]));
    assert_eq!(
        status(&shell, cx, "core.window.close"),
        json!({"step": null, "commands": []})
    );
    record.lock().expect("the record of the calls").clear();
    close(&shell, cx);
    assert_eq!(
        status(&shell, cx, "core.window.close"),
        json!({"step": "tabs", "commands": []})
    );
    assert_eq!(
        status(&shell, cx, "core.picker")["title"],
        "tab tab-bbbbbb 탭에 저장하지 않은 변경이 있습니다"
    );
    assert!(names(&record, &CLOSE_CALLS).is_empty());
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(
        names(&record, &CLOSE_CALLS),
        ["windowState", "workspace", "windowClose"]
    );
    assert_eq!(
        called(&record, "workspace"),
        [json!({"kind": "patch", "id": "p", "patch": {"geometry": geometry()}})]
    );
    assert_eq!(
        status(&shell, cx, "core.window.close"),
        json!({"step": null, "commands": []})
    );
}

#[test]
fn a_kept_tab_keeps_the_window_and_answers_window_close_kept() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&["tab-bbbbbb"]));
    close(&shell, cx);
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    assert_eq!(names(&record, &CLOSE_CALLS), ["windowCloseKept"]);
    assert_eq!(
        status(&shell, cx, "core.window.close"),
        json!({"step": null, "commands": []})
    );
    // A window without a modified tab saves and closes at once.
    let (shell, cx, record) = open(&mut app, model(&[]));
    close(&shell, cx);
    assert_eq!(
        names(&record, &CLOSE_CALLS),
        ["windowState", "workspace", "windowClose"]
    );
}

/// The close writes the entries of the tab state store that changed before it answers `windowClose`, without the delay that
/// spaces the writes of an entry ([tab state](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn a_close_writes_the_pending_tab_state_before_the_window_closes() {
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
    close(&shell, cx);
    let put = json!({"kind": "tabStatePut", "tab": "tab-aaaaaa", "entry": {"state": {"format": 1, "value": "draft"}}});
    let calls: Vec<(String, Value)> = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| CLOSE_CALLS.contains(&name.as_str()))
        .cloned()
        .collect();
    let at = |wanted: &(String, Value)| calls.iter().position(|call| call == wanted);
    let (put_at, close_at) = (
        at(&("workspace".to_string(), put)),
        at(&("windowClose".to_string(), Value::Null)),
    );
    assert!(
        put_at.is_some() && close_at.is_some() && put_at < close_at,
        "the put precedes windowClose: {calls:?}"
    );
}
