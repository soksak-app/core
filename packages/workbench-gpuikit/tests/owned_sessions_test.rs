//! The owned sessions of a window ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)): the view of a surface opens a
//! session of a plugin that declares `sessions` and acts on it with the commands of the owned sessions, which the window sends to the
//! sidecar of the plugin as the owned session messages
//! ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)); the status `core.sessions` lists the
//! open sessions, and the surface events of the owner change them.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    owned_sessions::session_plugins,
    registry::Changed,
    shell::{Model, Shell},
};

/// SIDECAR is the persistent sidecar of the plugin term, which declares sessions.
const SIDECAR: &str = "@scope/term-sidecar";

/// Host is the host of a test: each call of the window but `log` in order, the events that the window wrote through `log`, and the
/// view source generation of each surface on which the host mounted a view.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    events: Vec<Value>,
    views: Value,
    /// opened is the session id that the sidecar answers to an open, ses-1 when empty.
    opened: String,
}

type Shared = Arc<Mutex<Host>>;

/// answer answers the host call name with argument for host. The plugin state and the role status are those of a host without
/// plugins and roles; the sidecar answers
/// each owned session message with the reply body of its operation, and a read with a screen of one row.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().expect("the host");
    if name == "log" {
        let events = argument["request"]["events"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        host.events.extend(events);
        return Ok(Value::Null);
    }
    host.calls.push((name.to_string(), argument.clone()));
    let body = &argument["body"];
    let session = body["session"].clone();
    if let Some(answer) = plugin_state::answer(name) {
        return Ok(answer);
    }
    if roles::is_read(name, &argument) {
        return Ok(roles::status());
    }
    match name {
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "workspace" if argument["kind"] == "snapshot" => {
            Ok(json!({"projects": [], "common": {}, "pluginData": {}}))
        }
        "viewSourceOrigins" => Ok(json!({"floor": 0, "views": host.views})),
        "sidecarSend" | "viewSidecarSend" => match body["operation"].as_str() {
            Some("open") => {
                let id = if host.opened.is_empty() {
                    "ses-1"
                } else {
                    host.opened.as_str()
                };
                Ok(json!({"session": id, "creation": session["creation"]}))
            }
            Some("resize") => Ok(json!({"session": session, "size": body["size"]})),
            Some("end") => Ok(json!({"session": session, "ended": true})),
            Some("read") if body.get("from").is_some() => {
                Ok(json!({"from": body["from"], "count": body["count"], "rows": ["old"]}))
            }
            Some("read") => {
                Ok(json!({"from": 4, "rows": ["$ ls"], "cursor": {"row": 0, "column": 4}}))
            }
            _ => Ok(json!({"session": session})),
        },
        _ => Ok(Value::Null),
    }
}

/// open opens a window whose plugin term declares sessions with the sidecar SIDECAR and whose host is host, and draws a frame.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[]).expect("the declared model");
    model.sessions.plugins = [("term".to_string(), vec![SIDECAR.to_string()])].into();
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx)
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

/// call sends the view call command with params of the view of surface, runs the window until it rests and returns the result or the
/// error message of the reply of that call.
fn call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    surface: &str,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let id = host.lock().expect("the host").calls.len() as u64 + 1;
    let call = json!({"surface": surface, "plugin": "owner", "generation": 3, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    redraw(cx);
    redraw(cx);
    let reply = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument.clone())
        .unwrap_or_else(|| panic!("no reply to the view call {id} {command}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// sessions reads the status core.sessions.
fn sessions(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.sessions"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.sessions: {refusal:?}"))
}

/// sent returns the bodies of the owned session messages that the window sent, each with the host call that sent it.
fn sent(host: &Shared) -> Vec<(String, Value)> {
    host.lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(name, _)| name == "sidecarSend" || name == "viewSidecarSend")
        .map(|(name, argument)| {
            let mut body = argument["body"].clone();
            if body["operation"] == "open" {
                body["session"]["creation"] = json!("creation");
            }
            (name.clone(), body)
        })
        .collect()
}

/// SIZE is the size of a card of the tests.
fn size_of() -> Value {
    json!({"width": 640.0, "height": 384.0, "scale": 2.0})
}

