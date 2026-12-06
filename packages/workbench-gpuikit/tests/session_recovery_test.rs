//! The recovery of the owned sessions at the start of a window ([owned sessions](../../../docs/spec/persistent-services.md#owned-sessions)):
//! the sessions that a persistent sidecar holds are adopted when their owner is a surface of the window, the sessions of the services
//! of other windows are left to them, every other session ends with its reason, and the retain snapshot of every layout follows.

#[path = "support/plugin_state.rs"]
mod plugin_state;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{TestAppContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// SIDECAR is the persistent sidecar of the plugins term and relay, which declare sessions.
const SIDECAR: &str = "@scope/term-sidecar";

/// entry returns an entry of a `sidecarSessions` answer: the session session of the plugin plugin owned by surface, with the program
/// state idle, the params `{program: "cat"}` and a deferred session that has not started.
fn entry(session: &str, surface: &str, plugin: &str) -> Value {
    json!({"session": session, "surface": surface, "root": "/projects/p", "creation": format!("c-{session}"),
        "size": {"width": 640.0, "height": 384.0, "scale": 2.0}, "plugin": plugin, "program": "idle",
        "params": {"program": "cat"}, "deferred": true, "started": false})
}

/// listing returns the sessions that the sidecar holds: one of a tab of the layout, one of the service of relay in this window, one
/// of the service of relay in the window other, one of a tab that no layout holds, one of a plugin that is not installed and one of
/// a tab overlay.
fn listing() -> Value {
    json!({"sessions": [
        entry("ses-tab", "a1", "term"),
        entry("ses-service", "service/main/relay", "relay"),
        entry("ses-other", "service/other/relay", "relay"),
        entry("ses-gone", "a9", "term"),
        entry("ses-plugin", "a1", "removed"),
        entry("ses-overlay", "overlay/a1/lens.gui", "term"),
    ]})
}

/// model returns the window main whose plugins term and relay declare sessions of SIDECAR, relay with a service, and whose workspace
/// holds the project p with the tab a1 of term in its space s1 and the tab c1 of term in its space s2.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let relay = json!({"id": "relay", "name": "Relay", "service": {"page": "service.html"}});
    let mut model = Model::declared("main", &environment, &[relay]).expect("the declared model");
    model.sessions.plugins = [
        ("relay".to_string(), vec![SIDECAR.to_string()]),
        ("term".to_string(), vec![SIDECAR.to_string()]),
    ]
    .into();
    let card = |card: &str, tab: &str| json!({"card": card, "data": {"activeId": tab, "tabs": [{"id": tab, "plugin": "term", "title": tab}]}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": "s1", "spaces": [
            {"id": "s1", "title": "s1", "layout": {"state": {"root": card("a", "a1")}, "leader": "a", "lastCard": 1}},
            {"id": "s2", "title": "s2", "layout": {"state": {"root": card("c", "c1")}, "leader": "c", "lastCard": 1}},
        ]}),
    }];
    model
}

/// A session of a tab of a layout and of the service of this window is adopted with its program state, params and flags; the service
/// of another window keeps its session; a session of a tab that no layout holds and of a tab overlay ends with owner-absent and a
/// session of a plugin that is not installed with plugin-absent; a second listing adopts nothing twice.
// contract: service.keeps-its-sessions
#[test]
fn a_listing_adopts_the_sessions_of_the_surfaces_of_the_window_and_ends_the_others() {
    let mut model = model();
    assert_eq!(model.session_sidecars(), [SIDECAR]);
    assert_eq!(model.adopt_sessions(SIDECAR, &listing()), Ok(()));
    let adopted: Vec<(String, String, Option<String>, bool, bool)> = model
        .sessions
        .open
        .iter()
        .map(|open| {
            (
                open.session.clone(),
                open.owner.clone(),
                open.program.clone(),
                open.deferred,
                open.started,
            )
        })
        .collect();
    let idle = Some("idle".to_string());
    assert_eq!(
        adopted,
        [
            ("ses-tab".into(), "a1".into(), idle.clone(), true, false),
            (
                "ses-service".into(),
                "service/main/relay".into(),
                idle,
                true,
                false
            ),
        ]
    );
    assert_eq!(model.sessions.open[1].plugin, "relay");
    assert_eq!(model.sessions.open[1].params, json!({"program": "cat"}));
    assert_eq!(
        model.sessions.recovery.listens,
        [
            (SIDECAR.to_string(), "a1".to_string()),
            (SIDECAR.to_string(), "service/main/relay".to_string()),
        ]
    );
    let ends: Vec<(String, Value, String)> = model
        .sessions
        .recovery
        .ends
        .iter()
        .map(|(end, reason)| (end.owner.clone(), end.bodies[0].0.clone(), reason.clone()))
        .collect();
    assert_eq!(
        ends,
        [
            (
                "a9".into(),
                json!({"operation": "end", "session": "ses-gone"}),
                "owner-absent".into()
            ),
            (
                "a1".into(),
                json!({"operation": "end", "session": "ses-plugin"}),
                "plugin-absent".into()
            ),
            (
                "overlay/a1/lens.gui".into(),
                json!({"operation": "end", "session": "ses-overlay"}),
                "owner-absent".into()
            ),
        ]
    );
    assert_eq!(model.adopt_sessions(SIDECAR, &listing()), Ok(()));
    assert_eq!(
        model.sessions.open.len(),
        2,
        "a listing adopts a session once"
    );
    assert_eq!(
        model.adopt_sessions(SIDECAR, &json!({"x": 1})),
        Err(format!(
            "sidecarSessions {SIDECAR} answered {{\"x\":1}}, not {{sessions}}"
        ))
    );
    assert_eq!(
        model.retained_surfaces(),
        Ok(vec![
            json!({"surface": "a1", "root": "/projects/p", "plugin": "term"}),
            json!({"surface": "c1", "root": "/projects/p", "plugin": "term"}),
        ]),
        "the retain snapshot holds the tabs of every space"
    );
}

