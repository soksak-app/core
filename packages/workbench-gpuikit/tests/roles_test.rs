//! The role definitions of a window ([agent roles](../../../docs/spec/agent-roles.md#role-definitions)): the status `core.roles` is the
//! role status that the host answers, which the window reads when it starts and at each change of the workspace (`read_roles`), and the commands
//! `core.role.define` and `core.role.remove` change the definitions through the host, which checks them and answers or refuses.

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
    commands::ShellCommand,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// Host is the host of a test: each role call of the window in order, the role definitions by identifier with the sequence of the
/// role status, the error with which the host refuses the next role call, and the tab that uses the role reviewer.
#[derive(Default)]
struct Host {
    calls: Vec<Value>,
    replies: Vec<Value>,
    roles: Vec<Value>,
    seq: u64,
    refusal: Option<String>,
    used: Option<String>,
}

type Shared = Arc<Mutex<Host>>;

/// answer answers the host call name with argument for host. The plugin state is that of a host without plugins; the role calls of
/// `workspace` change the definitions as the host does, and the refusal of the host refuses the next one.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    if let Some(answer) = plugin_state::answer(name) {
        return Ok(answer);
    }
    let mut host = host.lock().expect("the host");
    if name == "viewReply" {
        host.replies.push(argument);
        return Ok(Value::Null);
    }
    match name {
        "appearance" => return Ok(json!({"mode": "dark"})),
        "appUpdateState" => return Ok(json!({"version": "1.0.0", "available": null})),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => return Ok(json!({"ticket": 1, "placements": []})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => return Ok(Value::Null),
        "workspace" if argument["kind"] == "snapshot" => {
            return Ok(json!({"projects": [], "common": {}, "pluginData": {}}));
        }
        _ => {}
    }
    let kind = argument["kind"].as_str().unwrap_or_default().to_string();
    if name != "workspace" || !kind.starts_with("role") {
        return Ok(Value::Null);
    }
    host.calls.push(argument.clone());
    if let Some(refusal) = host.refusal.take() {
        return Err(refusal);
    }
    let id = argument["id"].as_str().unwrap_or_default().to_string();
    match kind.as_str() {
        "rolesStatus" => Ok(json!({"seq": host.seq, "roles": host.roles})),
        "roleDefine" => {
            let mut stored = argument["entry"].clone();
            stored["id"] = json!(id);
            host.roles.retain(|role| role["id"] != json!(id));
            host.roles.push(stored.clone());
            host.seq += 1;
            Ok(stored)
        }
        "roleDefinitionRemove" => {
            if !host.roles.iter().any(|role| role["id"] == json!(id)) {
                return Err(format!("role {id} is not defined"));
            }
            if let Some(tab) = &host.used {
                return Err(format!("role {id} is used by tab {tab}"));
            }
            host.roles.retain(|role| role["id"] != json!(id));
            host.seq += 1;
            Ok(json!(true))
        }
        _ => Err(format!("the test host answers no {kind}")),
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
/// result or the error message of the reply of that call.
fn call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    command: &str,
    params: Value,
) -> Result<Value, String> {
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
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// roles reads the status core.roles: its value, or the message of its refusal.
fn roles(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.roles"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
}

/// calls returns the role calls of the window, each as its kind with its identifier.
fn calls(host: &Shared) -> Vec<String> {
    host.lock()
        .expect("the host")
        .calls
        .iter()
        .map(|call| match call["id"].as_str() {
            Some(id) => format!("{} {id}", call["kind"].as_str().unwrap_or_default()),
            None => call["kind"].as_str().unwrap_or_default().to_string(),
        })
        .collect()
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

/// reviewer returns the definition of the role reviewer with its text.
fn reviewer(text: &str) -> Value {
    json!({"id": "reviewer", "text": text, "ko": "검토", "files": ["/workspace/rules.md"]})
}

#[gpui_kit::test]
fn the_roles_status_is_the_role_status_of_the_host_at_start_and_at_each_workspace_change(
    app: &mut TestAppContext,
) {
    let host: Shared = Arc::default();
    host.lock().expect("the host").roles = vec![reviewer("Review")];
    let (shell, cx) = open(app, host.clone());
    assert_eq!(
        roles(&shell, cx),
        Ok(json!({"seq": 0, "roles": [reviewer("Review")]}))
    );
    {
        let mut host = host.lock().expect("the host");
        host.roles = Vec::new();
        host.seq = 1;
    }
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_roles(cx)));
    redraw(cx);
    assert_eq!(roles(&shell, cx), Ok(json!({"seq": 1, "roles": []})));
    assert_eq!(calls(&host), ["rolesStatus", "rolesStatus"]);
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_roles_status_that_the_host_refuses_shows_its_error_and_is_the_error_of_the_status(
    app: &mut TestAppContext,
) {
    let host: Shared = Arc::default();
    host.lock().expect("the host").refusal =
        Some("/config/roles.json: roles: format must be 3, found 2".to_string());
    let (shell, cx) = open(app, host.clone());
    assert_eq!(
        roles(&shell, cx),
        Err("status core.roles: /config/roles.json: roles: format must be 3, found 2".to_string())
    );
    assert_eq!(
        failures(&shell, cx),
        ["core.roles: /config/roles.json: roles: format must be 3, found 2"]
    );
}

#[gpui_kit::test]
fn a_define_stores_the_definition_through_the_host_and_reads_the_roles_again(
    app: &mut TestAppContext,
) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    assert_eq!(
        call(&shell, cx, &host, "core.role.define", reviewer("Review")),
        Ok(reviewer("Review"))
    );
    assert_eq!(
        host.lock().expect("the host").calls[1],
        json!({"kind": "roleDefine", "id": "reviewer", "entry": {"text": "Review", "ko": "검토", "files": ["/workspace/rules.md"]}})
    );
    assert_eq!(
        roles(&shell, cx),
        Ok(json!({"seq": 1, "roles": [reviewer("Review")]}))
    );
    assert_eq!(
        calls(&host),
        ["rolesStatus", "roleDefine reviewer", "rolesStatus"]
    );
}

#[gpui_kit::test]
fn a_refused_define_answers_and_shows_the_error_of_the_host(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    host.lock().expect("the host").refusal =
        Some("role reviewer: file /workspace/rules.md does not exist".to_string());
    assert_eq!(
        call(&shell, cx, &host, "core.role.define", reviewer("Review")),
        Err("role reviewer: file /workspace/rules.md does not exist".to_string())
    );
    assert_eq!(
        failures(&shell, cx),
        ["core.role.define: role reviewer: file /workspace/rules.md does not exist"]
    );
    // A define whose tab failed has changed roles.json, so the window reads the roles after a refusal too.
    assert_eq!(
        calls(&host),
        ["rolesStatus", "roleDefine reviewer", "rolesStatus"]
    );
}

#[gpui_kit::test]
fn a_remove_removes_an_unused_definition_and_the_host_refuses_a_used_one(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    host.lock().expect("the host").roles = vec![reviewer("Review")];
    host.lock().expect("the host").used = Some("tab-bbbbb1".to_string());
    let (shell, cx) = open(app, host.clone());
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "core.role.remove",
            json!({"id": "reviewer"})
        ),
        Err("role reviewer is used by tab tab-bbbbb1".to_string())
    );
    assert_eq!(
        failures(&shell, cx),
        ["core.role.remove: role reviewer is used by tab tab-bbbbb1"]
    );
    host.lock().expect("the host").used = None;
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            "core.role.remove",
            json!({"id": "reviewer"})
        ),
        Ok(json!(true))
    );
    assert_eq!(roles(&shell, cx), Ok(json!({"seq": 1, "roles": []})));
    assert_eq!(
        calls(&host),
        [
            "rolesStatus",
            "roleDefinitionRemove reviewer",
            "rolesStatus",
            "roleDefinitionRemove reviewer",
            "rolesStatus"
        ]
    );
}

#[gpui_kit::test]
fn a_role_command_whose_identifier_is_no_text_sends_nothing(app: &mut TestAppContext) {
    let host: Shared = Arc::default();
    let (shell, cx) = open(app, host.clone());
    let mut define = reviewer("Review");
    define["id"] = json!(7);
    for (command, params) in [
        ("core.role.define", define),
        ("core.role.remove", json!({"id": null})),
    ] {
        assert_eq!(
            cx.update(|_, cx| shell
                .read(cx)
                .model()
                .role_request(ShellCommand::of(command).expect("a role command"), &params)),
            Err(format!(
                "{command}: id is {}, not a role identifier",
                params["id"]
            ))
        );
    }
    assert_eq!(calls(&host), ["rolesStatus"]);
}
