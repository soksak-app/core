//! The plugin commands of a window ([plugin commands](../../../docs/spec/settings.md#plugin-commands)): the operations of
//! `pluginsRun` with their record in `core.plugins`, `core.plugins.update-all`, `core.plugins.replace`, `core.plugins.registry`,
//! `core.plugins.browse`, `core.plugins.show-updates` and the confirmation of the removal of a plugin.

#[path = "support/roles.rs"]
mod roles;

use std::{
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    registry::{self, Changed},
    shell::{Confirm, Model, Shell},
};

/// Host is the host of a test window: its calls in order with their arguments, the errors with which it refuses a call by the name
/// of the call and its plugin, `<call> <plugin>`, and the replies of the window to its requests.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
    refused: HashMap<String, String>,
    replies: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// state returns the answer of `pluginsState` for core 1.0.0 whose installed plugins alpha, beta and gamma 1.0.0 have the update
/// 1.1.0 in the index.
fn state() -> Value {
    let installed =
        json!({"version": "1.0.0", "path": "/plugins/x/1.0.0", "enabled": true, "sidecars": {}});
    let entry = |id: &str| {
        json!({"id": id, "package": format!("@x/{id}"), "name": id, "description": id, "license": "MIT",
               "repository": "https://example.com/x", "maker": "soksak", "categories": [], "updated": "2026-12-01",
               "installs": 1, "versions": [{"version": "1.1.0", "release": {"url": "https://example.com/x.tgz",
               "sha256": "0".repeat(64)}, "engines": {"soksak": "^1.0.0"}, "sidecars": {}, "plugins": {}}]})
    };
    json!({"core": "1.0.0", "registry": "https://example.com/index.json", "folders": 3, "firstRun": false, "starter": null,
           "held": [], "installed": {"format": 3, "sidecars": {},
           "plugins": {"alpha": installed, "beta": installed, "gamma": installed}},
           "index": {"format": 4, "plugins": [entry("alpha"), entry("beta"), entry("gamma")], "sidecars": [], "packs": [],
                     "revoked": {"plugins": [], "sidecars": []}}})
}

/// answer answers the call name of the window with argument from host.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().map_err(|error| error.to_string())?;
    if name == "exposureReply" {
        let text = argument.as_str().ok_or("the reply is no text")?;
        let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
        host.replies.push(reply);
        return Ok(Value::Null);
    }
    host.calls.push((name.to_string(), argument.clone()));
    let refused = format!("{name} {}", argument["plugin"].as_str().unwrap_or_default());
    if let Some(error) = host.refused.get(&refused) {
        return Err(error.clone());
    }
    match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "pluginsState" => Ok(state()),
        "sidecarsOutdated" => Ok(json!([])),
        "pluginsRun" => Ok(json!({"plugin": argument["plugin"]})),
        "pluginsUseRegistry" => Ok(json!({"index": argument["index"]})),
        _ => Ok(Value::Null),
    }
}

/// open opens a window whose host is host and returns its shell.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, _, cx) = open_bound(app, host);
    (shell, cx)
}

/// open_bound opens a window whose host is host and returns its shell and the binder of its elements.
fn open_bound(
    app: &mut TestAppContext,
    host: Shared,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, &[]).expect("the declared model");
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let binder = Rc::new(Binder::default());
    let bound = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(bound, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, binder, cx)
}

/// redraw runs the window on and draws its next frame.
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

/// click clicks the element of name at index in the last frame and draws the next frame.
fn click(binder: &Rc<Binder>, cx: &mut VisualTestContext, name: &str, index: usize) {
    let fields = json!({"name": name, "index": index, "action": "click"});
    cx.update(|window, cx| registry::answer(binder, "element.act", &fields, window, cx))
        .unwrap_or_else(|refusal| panic!("{name} {index}: {refusal:?}"));
    redraw(cx);
}

/// start runs command with params as a press does, without running the window on.
fn start(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
}

