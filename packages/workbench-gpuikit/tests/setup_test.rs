//! The setup parts of a window ([agents](../../../docs/spec/settings.md#agents)): `core.setup.check` reads the parts through the host
//! call `setupState`, `core.setup.install` installs the kinds of its list through `setupInstall`, `core.setup.change` saves the
//! desired state of the path part through `setupChange`, and the status `core.setup` is the parts of the last answer with the kinds
//! of the operation that runs.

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
    commands::ModelCommand,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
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
        // The window reads the role status when it opens; this host holds no role.
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "viewReply" => {
            host.replies.push(argument);
            Ok(Value::Null)
        }
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "workspace" if argument["kind"] == "snapshot" => {
            Ok(json!({"projects": [], "common": {}, "pluginData": {}}))
        }
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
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
                // A list of another kind than skill and mcp, and parts that are no list, are refused by the schema of the command
                // before it runs (docs/spec/exposure.md#command-parameters); the command refuses an empty list and a repetition.
                if parts.as_array().is_some_and(|parts| {
                    parts.iter().all(|part| part == "skill" || part == "mcp")
                }) {
                    format!(
                        "parts must be a non-empty list of skill and mcp without repetition: {parts}"
                    )
                } else {
                    "invalid params for core.setup.install".to_string()
                }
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
            json!({"part": "path", "enabled": true})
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

/// open_settings opens a window whose host is host and that shows the settings tab of the project p in front on the page with the behavior key of workbench.json, and
/// draws a frame; it returns the binder of the window too.
fn open_settings(
    app: &mut TestAppContext,
    host: Shared,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[]).expect("the declared model");
    let card = json!({"card": "a", "data": {"activeId": null, "tabs": []}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 1,
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": {"root": card}, "leader": "a", "lastCard": 1, "focusedId": "a"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
        .run(ModelCommand::SettingsOpen, &json!({}))
        .expect("the settings tab opens");
    model
        .run(ModelCommand::SettingsTabNav, &json!({"page": "behavior"}))
        .expect("the page 동작");
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    redraw(cx);
    (shell, binder, cx)
}

/// reads returns the number of the reads of the setup parts that the window started through `setupState`.
fn reads(host: &Shared) -> usize {
    calls(host)
        .iter()
        .filter(|(name, _)| name == "setupState")
        .count()
}

/// perform runs the command name with params on the shell and draws the window again.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str, params: Value) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(name, &params, cx)));
    redraw(cx);
    redraw(cx);
}

/// The agents page reads the setup parts when it appears, again when the window becomes the key window and after `setup-changed`
/// while it shows them, and never while another page is shown; a frame that keeps it shown reads nothing. It draws the row of each
/// part of the last read ([agents](../../../docs/spec/settings.md#agents)).
#[gpui_kit::test]
fn the_agents_page_reads_the_parts_when_it_appears_and_on_its_events(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    host.lock().expect("the host").parts = vec![part("skill", "ok"), part("mcp", "missing")];
    let (shell, binder, cx) = open_settings(app, host.clone());
    assert_eq!(reads(&host), 0, "the page 동작 reads no setup part");
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "agents"}),
    );
    assert_eq!(
        reads(&host),
        1,
        "the agents page reads the parts when it appears"
    );
    assert_eq!(
        binder
            .tree()
            .iter()
            // Each part is one row, the element core.settings-tab.status-row of every row of a Status
            // ([agents](../../../docs/spec/settings.md#agents)).
            .filter(|element| element.name == "core.settings-tab.status-row")
            .count(),
        2,
        "the agents page draws a row for each part"
    );
    redraw(cx);
    assert_eq!(reads(&host), 1, "a frame that keeps the page reads nothing");
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
    redraw(cx);
    assert_eq!(reads(&host), 2, "window-active reads the parts again");
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.setup_changed(cx)));
    redraw(cx);
    assert_eq!(reads(&host), 3, "setup-changed reads the parts again");
    perform(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "behavior"}),
    );
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.setup_changed(cx)));
    redraw(cx);
    assert_eq!(reads(&host), 3, "another page reads no setup part");
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}
