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
    binder::{Binder, Element},
    host_calls::Calls,
    registry::{self, Changed},
    shell::{Model, Shell},
};

/// Host is the keychain of the host of a test by `<plugin>/<key>`, the calls of the window to it in order, and whether the
/// platform of the host has no keychain.
#[derive(Default)]
struct Host {
    keychain: BTreeMap<String, String>,
    calls: Vec<String>,
    unsupported: bool,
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

/// answer answers the call name of the window from host: the keychain calls read, write and remove its items, fail with `locked`
/// for the key broken, and fail with `not implemented on windows` on a host without a keychain.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().map_err(|error| error.to_string())?;
    if !name.starts_with("secret") {
        return Ok(Value::Null);
    }
    host.calls.push(name.to_string());
    if host.unsupported {
        return Err("not implemented on windows".to_string());
    }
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

/// open opens a window of 1200 by 2000 whose model loads the plugin notes and whose host is host, and returns its shell and its
/// binder.
fn open(
    app: &mut TestAppContext,
    host: Shared,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, &[manifest()]).expect("the declared model");
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(2000.)));
    cx.run_until_parked();
    (shell, binder, cx)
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

/// named returns the elements of name in the last frame.
fn named(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .collect()
}

/// act runs element.act with fields on the element of name at index in the last frame and draws the next frame.
fn act(
    binder: &Rc<Binder>,
    cx: &mut VisualTestContext,
    name: &str,
    index: usize,
    mut fields: Value,
) {
    fields["name"] = json!(name);
    fields["index"] = json!(index);
    cx.update(|window, cx| registry::answer(binder, "element.act", &fields, window, cx))
        .unwrap_or_else(|refusal| panic!("{name} {index}: {refusal:?}"));
    redraw(cx);
}

/// plugin_page opens the settings tab on the plugin page of notes and draws it.
fn plugin_page(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    run(shell, cx, "core.settings.open", json!({}));
    run(
        shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "notes"}),
    );
    redraw(cx);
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
    let (shell, _, cx) = open(&mut app, host.clone());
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
    let (shell, _, cx) = open(&mut app, host.clone());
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

/// The plugin page draws a secret row for each secret key: the masked field core.settings-tab.secret, the badge
/// core.settings-tab.secret-state only for a key with a state, and the buttons core.settings-tab.secret-set and
/// core.settings-tab.secret-clear; Enter in the field sends the typed text with core.settings.secret.set and empties the field, and
/// 지우기 runs core.settings.secret.clear.
#[test]
fn the_secret_row_sets_and_clears_its_key() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock()
        .expect("the host")
        .keychain
        .insert("notes/token".to_string(), "s3cret".to_string());
    let (shell, binder, cx) = open(&mut app, host.clone());
    plugin_page(&shell, cx);
    let fields = named(&binder, "core.settings-tab.secret");
    assert_eq!(fields.len(), 3);
    assert!(fields.iter().all(|field| field.role == Some("textbox")));
    assert_eq!(named(&binder, "core.settings-tab.secret-state").len(), 2);
    assert_eq!(named(&binder, "core.settings-tab.secret-set").len(), 3);
    assert_eq!(named(&binder, "core.settings-tab.secret-clear").len(), 3);

    act(
        &binder,
        cx,
        "core.settings-tab.secret",
        1,
        json!({"action": "input", "value": "abc"}),
    );
    act(
        &binder,
        cx,
        "core.settings-tab.secret-clear",
        0,
        json!({"action": "click"}),
    );
    assert_eq!(
        host.lock().expect("the host").keychain,
        BTreeMap::from([("notes/spare".to_string(), "abc".to_string())])
    );
    assert_eq!(
        status(&shell, cx),
        json!({"notes.token": "unset", "notes.spare": "set"})
    );
    let typed = cx.update(|_, cx| {
        shell.read(cx).fields().settings_secrets["notes.spare"]
            .state()
            .read(cx)
            .value()
    });
    assert_eq!(typed.as_ref(), "", "the field keeps no typed text");
}

/// On a platform without a keychain the read of each key fails with `not implemented on <os>`, which goes through the error display
/// path, and each secret row draws its field and both buttons disabled.
#[test]
fn a_platform_without_a_keychain_disables_the_secret_rows() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock().expect("the host").unsupported = true;
    let (shell, binder, cx) = open(&mut app, host.clone());
    let errors = run(&shell, cx, "core.settings.open", json!({}));
    assert_eq!(errors.len(), 3);
    assert!(
        errors
            .iter()
            .all(|error| error.ends_with(": not implemented on windows"))
    );
    plugin_page(&shell, cx);
    let fields = named(&binder, "core.settings-tab.secret");
    assert_eq!(fields.len(), 3);
    assert!(fields.iter().all(|field| field.value.is_none()));
    assert!(
        named(&binder, "core.settings-tab.secret-set")
            .into_iter()
            .chain(named(&binder, "core.settings-tab.secret-clear"))
            .all(|button| button.press.is_none())
    );
    assert!(named(&binder, "core.settings-tab.secret-state").is_empty());
}