/// run runs command with params as a press does and returns the errors that the window shows after it as `<place>: <text>`.
fn run(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Vec<String> {
    let before = cx.update(|_, cx| shell.read(cx).model().failures.len());
    start(shell, cx, command, params);
    cx.run_until_parked();
    cx.update(|_, cx| {
        shell.read(cx).model().failures[before..]
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    })
}

/// made returns the calls name of host, in their order, each with its argument, and forgets every call.
fn made(host: &Shared, name: &str) -> Vec<Value> {
    let mut host = host.lock().expect("the host");
    let made = host
        .calls
        .iter()
        .filter(|(call, _)| call == name)
        .map(|(_, argument)| argument.clone())
        .collect();
    host.calls.clear();
    made
}

/// plugins reads the status core.plugins.
fn plugins(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.plugins"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.plugins: {refusal:?}"))
}

/// A plugin command runs `pluginsRun` with its action, its plugin and `end` when given, and `core.plugins` records the operation as
/// running before the call and done or failed after it; a failure shows at the place of the command, and an operation while another
/// one runs is refused before the host.
#[test]
fn a_plugin_command_runs_its_operation_and_records_it() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = open(&mut app, host.clone());
    made(&host, "pluginsRun");
    assert_eq!(plugins(&shell, cx)["operation"], Value::Null);

    start(
        &shell,
        cx,
        "core.plugins.enable",
        json!({"plugin": "beta", "end": true}),
    );
    assert_eq!(
        plugins(&shell, cx)["operation"],
        json!({"action": "enable", "plugin": "beta", "state": "running", "error": null})
    );
    start(
        &shell,
        cx,
        "core.plugins.disable",
        json!({"plugin": "alpha"}),
    );
    cx.run_until_parked();
    assert_eq!(
        made(&host, "pluginsRun"),
        [json!({"action": "enable", "plugin": "beta", "end": true})]
    );
    assert_eq!(
        plugins(&shell, cx)["operation"],
        json!({"action": "enable", "plugin": "beta", "state": "done", "error": null})
    );
    let failures: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    });
    assert_eq!(
        failures,
        ["core.plugins.disable: another plugin operation is running"]
    );

    host.lock().expect("the host").refused.insert(
        "pluginsRun gamma".to_string(),
        "gamma: no release for linux-x64".to_string(),
    );
    assert_eq!(
        run(
            &shell,
            cx,
            "core.plugins.install",
            json!({"plugin": "gamma"})
        ),
        ["core.plugins.install: gamma: no release for linux-x64"]
    );
    assert_eq!(
        plugins(&shell, cx)["operation"],
        json!({"action": "install", "plugin": "gamma", "state": "failed",
               "error": "gamma: no release for linux-x64"})
    );
    assert_eq!(
        run(&shell, cx, "core.plugins.remove", json!({"plugin": ""})),
        ["core.plugins.remove: plugin must be a non-empty string"]
    );
    assert_eq!(
        run(
            &shell,
            cx,
            "core.plugins.update",
            json!({"plugin": "alpha", "end": false})
        ),
        ["core.plugins.update: end must be true"]
    );
    assert_eq!(
        made(&host, "pluginsRun"),
        [json!({"action": "install", "plugin": "gamma"})]
    );
}

/// A request `command.run` of a plugin command with an empty plugin or an `end` that is not true is refused with -32602 before the
/// host is called.
#[test]
fn a_request_with_invalid_plugin_params_is_refused() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = open(&mut app, host.clone());
    made(&host, "pluginsRun");
    let request = json!({"id": 7, "method": "command.run", "params": {
        "name": "core.plugins.enable", "params": {"plugin": "alpha", "end": false}, "caller": {"kind": "core"}}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
    assert_eq!(
        host.lock().expect("the host").replies,
        [
            json!({"id": 7, "error": {"code": -32602, "message": "core.plugins.enable: end must be true"}})
        ]
    );
    assert_eq!(made(&host, "pluginsRun"), Vec::<Value>::new());
}

/// core.plugins.update-all updates each plugin of `updates` in id order, reads the plugin state after each, and stops at the first
/// failure, which shows at the place of the command.
#[test]
fn update_all_updates_in_id_order_and_stops_at_the_first_failure() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = open(&mut app, host.clone());
    assert_eq!(
        plugins(&shell, cx)["updates"].as_array().map(Vec::len),
        Some(3)
    );
    made(&host, "pluginsRun");
    host.lock()
        .expect("the host")
        .refused
        .insert("pluginsRun beta".to_string(), "beta: held".to_string());
    let before = host.lock().expect("the host").calls.len();
    assert_eq!(before, 0);
    assert_eq!(
        run(&shell, cx, "core.plugins.update-all", json!({})),
        ["core.plugins.update-all: beta: held"]
    );
    let calls: Vec<String> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .filter(|(name, _)| name.starts_with("plugins"))
        .map(|(name, argument)| {
            format!("{name} {}", argument["plugin"].as_str().unwrap_or_default())
        })
        .collect();
    assert_eq!(
        calls,
        [
            "pluginsRun alpha",
            "pluginsState ",
            "pluginsRun beta",
            "pluginsState ",
            "pluginsState "
        ]
    );
    assert_eq!(
        plugins(&shell, cx)["operation"],
        json!({"action": "update", "plugin": "beta", "state": "failed", "error": "beta: held"})
    );
}

