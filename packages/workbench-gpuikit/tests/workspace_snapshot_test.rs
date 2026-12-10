//! The window reads the workspace snapshot of the host, at its start and at each `workspace-changed`
//! ([persistence](../../../docs/spec/projects.md#persistence), [plugin data](../../../docs/spec/plugins.md#plugin-data)): the projects of
//! the registry, the common settings and the plugin keys. The window keeps the spaces of the projects that it holds, because it writes
//! their layout, and shows each error of the snapshot once.

#[path = "support/loaded_plugins.rs"]
mod loaded_plugins;
#[path = "support/roles.rs"]
mod roles;

use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// record returns the stored record of the project id with the title title and one space whose card holds no tab.
fn record(id: &str, title: &str, card: &str) -> Value {
    json!({
        "id": id,
        "title": title,
        "root": format!("/projects/{id}"),
        "identity": format!("identity-{id}"),
        "activeSpaceId": "s1",
        "named": 0,
        "spaces": [{"id": "s1", "title": "space 1", "layout": {
            "state": {"root": {"card": card, "data": {"tabs": []}}}, "leader": card, "lastCard": 1, "focusedId": null,
        }}],
        "settings": {},
    })
}

/// model returns the model of the window main, which holds the projects p and q as project tabs and shows p.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    loaded_plugins::release(&mut model);
    let project = |id: &str| Project {
        id: id.into(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned: false,
        settings: Map::new(),
        record: record(id, &format!("project {id}"), "here"),
    };
    model.projects = vec![project("p"), project("q")];
    model.open = vec!["p".into(), "q".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model and whose host answers `workspace snapshot` with the value that
/// snapshot holds at the time of the call, and draws a frame.
fn open(
    app: &mut TestAppContext,
    snapshot: Arc<Mutex<Value>>,
) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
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
        "workspace" if argument["kind"] == "snapshot" => {
            Ok(snapshot.lock().expect("the snapshot").clone())
        }
        _ => Ok(loaded_plugins::answer(name, &["plain"]).unwrap_or(Value::Null)),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, cx)
}

/// changed runs the read of the window for a `workspace-changed` of the host and the work that it starts.
fn changed(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    cx.run_until_parked();
}

/// failures returns the place and the text of each error that the window shows.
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

#[test]
fn a_read_takes_the_projects_the_common_settings_and_the_plugin_keys() {
    let mut app = TestAppContext::single();
    let entry = json!({"format": 1, "value": [{"id": "work", "kind": "claude"}]});
    let snapshot = Arc::new(Mutex::new(json!({
        "projects": [record("p", "project p", "here"), record("q", "project q", "here"), record("r", "project r", "far")],
        "common": {"gap": 4},
        "pluginData": {"agent": {"accounts": entry}},
    })));
    let (shell, cx) = open(&mut app, snapshot);
    changed(&shell, cx);
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let ids: Vec<&str> = model
            .projects
            .iter()
            .map(|project| project.id.as_str())
            .collect();
        assert_eq!(ids, ["p", "q", "r"]);
        assert_eq!(model.common.get("gap"), Some(&json!(4)));
        assert_eq!(
            model.plugin_data,
            Ok(Map::from_iter([(
                "agent".to_string(),
                json!({"accounts": entry})
            )]))
        );
    });
    assert_eq!(failures(&shell, cx), Vec::<String>::new());
}

/// The host sends `workspace-changed` after every write, also after a write of this window, so a snapshot that changes nothing the
/// window holds notifies no view and draws nothing, and a snapshot that changes the common settings notifies it.
#[test]
fn a_snapshot_that_changes_nothing_notifies_no_view() {
    let mut app = TestAppContext::single();
    let snapshot = Arc::new(Mutex::new(json!({
        "projects": [record("p", "project p", "here")],
        "common": {"gap": 4},
        "pluginData": {},
    })));
    let (shell, cx) = open(&mut app, snapshot.clone());
    changed(&shell, cx);
    let notified = Rc::new(Cell::new(0));
    let _observed = cx.update(|_, cx| {
        let notified = notified.clone();
        cx.observe(&shell, move |_, _| notified.set(notified.get() + 1))
    });
    changed(&shell, cx);
    assert_eq!(notified.get(), 0, "the same snapshot notifies no view");
    snapshot.lock().expect("the snapshot")["common"]["gap"] = json!(8);
    changed(&shell, cx);
    // The gap changes the theme, so the window sends setTheme (shell.rs, tell_theme), and its answer re-places the window with a
    // second notify ([theme reply](../../../docs/spec/native-surfaces.md#view-surfaces)).
    assert!(
        notified.get() >= 1,
        "a changed snapshot notifies the view, got {}",
        notified.get()
    );
}

#[test]
fn a_read_keeps_the_spaces_of_the_held_projects_and_ends_the_removed_ones() {
    let mut app = TestAppContext::single();
    // The stored record of p has another title and another layout than the window holds; q is no longer stored.
    let snapshot = Arc::new(Mutex::new(json!({
        "projects": [record("p", "renamed p", "elsewhere")],
        "common": {},
        "pluginData": {},
    })));
    let (shell, cx) = open(&mut app, snapshot.clone());
    changed(&shell, cx);
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        assert_eq!(model.projects.len(), 1);
        assert_eq!(model.projects[0].title, "renamed p");
        assert_eq!(
            model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["card"], "here",
            "the window keeps the layout of a project that it holds"
        );
        assert_eq!(
            model.open,
            ["p"],
            "a project that the registry no longer holds leaves the project tabs"
        );
        assert_eq!(model.shown.as_deref(), Some("p"));
    });
    *snapshot.lock().expect("the snapshot") =
        json!({"projects": [], "common": {}, "pluginData": {}});
    changed(&shell, cx);
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        assert_eq!(model.open, Vec::<String>::new());
        assert_eq!(
            model.shown, None,
            "the window shows the project home when its shown project is removed"
        );
    });
}

#[test]
fn the_errors_of_a_snapshot_show_once() {
    let mut app = TestAppContext::single();
    let snapshot = Arc::new(Mutex::new(json!({
        "projectsError": "projects.json: format 3 is not 4",
        "settingsError": "settings.json: not JSON",
        "pluginDataError": "plugin-data.json: format 2 is not 1",
        "projects": [],
        "common": {},
    })));
    let (shell, cx) = open(&mut app, snapshot);
    changed(&shell, cx);
    changed(&shell, cx);
    assert_eq!(
        failures(&shell, cx),
        [
            "workspace: projects.json: format 3 is not 4",
            "workspace: settings.json: not JSON",
            "workspace: plugin-data.json: format 2 is not 1",
        ]
    );
    cx.update(|_, cx| {
        assert_eq!(
            shell.read(cx).model().plugin_data,
            Err("plugin-data.json: format 2 is not 1".to_string())
        );
    });
}

#[test]
fn a_snapshot_of_another_form_is_refused() {
    let mut app = TestAppContext::single();
    let snapshot = Arc::new(Mutex::new(json!({"projects": [], "common": {}})));
    let (shell, cx) = open(&mut app, snapshot);
    changed(&shell, cx);
    assert_eq!(
        failures(&shell, cx),
        [
            r#"workspace: the workspace snapshot has neither pluginData nor pluginDataError: {"projects":[],"common":{}}"#
        ]
    );
}
