//! The project that a window shows without a command of its person ([project
//! opening](../../../docs/spec/projects.md#project-opening)): the project of the address of the window at its start, and the project
//! of the event `project-activate`.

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
    shell::{Model, Shell},
};

/// Host holds the name and the argument of each call that the window made.
type Host = Arc<Mutex<Vec<(String, Value)>>>;

/// record returns the stored record of the project id, whose space holds an empty card.
fn record(id: &str) -> Value {
    json!({"id": id, "root": format!("/work/{id}"), "title": id, "pinned": false, "lastOpened": 1, "settings": {},
        "identity": format!("device:{id}"), "activeSpaceId": "space-1",
        "spaces": [{"id": "space-1", "name": "작업", "layout": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}]})
}

/// open opens a window on a host whose registry holds the projects one and two, and records its calls.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, Host, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, &[]).expect("the model");
    let host = Host::default();
    let calls: Calls = Arc::new({
        let host = host.clone();
        move |name, argument| {
            host.lock()
                .expect("the calls")
                .push((name.to_string(), argument.clone()));
            Ok(match name {
                _ if roles::is_read(name, &argument) => roles::status(),
                "appearance" => json!({"mode": "dark"}),
                "syncSurfaces" => json!({"ticket": 1, "placements": []}),
                "workspace" if argument["kind"] == "snapshot" => {
                    json!({"projects": [record("one"), record("two")], "common": {}, "pluginData": {}})
                }
                "projectFolder" => {
                    let root = argument.as_str().expect("a root");
                    json!({"root": root, "identity": format!("device:{}", root.trim_start_matches("/work/"))})
                }
                "projectOpen" => json!({"local": true, "staged": false}),
                _ => Value::Null,
            })
        }
    });
    let (shell, cx) = app
        .add_window_view(|window, cx| Shell::new(Rc::new(Binder::default()), model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, host, cx)
}

/// steps returns the calls that commit a shown project and that report the window ready, in their order, each commit with its project.
fn steps(host: &Host) -> Vec<String> {
    host.lock()
        .expect("the calls")
        .iter()
        .filter_map(|(name, argument)| match name.as_str() {
            "projectShown" => Some(format!("shown {}", argument["project"]["id"])),
            "windowReady" => Some("ready".to_string()),
            _ => None,
        })
        .collect()
}

/// shown returns the project that shell shows in front of the project home, and the project that its address names.
fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Option<String>, Option<String>) {
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        let model = shell.model();
        (
            model.shown.clone().filter(|_| !model.browsing),
            shell.addressed().map(str::to_string),
        )
    })
}

/// start starts the window at the project that its address names.
fn start(shell: &Entity<Shell>, project: Option<&str>, cx: &mut VisualTestContext) {
    let project = project.map(str::to_string);
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.read_workspace(cx);
            shell.start_at(project, cx);
        })
    });
    cx.run_until_parked();
}

// contract: projects.start.shows-the-project-of-the-address
#[test]
fn a_start_shows_the_project_of_the_address_before_the_window_is_ready() {
    let mut app = TestAppContext::single();
    let (shell, host, cx) = open(&mut app);
    start(&shell, Some("one"), cx);
    assert_eq!(steps(&host), ["shown \"one\"", "ready"]);
    let one = Some("one".to_string());
    assert_eq!(shown(&shell, cx), (one.clone(), one));
}

/// A window whose address names no project, or one that left the registry, starts at the project home and is ready.
#[test]
fn a_start_without_a_project_of_the_registry_shows_the_project_home() {
    for project in [None, Some("gone")] {
        let mut app = TestAppContext::single();
        let (shell, host, cx) = open(&mut app);
        start(&shell, project, cx);
        assert_eq!(steps(&host), ["ready"], "{project:?}");
        assert_eq!(shown(&shell, cx), (None, None), "{project:?}");
    }
}

// contract: projects.activate.shows-the-project-of-the-event
#[test]
fn the_event_project_activate_shows_its_project() {
    let mut app = TestAppContext::single();
    let (shell, host, cx) = open(&mut app);
    start(&shell, Some("one"), cx);
    host.lock().expect("the calls").clear();
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| shell.project_activated(&json!("two"), cx))
    });
    cx.run_until_parked();
    assert_eq!(steps(&host), ["shown \"two\""]);
    let two = Some("two".to_string());
    assert_eq!(shown(&shell, cx), (two.clone(), two));
}