/// core.plugins.replace runs `sidecarsReplace`, and core.plugins.registry `pluginsUseRegistry` followed by a read of the plugin
/// state; an empty sidecar or index is refused before the host.
#[test]
fn replace_and_registry_call_the_host_and_read_the_state_again() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = open(&mut app, host.clone());
    made(&host, "");
    assert!(
        run(
            &shell,
            cx,
            "core.plugins.replace",
            json!({"sidecar": "@x/tty"})
        )
        .is_empty()
    );
    assert!(
        run(
            &shell,
            cx,
            "core.plugins.registry",
            json!({"index": "https://example.com/i.json"})
        )
        .is_empty()
    );
    let calls: Vec<String> = host
        .lock()
        .expect("the host")
        .calls
        .iter()
        .map(|(name, argument)| format!("{name} {argument}"))
        .collect();
    assert_eq!(
        calls,
        [
            r#"sidecarsReplace {"sidecar":"@x/tty"}"#,
            r#"pluginsUseRegistry {"index":"https://example.com/i.json"}"#,
            "pluginsState null",
            "sidecarsOutdated null",
        ]
    );
    assert_eq!(
        run(&shell, cx, "core.plugins.registry", json!({"index": ""})),
        ["core.plugins.registry: index must be a non-empty string"]
    );
}

/// core.plugins.browse opens the settings tab on Installed, and core.plugins.show-updates on Installed with the filter updates.
#[test]
fn browse_and_show_updates_open_the_installed_page() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, Shared::default());
    run(&shell, cx, "core.settings.open", json!({}));
    run(
        &shell,
        cx,
        "core.settings-tab.nav",
        json!({"page": "start"}),
    );
    run(&shell, cx, "core.settings.close", json!({}));
    assert!(run(&shell, cx, "core.plugins.browse", json!({})).is_empty());
    let tab =
        |cx: &mut VisualTestContext| cx.update(|_, cx| shell.read(cx).model().settings.clone());
    let shown = tab(cx);
    assert_eq!(
        (
            shown.open,
            shown.front,
            shown.page.as_str(),
            shown.filter.as_str()
        ),
        (true, true, "installed", "all")
    );
    assert!(run(&shell, cx, "core.plugins.show-updates", json!({})).is_empty());
    assert_eq!(tab(cx).filter, "updates");
}

