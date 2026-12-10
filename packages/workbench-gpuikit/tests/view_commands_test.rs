//! The commands of the views of a window of the gpuikit workbench ([view commands](../../../docs/spec/native-surfaces.md#view-surfaces)):
//! a view registers each command that it serves with the view call `runtime.command.register`, the window delivers a request of
//! such a command to the view with the host call `viewRequest`, and answers the request with the reply of the view, which the host
//! sends as the event `view-reply`.

#[path = "support/cases.rs"]
#[allow(dead_code)]
mod cases;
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
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// SURFACE is the tab of the save close probe that the window shows.
const SURFACE: &str = "tab-cccccc";

/// probe returns the manifest of the save close probe of the window checks, from the copy of
/// `e2e/fixtures/save-close/probe/plugin.json` in `tests/testdata/save-close-probe.json`: a test of this package reads no path of
/// another package.
fn probe() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/testdata/save-close-probe.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with the tab
/// [SURFACE] of the save close probe.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "probeclose", "title": "Probe"}]},
    }}});
    let mut model = Model::declared("main", &environment, &[probe()]).expect("the declared model");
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
                    "activeId": SURFACE,
                    "tabs": [{"id": SURFACE, "plugin": "probeclose", "title": "probe", "origin": {"directory": null}}],
                }}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws a frame.
/// The host answers `viewRequest` with answer and every other call that the window makes here with null.
fn open(
    app: &mut TestAppContext,
    answer: Value,
) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    open_model(app, answer, model())
}

/// open_model opens the window of [open] whose shell shows model.
fn open_model(
    app: &mut TestAppContext,
    answer: Value,
    model: Model,
) -> (Entity<Shell>, &mut VisualTestContext, Record) {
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
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "viewRequest" => Ok(answer.clone()),
            // The window reads the plugin state when it opens.
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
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

/// view_call sends the call id of command with params from the view of [SURFACE] of generation and returns the result or the
/// error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    generation: u64,
    id: u64,
    command: &str,
    params: &Value,
) -> Result<Value, String> {
    let call = json!({"surface": SURFACE, "plugin": "probeclose", "generation": generation, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    settle(cx);
    let reply = called(record, "viewReply")
        .into_iter()
        .rev()
        .find(|reply| reply["id"] == json!(id) && reply["generation"] == json!(generation))
        .unwrap_or_else(|| panic!("no reply to the view call {id} {command}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// request sends the exposure request id with method and params to the window, as the host forwards it.
fn request(shell: &Entity<Shell>, cx: &mut VisualTestContext, request: Value) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    settle(cx);
}

/// answered returns the reply of the exposure request id that the window sent through `exposureReply`.
fn answered(record: &Record, id: u64) -> Option<Value> {
    called(record, "exposureReply")
        .into_iter()
        .find_map(|text| {
            let reply: Value = serde_json::from_str(text.as_str()?).ok()?;
            (reply["id"] == json!(id) && reply.get("surface").is_none()).then_some(reply)
        })
}

/// reply sends the event `view-reply` of the view of [SURFACE] with the reply member and value to the request id.
fn reply(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    id: &Value,
    member: &str,
    value: Value,
) {
    let mut payload =
        json!({"surface": SURFACE, "plugin": "probeclose", "id": id, "generation": 1});
    payload[member] = value;
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_reply(&payload, cx)));
    settle(cx);
}

/// status reads the core status name of the window: its value, or the message of its refusal.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
}

/// The window plays the view side of the save close probe as the case `save-close-fixture-modified` records it: each call of the
/// view gets the reply of the case, each exposure request of a status reaches the view as the notice of the case, and each request
/// of a command of the view reaches it as `viewRequest` with the command, the params and the caller of the case, whose reply answers
/// the request ([view-wire cases](../../../docs/spec/cases/view-wire/README.md)).
#[test]
fn the_window_plays_the_view_side_of_the_save_close_case() {
    let path = cases::folder().join("view-wire/save-close-fixture-modified.json");
    let case: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .unwrap_or_else(|error| panic!("{path:?}: {error}"));
    assert_eq!(case["plugin"], "probeclose");
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Value::Null);
    let steps = case["steps"].as_array().expect("the steps of the case");
    let (mut id, mut last, mut pending) = (0, None::<Result<Value, String>>, None::<(u64, Value)>);
    // The view answers a request after the calls that its handler makes, so the reply of a pending request goes out before the
    // next notice or request of the case.
    let end = |pending: &mut Option<(u64, Value)>, cx: &mut VisualTestContext| {
        if let Some((asked, sent)) = pending.take() {
            reply(&shell, cx, &sent, "result", Value::Null);
            assert_eq!(
                answered(&record, asked),
                Some(json!({"id": asked, "result": null})),
                "the answer of the request {asked}"
            );
        }
    };
    for step in steps {
        if let Some(call) = step.get("call") {
            // The host answers the calls runtime.log of a view by itself, and the case log-batch replays them.
            if call["command"] == "runtime.log" {
                last = None;
                continue;
            }
            id += 1;
            last = Some(view_call(
                &shell,
                cx,
                &record,
                1,
                id,
                call["command"].as_str().expect("a command"),
                &call["params"],
            ));
        } else if let Some(expected) = step.get("reply") {
            let Some(answer) = last.take() else {
                continue;
            };
            match expected.get("error") {
                Some(error) => {
                    assert_eq!(answer, Err(error.as_str().expect("a message").to_string()))
                }
                None => assert_eq!(
                    answer,
                    Ok(expected["result"].clone()),
                    "the reply of call {id}"
                ),
            }
        } else if let Some(notice) = step.get("notice") {
            end(&mut pending, cx);
            assert_eq!(notice["event"], "exposure-request");
            let data = &notice["data"];
            request(
                &shell,
                cx,
                json!({"id": data["id"], "method": data["method"], "params": data["params"], "surface": SURFACE}),
            );
            let mut delivered = called(&record, "viewEvent")
                .pop()
                .expect("the delivery of the exposure request");
            assert_eq!(delivered["event"], "exposure-request");
            delivered["data"]
                .as_object_mut()
                .expect("the data of the request")
                .remove("surface");
            assert_eq!(delivered["data"], *data);
        } else if let Some(asked) = step.get("request") {
            end(&mut pending, cx);
            let exposure = asked["id"].as_u64().expect("the id of the request");
            request(
                &shell,
                cx,
                json!({"id": exposure, "method": "command.run", "params": {"name": asked["command"], "params": asked["params"], "caller": asked["caller"]}}),
            );
            let sent = called(&record, "viewRequest")
                .pop()
                .unwrap_or_else(|| panic!("no viewRequest for the request {exposure}"));
            assert_eq!(
                (
                    &sent["surface"],
                    &sent["generation"],
                    &sent["command"],
                    &sent["params"],
                    &sent["caller"]
                ),
                (
                    &json!(SURFACE),
                    &json!(1),
                    &asked["command"],
                    &asked["params"],
                    &asked["caller"]
                ),
            );
            assert_eq!(answered(&record, exposure), None);
            pending = Some((exposure, sent["id"].clone()));
        } else {
            panic!("a step of another kind: {step}");
        }
    }
    end(&mut pending, cx);
}

