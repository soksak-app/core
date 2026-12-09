//! The unload and the restore of a tab in a window of the GPUI test platform: an unload marks a hidden tab unloaded, leaves its
//! surface out of the next placement and emits `workbench.tab.unloaded` after the host took that placement; a show of the unloaded
//! tab places its surface again with its start values and emits `workbench.tab.restored`; a protected tab is refused with its
//! reasons, and a placement that the host refuses returns the tab to loaded with `workbench.tab.unload.failed` through the error
//! display ([memory saver](../../../docs/spec/plugins.md#memory-saver), [memory saver events](../../../docs/spec/logging.md#memory-saver-events)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    shell::{Model, Project, Shell},
};

/// model returns the model of a window that loaded keeper, whose surface declares `surface.unload`, and plain, whose surface does
/// not, and shows the project p, whose space s1 holds the card a with the keeper tabs a1, active, and a2 and the plain tab a3. The
/// tab state store is open and empty.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "keeper", "title": "Keeper"}]},
    }}});
    let surface = |unload: bool| {
        let mut surface = json!({"composition": {"kind": "view", "page": "index.html"}});
        if unload {
            surface["unload"] = json!({"format": 1, "maxBytes": 4096});
        }
        surface
    };
    let manifests = [
        json!({"id": "keeper", "name": "Keeper", "mark": "K", "icon": "<path d=\"M2 2h12\"/>", "surface": surface(true)}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": "<path d=\"M2 2h12\"/>", "surface": surface(false)}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str, plugin: &str| json!({"id": id, "plugin": plugin, "title": id, "origin": {"directory": null}});
    let card = json!({"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1", "keeper"), tab("a2", "keeper"), tab("a3", "plain")]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 1,
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": {"root": card}, "leader": "a", "lastCard": 1, "focusedId": "a"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
        .tab_states
        .open(&json!({"format": 1, "tabs": {}}))
        .expect("the tab state store opens");
    model
}

/// Host is what the host of a test window received: the surfaces `{id, visible, start}` of each `syncSurfaces` request and the name
/// and the fields of each logged event, and whether it refuses the next requests `syncSurfaces`.
#[derive(Default)]
struct Host {
    placements: Mutex<Vec<Vec<Value>>>,
    events: Mutex<Vec<(String, Value)>>,
    refuse: AtomicBool,
}

/// Window is a window of the tests: its shell and its host.
struct Window<'a> {
    shell: Entity<Shell>,
    host: Arc<Host>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 800 whose shell shows the model of the tests, and draws a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    open_model(app, model())
}

/// open_model opens a window of 1200 by 800 whose shell shows model, and draws a frame.
fn open_model(app: &mut TestAppContext, model: Model) -> Window<'_> {
    app.update(gpui_kit::init);
    let host = Arc::new(Host::default());
    let (shell, cx) = app.add_window_view({
        let host = host.clone();
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                "syncSurfaces" => {
                    if host.refuse.load(Ordering::SeqCst) {
                        return Err("the host refused the placement".to_string());
                    }
                    let surfaces = argument["surfaces"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|surface| json!({"id": surface["id"], "visible": surface["visible"], "start": surface.get("start").is_some()}))
                        .collect();
                    host.placements.lock().expect("the placements").push(surfaces);
                    Ok(json!({"ticket": 1, "placements": []}))
                }
                "log" => {
                    let mut events = host.events.lock().expect("the events");
                    for event in argument["request"]["events"].as_array().into_iter().flatten() {
                        // default: a logged event names itself.
                        let named = event["event"].as_str().unwrap_or_default().to_string();
                        events.push((named, event["fields"].clone()));
                    }
                    Ok(Value::Null)
                }
                _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
            });
            Shell::new(Rc::new(Binder::default()), model, calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    Window { shell, host, cx }
}

/// redraw runs the pending work of the window, draws the next frame and runs the work that the frame started.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