#[test]
fn the_sessions_of_the_installed_plugins_are_the_dependencies_that_name_no_plugin() {
    let entries = [
        json!({"id": "term", "package": "@scope/term", "manifest": {"id": "term", "sessions": true,
            "dependencies": {"@scope/term-sidecar": "^1", "@scope/notes": "^1"}}}),
        json!({"id": "notes", "package": "@scope/notes", "manifest": {"id": "notes",
            "dependencies": {"@scope/notes-sidecar": "^1"}}}),
    ];
    assert_eq!(
        session_plugins(&entries),
        [("term".to_string(), vec![SIDECAR.to_string()])].into()
    );
}

/// The view of the owner opens a session through its view source, which the window starts to listen to, and the commands of the owner
/// act on it with one message each, a send with a paste and the declared steer input, a sendnow with a paste and the declared sendNow
/// input; the end removes it from the status.
#[test]
fn the_owner_opens_a_session_and_acts_on_it_through_the_sidecar() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").views = json!({"tab-owner": 3});
    let (shell, cx) = open(&mut app, host.clone());
    assert_eq!(sessions(&shell, cx), json!([]));
    let opened = call(
        &shell,
        cx,
        &host,
        "tab-owner",
        "core.session.open",
        json!({"plugin": "term", "params": {"program": "cat"}, "size": size_of(),
            "input": {"steer": "\r", "sendNow": "\u{18}\u{13}"}}),
    );
    assert_eq!(opened, Ok(json!({"session": "ses-1"})));
    assert_eq!(
        sessions(&shell, cx),
        json!([{"input": {"steer": "\r", "sendNow": "\u{18}\u{13}"}, "owner": "tab-owner", "params": {"program": "cat"},
            "plugin": "term", "program": null, "session": "ses-1", "shownBy": null}])
    );
    let owner =
        |command: &str, params: Value| call(&shell, cx, &host, "tab-owner", command, params);
    let mut owner = owner;
    assert_eq!(
        owner(
            "core.session.input",
            json!({"session": "ses-1", "text": "ls\r"})
        ),
        Ok(json!({}))
    );
    assert_eq!(
        owner(
            "core.session.send",
            json!({"session": "ses-1", "text": "make"})
        ),
        Ok(json!({}))
    );
    assert_eq!(
        owner(
            "core.session.sendnow",
            json!({"session": "ses-1", "text": "stop"})
        ),
        Ok(json!({}))
    );
    assert_eq!(
        owner("core.session.read", json!({"session": "ses-1"})),
        Ok(json!({"from": 4, "rows": ["$ ls"], "cursor": {"row": 0, "column": 4}}))
    );
    assert_eq!(
        owner(
            "core.session.read",
            json!({"session": "ses-1", "from": 0, "count": 2})
        ),
        Ok(json!({"from": 0, "count": 2, "rows": ["old"]}))
    );
    assert_eq!(
        owner(
            "core.session.resize",
            json!({"session": "ses-1", "size": {"width": 320, "height": 200, "scale": 1}})
        ),
        Ok(json!({"session": "ses-1", "size": {"width": 320.0, "height": 200.0, "scale": 1.0}}))
    );
    assert_eq!(
        owner("core.session.end", json!({"session": "ses-1"})),
        Ok(Value::Null)
    );
    assert_eq!(sessions(&shell, cx), json!([]));
    let listens: Vec<Value> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(name, _)| name == "sidecarListen")
        .map(|(_, argument)| argument.clone())
        .collect();
    assert_eq!(
        listens,
        [json!({"sidecar": SIDECAR, "id": "tab-owner", "on": true})]
    );
    let view = |body: Value| ("viewSidecarSend".to_string(), body);
    assert_eq!(
        sent(&host),
        [
            view(
                json!({"operation": "open", "session": {"creation": "creation"}, "plugin": "term",
                "size": size_of(), "params": {"program": "cat"}, "input": {"steer": "\r", "sendNow": "\u{18}\u{13}"}})
            ),
            view(json!({"operation": "input", "session": "ses-1", "text": "ls\r"})),
            view(json!({"operation": "paste", "session": "ses-1", "text": "make"})),
            view(json!({"operation": "input", "session": "ses-1", "text": "\r"})),
            view(json!({"operation": "paste", "session": "ses-1", "text": "stop"})),
            view(json!({"operation": "input", "session": "ses-1", "text": "\u{18}\u{13}"})),
            view(json!({"operation": "read", "session": "ses-1"})),
            view(json!({"operation": "read", "session": "ses-1", "from": 0, "count": 2})),
            view(
                json!({"operation": "resize", "session": "ses-1", "size": {"width": 320.0, "height": 200.0, "scale": 1.0}})
            ),
            view(json!({"operation": "end", "session": "ses-1"})),
        ]
    );
    let events: Vec<Value> = host
        .lock()
        .expect("the host")
        .events
        .iter()
        .filter(|event| {
            event["event"]
                .as_str()
                .is_some_and(|name| name.starts_with("workbench.session."))
        })
        .map(|event| json!({"event": event["event"], "fields": event["fields"]}))
        .collect();
    assert_eq!(
        events,
        [
            json!({"event": "workbench.session.open", "fields": {"session": "ses-1", "plugin": "term",
                "owner": "tab-owner", "size": size_of()}}),
            json!({"event": "workbench.session.end", "fields": {"session": "ses-1", "reason": "ended"}}),
        ]
    );
}

