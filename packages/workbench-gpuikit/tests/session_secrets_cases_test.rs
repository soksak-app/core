//! The shared cases of `core.session.secrets` (`docs/spec/cases/session-secrets.json`,
//! [owned sessions](../../../docs/spec/plugins.md#owned-sessions), [secret settings](../../../docs/spec/settings.md#secret-settings),
//! [owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)) run against the gpuikit shell: each case
//! is one named test that opens a window whose owner opened ses-plain and the deferred ses-1, runs the request of the case from its
//! caller, and compares the answer, the keychain reads in their order and the one env message under the owner surface with the case;
//! no event and no status of the window holds a value. One more test runs the shapes that the params schema of the declaration refuses.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};
use support::cases::{Case, CaseFile, List, load};

/// SIDECAR is the persistent sidecar of the plugin term, which declares sessions.
const SIDECAR: &str = "@scope/term-sidecar";
/// OWNER is the surface of term that opens the sessions, and CONSUMER the surface of the plugin keys, whose settings are those of the
/// case file.
const OWNER: (&str, &str) = ("service/main/term", "term");
const CONSUMER: (&str, &str) = ("tab-keys", "keys");
/// PATH is the shared case file.
const PATH: &str = "session-secrets.json";

fn main() {
    let arguments = Arguments::from_args();
    let lists = [List {
        name: "cases",
        fields: &["caller", "started", "params", "error", "reads", "env"],
    }];
    let trials = match load(
        PATH,
        &lists,
        &["settings", "keychain", "accounts", "accountKeys"],
    ) {
        Ok(file) => {
            let file = Arc::new(file);
            let mut trials: Vec<Trial> = (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!(
                        "{PATH}: {}: {}",
                        file.cases[index].list, file.cases[index].name
                    );
                    Trial::test(name, move || {
                        answered(&file, &file.cases[index]).map_err(Failed::from)
                    })
                })
                .collect();
            trials.push(Trial::test(
                "session_secrets_refuses_the_shape_of_its_declaration",
                move || refused_shapes(&file).map_err(Failed::from),
            ));
            trials
        }
        Err(error) => vec![Trial::test(PATH.to_string(), move || {
            Err(Failed::from(error))
        })],
    };
    libtest_mimic::run(&arguments, trials).exit();
}

/// Host is the host of a test: each call of the window but `log` in order, the events that the window wrote through `log`, the
/// answers of the keychain of the case file by setting, the answers of `accountKeyGet` by item `<plugin>/account/<id>`, and the
/// account records of the plugin keys.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    events: Vec<Value>,
    keychain: Map<String, Value>,
    account_keys: Map<String, Value>,
    records: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// records returns the account records of the plugin keys from the accounts of the case file: `{id, kind}` for an account of a kind
/// and `{id, kind, models: []}` for an account of a custom provider ([custom providers](../../../docs/spec/plugins.md#custom-providers)).
fn records(file: &CaseFile) -> Result<Vec<Value>, String> {
    let accounts = file.shared["accounts"]
        .as_array()
        .ok_or("the accounts of the case file are not a list")?;
    Ok(accounts
        .iter()
        .map(|account| match account["provider"].is_null() {
            true => json!({"id": account["id"], "kind": account["kind"]}),
            false => json!({"id": account["id"], "kind": account["kind"], "models": []}),
        })
        .collect())
}

/// manifest returns the plugin keys, whose settings are the settings of the case file and whose accounts declare the kind claude and
/// the providers of the accounts of the case file.
fn manifest(file: &CaseFile) -> Result<Value, String> {
    let settings = file.shared["settings"]
        .as_array()
        .ok_or("the settings of the case file are not a list")?;
    let items: Vec<Value> = settings
        .iter()
        .map(|setting| {
            let key = &setting["key"];
            match setting["kind"].as_str() {
                Some("secret") => {
                    json!({"component": "Text", "kind": "secret", "consumer": setting["consumer"],
                    "key": key, "label": key})
                }
                _ => json!({"component": "Text", "kind": setting["kind"], "key": key, "label": key,
                    "maxLength": 40, "default": "keys"}),
            }
        })
        .collect();
    let accounts = file.shared["accounts"]
        .as_array()
        .ok_or("the accounts of the case file are not a list")?;
    let providers: Vec<Value> = accounts
        .iter()
        .filter_map(|account| account["provider"].as_str())
        .map(|provider| {
            let interface = match provider.ends_with("codex") {
                true => "codex",
                false => "claude",
            };
            json!({"id": provider, "label": provider, "interface": interface, "base": "https://gateway.example"})
        })
        .collect();
    let program = json!({"program": "plugin:bin/account", "args": [{"pattern": "[a-z-]+"}, {"pattern": ".+"}]});
    Ok(json!({
        "id": "keys",
        "name": "Keys",
        "accounts": {
            "kinds": [{"value": "claude", "label": "Claude"}, {"value": "codex", "label": "Codex"}],
            "programs": {"status": "status", "login": "login", "logout": "logout"},
            "providers": providers,
        },
        "programs": {"status": program, "login": program, "logout": program},
        "data": {"accounts": {"scope": "plugin", "default": [], "schema": {"type": "array"}}},
        "settings": [{
            "id": "main",
            "label": "키",
            "description": "키 설정.",
            "sections": [{"id": "keys", "label": "키", "items": items}]
        }]
    }))
}