impl Window<'_> {
    /// update runs change on the shell, draws the next frame and returns what change returned.
    fn update<T>(
        &mut self,
        change: impl FnOnce(&mut Shell, &mut gpui_kit::Context<Shell>) -> T,
    ) -> T {
        let shell = self.shell.clone();
        let changed = self.cx.update(|_, cx| shell.update(cx, change));
        redraw(self.cx);
        changed
    }

    /// select selects the tab tab of the shown project.
    fn select(&mut self, tab: &str) {
        let params = json!({"tab": tab});
        self.update(|shell, cx| shell.perform("core.tab.select", &params, cx));
    }

    /// unload starts the unload of tab with the trigger command.
    fn unload(&mut self, tab: &str) -> Result<(), String> {
        self.update(|shell, cx| shell.unload_tab(tab, "command", cx))
    }

    /// state returns the memory state of the tab tab.
    fn state(&mut self, tab: &str) -> &'static str {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.read(cx).model().tab_memory_state(tab))
    }

    /// placed takes the surfaces of the last request `syncSurfaces` since the last take, None when the host received none.
    fn placed(&self) -> Option<Vec<Value>> {
        let mut placements = self.host.placements.lock().expect("the placements");
        std::mem::take(&mut *placements).pop()
    }

    /// events takes the logged events of the memory saver since the last take.
    fn events(&self) -> Vec<(String, Value)> {
        let mut events = self.host.events.lock().expect("the events");
        std::mem::take(&mut *events)
            .into_iter()
            .filter(|(name, _)| name.starts_with("workbench.tab."))
            .collect()
    }

    /// failures returns the place and the text of each error that the window shows.
    fn failures(&mut self) -> Vec<(String, String)> {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| (failure.place.clone(), failure.text.clone()))
                .collect()
        })
    }
}

/// An unload leaves the surface of the hidden tab out of the next placement and emits `workbench.tab.unloaded` after the host took
/// it; a request to the unloaded tab is refused with the tab; a show of the tab places its surface again with its start values and
/// emits `workbench.tab.restored` without a session history.
#[gpui_kit::test]
fn an_unloaded_tab_leaves_the_placement_and_a_show_restores_it(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    assert_eq!(
        window.placed(),
        Some(vec![
            json!({"id": "a2", "visible": true, "start": true}),
            json!({"id": "a1", "visible": false, "start": false}),
        ]),
        "the hidden tab a1 keeps its view"
    );
    window.events();
    assert_eq!(window.state("a1"), "loaded");
    assert_eq!(window.unload("a1"), Ok(()));
    assert_eq!(
        window.placed(),
        Some(vec![json!({"id": "a2", "visible": true, "start": false})]),
        "the unload leaves the surface of a1 out"
    );
    assert_eq!(window.state("a1"), "unloaded");
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.unloaded".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "trigger": "command"})
        )]
    );
    window.update(|shell, cx| shell.perform("core.tab.reload", &json!({"tab": "a1"}), cx));
    assert_eq!(
        window.failures(),
        [(
            "core.tab.reload".to_string(),
            "tab a1 is unloaded".to_string()
        )]
    );
    assert_eq!(
        window.unload("a1"),
        Err("tab a1 is unloaded".to_string()),
        "an unloaded tab is not unloaded again"
    );
    window.select("a1");
    assert_eq!(
        window.placed(),
        Some(vec![
            json!({"id": "a1", "visible": true, "start": true}),
            json!({"id": "a2", "visible": false, "start": false}),
        ]),
        "the show of a1 creates its view again"
    );
    assert_eq!(window.state("a1"), "loaded");
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.restored".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "history": false})
        )]
    );
}

/// An unload of a tab with a standing protection is refused with its reasons and changes no placement, and a tab that no space of
/// the window holds is refused with the window.
#[gpui_kit::test]
fn a_protected_tab_is_not_unloaded(app: &mut TestAppContext) {
    let mut window = open(app);
    window.placed();
    assert_eq!(
        window.unload("a1"),
        Err("tab a1 is protected: shown".to_string())
    );
    assert_eq!(
        window.unload("a3"),
        Err("tab a3 is protected: undeclared".to_string())
    );
    assert_eq!(
        window.unload("x9"),
        Err("tab x9 is no tab of window main".to_string())
    );
    assert_eq!(window.placed(), None);
    assert_eq!(window.state("a1"), "loaded");
    assert_eq!(window.events(), []);
}

