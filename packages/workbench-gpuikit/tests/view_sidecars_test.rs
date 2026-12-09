//! The sidecar, session screen and file watch calls of the views of the gpuikit workbench
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): `runtime.sidecar.send` sends to a sidecar that the plugin
//! of the view declares through `viewSidecarSend`, `runtime.sidecar.on` routes the messages of a session to the view with
//! `viewSidecarRoute`, `runtime.sidecar.onFailure` passes the event `sidecar-failure` of the session to the view as `sidecar.failure`,
//! `runtime.session.watch` and `runtime.session.unwatch` register the screen notifications of an owned session at its sidecar and
//! pass each `session.screen` to the view ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)), and `runtime.files.watch`
//! and `runtime.files.unwatch` pass the file watches of the view to the host
//! ([file watches](../../../docs/spec/native-surfaces.md#file-watches)), as the page and the mygo workbench answer them
//! (packages/plugin-api/view-answer.js, packages/workbench-mygo/src/view_calls.go).

#[path = "support/plugin_state.rs"]
mod plugin_state;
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
    owned_sessions::{OwnedSession, SessionInput},
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// SIDECAR is the sidecar that the plugin notes declares: a dependency that names no package of a loaded plugin.
const SIDECAR: &str = "notes-host";

/// tab returns the stored tab id of notes.
fn tab(id: &str) -> Value {
    json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": "/work"}})
}

/// session returns the open session id of notes whose owner is owner.
fn session(id: &str, owner: &str) -> OwnedSession {
    OwnedSession {
        session: id.into(),
        plugin: "notes".into(),
        sidecar: SIDECAR.into(),
        owner: owner.into(),
        program: None,
        params: Value::Null,
        input: SessionInput::default(),
        deferred: false,
        started: true,
    }
}

/// model returns the window main that shows the project p, whose card a holds the tabs a1 and b1 of notes, a plugin that declares
/// the sidecar notes-host; the session s1 of a1 and the session s2 of b1 are open.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = vec![json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "dependencies": {SIDECAR: "^1.0.0"}, "sessions": true,
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
    })];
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
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1"), tab("b1")]}}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model.sessions.open = vec![session("s1", "a1"), session("s2", "b1")];
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws frames
/// until its calls have run. The sidecar answers a watch request with the session and the value of enabled, and the host answers a
/// file watch with the watch 7.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "viewSourceOrigins" => Ok(json!({"views": {"a1": 2}})),
            "viewSidecarSend" if argument["body"]["operation"] == "watch" => Ok(
                json!({"session": argument["body"]["session"], "watching": argument["body"]["enabled"]}),
            ),
            "viewSidecarSend" => Ok(json!({"sent": argument["body"]})),
            "filesWatch" => Ok(json!({"watch": 7})),
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let model = model();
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

/// view_call sends the view call command with params from the view of a1 of generation 2 with the id id and returns the result or the
/// error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": id, "command": command, "params": params});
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

/// calls returns the argument of each host call name in their order.
fn calls(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(called, _)| called == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// events returns `(surface, generation, data)` of each view event event that the window sent through `viewEvent`, in their order.
fn events(record: &Record, event: &str) -> Vec<Value> {
    calls(record, "viewEvent")
        .into_iter()
        .filter(|argument| argument["event"] == event)
        .map(|argument| {
            json!([
                argument["surface"],
                argument["generation"],
                argument["data"]
            ])
        })
        .collect()
}

/// message delivers the event `sidecar-message` of the sidecar with the surface event body of surface.
fn message(shell: &Entity<Shell>, cx: &mut VisualTestContext, surface: &str, body: Value) {
    let payload = json!({"sidecar": SIDECAR, "surface": surface, "body": body});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.sidecar_message(&payload, cx)));
    settle(cx);
}

/// failure delivers the event `sidecar-failure` of the sidecar for surface with reason.
fn failure(shell: &Entity<Shell>, cx: &mut VisualTestContext, surface: &str, reason: &str) {
    let payload = json!({"sidecar": SIDECAR, "surface": surface, "reason": reason});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.sidecar_failure(&payload, cx)));
    settle(cx);
}

