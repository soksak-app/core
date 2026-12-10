//! The status `core.focus` of the gpuikit workbench ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)): the focused
//! exposed element of the workbench while the workbench holds the first responder, the element that the view of a surface reported
//! with the view call `tab.focus` while that surface holds it, and null while another document holds it.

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

/// model returns the model of the window main with the project p, whose space s1 holds the card main with the view tabs tab-aaaaaa
/// and tab-bbbbbb of notes, tab-aaaaaa active; shown makes the window show p, and otherwise the window shows the project home.
fn model(shown: bool) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str| json!({"id": id, "plugin": "notes", "title": format!("tab {id}"), "origin": {"directory": null}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "main", "data": {
                    "activeId": "tab-aaaaaa",
                    "tabs": [tab("tab-aaaaaa"), tab("tab-bbbbbb")],
                }}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    if shown {
        model.open = vec!["p".into()];
        model.shown = Some("p".into());
    }
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws a frame.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext, Record) {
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
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
}

/// settle draws frames until the calls of the window have run.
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

/// focus reads `core.focus` through the event `exposure-request` with the request id id and returns the value of its reply.
fn focus(shell: &Entity<Shell>, cx: &mut VisualTestContext, record: &Record, id: u64) -> Value {
    let request = json!({"id": id, "method": "status.get", "params": {"name": "core.focus"}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    settle(cx);
    let reply = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find_map(|(name, argument)| {
            let reply: Value = (name == "exposureReply")
                .then(|| serde_json::from_str(argument.as_str()?).ok())
                .flatten()?;
            (reply["id"] == json!(id)).then_some(reply)
        })
        .unwrap_or_else(|| panic!("no reply to the request {id}"));
    match reply.get("result") {
        Some(result) => result.clone(),
        None => panic!("core.focus refused: {reply}"),
    }
}

/// responder sends the event `window-responder` with owner and surface and draws the frames that follow it.
fn responder(shell: &Entity<Shell>, cx: &mut VisualTestContext, owner: &str, surface: Value) {
    let payload = json!({"owner": owner, "surface": surface, "document": null});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_responder(&payload, cx)));
    settle(cx);
}

/// view_call sends the view call `tab.focus` with params from the view of tab-aaaaaa of generation 2 and returns the result or the
/// error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    id: u64,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": "tab-aaaaaa", "plugin": "notes", "generation": 2, "id": id, "command": "tab.focus", "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    settle(cx);
    let reply = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument.clone())
        .unwrap_or_else(|| panic!("no reply to the view call {id}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

#[test]
fn the_workbench_reports_its_focused_element_while_it_holds_the_first_responder() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(false));
    let focused = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.home.search.focus", &json!({}), cx)
        })
    });
    assert!(focused.is_ok(), "core.home.search.focus: {focused:?}");
    settle(cx);
    // Before the first window-responder event the workbench holds the focus.
    let search = json!({"name": "core.home.search", "index": 0, "surface": null});
    assert_eq!(focus(&shell, cx, &record, 2), search);
    responder(&shell, cx, "document", Value::Null);
    assert_eq!(focus(&shell, cx, &record, 3), Value::Null);
    responder(&shell, cx, "workbench", Value::Null);
    assert_eq!(focus(&shell, cx, &record, 4), search);
}

#[test]
fn a_surface_reports_the_element_of_its_view_until_the_view_ends_or_the_surface_closes() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(true));
    // The workbench holds the focus before the first window-responder event, and no element of the shown project holds it.
    assert_eq!(focus(&shell, cx, &record, 10), Value::Null);
    responder(&shell, cx, "surface", json!("tab-aaaaaa"));
    assert_eq!(focus(&shell, cx, &record, 1), Value::Null);
    let title = json!({"name": "notes.title", "index": 1});
    assert_eq!(
        view_call(&shell, cx, &record, 1, title.clone()),
        Ok(Value::Null)
    );
    let reported = json!({"name": "notes.title", "index": 1, "surface": "tab-aaaaaa"});
    assert_eq!(focus(&shell, cx, &record, 2), reported);
    assert_eq!(
        view_call(&shell, cx, &record, 2, json!({"name": "notes.title"})),
        Err(
            r#"view call tab.focus requires {name, index} or null, not {"name":"notes.title"}"#
                .to_string()
        )
    );
    assert_eq!(focus(&shell, cx, &record, 3), reported);
    // Another owner reports no exposed focus, and the surface reports its element again when it holds the first responder.
    responder(&shell, cx, "native", Value::Null);
    assert_eq!(focus(&shell, cx, &record, 4), Value::Null);
    responder(&shell, cx, "surface", json!("tab-aaaaaa"));
    assert_eq!(focus(&shell, cx, &record, 5), reported);
    assert_eq!(
        view_call(&shell, cx, &record, 3, Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(focus(&shell, cx, &record, 6), Value::Null);
    // The end of the view document forgets the element that it reported.
    assert_eq!(
        view_call(&shell, cx, &record, 4, title.clone()),
        Ok(Value::Null)
    );
    let ended = json!({"surface": "tab-aaaaaa", "generation": 2});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    settle(cx);
    assert_eq!(focus(&shell, cx, &record, 7), Value::Null);
    // The close of the surface forgets it too.
    assert_eq!(view_call(&shell, cx, &record, 5, title), Ok(Value::Null));
    assert_eq!(focus(&shell, cx, &record, 8), reported);
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.close", &json!({"tab": "tab-aaaaaa"}), cx)
        })
    });
    assert!(closed.is_ok(), "core.tab.close: {closed:?}");
    settle(cx);
    assert_eq!(focus(&shell, cx, &record, 9), Value::Null);
}

/// answer runs command with params from the core caller, draws the frames that follow it and returns its answer.
fn answer(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    settle(cx);
    answered
}

/// `core.focus.set {name, index}` gives the keyboard focus to the element of the workbench of that name at that index, the first
/// without one, and `core.focus` then reports it; it refuses a name that the declaration does not hold, an index that no element of
/// the name has and an element that takes no keyboard focus ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
#[test]
fn the_focus_command_focuses_a_named_element_of_the_workbench() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(false));
    assert_eq!(
        answer(&shell, cx, "core.settings.open", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.focus.set",
            json!({"name": "core.settings-tab.find"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        focus(&shell, cx, &record, 20),
        json!({"name": "core.settings-tab.find", "index": 0, "surface": null})
    );
    let refusals = [
        (
            json!({"name": "core.nothing"}),
            "unknown element core.nothing",
        ),
        (
            json!({"name": "core.settings-tab.find", "index": 1}),
            "element core.settings-tab.find has no element at index 1",
        ),
        // The row of the title bar is a group, which takes no keyboard focus; the bell core.chrome.notices is a button of the title
        // bar (docs/spec/notifications.md#bell), which takes it.
        (
            json!({"name": "core.chrome.bar"}),
            "element core.chrome.bar at index 0 takes no keyboard focus",
        ),
    ];
    for (params, refusal) in refusals {
        assert_eq!(
            answer(&shell, cx, "core.focus.set", params.clone()),
            Err(refusal.to_string()),
            "{params}"
        );
    }
    assert_eq!(
        focus(&shell, cx, &record, 21),
        json!({"name": "core.settings-tab.find", "index": 0, "surface": null}),
        "a refusal keeps the focus"
    );
}