/// runtime.command.register takes a command that the plugin of the view declares, once in a generation of its document; the name
/// of a core document command, a command that the plugin does not declare and a second registration in the generation are
/// refused, and a new document registers the command again.
#[test]
fn a_view_registers_each_declared_command_once_in_a_generation() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Value::Null);
    let mut register = |id: u64, generation: u64, name: Value| {
        view_call(
            &shell,
            cx,
            &record,
            generation,
            id,
            "runtime.command.register",
            &json!({"name": name}),
        )
    };
    assert_eq!(register(1, 1, json!("probeclose.save")), Ok(Value::Null));
    assert_eq!(
        register(2, 1, json!("probeclose.save")),
        Err("view call runtime.command.register: command probeclose.save is registered twice in generation 1".to_string())
    );
    assert_eq!(
        register(3, 1, json!("probeclose.other")),
        Err("view call runtime.command.register: command probeclose.other is not declared for probeclose".to_string())
    );
    assert_eq!(
        register(4, 1, json!("core.surface.hit")),
        Err("view call runtime.command.register: command core.surface.hit is not declared for probeclose".to_string())
    );
    assert_eq!(
        register(5, 1, json!("")),
        Err(r#"view call runtime.command.register requires {name} with a non-empty name, not {"name":""}"#.to_string())
    );
    assert_eq!(register(6, 2, json!("probeclose.save")), Ok(Value::Null));
}