#[test]
fn a_view_sends_to_its_declared_sidecar_for_its_own_surface() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let send = "runtime.sidecar.send";
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            send,
            json!({"sidecar": SIDECAR, "id": "a1", "body": {"x": 1}})
        ),
        Ok(json!({"sent": {"x": 1}}))
    );
    assert_eq!(
        calls(&record, "viewSidecarSend"),
        vec![
            json!({"source": "a1", "generation": 2, "sidecar": SIDECAR, "surface": "a1", "body": {"x": 1}, "cids": []})
        ]
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            2,
            send,
            json!({"sidecar": SIDECAR, "id": "a1", "body": {}, "cids": ["c1"], "grant": "notes.folder"})
        ),
        Ok(json!({"sent": {}}))
    );
    assert_eq!(
        calls(&record, "viewSidecarSend")[1],
        json!({"source": "a1", "generation": 2, "sidecar": SIDECAR, "surface": "a1", "body": {}, "cids": ["c1"], "grant": "notes.folder"})
    );
    let refused = [
        (
            json!({"sidecar": "other", "id": "a1"}),
            "surface a1 cannot send to sidecar other",
        ),
        (
            json!({"sidecar": SIDECAR, "id": "b1"}),
            "surface a1 cannot send to sidecar surface b1",
        ),
        (
            json!({"sidecar": "", "id": "a1"}),
            "view call runtime.sidecar.send requires a non-empty sidecar",
        ),
        (
            json!({"sidecar": SIDECAR, "id": "a1", "grant": ""}),
            "view call runtime.sidecar.send grant must be a non-empty setting key",
        ),
        (
            json!("text"),
            "view call runtime.sidecar.send requires an object",
        ),
    ];
    for (id, (params, refusal)) in (3..).zip(refused) {
        assert_eq!(
            view_call(&shell, cx, &record, id, send, params),
            Err(refusal.to_string())
        );
    }
    assert_eq!(
        calls(&record, "viewSidecarSend").len(),
        2,
        "a refused send sends nothing"
    );
}

#[test]
fn a_view_routes_the_messages_and_follows_the_failures_of_a_session() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let on = json!({"id": "a1", "sidecar": SIDECAR});
    assert_eq!(
        view_call(&shell, cx, &record, 1, "runtime.sidecar.on", on.clone()),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &record, 2, "runtime.sidecar.on", on),
        Ok(Value::Null)
    );
    assert_eq!(
        calls(&record, "viewSidecarRoute"),
        vec![json!({"surface": "a1", "generation": 2, "sidecar": SIDECAR, "id": "a1", "on": true})],
        "a second subscription registers nothing"
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            3,
            "runtime.sidecar.on",
            json!({"id": "a1", "sidecar": "other"})
        ),
        Err("view call runtime.sidecar.on: notes declares no sidecar other".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            4,
            "runtime.sidecar.onFailure",
            json!({"id": ""})
        ),
        Err("view call runtime.sidecar.onFailure requires a non-empty id".to_string())
    );
    // A failure of a session that no view follows shows as an error of the window.
    failure(&shell, cx, "a1", "restart limit");
    assert_eq!(events(&record, "sidecar.failure"), Vec::<Value>::new());
    let shown = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| failure.text.clone())
                .collect::<Vec<_>>()
        })
    };
    assert!(
        shown(cx).contains(&format!(
            "sidecar {SIDECAR} failed for surface a1: restart limit"
        )),
        "{:?}",
        shown(cx)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            5,
            "runtime.sidecar.onFailure",
            json!({"id": "a1", "sidecar": SIDECAR})
        ),
        Ok(Value::Null)
    );
    failure(&shell, cx, "a1", "output closed: exit status 3");
    assert_eq!(
        events(&record, "sidecar.failure"),
        vec![json!(["a1", 2, {"id": "a1", "reason": "output closed: exit status 3"}])]
    );
    // The end of the view document ends its follow, so the next failure shows again.
    let ended = json!({"surface": "a1", "generation": 2});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    settle(cx);
    failure(&shell, cx, "a1", "restart limit");
    assert_eq!(events(&record, "sidecar.failure").len(), 1);
}

