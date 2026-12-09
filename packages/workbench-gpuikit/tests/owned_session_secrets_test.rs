//! `core.session.secrets` adds secret settings of their consumer to the environment of a deferred session that another surface owns
//! ([owned sessions](../../../docs/spec/plugins.md#owned-sessions), [secret settings](../../../docs/spec/settings.md#secret-settings),
//! [owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)). The refusals come in the order of the
//! form, the session and each setting before any keychain read and any sidecar request; the window reads each value itself and sends
//! the variables in one env message under the owner surface, and no event or status holds a value. The cases are those of
//! packages/workbench/test/owned-sessions-secrets.test.mjs.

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
    registry::Changed,
    shell::{Model, Shell},
};

/// SIDECAR is the persistent sidecar of the plugin term, which declares sessions.
const SIDECAR: &str = "@scope/term-sidecar";
/// OWNER is the surface that opens the sessions, and CONSUMER the surface of the plugin keys, the consumer of its secret settings.
const OWNER: &str = "service/main/term";
const CONSUMER: &str = "tab-keys";
/// VALUE is the stored value of keys.token in the fixture keychain, a fixture text that no event or status may hold.
const VALUE: &str = "fixture-stored-value";

/// Host is the host of a test: each call of the window but `log` in order, and the events that the window wrote through `log`.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    events: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// manifest returns the plugin keys, whose settings declare the secret keys token (stored), empty (no stored value) and broken (a
/// keychain failure) consumed by keys, other consumed by term, and the text key name.
fn manifest() -> Value {
    let secret = |key: &str, consumer: &str| json!({"component": "Text", "kind": "secret", "consumer": consumer, "key": key, "label": key});
    json!({
        "id": "keys",
        "name": "Keys",
        "settings": [{
            "id": "main",
            "label": "키",
            "description": "키 설정.",
            "sections": [{
                "id": "keys",
                "label": "키",
                "items": [
                    secret("token", "keys"),
                    secret("empty", "keys"),
                    secret("broken", "keys"),
                    secret("other", "term"),
                    {"component": "Text", "kind": "text", "key": "name", "label": "이름", "maxLength": 40,
                     "default": "keys"}
                ]
            }]
        }]
    })
}

/// answer answers the host call name with argument for host: the sidecar opens ses-1 for a deferred open and ses-plain for any other
/// and answers every other message with its session, and the keychain holds keys.token, holds nothing for keys.empty and fails for
/// keys.broken.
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
    if let Some(answer) = plugin_state::answer(name) {
        return Ok(answer);
    }
    if roles::is_read(name, &argument) {
        return Ok(roles::status());
    }
    match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "workspace" if argument["kind"] == "snapshot" => {
            Ok(json!({"projects": [], "common": {}, "pluginData": {}}))
        }
        "viewSourceOrigins" => Ok(json!({"floor": 0, "views": {}})),
        "sidecarSend" | "viewSidecarSend" => match body["operation"].as_str() {
            Some("open") => {
                let session = match body["deferred"] == true {
                    true => "ses-1",
                    false => "ses-plain",
                };
                Ok(json!({"session": session, "creation": body["session"]["creation"]}))
            }
            _ => Ok(json!({"session": body["session"]})),
        },
        "secretGet" => match argument["key"].as_str() {
            Some("token") => Ok(json!(VALUE)),
            Some("broken") => Err("keychain is locked".to_string()),
            _ => Ok(Value::Null),
        },
        _ => Ok(Value::Null),
    }
}

/// open opens a window whose plugin term declares sessions with the sidecar SIDECAR, which loads the plugin keys and whose host is
/// host, and draws a frame.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &[manifest()]).expect("the declared model");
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

/// call sends the view call command with params of the view of surface of plugin, runs the window until it rests and returns the
/// result or the error message of the reply of that call.
fn call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    (surface, plugin): (&str, &str),
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let id = host.lock().expect("the host").calls.len() as u64 + 1;
    let call = json!({"surface": surface, "plugin": plugin, "generation": 3, "id": id, "command": command, "params": params});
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

/// calls returns the host calls of name that the window sent, with their arguments.
fn calls(host: &Shared, name: &str) -> Vec<Value> {
    host.lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(called, _)| called == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// opened opens the window and, from the owner, ses-plain, a session that starts at once, and ses-1, a deferred session with the env
/// API_TOKEN of its open.
fn opened<'a>(
    app: &'a mut TestAppContext,
    host: &Shared,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let (shell, cx) = open(app, host.clone());
    let size = json!({"width": 640.0, "height": 384.0, "scale": 2.0});
    for params in [
        json!({"plugin": "term", "size": size}),
        json!({"plugin": "term", "size": size, "deferred": true,
            "env": [{"name": "API_TOKEN", "value": "open-value"}]}),
    ] {
        call(
            &shell,
            cx,
            host,
            (OWNER, "term"),
            "core.session.open",
            params,
        )
        .expect("core.session.open");
    }
    (shell, cx)
}

/// token is the item that adds keys.token as the variable API_TOKEN.
fn token() -> Value {
    json!({"name": "API_TOKEN", "plugin": "keys", "key": "token"})
}