/// A request of a command that no view registered is refused, the error of the view answers the request, a view without a ready
/// document refuses it, and the end of the view ends the request that waits for its reply.
#[test]
fn a_request_ends_with_the_error_of_the_view_or_the_end_of_the_view() {
    let run = |id: u64| json!({"id": id, "method": "command.run", "params": {"name": "probeclose.save", "params": {}, "caller": {"kind": "core"}}});
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Value::Null);
    request(&shell, cx, run(1));
    assert_eq!(
        answered(&record, 1),
        Some(
            json!({"id": 1, "error": {"code": 1002, "message": "command probeclose.save is not registered"}})
        )
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            1,
            "runtime.command.register",
            &json!({"name": "probeclose.save"})
        ),
        Ok(Value::Null)
    );
    request(&shell, cx, run(2));
    let sent = called(&record, "viewRequest").pop().expect("the request 2");
    reply(
        &shell,
        cx,
        &sent["id"],
        "error",
        json!({"code": -32000, "message": "disk full"}),
    );
    assert_eq!(
        answered(&record, 2),
        Some(json!({"id": 2, "error": {"code": -32000, "message": "disk full"}}))
    );
    request(&shell, cx, run(3));
    let sent = called(&record, "viewRequest").pop().expect("the request 3");
    let ended = json!({"surface": SURFACE, "generation": 1});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    settle(cx);
    assert_eq!(
        answered(&record, 3),
        Some(
            json!({"id": 3, "error": {"code": 1003, "message": format!("view request {} of {SURFACE} ended with its view", sent["id"])}})
        )
    );
    // A view without a ready document does not take the request.
    let (shell, cx, record) = open(&mut app, json!({"cancelled": true, "sourceGeneration": 1}));
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            1,
            "runtime.command.register",
            &json!({"name": "probeclose.save"})
        ),
        Ok(Value::Null)
    );
    request(&shell, cx, run(4));
    assert_eq!(
        answered(&record, 4),
        Some(
            json!({"id": 4, "error": {"code": 1003, "message": format!("{SURFACE} has no ready document")}})
        )
    );
}

/// A request `command.run` that the host forwarded to [SURFACE] for a command that its view registered with
/// `runtime.command.register` reaches the view as `viewRequest` and not as the event `exposure-request`, also while the view
/// subscribes to that event, and the window answers it through `exposureReply` with `{id, surface, result}` or
/// `{id, surface, error}` from the reply of the view ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces),
/// view exposure).
#[test]
fn a_forwarded_request_of_a_registered_command_reaches_the_view_as_a_view_request() {
    let run = |id: u64| {
        json!({"id": id, "method": "command.run", "surface": SURFACE,
            "params": {"name": "probeclose.save", "params": {"to": "disk"}, "caller": {"kind": "outside"}}})
    };
    let forwarded = |record: &Record, id: u64| {
        called(record, "exposureReply")
            .into_iter()
            .find_map(|text| {
                let reply: Value = serde_json::from_str(text.as_str()?).ok()?;
                (reply["id"] == json!(id) && reply["surface"] == SURFACE).then_some(reply)
            })
    };
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Value::Null);
    for (id, command, name) in [
        (1, "runtime.native.on", "exposure-request"),
        (2, "runtime.command.register", "probeclose.save"),
    ] {
        assert_eq!(
            view_call(&shell, cx, &record, 1, id, command, &json!({"name": name})),
            Ok(Value::Null)
        );
    }
    request(&shell, cx, run(11));
    assert_eq!(called(&record, "viewEvent"), Vec::<Value>::new());
    let sent = called(&record, "viewRequest")
        .pop()
        .expect("the viewRequest of the forwarded request 11");
    assert_eq!(
        (
            &sent["surface"],
            &sent["generation"],
            &sent["command"],
            &sent["params"],
            &sent["caller"]
        ),
        (
            &json!(SURFACE),
            &json!(1),
            &json!("probeclose.save"),
            &json!({"to": "disk"}),
            &json!({"kind": "outside"})
        ),
    );
    assert_eq!(forwarded(&record, 11), None);
    reply(&shell, cx, &sent["id"], "result", json!({"saves": 1}));
    assert_eq!(
        forwarded(&record, 11),
        Some(json!({"id": 11, "surface": SURFACE, "result": {"saves": 1}}))
    );
    request(&shell, cx, run(12));
    let sent = called(&record, "viewRequest")
        .pop()
        .expect("the viewRequest of the forwarded request 12");
    reply(
        &shell,
        cx,
        &sent["id"],
        "error",
        json!({"code": -32000, "message": "disk full"}),
    );
    assert_eq!(
        forwarded(&record, 12),
        Some(
            json!({"id": 12, "surface": SURFACE, "error": {"code": -32000, "message": "disk full"}})
        )
    );
    assert_eq!(answered(&record, 11), None);
}

