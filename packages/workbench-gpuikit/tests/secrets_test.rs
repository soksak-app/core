//! The secret settings of a loaded plugin ([secret settings](../../../docs/spec/settings.md#secret-settings)): when the settings
//! page opens the window reads the stored state of every declared secret key with `secretGet`, `core.settings.secret.set` and
//! `core.settings.secret.clear` write and remove the keychain item with `secretSet` and `secretDelete`, and the status
//! `core.settings.secret` reports `set` or `unset` for each key with a state, never the value.

use std::{
    collections::BTreeMap,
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

/// Host is the keychain of the host of a test by `<plugin>/<key>`, and the calls of the window to it in order.
#[derive(Default)]
struct Host {
    keychain: BTreeMap<String, String>,
    calls: Vec<String>,
}

type Shared = Arc<Mutex<Host>>;

/// manifest returns the plugin notes, whose settings page declares the secret keys token, spare and broken, whose keychain item the
/// host cannot reach, and the text key title.
fn manifest() -> Value {
    let secret = |key: &str| json!({"component": "Text", "kind": "secret", "consumer": "notes", "key": key, "label": key});
    json!({
        "id": "notes",
        "name": "Notes",
        "settings": [{
            "id": "main",
            "label": "노트",
            "description": "노트 설정.",
            "sections": [{
                "id": "keys",
                "label": "키",
                "items": [
                    secret("token"),
                    secret("spare"),
                    secret("broken"),
                    {"component": "Text", "kind": "text", "key": "title", "label": "제목", "maxLength": 40,
                     "default": "Notes"}
                ]
            }]
        }]
    })
}

/// answer answers the call name of the window from host: the keychain calls read, write and remove its items, and fail with
/// `locked` for the key broken.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().map_err(|error| error.to_string())?;
    if !name.starts_with("secret") {
        return Ok(Value::Null);
    }
    host.calls.push(name.to_string());
    let item = format!(
        "{}/{}",
        argument["plugin"].as_str().unwrap_or_default(),
        argument["key"].as_str().unwrap_or_default()
    );
    if item == "notes/broken" {
        return Err("locked".to_string());
    }
    match name {
        "secretGet" => Ok(host
            .keychain
            .get(&item)
            .map_or(Value::Null, |value| json!(value))),
        "secretSet" => {
            let value = argument["value"].as_str().ok_or("no value")?.to_string();
            host.keychain.insert(item, value);
            Ok(Value::Null)
        }
        "secretDelete" => {
            host.keychain.remove(&item);
            Ok(Value::Null)
        }
        _ => Err(format!("no host call {name}")),
    }
}

/// open opens a window whose model loads the plugin notes and whose host is host, and draws a frame.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, &[manifest()]).expect("the declared model");
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, cx)
}

/// run runs command with params as a press does and returns the errors that the window shows after it as `<place>: <text>`.
fn run(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Vec<String> {
    let before = cx.update(|_, cx| shell.read(cx).model().failures.len());
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| {
        shell.read(cx).model().failures[before..]
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    })
}

/// status reads the status core.settings.secret.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status(
                "status.get",
                &json!({"name": "core.settings.secret"}),
                &changed,
            )
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.settings.secret: {refusal:?}"))
}

/// Opening the settings page reads every declared secret key: a stored item is set, a missing one unset, and a key whose read fails
/// has no state and shows its error at the place of the key; a set and a clear then write the keychain and the state, and a failed
/// write keeps the state.
#[test]
fn the_settings_page_reads_the_secrets_and_the_commands_write_them() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock()
        .expect("the host")
        .keychain
        .insert("notes/token".to_string(), "s3cret".to_string());
    let (shell, cx) = open(&mut app, host.clone());
    assert_eq!(
        status(&shell, cx),
        json!({}),
        "no key has a state before the page opens"
    );

    let errors = run(&shell, cx, "core.settings.open", json!({}));
    assert_eq!(errors, ["secret notes.broken: locked"]);
    assert_eq!(
        status(&shell, cx),
        json!({"notes.token": "set", "notes.spare": "unset"})
    );

    let errors = run(
        &shell,
        cx,
        "core.settings.secret.set",
        json!({"plugin": "notes", "key": "spare", "value": "abc"}),
    );
    assert!(errors.is_empty(), "{errors:?}");
    let errors = run(
        &shell,
        cx,
        "core.settings.secret.clear",
        json!({"plugin": "notes", "key": "token"}),
    );
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        status(&shell, cx),
        json!({"notes.token": "unset", "notes.spare": "set"})
    );
    assert_eq!(
        host.lock().expect("the host").keychain,
        BTreeMap::from([("notes/spare".to_string(), "abc".to_string())])
    );

    let errors = run(
        &shell,
        cx,
        "core.settings.secret.set",
        json!({"plugin": "notes", "key": "broken", "value": "x"}),
    );
    assert_eq!(errors, ["secret notes.broken: locked"]);
    assert!(status(&shell, cx).get("notes.broken").is_none());
}

/// A key that is not a declared secret setting is refused before the keychain is called.
#[test]
fn a_key_that_is_no_secret_is_refused_before_the_keychain() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = open(&mut app, host.clone());
    let errors = run(
        &shell,
        cx,
        "core.settings.secret.set",
        json!({"plugin": "notes", "key": "title", "value": "x"}),
    );
    assert_eq!(
        errors,
        ["core.settings.secret.set: secret notes.title is not a declared secret setting"]
    );
    let errors = run(
        &shell,
        cx,
        "core.settings.secret.clear",
        json!({"plugin": "other", "key": "token"}),
    );
    assert_eq!(
        errors,
        ["core.settings.secret.clear: secret other.token is not a declared secret setting"]
    );
    assert!(host.lock().expect("the host").calls.is_empty());
}
