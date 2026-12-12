//! The recovery of the owned sessions at the start of a window ([owned sessions](../../../docs/spec/persistent-services.md#owned-sessions)):
//! the sessions that a persistent sidecar holds are adopted when their owner is a surface of the window, the sessions of the services
//! of other windows are left to them, every other session ends with its reason, and the retain snapshot of every layout follows.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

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
    session_recovery::left_layouts,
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
/// a tab overlay that a1 does not store.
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
/// of another window keeps its session; a session of a tab that no layout holds and of an overlay that a1 does not store ends with
/// owner-absent and a session of a plugin that is not installed with plugin-absent; a second listing adopts nothing twice.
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

/// A tab in the box of a group card is a tab of the layout, as the cards of a room are: its session is adopted, nothing ends, and the
/// retain snapshot lists it, so a reload or a restart keeps the sessions of the members of a room (F2003,
/// [owned sessions](../../../docs/spec/persistent-services.md#owned-sessions)).
// contract: service.keeps-its-sessions
#[test]
fn the_session_of_a_tab_inside_a_group_card_is_adopted() {
    let mut model = model();
    let card = |card: &str, tab: &str| json!({"card": card, "data": {"activeId": tab, "tabs": [{"id": tab, "plugin": "term", "title": tab}]}});
    let root = json!({"cut": "x", "kids": [
        {"share": 0.75, "node": {"box": "g", "data": {"name": "Room", "leader": "a"}, "inner": {"cut": "x", "kids": [
            {"share": 0.5, "node": card("a", "a1")}, {"share": 0.5, "node": card("b", "b1")}]}}},
        {"share": 0.25, "node": card("d", "d1")}]});
    model.projects[0].record = json!({"activeSpaceId": "s1", "spaces": [
        {"id": "s1", "title": "s1", "layout": {"state": {"root": root}, "leader": "g", "lastCard": 1}}]});
    assert_eq!(
        model.adopt_sessions(
            SIDECAR,
            &json!({"sessions": [entry("ses-room", "b1", "term")]})
        ),
        Ok(())
    );
    let adopted: Vec<(String, String)> = model
        .sessions
        .open
        .iter()
        .map(|open| (open.session.clone(), open.owner.clone()))
        .collect();
    assert_eq!(adopted, [("ses-room".to_string(), "b1".to_string())]);
    assert!(
        model.sessions.recovery.ends.is_empty(),
        "the adoption ended a session of a tab inside a group card"
    );
    assert_eq!(
        model.retained_surfaces(),
        Ok(vec![
            json!({"surface": "a1", "root": "/projects/p", "plugin": "term"}),
            json!({"surface": "b1", "root": "/projects/p", "plugin": "term"}),
            json!({"surface": "d1", "root": "/projects/p", "plugin": "term"}),
        ])
    );
}

/// An adopted session keeps the input that its entry lists, as it keeps its params, and an entry without input has the default input
/// `{steer: "\r"}`, which the service lists for a session whose open declared none
/// ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
#[test]
fn an_adopted_session_keeps_the_input_that_its_entry_lists() {
    let mut model = model();
    let mut declared = entry("ses-tab", "a1", "term");
    declared["input"] = json!({"steer": "\r", "sendNow": "\u{18}\u{13}"});
    let listed =
        json!({"sessions": [declared, entry("ses-service", "service/main/relay", "relay")]});
    assert_eq!(model.adopt_sessions(SIDECAR, &listed), Ok(()));
    let inputs: Vec<Value> = model
        .sessions_status()
        .as_array()
        .expect("the sessions")
        .iter()
        .map(|session| session["input"].clone())
        .collect();
    assert_eq!(
        inputs,
        [
            json!({"steer": "\r", "sendNow": "\u{18}\u{13}"}),
            json!({"steer": "\r"})
        ]
    );
}