/// The removal of a plugin is confirmed on its page: ask opens the confirmation of an installed plugin only, no closes it, and yes
/// closes it, runs `core.plugins.remove` and returns to Installed; an answer without an open confirmation fails.
#[test]
fn a_confirmed_removal_removes_the_plugin_and_returns_to_installed() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, cx) = open(&mut app, host.clone());
    run(&shell, cx, "core.settings.open", json!({}));
    assert!(
        run(
            &shell,
            cx,
            "core.settings-tab.plugin",
            json!({"plugin": "alpha"})
        )
        .is_empty()
    );
    made(&host, "pluginsRun");
    let confirm = |id: &str, answer: &str| json!({"kind": "plugin", "id": id, "answer": answer});
    let tab =
        |cx: &mut VisualTestContext| cx.update(|_, cx| shell.read(cx).model().settings.clone());
    let failed = |errors: Vec<String>, text: &str| errors.iter().any(|error| error.ends_with(text));
    assert!(failed(
        run(
            &shell,
            cx,
            "core.settings-tab.confirm",
            confirm("alpha", "yes")
        ),
        "core.settings-tab.confirm: plugin alpha has no open confirmation"
    ));
    assert!(failed(
        run(
            &shell,
            cx,
            "core.settings-tab.confirm",
            confirm("zeta", "ask")
        ),
        "core.settings-tab.confirm: no installed plugin zeta"
    ));
    assert!(
        run(
            &shell,
            cx,
            "core.settings-tab.confirm",
            confirm("alpha", "ask")
        )
        .is_empty()
    );
    assert_eq!(tab(cx).confirm, Some(Confirm::Plugin("alpha".to_string())));
    assert!(
        run(
            &shell,
            cx,
            "core.settings-tab.confirm",
            confirm("alpha", "no")
        )
        .is_empty()
    );
    assert_eq!(tab(cx).confirm, None);
    assert_eq!(made(&host, "pluginsRun"), Vec::<Value>::new());
    assert!(
        run(
            &shell,
            cx,
            "core.settings-tab.confirm",
            confirm("alpha", "ask")
        )
        .is_empty()
    );
    assert!(
        run(
            &shell,
            cx,
            "core.settings-tab.confirm",
            confirm("alpha", "yes")
        )
        .is_empty()
    );
    assert_eq!(
        made(&host, "pluginsRun"),
        vec![json!({"action": "remove", "plugin": "alpha"})]
    );
    let shown = tab(cx);
    assert_eq!(
        (shown.confirm, shown.page.as_str(), shown.plugin),
        (None, "installed", None)
    );
}

/// The info card of an installed plugin page draws the row Uses with the switch and the update to the release of the index, and the
/// row Remove: its button Remove… asks, Cancel closes the question without a run, and Remove runs `core.plugins.remove` and returns to
/// Installed ([plugin page](../../../docs/spec/settings.md#plugin-page)).
#[test]
fn the_plugin_page_draws_its_info_card_and_presses_the_removal_buttons() {
    let mut app = TestAppContext::single();
    let host = Shared::default();
    let (shell, binder, cx) = open_bound(&mut app, host.clone());
    run(&shell, cx, "core.settings.open", json!({}));
    run(
        &shell,
        cx,
        "core.settings-tab.plugin",
        json!({"plugin": "alpha"}),
    );
    redraw(cx);
    made(&host, "pluginsRun");
    let tab =
        |cx: &mut VisualTestContext| cx.update(|_, cx| shell.read(cx).model().settings.clone());
    assert_eq!(named(&binder, "core.settings-tab.plugins.switch").len(), 1);
    assert_eq!(named(&binder, "core.settings-tab.plugins.action").len(), 1);

    assert_eq!(named(&binder, "core.settings-tab.delete").len(), 1);
    assert!(named(&binder, "core.settings-tab.confirm-no").is_empty());
    click(&binder, cx, "core.settings-tab.delete", 0);
    assert_eq!(tab(cx).confirm, Some(Confirm::Plugin("alpha".to_string())));
    assert!(named(&binder, "core.settings-tab.delete").is_empty());
    assert_eq!(named(&binder, "core.settings-tab.confirm-yes").len(), 1);

    click(&binder, cx, "core.settings-tab.confirm-no", 0);
    assert_eq!(tab(cx).confirm, None);
    assert_eq!(named(&binder, "core.settings-tab.delete").len(), 1);
    assert_eq!(made(&host, "pluginsRun"), Vec::<Value>::new());

    click(&binder, cx, "core.settings-tab.delete", 0);
    click(&binder, cx, "core.settings-tab.confirm-yes", 0);
    assert_eq!(
        made(&host, "pluginsRun"),
        vec![json!({"action": "remove", "plugin": "alpha"})]
    );
    let shown = tab(cx);
    assert_eq!(
        (shown.confirm, shown.page.as_str(), shown.plugin),
        (None, "installed", None)
    );
}
