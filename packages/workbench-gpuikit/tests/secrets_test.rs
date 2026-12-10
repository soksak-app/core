//! The secret settings of a loaded plugin ([secret settings](../../../docs/spec/settings.md#secret-settings)): when the settings
//! page opens the window reads the stored state of every declared secret key with `secretGet`, `core.settings.secret.set` and
//! `core.settings.secret.clear` write and remove the keychain item with `secretSet` and `secretDelete`, `core.settings.secret.read`
//! answers `{value}` to the consumer, and the status `core.settings.secret` reports `set` or `unset` for each key with a state, never
//! the value. The fixture keychain answers `secretGet` with `{found, value}`, as the host does.

use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    registry::{self, Changed},
    shell::{Model, Project, Shell},
};

/// Host is the keychain of the host of a test by `<plugin>/<key>`, the calls of the window to it in order, whether the platform of
/// the host has no keychain, and the replies of the window to view calls and to exposure requests.
#[derive(Default)]
struct Host {
    keychain: BTreeMap<String, String>,
    calls: Vec<String>,
    unsupported: bool,
    replies: Vec<Value>,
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

/// answer answers the call name of the window from host: it records the replies of the window to view calls and to exposure
/// requests, opens a project in this window from a readable folder and answers a preparation of the views with no placement; the
/// keychain calls read, write and remove its items, fail with `locked` for the key broken, and fail with `not implemented on
/// windows` on a host without a keychain.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().map_err(|error| error.to_string())?;
    match name {
        "viewReply" => {
            host.replies.push(argument);
            return Ok(Value::Null);
        }
        "exposureReply" => {
            let text = argument.as_str().ok_or("the reply is no text")?;
            host.replies
                .push(serde_json::from_str(text).map_err(|error| error.to_string())?);
            return Ok(Value::Null);
        }
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => return Ok(Value::Null),
        "projectOpen" => return Ok(json!({"local": true, "staged": true})),
        "projectFolder" => return Ok(json!({"root": argument, "identity": "1:1"})),
        "syncSurfaces" => {
            return Ok(
                json!({"ticket": 4, "placements": [], "chrome": {"controls": null, "row": 38}}),
            );
        }
        _ => {}
    }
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
        // The host answers secretGet with {found, value}, and found false with the empty text without an item
        // (`settings.secret.host-calls`).
        "secretGet" => Ok(host.keychain.get(&item).map_or(
            json!({"found": false, "value": ""}),
            |value| json!({"found": true, "value": value}),
        )),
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
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, &[manifest()]).expect("the declared model");
    open_model(app, host, model)
}

/// open_model opens the window of open whose shell shows model.
fn open_model(
    app: &mut TestAppContext,
    host: Shared,
    model: Model,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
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
/// Clear runs core.settings.secret.clear.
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

/// view_call sends the view call command with params from a view of plugin, runs the window until it rests and returns the result or
/// the error message of the reply of that call.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    (plugin, id): (&str, u64),
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": "v1", "plugin": plugin, "generation": 1, "id": id, "command": command, "params": params});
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

/// core.settings.secret.read answers {value} only to its consumer: a view of notes reads the stored value of token and null for
/// spare, which has none, and another plugin and the workbench itself are refused with `secret <plugin>.<key> is read by <consumer>
/// only`; a write whose keychain call fails answers the error that the window shows at the place of the key.
#[test]
fn only_the_consumer_reads_a_secret() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock()
        .expect("the host")
        .keychain
        .insert("notes/token".to_string(), "s3cret".to_string());
    let (shell, _, cx) = open(&mut app, host.clone());
    let read = |key: &str| json!({"plugin": "notes", "key": key});
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            ("notes", 1),
            "core.settings.secret.read",
            read("token")
        ),
        Ok(json!({"value": "s3cret"}))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            ("notes", 2),
            "core.settings.secret.read",
            read("spare")
        ),
        Ok(json!({"value": null}))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            ("other", 3),
            "core.settings.secret.read",
            read("token")
        ),
        Err("secret notes.token is read by notes only".to_string())
    );
    assert_eq!(
        run(&shell, cx, "core.settings.secret.read", read("token")),
        ["core.settings.secret.read: secret notes.token is read by notes only"]
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            ("notes", 4),
            "core.settings.secret.set",
            json!({"plugin": "notes", "key": "broken", "value": "x"})
        ),
        Err("locked".to_string())
    );
    assert_eq!(
        status(&shell, cx),
        json!({"notes.token": "set", "notes.spare": "unset"})
    );
}