/// Host is the host of a test: each call of the window but `log` in order and the events that the window wrote through `log`. Its
/// workspace snapshot holds the project p of model.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    events: Vec<Value>,
}

/// The window reads the sessions of each sidecar after the workspace snapshot, starts to receive the messages of the owners of the
/// adopted sessions, ends the sessions that it did not adopt with `workbench.session.end` and their reasons, and then sends the
/// retain snapshot; `core.sessions` lists the adopted sessions.
#[test]
fn the_window_adopts_the_sessions_at_its_start_and_then_retains() {
    let host: Arc<Mutex<Host>> = Arc::default();
    let shared = host.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        let mut host = shared.lock().expect("the host");
        if name == "log" {
            let events = argument["request"]["events"].as_array().cloned();
            // default: a batch without events adds none.
            host.events.extend(events.unwrap_or_default());
            return Ok(Value::Null);
        }
        host.calls.push((name.to_string(), argument.clone()));
        if let Some(answer) = plugin_state::answer(name) {
            return Ok(answer);
        }
        match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "workspace" if argument["kind"] == "snapshot" => {
                let mut stored = model().projects[0].record.clone();
                for (key, value) in [
                    ("id", json!("p")),
                    ("title", json!("p")),
                    ("root", json!("/projects/p")),
                    ("settings", json!({})),
                ] {
                    stored[key] = value;
                }
                Ok(json!({"projects": [stored], "common": {}, "pluginData": {}}))
            }
            "sidecarSessions" => Ok(listing()),
            "viewSourceOrigins" => Ok(json!({"floor": 0, "views": {}})),
            "sidecarSend" => Ok(json!({"session": argument["body"]["session"], "ended": true})),
            "sidecarsRetain" => Ok(json!({"closed": 0})),
            _ => Ok(Value::Null),
        }
    });
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let model = model();
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.read_workspace(cx);
            shell.recover_sessions(cx);
        })
    });
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
    let made: Vec<(String, Value)> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(name, _)| {
            matches!(
                name.as_str(),
                "sidecarSessions" | "sidecarListen" | "sidecarSend" | "sidecarsRetain"
            )
        })
        .map(|(name, argument)| {
            let shown = match name.as_str() {
                "sidecarSend" => json!({"surface": argument["surface"], "body": argument["body"]}),
                _ => argument.clone(),
            };
            (name.clone(), shown)
        })
        .collect();
    let end = |surface: &str, session: &str| {
        (
            "sidecarSend".to_string(),
            json!({"surface": surface, "body": {"operation": "end", "session": session}}),
        )
    };
    let listen = |owner: &str| {
        (
            "sidecarListen".to_string(),
            json!({"sidecar": SIDECAR, "id": owner, "on": true}),
        )
    };
    assert_eq!(
        made,
        [
            ("sidecarSessions".to_string(), json!({"sidecar": SIDECAR})),
            listen("a1"),
            listen("service/main/relay"),
            end("a9", "ses-gone"),
            end("a1", "ses-plugin"),
            end("overlay/a1/lens.gui", "ses-overlay"),
            (
                "sidecarsRetain".to_string(),
                json!({"surfaces": [
                    {"surface": "a1", "root": "/projects/p", "plugin": "term"},
                    {"surface": "c1", "root": "/projects/p", "plugin": "term"},
                ]})
            ),
        ]
    );
    let ended: Vec<Value> = host
        .lock()
        .expect("the host")
        .events
        .iter()
        .filter(|event| event["event"] == "workbench.session.end")
        .map(|event| event["fields"].clone())
        .collect();
    assert_eq!(
        ended,
        [
            json!({"session": "ses-gone", "reason": "owner-absent"}),
            json!({"session": "ses-plugin", "reason": "plugin-absent"}),
            json!({"session": "ses-overlay", "reason": "owner-absent"}),
        ]
    );
    let changed: Changed = Rc::new(|_, _| {});
    let status = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.sessions"}), &changed)
            })
        })
        .unwrap_or_else(|refusal| panic!("the status core.sessions: {refusal:?}"));
    let listed: Vec<&Value> = status
        .as_array()
        .expect("the sessions")
        .iter()
        .map(|session| &session["session"])
        .collect();
    assert_eq!(listed, [&json!("ses-tab"), &json!("ses-service")]);
}