#[test]
fn session_secrets_refuses_in_its_order_before_any_read_or_request() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = opened(&mut app, &host);
    let before = calls(&host, "sidecarSend").len();
    let keys = (CONSUMER, "keys");
    let owner = (OWNER, "term");
    let form = "core.session.secrets secrets must be a non-empty array of {name, plugin, key}";
    let shape = "invalid params for core.session.secrets";
    let named = |index: usize| {
        format!(
            "core.session.secrets secrets[{index}] name must be a non-empty text without = or NUL"
        )
    };
    let cases = [
        // The shape of secrets, which the params schema of the declaration refuses with the texts of every registry.
        (
            keys,
            json!({"session": "s-missing"}),
            "command core.session.secrets: parameter secrets is required".to_string(),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": {"name": "A"}}),
            shape.to_string(),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [null]}),
            shape.to_string(),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [{"name": "A", "plugin": "keys"}]}),
            shape.to_string(),
        ),
        // The form of secrets, before the session: the session of these requests is not open.
        (
            keys,
            json!({"session": "s-missing", "secrets": []}),
            form.to_string(),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [{"name": "", "plugin": "keys", "key": "token"}]}),
            named(0),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [token(), {"name": "A=B", "plugin": "keys", "key": "token"}]}),
            named(1),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [{"name": "A\u{0}B", "plugin": "keys", "key": "token"}]}),
            named(0),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [{"name": "API_TOKEN", "plugin": "keys", "key": "token", "value": "x"}]}),
            "core.session.secrets secrets[0] has unknown member value".to_string(),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [{"name": "A", "plugin": "", "key": "token"}]}),
            "core.session.secrets secrets[0] plugin and key must be non-empty texts".to_string(),
        ),
        (
            keys,
            json!({"session": "s-missing", "secrets": [token(), {"name": "API_TOKEN", "plugin": "keys", "key": "empty"}]}),
            "core.session.secrets secret API_TOKEN is given twice".to_string(),
        ),
        // The session, before the settings: the caller of these requests is no consumer.
        (
            owner,
            json!({"session": "s-missing", "secrets": [token()]}),
            "session s-missing is not open".to_string(),
        ),
        (
            owner,
            json!({"session": "ses-plain", "secrets": [token()]}),
            "session ses-plain is not deferred".to_string(),
        ),
        // Each setting in its order, before any read.
        (
            keys,
            json!({"session": "ses-1", "secrets": [{"name": "A", "plugin": "keys", "key": "name"}, token()]}),
            "secret keys.name is not a declared secret setting".to_string(),
        ),
        (
            owner,
            json!({"session": "ses-1", "secrets": [token()]}),
            "secret keys.token is read by keys only".to_string(),
        ),
        (
            keys,
            json!({"session": "ses-1", "secrets": [token(), {"name": "B", "plugin": "keys", "key": "other"}]}),
            "secret keys.other is read by term only".to_string(),
        ),
    ];
    for (caller, params, refusal) in cases {
        assert_eq!(
            call(
                &shell,
                cx,
                &host,
                caller,
                "core.session.secrets",
                params.clone()
            ),
            Err(refusal),
            "{params}"
        );
    }
    assert_eq!(calls(&host, "secretGet"), Vec::<Value>::new());
    // After the reads: a setting without a stored value and a keychain failure send nothing.
    for (params, refusal) in [
        (
            json!({"session": "ses-1", "secrets": [token(), {"name": "EMPTY", "plugin": "keys", "key": "empty"}]}),
            "secret keys.empty has no stored value for variable EMPTY",
        ),
        (
            json!({"session": "ses-1", "secrets": [{"name": "BROKEN", "plugin": "keys", "key": "broken"}]}),
            "secret keys.broken: keychain is locked",
        ),
    ] {
        assert_eq!(
            call(&shell, cx, &host, keys, "core.session.secrets", params),
            Err(refusal.to_string())
        );
    }
    assert_eq!(calls(&host, "sidecarSend").len(), before);
}

#[test]
fn session_secrets_sends_the_read_values_in_one_env_message_under_the_owner() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = opened(&mut app, &host);
    let before = calls(&host, "sidecarSend").len();
    let params = json!({"session": "ses-1", "secrets": [token()]});
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            (CONSUMER, "keys"),
            "core.session.secrets",
            params.clone()
        ),
        Ok(json!({}))
    );
    assert_eq!(
        calls(&host, "secretGet"),
        [json!({"plugin": "keys", "key": "token"})]
    );
    let sent = calls(&host, "sidecarSend")[before..].to_vec();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["surface"], OWNER);
    assert_eq!(
        sent[0]["body"],
        json!({"operation": "env", "session": "ses-1", "env": [{"name": "API_TOKEN", "value": VALUE}]})
    );
    // The owner starts the session as before; a later request is refused as started.
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            (OWNER, "term"),
            "core.session.start",
            json!({"session": "ses-1"})
        ),
        Ok(json!({"session": "ses-1"}))
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &host,
            (CONSUMER, "keys"),
            "core.session.secrets",
            params
        ),
        Err("session ses-1 has started".to_string())
    );
    // No event of the window and no status holds the value.
    let events = serde_json::to_string(&host.lock().expect("the host").events).expect("the events");
    assert!(!events.contains(VALUE), "an event holds the secret value");
    let changed: Changed = Rc::new(|_, _| {});
    let status = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.sessions"}), &changed)
            })
        })
        .unwrap_or_else(|refusal| panic!("the status core.sessions: {refusal:?}"));
    assert!(
        !status.to_string().contains(VALUE),
        "core.sessions holds the secret value"
    );
}