/// An owner without a mounted view sends its messages through the window; a deferred session starts once, through its owner.
#[test]
fn a_deferred_session_starts_once_through_its_owner() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").views = json!({});
    let (shell, cx) = open(&mut app, host.clone());
    let env = json!([{"name": "TOKEN", "value": "secret"}]);
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "service/main/term",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "env": env, "deferred": true})
        ),
        Ok(json!({"session": "ses-1"}))
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "tab-other",
            "core.session.start",
            json!({"session": "ses-1"})
        ),
        Err("surface tab-other does not own session ses-1".to_string())
    );
    let mut start = || {
        call(
            &shell,
            cx,
            &host,
            "service/main/term",
            "core.session.start",
            json!({"session": "ses-1"}),
        )
    };
    assert_eq!(start(), Ok(json!({"session": "ses-1"})));
    assert_eq!(start(), Err("session already started".to_string()));
    let window = |body: Value| ("sidecarSend".to_string(), body);
    assert_eq!(
        sent(&host),
        [
            window(
                json!({"operation": "open", "session": {"creation": "creation"}, "plugin": "term",
                "size": size_of(), "params": null, "env": env, "deferred": true})
            ),
            window(json!({"operation": "start", "session": "ses-1"})),
        ]
    );
}

/// Each refusal of [owned sessions](../../../docs/spec/plugins.md#owned-sessions) comes before any message to the sidecar.
#[test]
fn a_refused_session_command_sends_nothing() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").views = json!({});
    let (shell, cx) = open(&mut app, host.clone());
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of()})
        ),
        Ok(json!({"session": "ses-1"}))
    );
    let before = sent(&host).len();
    for (surface, command, params, refusal) in [
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "notes", "size": size_of()}),
            "plugin notes declares no sessions",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": {"width": 0, "height": 1, "scale": 1}}),
            "size width, height and scale must be positive numbers",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "env": [{"name": "A=B", "value": "x"}]}),
            "core.session.open env[0] name must be a non-empty text without = or NUL",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "env": [{"name": "A", "value": "x"}, {"name": "A", "value": "y"}]}),
            "core.session.open env A is given twice",
        ),
        (
            "tab-owner",
            "core.session.start",
            json!({"session": "ses-1"}),
            "session is not deferred",
        ),
        (
            "tab-owner",
            "core.session.end",
            json!({"session": "ses-9"}),
            "session ses-9 is not open",
        ),
        (
            "tab-other",
            "core.session.end",
            json!({"session": "ses-1"}),
            "surface tab-other does not own session ses-1",
        ),
        (
            "tab-other",
            "core.session.resize",
            json!({"session": "ses-1", "size": size_of()}),
            "surface tab-other does not own session ses-1",
        ),
        (
            "tab-other",
            "core.session.read",
            json!({"session": "ses-1"}),
            "session ses-1 is owned by tab-owner",
        ),
        (
            "tab-owner",
            "core.session.send",
            json!({"session": "ses-1", "text": "a\nb"}),
            "core.session.send text must not contain CR or LF",
        ),
        (
            "tab-owner",
            "core.session.sendnow",
            json!({"session": "ses-1", "text": "stop"}),
            "session ses-1 declares no sendNow input",
        ),
        (
            "tab-other",
            "core.session.sendnow",
            json!({"session": "ses-1", "text": "stop"}),
            "session ses-1 is owned by tab-owner",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "input": {}}),
            "core.session.open input must be {steer, sendNow?} with non-empty texts",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "input": {"steer": ""}}),
            "core.session.open input must be {steer, sendNow?} with non-empty texts",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "input": {"steer": "\r", "sendNow": ""}}),
            "core.session.open input must be {steer, sendNow?} with non-empty texts",
        ),
        (
            "tab-owner",
            "core.session.open",
            json!({"plugin": "term", "size": size_of(), "input": {"steer": "\r", "queue": "\t"}}),
            "core.session.open input must be {steer, sendNow?} with non-empty texts",
        ),
        (
            "tab-owner",
            "core.session.read",
            json!({"session": "ses-1", "from": 2}),
            "core.session.read from and count are required together",
        ),
        (
            "tab-owner",
            "core.session.read",
            json!({"session": "ses-1", "from": 0, "count": 201}),
            "core.session.read count must be an integer from 1 to 200",
        ),
    ] {
        assert_eq!(
            call(&shell, cx, &host, surface, command, params),
            Err(refusal.to_string()),
            "{command}"
        );
    }
    assert_eq!(sent(&host).len(), before);
}