/// The core statuses of the plugin processes follow the commands of the views ([plugin processes](../../../docs/spec/plugin-processes.md)):
/// `core.plugin.open-calls` counts a request that the view has not answered with the start of the oldest one, a reply ends it, a
/// reply after the end of its view process is a late reply of `core.plugin.losses` that shows no error, a presentation wait that
/// ended without the presentation is an abandoned one, and `core.plugin.views` holds the responsiveness that the host reported.
// contract: exposure.status.plugin-views-rows
#[test]
fn the_plugin_process_statuses_follow_the_commands_of_the_views() {
    let run = |id: u64| json!({"id": id, "method": "command.run", "params": {"name": "probeclose.save", "params": {}, "caller": {"kind": "core"}}});
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Value::Null);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            1,
            "runtime.command.register",
            &json!({"name": "probeclose.save"})
        ),
        Ok(Value::Null)
    );
    request(&shell, cx, run(1));
    let sent = called(&record, "viewRequest").pop().expect("the request 1");
    let open_calls = status(&shell, cx, "core.plugin.open-calls");
    let started = open_calls
        .as_ref()
        .ok()
        .and_then(|rows| rows[0]["oldestStartedAt"].as_u64())
        .filter(|started| *started > 0);
    assert_eq!(
        open_calls,
        Ok(json!([{"plugin": "probeclose", "count": 1, "oldestStartedAt": started}]))
    );
    reply(&shell, cx, &sent["id"], "result", Value::Null);
    assert_eq!(answered(&record, 1), Some(json!({"id": 1, "result": null})));
    assert_eq!(status(&shell, cx, "core.plugin.open-calls"), Ok(json!([])));
    request(&shell, cx, run(2));
    let sent = called(&record, "viewRequest").pop().expect("the request 2");
    let ended = json!({"surface": SURFACE, "generation": 1});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    settle(cx);
    assert_eq!(status(&shell, cx, "core.plugin.open-calls"), Ok(json!([])));
    reply(&shell, cx, &sent["id"], "result", Value::Null);
    assert_eq!(
        cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| failure.text.clone())
                .collect::<Vec<_>>()
        }),
        Vec::<String>::new()
    );
    let abandoned = json!({"surface": SURFACE});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.presentation_abandoned(&abandoned, cx)));
    assert_eq!(
        status(&shell, cx, "core.plugin.losses"),
        Ok(json!([{"plugin": "probeclose", "abandoned": 1, "lateReplies": 1, "peerLost": 0}]))
    );
    let notice =
        json!({"surface": SURFACE, "plugin": "probeclose", "generation": 2, "responsive": false});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_responsiveness(&notice, cx)));
    assert_eq!(
        status(&shell, cx, "core.plugin.views"),
        Ok(json!([{"plugin": "probeclose", "surface": SURFACE, "responsive": false}]))
    );
}

/// A request of a view whose surface closes before the view replies ends with the end of its view and counts as a lost peer of its
/// plugin in `core.plugin.losses`, and the view leaves `core.plugin.views` ([plugin processes](../../../docs/spec/plugin-processes.md#rules)).
#[test]
fn a_request_whose_surface_closes_is_a_lost_peer_of_its_plugin() {
    let mut model = model();
    // The card main holds a second tab, so the card stays when the tab of [SURFACE] closes.
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["data"]["tabs"]
        .as_array_mut()
        .expect("the tabs of the card main")
        .push(json!({"id": "tab-dddddd", "plugin": "probeclose", "title": "probe 2", "origin": {"directory": null}}));
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open_model(&mut app, Value::Null, model);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            1,
            "runtime.command.register",
            &json!({"name": "probeclose.save"})
        ),
        Ok(Value::Null)
    );
    let notice =
        json!({"surface": SURFACE, "plugin": "probeclose", "generation": 1, "responsive": true});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_responsiveness(&notice, cx)));
    request(
        &shell,
        cx,
        json!({"id": 1, "method": "command.run", "params": {"name": "probeclose.save", "params": {}, "caller": {"kind": "core"}}}),
    );
    let sent = called(&record, "viewRequest").pop().expect("the request 1");
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.layout.close", &json!({"tab": SURFACE}), cx)
        })
    });
    assert_eq!(closed, Ok(json!({"closed": true})));
    settle(cx);
    assert_eq!(
        answered(&record, 1),
        Some(
            json!({"id": 1, "error": {"code": 1003, "message": format!("view request {} of {SURFACE} ended with its view", sent["id"])}})
        )
    );
    assert_eq!(status(&shell, cx, "core.plugin.open-calls"), Ok(json!([])));
    assert_eq!(
        status(&shell, cx, "core.plugin.losses"),
        Ok(json!([{"plugin": "probeclose", "abandoned": 0, "lateReplies": 0, "peerLost": 1}]))
    );
    assert_eq!(status(&shell, cx, "core.plugin.views"), Ok(json!([])));
}
