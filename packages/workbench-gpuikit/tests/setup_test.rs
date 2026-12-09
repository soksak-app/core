//! The setup parts of a window ([agents](../../../docs/spec/settings.md#agents)): `core.setup.check` reads the parts through the host
//! call `setupState`, `core.setup.install` installs the kinds of its list through `setupInstall`, `core.setup.change` saves the
//! desired state of the path part through `setupChange`, and the status `core.setup` is the parts of the last answer with the kinds
//! of the operation that runs.

#[path = "support/plugin_state.rs"]
mod plugin_state;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// Host is the host of a test: each setup call of the window with its argument in order, the parts that the host answers, and the
/// error with which the host refuses the next setup call.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    replies: Vec<Value>,
    parts: Vec<Value>,
    refusal: Option<String>,
}

type Shared = Arc<Mutex<Host>>;

/// answer answers the host call name with argument for host: a setup call answers the parts of the host, and the refusal of the host
/// refuses the next one.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    if let Some(answer) = plugin_state::answer(name) {
        return Ok(answer);
    }
    let mut host = host.lock().expect("the host");
    match name {
        "viewReply" => {
            host.replies.push(argument);
            Ok(Value::Null)
        }
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "workspace" if argument["kind"] == "snapshot" => {
            Ok(json!({"projects": [], "common": {}, "pluginData": {}}))
        }
        "setupState" | "setupInstall" | "setupChange" => {
            host.calls.push((name.to_string(), argument));
            match host.refusal.take() {
                Some(refusal) => Err(refusal),
                None => Ok(json!({"parts": host.parts})),
            }
        }
        _ => Ok(Value::Null),
    }
}

/// open opens a window whose host is host and draws a frame.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, &[]).expect("the declared model");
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

/// call sends the view call command with params of the view of the surface tab-aaaaa1, runs the window until it rests and returns the
/// result, or the code and the message of the error of the reply of that call.
fn call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    command: &str,
    params: Value,
) -> Result<Value, (i64, String)> {
    let id = host.lock().expect("the host").replies.len() as u64 + 1;
    let call = json!({"surface": "tab-aaaaa1", "plugin": "term", "generation": 1, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    redraw(cx);
    redraw(cx);
    let reply = host
        .lock()
        .expect("the host")
        .replies
        .iter()
        .find(|reply| reply["id"] == json!(id))
        .cloned()
        .unwrap_or_else(|| panic!("no reply to the view call {id} {command}"));
    match reply.get("error") {
        Some(error) => Err((
            error["code"].as_i64().expect("a code"),
            error["message"].as_str().expect("a message").to_string(),
        )),
        None => Ok(reply["result"].clone()),
    }
}

/// setup reads the status core.setup: its value, or the message of its refusal.
fn setup(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.setup"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
}

/// calls returns the setup calls of the window, each with its argument.
fn calls(host: &Shared) -> Vec<(String, Value)> {
    host.lock().expect("the host").calls.clone()
}

/// failures returns the errors that the window showed, each with its place.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    })
}

/// part returns a setup part of kind in state.
fn part(kind: &str, state: &str) -> Value {
    json!({"part": kind, "file": format!("/home/{kind}"), "state": state, "step": "user"})
}

#[gpui_kit::test]
fn a_check_reads_the_parts_through_the_host_and_answers_them(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    assert_eq!(setup(&shell, cx), Ok(json!({"parts": [], "running": null})));
    host.lock().expect("the host").parts = vec![part("skill", "ok"), part("mcp", "missing")];
    assert_eq!(
        call(&shell, cx, &host, "core.setup.check", json!({})),
        Ok(json!({"parts": [part("skill", "ok"), part("mcp", "missing")]}))
    );
    assert_eq!(calls(&host), [("setupState".to_string(), Value::Null)]);
    assert_eq!(
        setup(&shell, cx),
        Ok(json!({"parts": [part("skill", "ok"), part("mcp", "missing")], "running": null}))
    );
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}

#[gpui_kit::test]
fn an_install_installs_its_kinds_through_the_host_and_keeps_the_parts_it_answers(
    app: &mut TestAppContext,
) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    host.lock().expect("the host").parts = vec![part("skill", "ok"), part("mcp", "ok")];
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "core.setup.install",
            json!({"parts": ["mcp", "skill"]})
        ),
        Ok(json!({"parts": [part("skill", "ok"), part("mcp", "ok")]}))
    );
    assert_eq!(
        calls(&host),
        [(
            "setupInstall".to_string(),
            json!({"parts": ["mcp", "skill"]})
        )]
    );
    assert_eq!(
        setup(&shell, cx),
        Ok(json!({"parts": [part("skill", "ok"), part("mcp", "ok")], "running": null}))
    );
}

#[gpui_kit::test]
fn an_install_refuses_a_list_that_is_no_non_empty_list_of_skill_and_mcp(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    for parts in [
        json!([]),
        json!(["skill", "skill"]),
        json!(["hook"]),
        json!("skill"),
        Value::Null,
    ] {
        assert_eq!(
            call(
                &shell,
                cx,
                &host,
                "core.setup.install",
                json!({"parts": parts})
            ),
            Err((
                -32602,
                format!(
                    "parts must be a non-empty list of skill and mcp without repetition: {parts}"
                )
            ))
        );
    }
    assert_eq!(calls(&host), Vec::<(String, Value)>::new());
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_change_saves_the_desired_state_of_the_path_part_through_the_host(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    let off = json!({"part": "path", "file": "/bin/sok", "state": "ok", "step": "user", "enabled": false});
    host.lock().expect("the host").parts = vec![off.clone()];
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "core.setup.change",
            json!({"part": "path", "enabled": false})
        ),
        Ok(json!({"parts": [off.clone()]}))
    );
    assert_eq!(
        calls(&host),
        [(
            "setupChange".to_string(),
            json!({"part": "path", "enabled": false})
        )]
    );
    assert_eq!(
        setup(&shell, cx),
        Ok(json!({"parts": [off], "running": null}))
    );
}

#[gpui_kit::test]
fn a_refused_operation_answers_the_host_error_shows_it_and_keeps_the_parts(
    app: &mut TestAppContext,
) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    host.lock().expect("the host").parts = vec![part("skill", "missing")];
    assert!(call(&shell, cx, &host, "core.setup.check", json!({})).is_ok());
    let error = "setup change requires path and a boolean enabled";
    host.lock().expect("the host").refusal = Some(error.to_string());
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "core.setup.change",
            json!({"part": "skill", "enabled": true})
        ),
        Err((-32000, error.to_string()))
    );
    host.lock().expect("the host").refusal = Some("the skill file is locked".to_string());
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "core.setup.install",
            json!({"parts": ["skill"]})
        ),
        Err((-32000, "the skill file is locked".to_string()))
    );
    assert_eq!(
        failures(&shell, cx),
        [
            format!("setup: {error}"),
            "setup: the skill file is locked".to_string()
        ]
    );
    assert_eq!(
        setup(&shell, cx),
        Ok(json!({"parts": [part("skill", "missing")], "running": null}))
    );
}