/// answer answers the host call name with argument for host: the sidecar opens ses-1 for a deferred open and ses-plain for any other
/// and answers every other message with its session, and the keychain answers `secretGet` as the host does, with the entry of the case
/// file, `{found, value}` or the error, and `{found: false, value: ""}` for a setting without an entry.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().expect("the host");
    if name == "log" {
        let events = argument["events"]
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
        "workspace" if argument["kind"] == "snapshot" => Ok(json!({"projects": [], "common": {},
            "pluginData": {"keys": {"accounts": {"format": 1, "value": host.records}}}})),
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
        // The key of an account answers as the host answers accountKeyGet: the entry of the case file, or no stored key.
        "accountKeyGet" => {
            let item = format!(
                "{}/account/{}",
                argument["plugin"].as_str().unwrap_or_default(),
                argument["id"].as_str().unwrap_or_default()
            );
            Ok(host
                .account_keys
                .get(&item)
                .cloned()
                .unwrap_or(json!({"found": false, "value": ""})))
        }
        "secretGet" => {
            let setting = format!(
                "{}.{}",
                argument["plugin"].as_str().unwrap_or_default(),
                argument["key"].as_str().unwrap_or_default()
            );
            match host.keychain.get(&setting) {
                Some(entry) => match entry.get("error") {
                    Some(error) => Err(error.as_str().unwrap_or_default().to_string()),
                    None => Ok(entry.clone()),
                },
                None => Ok(json!({"found": false, "value": ""})),
            }
        }
        _ => Ok(Value::Null),
    }
}

/// open opens a window whose plugin term declares sessions with the sidecar SIDECAR, which loads the plugin keys of file and whose
/// host is host, and draws a frame.
fn open<'a>(
    app: &'a mut TestAppContext,
    file: &CaseFile,
    host: Shared,
) -> Result<(Entity<Shell>, &'a mut VisualTestContext), String> {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[manifest(file)?])?;
    model.sessions.plugins = [("term".to_string(), vec![SIDECAR.to_string()])].into();
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    Ok((shell, cx))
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
) -> Result<Result<Value, String>, String> {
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
        .ok_or_else(|| format!("no reply to the view call {id} {command}"))?;
    Ok(match reply.get("error") {
        Some(error) => Err(error["message"].as_str().unwrap_or_default().to_string()),
        None => Ok(reply["result"].clone()),
    })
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

/// reads returns the keychain reads of the window in their order: a read of a secret setting as `<plugin>.<key>` and a read of the key
/// of an account with `accountKeyGet` as `<plugin>/account/<id>`, as the case file names them.
fn reads(host: &Shared) -> Vec<Value> {
    host.lock()
        .expect("the host")
        .calls
        .iter()
        .filter_map(|(name, argument)| {
            let text = |member: &str| argument[member].as_str().unwrap_or_default().to_string();
            match name.as_str() {
                "secretGet" => Some(json!(format!("{}.{}", text("plugin"), text("key")))),
                "accountKeyGet" => Some(json!(format!("{}/account/{}", text("plugin"), text("id")))),
                _ => None,
            }
        })
        .collect()
}

/// opened returns a new host with the keychain of file, and opens the window and, from the owner, ses-plain, a session that starts at
/// once, and ses-1, a deferred session with the env API_TOKEN of its open.
fn opened<'a>(
    app: &'a mut TestAppContext,
    file: &CaseFile,
) -> Result<(Shared, Entity<Shell>, &'a mut VisualTestContext), String> {
    let host = Shared::default();
    host.lock().expect("the host").keychain = file.shared["keychain"]
        .as_object()
        .cloned()
        .ok_or("the keychain of the case file is not an object")?;
    host.lock().expect("the host").account_keys = file.shared["accountKeys"]
        .as_object()
        .cloned()
        .ok_or("the account keys of the case file are not an object")?;
    host.lock().expect("the host").records = records(file)?;
    let (shell, cx) = open(app, file, host.clone())?;
    // The window reads the plugin keys, which hold the account records of keys, from the snapshot.
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    let size = json!({"width": 640.0, "height": 384.0, "scale": 2.0});
    for params in [
        json!({"plugin": "term", "size": size}),
        json!({"plugin": "term", "size": size, "deferred": true,
            "env": [{"name": "API_TOKEN", "value": "open-value"}]}),
    ] {
        call(&shell, cx, &host, OWNER, "core.session.open", params)?
            .map_err(|error| format!("core.session.open: {error}"))?;
    }
    Ok((host, shell, cx))
}

