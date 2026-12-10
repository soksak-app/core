//! The apply of a change of the installed plugins ([applying a change](../../../docs/spec/installation.md#applying-a-change)): a
//! window that receives `plugins-changed` or runs `core.plugins.apply` asks about each modified tab of the window, answers
//! `{reloaded}`, and starts its workbench again through its connected restart after the replies of its requests.

use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    plugin_apply::Restart,
    plugin_state::Release,
    shell::{Model, Project, Shell},
};

#[path = "support/roles.rs"]
mod roles;

/// Host holds each host call of the window with its argument, and each start of its workbench as `restart`, in the order of the
/// calls.
type Host = Arc<Mutex<Vec<(String, Value)>>>;

/// record returns the stored project p, whose space s1 holds the card a with the tabs a1 and a2.
fn record() -> Value {
    json!({
        "id": "p", "title": "project p", "root": "/projects/p", "settings": {},
        "activeSpaceId": "s1",
        "spaces": [{"id": "s1", "title": "space 1", "layout": {
            "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [
                {"id": "a1", "plugin": "notes", "title": "tab a1", "origin": {"directory": null}},
                {"id": "a2", "plugin": "notes", "title": "tab a2", "origin": {"directory": null}},
            ]}}},
            "leader": "a", "lastCard": 1, "focusedId": "a",
        }}],
    })
}

/// model returns the model of a window that loaded notes 1.0.0 and shows the project p, with the tab a1 modified when modified holds.
fn model(modified: bool) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.releases = BTreeMap::from([(
        "notes".to_string(),
        Release {
            package: "@x/notes".to_string(),
            version: "1.0.0".to_string(),
        },
    )]);
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: record(),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model.set_modified("a1", modified);
    model
}

/// open opens a window of model whose host records each call and each start of the workbench in host, answers the workspace snapshot
/// with the project p and the plugin state with notes 1.0.0 installed and enabled, as the window loaded it, and draws a frame.
fn open(
    app: &mut TestAppContext,
    host: Host,
    model: Model,
) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let started = host.clone();
    let restart: Restart = Arc::new(move || {
        started
            .lock()
            .map_err(|error| error.to_string())?
            .push(("restart".to_string(), Value::Null));
        Ok(())
    });
    let calls: Calls = Arc::new(move |name, argument| {
        host.lock()
            .map_err(|error| error.to_string())?
            .push((name.to_string(), argument.clone()));
        Ok(match name {
            _ if roles::is_read(name, &argument) => roles::status(),
            "appearance" => json!({"mode": "dark"}),
            "appUpdateState" => json!({"version": "1.0.0", "available": null}),
            "syncSurfaces" => json!({"ticket": 1, "placements": []}),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Value::Null,
            "workspace" => json!({"projects": [record()], "common": {}, "pluginData": {}}),
            "pluginsState" => json!({
                "core": "1.0.0", "registry": null, "index": null, "folders": 1, "firstRun": false, "starter": null, "held": [],
                "installed": {"format": 3, "plugins": {"notes": {"version": "1.0.0", "path": "/plugins/notes/1.0.0", "enabled": true, "sidecars": {}}}, "sidecars": {}},
            }),
            "sidecarsOutdated" => json!([]),
            _ => Value::Null,
        })
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view(move |window, cx| {
        let mut shell = Shell::new(binder, model, calls, window, cx);
        shell.connect_restart(restart);
        shell
    });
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

/// restarts returns the number of the starts of the workbench that host recorded.
fn restarts(host: &Host) -> usize {
    host.lock()
        .expect("the host")
        .iter()
        .filter(|(name, _)| name == "restart")
        .count()
}

/// request sends the request command.run id of command with params and draws the frames that follow it.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    id: u64,
    command: &str,
    params: Value,
) {
    let request = json!({"id": id, "method": "command.run", "params": {
        "name": command, "params": params, "caller": {"kind": "core"},
    }});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    redraw(cx);
    redraw(cx);
}

/// reply returns the reply of the request id that host received and the position of its call among the calls of host.
fn reply(host: &Host, id: u64) -> (usize, Value) {
    host.lock()
        .expect("the host")
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| name == "exposureReply")
        .map(|(at, (_, argument))| {
            let text = argument.as_str().expect("the reply is a text");
            (at, serde_json::from_str::<Value>(text).expect("the reply"))
        })
        .find(|(_, reply)| reply["id"] == json!(id))
        .unwrap_or_else(|| panic!("no reply to the request {id}"))
}

/// A window follows `plugins-changed` only after it read its projects: the event before the read waits for it, and the window then
/// starts its workbench again once; a window whose loaded plugins match the installed ones starts nothing at its first read.
#[test]
fn plugins_changed_starts_the_workbench_again_after_the_projects_are_read() {
    let mut app = TestAppContext::single();
    let host: Host = Arc::default();
    let (shell, cx) = open(&mut app, host.clone(), model(false));
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.plugins_changed(cx)));
    redraw(cx);
    assert_eq!(restarts(&host), 0);
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    redraw(cx);
    assert_eq!(restarts(&host), 1);
}

/// `core.plugins.apply` asks for the modified tab a1 at the tab: Do not apply keeps the workbench and answers `{reloaded: false}`,
/// and Apply without saving discards the changes, answers `{reloaded: true}` and then starts the workbench again, after the reply.
#[test]
fn the_apply_asks_for_each_modified_tab_before_it_starts_again() {
    let mut app = TestAppContext::single();
    let host: Host = Arc::default();
    let (shell, cx) = open(&mut app, host.clone(), model(true));
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    request(&shell, cx, 1, "core.plugins.apply", json!({}));
    let asked = cx.update(|_, cx| {
        shell.read(cx).model().picker.as_ref().map(|picker| {
            (
                picker.title.clone(),
                picker
                    .items
                    .iter()
                    .map(|item| item.name.clone())
                    .collect::<Vec<_>>(),
            )
        })
    });
    assert_eq!(
        asked,
        Some((
            "tab a1 탭에 저장하지 않은 변경이 있습니다".to_string(),
            vec![
                "저장하지 않고 적용".to_string(),
                "적용하지 않기".to_string()
            ]
        ))
    );
    request(&shell, cx, 2, "core.picker.pick", json!({"index": 1}));
    assert_eq!(reply(&host, 1).1["result"], json!({"reloaded": false}));
    assert_eq!(restarts(&host), 0);

    request(&shell, cx, 3, "core.plugins.apply", json!({}));
    request(&shell, cx, 4, "core.picker.pick", json!({"index": 0}));
    let (replied, answer) = reply(&host, 3);
    assert_eq!(answer["result"], json!({"reloaded": true}));
    assert_eq!(restarts(&host), 1);
    let reloaded = host
        .lock()
        .expect("the host")
        .iter()
        .position(|(name, _)| name == "restart")
        .expect("the start of the workbench");
    assert!(replied < reloaded, "the reply precedes the new start");
}