#[test]
fn a_view_watches_the_screen_of_the_session_that_it_owns() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let watches = |record: &Record| {
        calls(record, "viewSidecarSend")
            .into_iter()
            .map(|argument| argument["body"].clone())
            .collect::<Vec<_>>()
    };
    let refused = [
        (
            json!({"session": ""}),
            "view call runtime.session.watch requires a non-empty session",
        ),
        (json!({"session": "s9"}), "session s9 is not open"),
        (json!({"session": "s2"}), "session s2 is owned by b1"),
    ];
    for (id, (params, refusal)) in (1..).zip(refused) {
        assert_eq!(
            view_call(&shell, cx, &record, id, "runtime.session.watch", params),
            Err(refusal.to_string())
        );
    }
    assert_eq!(
        watches(&record),
        Vec::<Value>::new(),
        "a refused watch sends no request"
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            4,
            "runtime.session.watch",
            json!({"session": "s1"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            5,
            "runtime.session.watch",
            json!({"session": "s1"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        watches(&record),
        vec![json!({"operation": "watch", "session": "s1", "enabled": true})],
        "a second watch sends no request"
    );
    message(
        &shell,
        cx,
        "a1",
        json!({"event": "session.screen", "session": "s1"}),
    );
    assert_eq!(
        events(&record, "session.screen"),
        vec![json!(["a1", 2, {"session": "s1"}])]
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            6,
            "runtime.session.unwatch",
            json!({"session": "s1"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        watches(&record)[1],
        json!({"operation": "watch", "session": "s1", "enabled": false})
    );
    message(
        &shell,
        cx,
        "a1",
        json!({"event": "session.screen", "session": "s1"}),
    );
    assert_eq!(
        events(&record, "session.screen").len(),
        1,
        "an ended watch delivers nothing"
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            7,
            "runtime.session.unwatch",
            json!({"session": "s1"})
        ),
        Ok(Value::Null),
        "an unwatch of a session that the view does not watch changes nothing"
    );
    assert_eq!(watches(&record).len(), 2);
}

/// After the connection notice `{event: "connection", connected: true}` of the sidecar to an owner surface, the window sends the
/// watch request with enabled true again for each session of that owner that a view watches, because the new connection holds no
/// registration; a notice of a failed connection and a notice to an owner whose sessions no view watches send nothing
/// ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)).
#[test]
fn a_reconnection_registers_the_watched_screens_again() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let watches = |record: &Record| {
        calls(record, "viewSidecarSend")
            .into_iter()
            .map(|argument| (argument["surface"].clone(), argument["body"].clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "runtime.session.watch",
            json!({"session": "s1"})
        ),
        Ok(Value::Null)
    );
    let watch = (
        json!("a1"),
        json!({"operation": "watch", "session": "s1", "enabled": true}),
    );
    assert_eq!(watches(&record), vec![watch.clone()]);
    message(
        &shell,
        cx,
        "a1",
        json!({"event": "connection", "connected": false, "reason": "restart limit"}),
    );
    message(
        &shell,
        cx,
        "b1",
        json!({"event": "connection", "connected": true}),
    );
    assert_eq!(
        watches(&record),
        vec![watch.clone()],
        "a failed connection and an owner without watches send nothing"
    );
    message(
        &shell,
        cx,
        "a1",
        json!({"event": "connection", "connected": true}),
    );
    assert_eq!(watches(&record), vec![watch.clone(), watch]);
    message(
        &shell,
        cx,
        "a1",
        json!({"event": "session.screen", "session": "s1"}),
    );
    assert_eq!(
        events(&record, "session.screen"),
        vec![json!(["a1", 2, {"session": "s1"}])],
        "the watch stands after the reconnection"
    );
}

#[test]
fn a_view_watches_files_through_the_host() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "runtime.files.watch",
            json!({"paths": ["/work/a"]})
        ),
        Ok(json!({"watch": 7}))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            2,
            "runtime.files.unwatch",
            json!({"watch": 7})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        calls(&record, "filesWatch"),
        vec![json!({"surface": "a1", "generation": 2, "paths": ["/work/a"], "recursive": false})]
    );
    assert_eq!(
        calls(&record, "filesUnwatch"),
        vec![json!({"surface": "a1", "generation": 2, "watch": 7})]
    );
    let refused = [
        (
            "runtime.files.watch",
            json!({"paths": []}),
            "view call runtime.files.watch requires paths as a non-empty array of texts",
        ),
        (
            "runtime.files.watch",
            json!({"paths": ["/work/a"], "recursive": 1}),
            "view call runtime.files.watch requires recursive as a boolean",
        ),
        (
            "runtime.files.unwatch",
            json!({"watch": 0}),
            "view call runtime.files.unwatch requires watch as a positive integer",
        ),
    ];
    for (id, (command, params, refusal)) in (3..).zip(refused) {
        assert_eq!(
            view_call(&shell, cx, &record, id, command, params),
            Err(refusal.to_string())
        );
    }
}