/// The retain snapshot lists after each tab the surface of each overlay that the tab stores in `overlays` or `overlay`, once, with
/// the plugin that the overlay name holds; a session of such an overlay is adopted, and a session of an overlay that its tab does not
/// store, or of a tab that no layout holds, ends with owner-absent.
// contract: tab-overlay.keeps-its-sessions
#[test]
fn the_stored_overlays_of_a_tab_keep_their_sessions() {
    let mut model = model();
    let tab =
        &mut model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["data"]["tabs"][0];
    tab["overlays"] = json!(["lens.gui", "peek.view"]);
    tab["overlay"] = json!("lens.gui");
    let surface = |surface: &str, plugin: &str| json!({"surface": surface, "root": "/projects/p", "plugin": plugin});
    assert_eq!(
        model.retained_surfaces(),
        Ok(vec![
            surface("a1", "term"),
            surface("overlay/a1/lens.gui", "lens"),
            surface("overlay/a1/peek.view", "peek"),
            surface("c1", "term"),
        ]),
        "a1 is followed by its stored overlays, lens.gui once"
    );
    let listed = json!({"sessions": [
        entry("ses-lens", "overlay/a1/lens.gui", "term"),
        entry("ses-unstored", "overlay/a1/gone.gui", "term"),
        entry("ses-closed", "overlay/a9/lens.gui", "term"),
    ]});
    assert_eq!(model.adopt_sessions(SIDECAR, &listed), Ok(()));
    let adopted: Vec<(&str, &str)> = model
        .sessions
        .open
        .iter()
        .map(|open| (open.session.as_str(), open.owner.as_str()))
        .collect();
    assert_eq!(adopted, [("ses-lens", "overlay/a1/lens.gui")]);
    assert_eq!(
        model.sessions.recovery.listens,
        [(SIDECAR.to_string(), "overlay/a1/lens.gui".to_string())]
    );
    let ends: Vec<(String, String)> = model
        .sessions
        .recovery
        .ends
        .iter()
        .map(|(end, reason)| (end.owner.clone(), reason.clone()))
        .collect();
    assert_eq!(
        ends,
        [
            (
                "overlay/a1/gone.gui".to_string(),
                "owner-absent".to_string()
            ),
            (
                "overlay/a9/lens.gui".to_string(),
                "owner-absent".to_string()
            ),
        ]
    );
}

/// A layout write that drops a tab or a space makes a retain due, and one that drops neither does not; a project that leaves the
/// registry, by the removal of the window or in a workspace snapshot, makes a retain due.
#[test]
fn a_tab_space_or_project_that_leaves_every_layout_makes_a_retain_due() {
    let before = json!({"kind": "patch", "id": "p", "patch": model().projects[0].record.clone()});
    let mut renamed = before.clone();
    renamed["patch"]["spaces"][1]["title"] = json!("renamed");
    let mut closed = before.clone();
    closed["patch"]["spaces"][0]["layout"]["state"]["root"]["data"]["tabs"] = json!([]);
    let mut moved = closed.clone();
    moved["patch"]["spaces"][1]["layout"]["state"]["root"]["data"]["tabs"] = json!([{"id": "c1", "plugin": "term", "title": "c1"}, {"id": "a1", "plugin": "term", "title": "a1"}]);
    let mut dropped = before.clone();
    dropped["patch"]["spaces"]
        .as_array_mut()
        .expect("the spaces")
        .pop();
    let mut empty = before.clone();
    empty["patch"]["spaces"][1]["layout"]["state"]["root"]["data"]["tabs"] = json!([]);
    let mut emptied = empty.clone();
    emptied["patch"]["spaces"]
        .as_array_mut()
        .expect("the spaces")
        .pop();
    let unread = json!({"kind": "patch", "id": "p", "patch": {"spaces": [{"id": "s1", "layout": {"state": 1}}]}});
    let left: Vec<bool> = [
        (&before, &renamed),
        (&before, &closed),
        (&before, &moved),
        (&before, &dropped),
        (&empty, &emptied),
        (&before, &unread),
    ]
    .into_iter()
    .map(|(before, after)| left_layouts(before, after))
    .collect();
    assert_eq!(
        left,
        [false, true, false, true, true, true],
        "a rename keeps every tab, a close drops a1, a move keeps a1, a closed space drops c1 and an empty space drops itself, \
         and a layout that cannot be read is taken as dropping"
    );
    let mut model = model();
    assert!(!model.sessions.retain);
    model.drop_project("p");
    assert!(model.sessions.retain, "the removal of p makes a retain due");
    let mut model = self::model();
    let mut kept = model.projects[0].record.clone();
    for (key, value) in [
        ("id", json!("p")),
        ("title", json!("p")),
        ("root", json!("/projects/p")),
        ("settings", json!({})),
    ] {
        kept[key] = value;
    }
    let snapshot = |projects: Value| json!({"projects": projects, "common": {}, "pluginData": {}});
    assert_eq!(
        model.take_snapshot(&snapshot(json!([kept]))).map(drop),
        Ok(())
    );
    assert!(
        !model.sessions.retain,
        "a snapshot that keeps p makes no retain due"
    );
    assert_eq!(model.take_snapshot(&snapshot(json!([]))), Ok(true));
    assert!(
        model.sessions.retain,
        "a snapshot without p makes a retain due"
    );
}