/// A placement that the host refuses returns the tab whose unload it carried to loaded and shows the failure through the error
/// display with `workbench.tab.unload.failed`.
#[gpui_kit::test]
fn a_refused_placement_returns_the_tab_to_loaded(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.events();
    window.host.refuse.store(true, Ordering::SeqCst);
    assert_eq!(window.unload("a1"), Ok(()));
    assert_eq!(window.state("a1"), "loaded");
    let failures = window.failures();
    assert!(
        failures.contains(&(
            "memory saver".to_string(),
            "tab a1: unload failed: the host refused the placement".to_string()
        )),
        "the failure shows through the error display: {failures:?}"
    );
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.unload.failed".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "trigger": "command", "reason": "the host refused the placement"})
        )]
    );
}

/// A placement that the host refuses releases no surface, so the next placement keeps the hidden tabs that the host held, with their
/// start values sent again.
#[gpui_kit::test]
fn a_refused_placement_keeps_the_hidden_surfaces(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.placed();
    window.host.refuse.store(true, Ordering::SeqCst);
    assert_eq!(window.unload("a1"), Ok(()));
    window.host.refuse.store(false, Ordering::SeqCst);
    window.select("a3");
    assert_eq!(
        window.placed(),
        Some(vec![
            json!({"id": "a3", "visible": true, "start": true}),
            json!({"id": "a2", "visible": false, "start": true}),
            json!({"id": "a1", "visible": false, "start": true}),
        ]),
        "the hidden tabs a2 and a1 keep their views"
    );
}

/// An unload after a placement that the host refused places the window without its tab, although no frame drew other lines.
#[gpui_kit::test]
fn an_unload_after_a_refused_placement_is_placed(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.placed();
    window.host.refuse.store(true, Ordering::SeqCst);
    assert_eq!(window.unload("a1"), Ok(()));
    window.host.refuse.store(false, Ordering::SeqCst);
    window.events();
    assert_eq!(window.unload("a1"), Ok(()));
    assert_eq!(
        window.placed(),
        Some(vec![json!({"id": "a2", "visible": true, "start": true})]),
        "the unload leaves the surface of a1 out"
    );
    assert_eq!(window.state("a1"), "unloaded");
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.unloaded".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "trigger": "command"})
        )]
    );
}

/// While the setting memorySaver is off, the hidden tabs of the window mount at startup.
#[gpui_kit::test]
fn hidden_tabs_mount_at_startup_while_the_memory_saver_is_off(app: &mut TestAppContext) {
    let mut model = model();
    model
        .common
        .insert("memorySaver".into(), Value::Bool(false));
    let window = open_model(app, model);
    let placements = std::mem::take(&mut *window.host.placements.lock().expect("the placements"));
    assert_eq!(
        placements.first().cloned(),
        Some(vec![
            json!({"id": "a1", "visible": true, "start": true}),
            json!({"id": "a2", "visible": false, "start": true}),
            json!({"id": "a3", "visible": false, "start": true}),
        ]),
        "the hidden tabs a2 and a3 mount with their start values"
    );
}

/// A hidden tab whose stored params do not match the declaration of its plugin mounts no view while the memory saver is off, as its card
/// would show the placeholder `params` and hold no view, and the hidden tab of a plugin whose params match mounts hidden
/// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded),
/// [memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[gpui_kit::test]
// contract: placeholder.params-hidden-tab-mounts-no-view
fn a_hidden_tab_whose_params_do_not_match_its_plugin_mounts_no_view(app: &mut TestAppContext) {
    let mut model = model();
    model
        .common
        .insert("memorySaver".into(), Value::Bool(false));
    // The plugin plain declares no tab params, so the params that the tab a3 stores do not match it.
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["data"]["tabs"][2]["params"] =
        json!({"path": 5});
    let window = open_model(app, model);
    let placements = std::mem::take(&mut *window.host.placements.lock().expect("the placements"));
    assert_eq!(
        placements.first().cloned(),
        Some(vec![
            json!({"id": "a1", "visible": true, "start": true}),
            json!({"id": "a2", "visible": false, "start": true}),
        ]),
        "the hidden tab a2 mounts and the hidden tab a3 does not"
    );
    assert!(
        placements
            .iter()
            .flatten()
            .all(|surface| surface["id"] != "a3"),
        "no placement holds the tab a3: {placements:?}"
    );
}