/// answered runs the request of case from its caller, after the owner started ses-1 when the case says so, and compares its answer,
/// the keychain reads and the env message with the case.
// contract: session.secrets.refusals-and-env
fn answered(file: &CaseFile, case: &Case) -> Result<(), String> {
    let mut app = TestAppContext::single();
    let (host, shell, cx) = opened(&mut app, file)?;
    if case.fields["started"] == true {
        let started = call(
            &shell,
            cx,
            &host,
            OWNER,
            "core.session.start",
            json!({"session": "ses-1"}),
        )?;
        if started != Ok(json!({"session": "ses-1"})) {
            return Err(format!("core.session.start answered {started:?}"));
        }
    }
    let caller = match case.fields["caller"].as_str() {
        Some("owner") => OWNER,
        Some("consumer") => CONSUMER,
        other => return Err(format!("unknown caller {other:?}")),
    };
    let reads_before = reads(&host).len();
    let sent_before = calls(&host, "sidecarSend").len();
    let params = case.fields["params"].clone();
    let answer = call(&shell, cx, &host, caller, "core.session.secrets", params)?;
    let expected = match case.fields["error"].as_str() {
        Some(error) => Err(error.to_string()),
        None => Ok(json!({})),
    };
    if answer != expected {
        return Err(format!("the answer is {answer:?}, not {expected:?}"));
    }
    let reads: Vec<Value> = reads(&host)[reads_before..].to_vec();
    if json!(reads) != case.fields["reads"] {
        return Err(format!(
            "the window read {reads:?}, not {}",
            case.fields["reads"]
        ));
    }
    let sent = calls(&host, "sidecarSend")[sent_before..].to_vec();
    let env = &case.fields["env"];
    if env.is_null() {
        return match sent.is_empty() {
            true => Ok(()),
            false => Err(format!("the window sent {sent:?}")),
        };
    }
    let message = json!({"operation": "env", "session": "ses-1", "env": env});
    if sent.len() != 1 || sent[0]["surface"] != OWNER.0 || sent[0]["body"] != message {
        return Err(format!(
            "the window sent {sent:?}, not {message} under {}",
            OWNER.0
        ));
    }
    // No event of the window and no status holds a value that the window sent.
    let events = serde_json::to_string(&host.lock().expect("the host").events)
        .map_err(|error| error.to_string())?;
    let changed: Changed = Rc::new(|_, _| {});
    let status = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.sessions"}), &changed)
            })
        })
        .map_err(|refusal| format!("the status core.sessions: {refusal:?}"))?
        .to_string();
    for variable in env.as_array().into_iter().flatten() {
        let value = variable["value"].as_str().unwrap_or_default();
        if events.contains(value) || status.contains(value) {
            return Err(format!(
                "an event or core.sessions holds the value of {}",
                variable["name"]
            ));
        }
    }
    Ok(())
}

/// refused_shapes runs the shapes of secrets that the params schema of the declaration refuses with the texts of every registry,
/// before the command runs, so no keychain read and no sidecar message follows.
fn refused_shapes(file: &CaseFile) -> Result<(), String> {
    let mut app = TestAppContext::single();
    let (host, shell, cx) = opened(&mut app, file)?;
    let sent_before = calls(&host, "sidecarSend").len();
    let shape = "invalid params for core.session.secrets";
    for (params, refusal) in [
        (
            json!({"session": "ses-missing"}),
            "command core.session.secrets: parameter secrets is required",
        ),
        (
            json!({"session": "ses-missing", "secrets": {"name": "A"}}),
            shape,
        ),
        (json!({"session": "ses-missing", "secrets": [null]}), shape),
        (
            json!({"session": "ses-missing", "secrets": [{"name": "A", "key": "token"}]}),
            shape,
        ),
    ] {
        let answer = call(
            &shell,
            cx,
            &host,
            CONSUMER,
            "core.session.secrets",
            params.clone(),
        )?;
        if answer != Err(refusal.to_string()) {
            return Err(format!("{params} answered {answer:?}, not {refusal}"));
        }
    }
    if !reads(&host).is_empty() || calls(&host, "sidecarSend").len() != sent_before {
        return Err("a refused shape read the keychain or sent a message".to_string());
    }
    Ok(())
}