/// Host is the host of a test: each call of the window but `log` in order and the events that the window wrote through `log`. Its
/// workspace snapshot holds the project p of model.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    events: Vec<Value>,
}

/// The window that shows p sends the retain snapshot of every layout after the write of a layout that a tab close dropped a tab
/// from, and after a workspace snapshot without p; a layout change that drops nothing sends none.
#[test]
fn the_window_retains_after_a_tab_close_and_a_project_removal() {
    let host: Arc<Mutex<Host>> = Arc::default();
    let registry: Arc<Mutex<Vec<Value>>> = Arc::default();
    let mut stored = model().projects[0].record.clone();
    for (key, value) in [
        ("id", json!("p")),
        ("title", json!("p")),
        ("root", json!("/projects/p")),
        ("settings", json!({})),
    ] {
        stored[key] = value;
    }
    registry.lock().expect("the registry").push(stored);
    let (shared, listed) = (host.clone(), registry.clone());
    let calls: Calls = Arc::new(move |name, argument| {
        if name == "log" {
            return Ok(Value::Null);
        }
        shared
            .lock()
            .expect("the host")
            .calls
            .push((name.to_string(), argument.clone()));
        if let Some(answer) = plugin_state::answer(name) {
            return Ok(answer);
        }
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "workspace" if argument["kind"] == "snapshot" => {
                let projects = listed.lock().expect("the registry").clone();
                Ok(json!({"projects": projects, "common": {}, "pluginData": {}}))
            }
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "viewSourceOrigins" => Ok(json!({"floor": 0, "views": {}})),
            "sidecarsRetain" => Ok(json!({"closed": 0})),
            _ => Ok(Value::Null),
        }
    });
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let mut model = model();
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    let settle = |cx: &mut gpui_kit::VisualTestContext| {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx)
            });
        }
        cx.run_until_parked();
    };
    settle(cx);
    let taken = |host: &Arc<Mutex<Host>>| -> Vec<(String, Value)> {
        std::mem::take(&mut host.lock().expect("the host").calls)
            .into_iter()
            .filter(|(name, argument)| {
                name == "sidecarsRetain" || (name == "workspace" && argument["kind"] == "patch")
            })
            .map(|(name, argument)| match name.as_str() {
                "workspace" => (name, json!("patch")),
                _ => (name, argument),
            })
            .collect()
    };
    taken(&host);
    let mut perform = |command: &str, params: Value| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.perform(command, &params, cx);
                cx.notify();
            })
        });
        settle(cx);
        let failures: Vec<String> = cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| format!("{}: {}", failure.place, failure.text))
                .collect()
        });
        assert_eq!(failures, Vec::<String>::new(), "{command}");
        taken(&host)
    };
    let patch = ("workspace".to_string(), json!("patch"));
    let retain = |surfaces: Value| ("sidecarsRetain".to_string(), json!({"surfaces": surfaces}));
    let c1 = json!({"surface": "c1", "root": "/projects/p", "plugin": "term"});
    assert_eq!(
        perform("core.space.rename", json!({"id": "s2", "title": "renamed"})),
        std::slice::from_ref(&patch),
        "a rename drops no tab and sends no retain"
    );
    assert_eq!(
        perform("core.tab.close", json!({"tab": "a1"})),
        [patch, retain(json!([c1]))],
        "the close of a1 writes the layout and then retains c1"
    );
    registry.lock().expect("the registry").clear();
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    settle(cx);
    assert_eq!(
        taken(&host),
        [retain(json!([]))],
        "a snapshot without p retains the layouts of the remaining projects"
    );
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
            let events = argument["events"].as_array().cloned();
            // default: a batch without events adds none.
            host.events.extend(events.unwrap_or_default());
            return Ok(Value::Null);
        }
        host.calls.push((name.to_string(), argument.clone()));
        if let Some(answer) = plugin_state::answer(name) {
            return Ok(answer);
        }
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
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