/// views opens a window whose shown project holds the card a with the view a1 of notes and the card b with the view b1 of other,
/// and returns its shell once the window placed both views.
fn views(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    let view = json!({"composition": {"kind": "view", "page": "index.html"}});
    let mut notes = manifest();
    notes["mark"] = json!("N");
    notes["icon"] = json!("<path d=\"M0 0h16v16H0z\"/>");
    notes["surface"] = view.clone();
    let other = json!({"id": "other", "name": "Other", "mark": "O", "icon": "<path d=\"M0 0h16v16H0z\"/>", "surface": view});
    let card = |card: &str, tab: &str, plugin: &str| {
        json!({"share": 0.5, "node": {"card": card, "data": {"activeId": tab, "tabs": [
            {"id": tab, "plugin": plugin, "title": tab, "role": null, "origin": {"directory": null}}
        ]}}})
    };
    let state =
        json!({"root": {"cut": "x", "kids": [card("a", "a1", "notes"), card("b", "b1", "other")]}});
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &[notes, other]).expect("the declared model");
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "project p".to_string(),
        root: "/projects/p".to_string(),
        pinned: true,
        settings: Map::new(),
        record: json!({"identity": "1:1", "activeSpaceId": "s1", "spaces": [
            {"id": "s1", "title": "space 1", "layout": {"state": state, "leader": "a", "lastCard": 1}}
        ]}),
    }];
    let (shell, binder, cx) = open_model(app, host, model);
    act(&binder, cx, "core.home.open", 0, json!({"action": "click"}));
    redraw(cx);
    (shell, cx)
}

/// request sends the exposure request command.run of command with params from the process of the view surface, runs the window
/// until it rests and returns the result or the error message of the reply of the request id.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    (surface, id): (&str, u64),
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let request = json!({"id": id, "method": "command.run", "params": {
        "name": command, "params": params, "caller": {"kind": "surface", "surface": surface}
    }});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    redraw(cx);
    redraw(cx);
    let reply = host
        .lock()
        .expect("the host")
        .replies
        .iter()
        .find(|reply| reply["id"] == json!(id))
        .cloned()
        .unwrap_or_else(|| panic!("no reply to the request {id} {command}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// A forwarded command.run names the view surface of its process as its caller, and the plugin of that surface is the caller of
/// core.settings.secret.read: the process of the view of notes reads the value of token, and the process of the view of other and a
/// surface that the window did not place are refused.
#[test]
fn a_forwarded_read_answers_the_consumer_of_its_surface_only() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    host.lock()
        .expect("the host")
        .keychain
        .insert("notes/token".to_string(), "s3cret".to_string());
    let (shell, cx) = views(&mut app, host.clone());
    let read = json!({"plugin": "notes", "key": "token"});
    let refused = Err("secret notes.token is read by notes only".to_string());
    assert_eq!(
        request(
            &shell,
            cx,
            &host,
            ("a1", 1),
            "core.settings.secret.read",
            read.clone()
        ),
        Ok(json!({"value": "s3cret"}))
    );
    assert_eq!(
        request(
            &shell,
            cx,
            &host,
            ("b1", 2),
            "core.settings.secret.read",
            read.clone()
        ),
        refused
    );
    assert_eq!(
        request(
            &shell,
            cx,
            &host,
            ("z9", 3),
            "core.settings.secret.read",
            read
        ),
        refused
    );
}