/// The surface events of the owner change its sessions: `session.program` sets the program of the session and `session.ended` ends
/// it, and an event of a session that is not open shows its error.
#[test]
fn the_events_of_the_owner_change_its_sessions() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").views = json!({});
    let (shell, cx) = open(&mut app, host.clone());
    call(
        &shell,
        cx,
        &host,
        "tab-owner",
        "core.session.open",
        json!({"plugin": "term", "size": size_of()}),
    )
    .expect("the open");
    let event = |body: Value| json!({"sidecar": SIDECAR, "surface": "tab-owner", "body": body});
    let mut deliver = |body: Value| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.sidecar_message(&event(body), cx)));
        redraw(cx);
    };
    deliver(json!({"event": "session.program", "session": "ses-1", "state": "working"}));
    deliver(json!({"event": "session.ended", "session": "ses-1", "reason": "ended"}));
    deliver(json!({"event": "session.ended", "session": "ses-1", "reason": "ended"}));
    assert_eq!(sessions(&shell, cx), json!([]));
    let failures: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    });
    assert_eq!(
        failures,
        ["core.session.ended ses-1: session ses-1 is not open"]
    );
    let published: Vec<Value> = host
        .lock()
        .expect("the host")
        .events
        .iter()
        .filter(|event| {
            event["event"] == "workbench.session.program"
                || event["event"] == "workbench.session.end"
        })
        .map(|event| event["fields"].clone())
        .collect();
    assert_eq!(
        published,
        [
            json!({"session": "ses-1", "state": "working"}),
            json!({"session": "ses-1", "reason": "ended"}),
        ]
    );
}

/// The shared values of core.sessions (`docs/spec/cases/status-values.json`) in the fixtures that its scenarios name: one-card is a
/// window whose one card shows tab-a of term, and session-open-unshown is one in which tab-owner has opened the session s-1 of term
/// and no tab shows it. A value is compared as JSON, since the case records the text of the mygo fixture and the order of its members
/// is no part of the answer. The page and the workbench of the mygo host run the same cases.
// contract: status.values.sessions-recorded-in-the-fixtures
#[test]
fn the_recorded_values_of_core_sessions_are_the_values_the_window_answers() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/status-values.json"
    ))
    .expect("the shared status value cases");
    let file: Value = serde_json::from_str(&text).expect("the cases are JSON");
    let cases: Vec<&Value> = file["cases"]
        .as_array()
        .expect("the cases")
        .iter()
        .filter(|kase| kase["status"] == "core.sessions")
        .collect();
    assert!(
        !cases.is_empty(),
        "the cases hold no value of core.sessions"
    );
    for kase in cases {
        let name = kase["name"].as_str().expect("a name");
        let expected: Value =
            serde_json::from_str(kase["value"].as_str().expect("a value")).expect("a JSON value");
        let mut app = TestAppContext::single();
        let host = Shared::default();
        {
            let mut host = host.lock().expect("the host");
            host.views = json!({"tab-owner": 3});
            host.opened = "s-1".into();
        }
        let (shell, cx) = open(&mut app, host.clone());
        match kase["scenario"].as_str() {
            Some("one-card") => {}
            Some("session-open-unshown") => {
                let opened = call(
                    &shell,
                    cx,
                    &host,
                    "tab-owner",
                    "core.session.open",
                    json!({"plugin": "term", "params": {}, "size": size_of()}),
                );
                assert_eq!(opened, Ok(json!({"session": "s-1"})), "{name}");
            }
            other => panic!(
                "the case {name} names the fixture {other:?}, which this test does not build"
            ),
        }
        assert_eq!(sessions(&shell, cx), expected, "{name}");
    }
}
