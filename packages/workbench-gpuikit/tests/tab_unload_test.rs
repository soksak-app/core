//! The unload and the restore of a tab in a window of the GPUI test platform: an unload marks a hidden tab unloaded, leaves its
//! surface out of the next placement and emits `workbench.tab.unloaded` after the host took that placement; a show of the unloaded
//! tab places its surface again with its start values and emits `workbench.tab.restored`; a protected tab is refused with its
//! reasons, and a placement that the host refuses returns the tab to loaded with `workbench.tab.unload.failed` through the error
//! display ([memory saver](../../../docs/spec/plugins.md#memory-saver), [memory saver events](../../../docs/spec/logging.md#memory-saver-events)).
//! The requests `core.tab.unload`, `core.tab.keep` and `core.tab.menu` run them as the page and mygo run them
//! ([tab memory](../../../docs/spec/exposure.md#tab-memory)).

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
    time::Duration,
};

use gpui_kit::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
    VisualTestContext, point, size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    shell::{Model, Project, Shell},
};

/// DELAY is the default of the setting `memorySaverDelay`, 120 minutes.
const DELAY: Duration = Duration::from_secs(120 * 60);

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

/// Host is what the host of a test window received: the surfaces `{id, visible, start}` of each `syncSurfaces` request, the name
/// and the fields of each logged event and each reply of an exposure request, and whether it refuses the next requests
/// `syncSurfaces`; queries holds the argument of each `documentQuery`, whose reply plays audible media while media is set and fails
/// for the region lost.
#[derive(Default)]
struct Host {
    placements: Mutex<Vec<Vec<Value>>>,
    events: Mutex<Vec<(String, Value)>>,
    replies: Mutex<Vec<Value>>,
    refuse: AtomicBool,
    queries: Mutex<Vec<Value>>,
    media: AtomicBool,
}

/// Window is a window of the tests: its shell, its binder and its host.
struct Window<'a> {
    shell: Entity<Shell>,
    binder: Rc<Binder>,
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
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let (host, binder) = (host.clone(), binder.clone());
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                // The tab state store that the window reads when it opens is empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                // The tab files that the window lists when it opens are none.
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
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
                "exposureReply" => {
                    let text = argument.as_str().ok_or("the reply is no text")?;
                    let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
                    host.replies.lock().expect("the replies").push(reply);
                    Ok(Value::Null)
                }
                "documentQuery" => {
                    host.queries.lock().expect("the queries").push(argument.clone());
                    if argument["document"] == "lost" {
                        return Err("the document region lost is gone".to_string());
                    }
                    Ok(json!({"media": host.media.load(Ordering::SeqCst), "capture": false, "form": false}))
                }
                "log" => {
                    let mut events = host.events.lock().expect("the events");
                    for event in argument["events"].as_array().into_iter().flatten() {
                        // default: a logged event names itself.
                        let named = event["event"].as_str().unwrap_or_default().to_string();
                        events.push((named, event["fields"].clone()));
                    }
                    Ok(Value::Null)
                }
                _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
            });
            Shell::new(binder, model, calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    Window {
        shell,
        binder,
        host,
        cx,
    }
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

    /// request sends the exposure request command.run id of command with params from core, runs the window until it rests and
    /// returns the result or the code and the message of the error of its reply.
    fn request(&mut self, id: u64, command: &str, params: Value) -> Result<Value, (i64, String)> {
        let request = json!({"id": id, "method": "command.run", "params": {"name": command, "params": params, "caller": {"kind": "core"}}});
        let shell = self.shell.clone();
        self.cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
        });
        redraw(self.cx);
        redraw(self.cx);
        let reply = self
            .host
            .replies
            .lock()
            .expect("the replies")
            .iter()
            .find(|reply| reply["id"] == json!(id))
            .cloned()
            .unwrap_or_else(|| panic!("no reply to the request {id} {command}"));
        match reply.get("error") {
            Some(error) => Err((
                error["code"].as_i64().expect("a code"),
                error["message"].as_str().expect("a message").to_string(),
            )),
            None => Ok(reply["result"].clone()),
        }
    }

    /// picker returns the status core.picker.
    fn picker(&mut self) -> Value {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.read(cx).model().picker_status())
            .expect("the status core.picker")
    }

    /// attach attaches the document region name of the view of the tab tab through the view call `document.attach`.
    fn attach(&mut self, tab: &str, name: &str) {
        let call = json!({"surface": tab, "plugin": "keeper", "generation": 1, "id": 1, "command": "document.attach", "params": {"name": name}});
        self.update(|shell, cx| shell.view_call(&call, cx));
    }

    /// queries takes the argument of each `documentQuery` since the last take.
    fn queries(&self) -> Vec<Value> {
        std::mem::take(&mut *self.host.queries.lock().expect("the queries"))
    }

    /// reasons returns the reasons that protect the tab tab.
    fn reasons(&mut self, tab: &str) -> Vec<&'static str> {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .memory_reasons(tab)
                .expect("the reasons of the tab")
        })
    }

    /// named returns whether the last frame drew an element of the name name.
    fn named(&self, name: &str) -> bool {
        self.binder
            .tree()
            .iter()
            .any(|element| element.name == name)
    }

    /// state returns the memory state of the tab tab.
    fn is_layer(&mut self, tab: &str) -> bool {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.read(cx).model().is_layer(tab))
    }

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

    /// later moves the clock of the window by duration and runs the work that it started.
    fn later(&mut self, duration: Duration) {
        self.cx.executor().advance_clock(duration);
        redraw(self.cx);
    }

    /// pressure gives the window the memory pressure report report of the host.
    fn pressure(&mut self, report: Value) {
        self.update(|shell, cx| shell.memory_pressure(&report, cx));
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

/// While the setting memorySaver is on, a hidden tab that declares `surface.unload` starts unloaded, and a hidden tab without the
/// declaration mounts at startup, so its view reports its title ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[gpui_kit::test]
// contract: memory-saver.undeclared-hidden-tab-mounts-at-startup
fn an_undeclared_hidden_tab_mounts_at_startup_while_the_memory_saver_is_on(
    app: &mut TestAppContext,
) {
    let window = open(app);
    let placements = std::mem::take(&mut *window.host.placements.lock().expect("the placements"));
    assert_eq!(
        placements.first().cloned(),
        Some(vec![
            json!({"id": "a1", "visible": true, "start": true}),
            json!({"id": "a3", "visible": false, "start": true}),
        ]),
        "the hidden tab a3 of plain mounts and the hidden tab a2 of keeper starts unloaded"
    );
}

/// The requests `core.tab.unload`, `core.tab.keep` and `core.tab.menu` refuse a tab that no space of the window holds with -32602 and
/// `unknown tab "<id>"`, as the page and mygo refuse it ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
#[gpui_kit::test]
fn the_tab_memory_commands_refuse_an_unknown_tab(app: &mut TestAppContext) {
    let mut window = open(app);
    let requests = [
        ("core.tab.unload", json!({"tab": "x9"})),
        ("core.tab.keep", json!({"tab": "x9", "keep": true})),
        ("core.tab.menu", json!({"tab": "x9", "x": 10, "y": 10})),
    ];
    for (id, (command, params)) in (1..).zip(requests) {
        assert_eq!(
            window.request(id, command, params),
            Err((-32602, "unknown tab \"x9\"".to_string())),
            "{command}"
        );
    }
}

/// The request `core.tab.unload` unloads a hidden tab and answers null after the host took the placement without it, refuses a
/// protected tab with its reasons and answers null for a tab that is unloaded already, as the page and mygo answer it.
#[gpui_kit::test]
fn core_tab_unload_unloads_a_hidden_tab_and_answers_null(app: &mut TestAppContext) {
    let mut window = open(app);
    assert_eq!(
        window.request(1, "core.tab.unload", json!({"tab": "a1"})),
        Err((-32000, "tab a1 is protected: shown".to_string()))
    );
    window.select("a2");
    window.events();
    assert_eq!(
        window.request(2, "core.tab.unload", json!({"tab": "a1"})),
        Ok(Value::Null)
    );
    assert_eq!(window.state("a1"), "unloaded");
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.unloaded".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "trigger": "command"})
        )]
    );
    assert_eq!(
        window.request(3, "core.tab.unload", json!({"tab": "a1"})),
        Ok(Value::Null),
        "an unloaded tab is unloaded already"
    );
    assert_eq!(window.events(), []);
}

/// A placement that the host refuses fails the request `core.tab.unload` with the failure of the unload, and the tab stays loaded.
#[gpui_kit::test]
fn a_refused_placement_fails_the_unload_request(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.host.refuse.store(true, Ordering::SeqCst);
    assert_eq!(
        window.request(1, "core.tab.unload", json!({"tab": "a1"})),
        Err((
            -32000,
            "tab a1: unload failed: the host refused the placement".to_string()
        ))
    );
    assert_eq!(window.state("a1"), "loaded");
}

/// The request `core.tab.keep` sets and clears the mark `kept` of a tab with one `workbench.tab.keep.changed` per change, keeps it
/// in the tab state store, and refuses a tab that can never be unloaded; a kept tab is protected from an unload.
#[gpui_kit::test]
fn core_tab_keep_sets_the_mark_kept_once_per_change(app: &mut TestAppContext) {
    let mut window = open(app);
    window.events();
    assert_eq!(
        window.request(1, "core.tab.keep", json!({"tab": "a3", "keep": true})),
        Err((
            -32000,
            "tab a3 can never be unloaded: undeclared".to_string()
        ))
    );
    assert_eq!(
        window.request(2, "core.tab.keep", json!({"tab": "a2", "keep": true})),
        Ok(Value::Null)
    );
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.keep.changed".to_string(),
            json!({"tab": "a2", "keep": true})
        )]
    );
    assert_eq!(
        window.request(3, "core.tab.keep", json!({"tab": "a2", "keep": true})),
        Ok(Value::Null)
    );
    assert_eq!(
        window.events(),
        [],
        "a mark that does not change emits nothing"
    );
    assert!(window.reasons("a2").contains(&"kept"));
    let shell = window.shell.clone();
    let stored = window
        .cx
        .update(|_, cx| shell.read(cx).model().tab_states.kept("a2"));
    assert_eq!(stored, Ok(true), "the tab state store holds the mark");
    assert_eq!(
        window.request(4, "core.tab.unload", json!({"tab": "a2"})),
        Err((-32000, "tab a2 is protected: kept".to_string()))
    );
    assert_eq!(
        window.request(5, "core.tab.keep", json!({"tab": "a2", "keep": false})),
        Ok(Value::Null)
    );
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.keep.changed".to_string(),
            json!({"tab": "a2", "keep": false})
        )]
    );
    assert!(!window.reasons("a2").contains(&"kept"));
}

/// The request `core.tab.menu` opens the context menu with the keep item and, for a plugin that declares layer, the layer item.
/// A tab that can never unload still gets its declared layer item; the keep item remains absent.
#[gpui_kit::test]
fn core_tab_menu_offers_a_layer_item_for_a_declared_layer_plugin(app: &mut TestAppContext) {
    let mut model = model();
    if let Some(plugin) = model.plugins.iter_mut().find(|plugin| plugin.id == "keeper") {
        plugin.presentations.push("layer".into());
    }
    let mut window = open_model(app, model);
    assert_eq!(window.request(1, "core.tab.menu", json!({"tab": "a3", "x": 40, "y": 50})),
        Err((-32000, "tab a3 has no menu items".to_string())));
    assert_eq!(window.request(2, "core.tab.menu", json!({"tab": "a2", "x": 40, "y": 50})), Ok(Value::Null));
    assert_eq!(window.picker()["items"], json!([
        {"key": "keep", "name": "메모리에 유지", "active": false, "group": null, "icon": false},
        {"key": "layer", "name": "레이어로", "active": false, "group": null, "icon": false},
    ]));
    assert!(window.named("core.tab.menu-keep"));
    assert!(window.named("core.tab.menu-layer"));
    assert_eq!(window.request(3, "core.picker.pick", json!({"index": 1})),
        Ok(json!({"tab": "a2", "frame": {"x": 80, "y": 80, "width": 640, "height": 420}})));
    assert!(window.is_layer("a2"));
}

/// The context menu keeps the tab and exposes its memory item only when that is the available action.
#[gpui_kit::test]
fn core_tab_menu_opens_the_keep_item_whose_pick_toggles_the_mark(app: &mut TestAppContext) {
    let mut window = open(app);
    window.events();
    assert_eq!(
        window.request(1, "core.tab.menu", json!({"tab": "a3", "x": 40, "y": 50})),
        Err((-32000, "tab a3 has no menu items".to_string()))
    );
    assert_eq!(window.picker()["open"], false);
    assert_eq!(
        window.request(2, "core.tab.menu", json!({"tab": "a2", "x": 40, "y": 50})),
        Ok(Value::Null)
    );
    let item = |active: bool| json!([{"key": "keep", "name": "메모리에 유지", "active": active, "group": null, "icon": false}]);
    let picker = window.picker();
    assert_eq!(
        (&picker["open"], &picker["title"], &picker["items"]),
        (&json!(true), &json!("a2"), &item(false))
    );
    assert!(
        window.named("core.tab.menu-keep"),
        "the item is the element core.tab.menu-keep"
    );
    assert_eq!(
        window.request(3, "core.picker.pick", json!({"index": 0})),
        Ok(Value::Null)
    );
    assert_eq!(window.picker()["open"], false);
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.keep.changed".to_string(),
            json!({"tab": "a2", "keep": true})
        )]
    );
    assert_eq!(
        window.request(4, "core.tab.menu", json!({"tab": "a2", "x": 40, "y": 50})),
        Ok(Value::Null)
    );
    assert_eq!(window.picker()["items"], item(true));
    assert_eq!(
        window.request(5, "core.picker.pick", json!({"index": 0})),
        Ok(Value::Null)
    );
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.keep.changed".to_string(),
            json!({"tab": "a2", "keep": false})
        )]
    );
}

/// The request `core.tab.read` refuses a tab that no layout of the window holds, and a tab of the window without a background
/// session, which every tab of a window that opens no background session is, as the page and mygo refuse them
/// ([background sessions](../../../docs/spec/plugins.md#background-sessions)).
#[gpui_kit::test]
fn core_tab_read_refuses_a_tab_that_is_not_open_or_has_no_background_session(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    assert_eq!(
        window.request(1, "core.tab.read", json!({"tab": "x9"})),
        Err((-32000, "core.tab.read: tab x9 is not open".to_string()))
    );
    assert_eq!(
        window.request(2, "core.tab.read", json!({"tab": "a2"})),
        Err((
            -32000,
            "core.tab.read: tab a2 has no background session".to_string()
        ))
    );
}

/// The status `core.tab.memory` reports the settings of the memory saver, the last memory pressure, `normal` with seq 0 before any
/// report, and each tab of the window with its plugin, its state and the reasons that protect it; the gpuikit window keeps no time
/// of a hidden tab, so the times are null ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
#[gpui_kit::test]
fn core_tab_memory_reports_each_tab_with_its_state_and_reasons(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    assert_eq!(window.unload("a1"), Ok(()));
    let entry = |tab: &str, plugin: &str, state: &str, reasons: Value| {
        json!({"tab": tab, "kind": "tab", "plugin": plugin, "state": state, "reasons": reasons,
               "hiddenAt": null, "unloadAt": null, "checkedAt": null})
    };
    let request = json!({"id": 1, "method": "status.get", "params": {"name": "core.tab.memory", "caller": {"kind": "core"}}});
    let shell = window.shell.clone();
    window.cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    redraw(window.cx);
    let reply = window
        .host
        .replies
        .lock()
        .expect("the replies")
        .iter()
        .find(|reply| reply["id"] == 1)
        .cloned()
        .expect("the reply of the status");
    assert_eq!(
        reply["result"],
        json!({
            "enabled": true,
            "delay": 120,
            "pressure": {"level": "normal", "seq": 0},
            "tabs": [
                entry("a1", "keeper", "unloaded", json!([])),
                entry("a2", "keeper", "loaded", json!(["shown"])),
                entry("a3", "plain", "loaded", json!(["undeclared"])),
            ],
        })
    );
}

/// A right click on a tab button runs `core.tab.menu` at the point of the click when the menu of the tab has an item: the menu of a
/// tab that the memory saver can unload opens with the keep item, and a tab that can never be unloaded opens no menu
/// ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
#[gpui_kit::test]
fn a_right_click_on_a_tab_button_opens_its_menu(app: &mut TestAppContext) {
    let mut window = open(app);
    let right_click = |window: &mut Window, index: usize| {
        let tab = window
            .binder
            .tree()
            .into_iter()
            .find(|element| element.name == "core.card.tab" && element.index == index)
            .expect("the tab button");
        let bounds = tab.bounds.expect("a drawn tab button");
        let at = point(
            bounds.origin.x + bounds.size.width / 2.,
            bounds.origin.y + bounds.size.height / 2.,
        );
        window.cx.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Right,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        window.cx.simulate_event(MouseUpEvent {
            position: at,
            button: MouseButton::Right,
            modifiers: Modifiers::none(),
            click_count: 1,
        });
        redraw(window.cx);
    };
    right_click(&mut window, 2);
    assert_eq!(
        window.picker()["open"],
        false,
        "the plain tab a3 has no menu item"
    );
    right_click(&mut window, 1);
    let picker = window.picker();
    assert_eq!(
        (&picker["open"], &picker["title"]),
        (&json!(true), &json!("a2"))
    );
    assert!(window.named("core.tab.menu-keep"));
    assert_eq!(
        window
            .cx
            .update(|_, cx| window.shell.read(cx).model().failures.clone()),
        Vec::new()
    );
}

/// At a decision the memory saver asks each document region of the tab with `documentQuery`: a region that plays audible media
/// protects the tab with `media`, so its delay deadline ends the attempt with `workbench.tab.unload.skipped` and gives the tab its
/// next deadline one delay later, at which a decision that finds no media unloads it; the command `core.tab.unload` does not wait for
/// the reasons of the regions ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[gpui_kit::test]
fn a_document_region_that_plays_media_protects_its_tab(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.attach("a1", "page");
    window.events();
    window.queries();
    window.host.media.store(true, Ordering::SeqCst);
    window.later(DELAY);
    assert_eq!(
        window.queries(),
        [json!({"surface": "a1", "document": "page"})]
    );
    assert_eq!(window.state("a1"), "loaded");
    assert!(window.reasons("a1").contains(&"media"));
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.unload.skipped".to_string(),
            json!({"trigger": "delay", "seq": 0, "reasons": ["media"]})
        )]
    );
    window.later(DELAY - Duration::from_secs(1));
    assert_eq!(
        window.queries(),
        Vec::<Value>::new(),
        "the next deadline is one delay later"
    );
    assert_eq!(
        window.update(|shell, cx| shell.unload_tab("a1", "command", cx)),
        Ok(())
    );
    assert_eq!(window.queries().len(), 1);
    assert_eq!(window.state("a1"), "unloaded");
}

/// A tab hidden for the delay without a protection is unloaded at its deadline with the trigger `delay`, and not before it; a tab
/// that the window never mounted has no view to unload ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[gpui_kit::test]
fn a_hidden_tab_unloads_at_its_delay_deadline(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.events();
    window.later(DELAY - Duration::from_secs(1));
    assert_eq!(window.state("a1"), "loaded");
    assert_eq!(window.events(), []);
    window.later(Duration::from_secs(1));
    assert_eq!(window.state("a1"), "unloaded");
    assert_eq!(
        window.placed(),
        Some(vec![json!({"id": "a2", "visible": true, "start": false})]),
        "the deadline leaves the surface of a1 out"
    );
    assert_eq!(
        window.events(),
        [(
            "workbench.tab.unloaded".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "trigger": "delay"})
        )]
    );
}

/// A tab shown again before its deadline is not unloaded at that deadline: its hidden time starts again at its next hide.
#[gpui_kit::test]
fn a_shown_tab_starts_its_delay_again(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.later(DELAY / 2);
    window.select("a1");
    window.select("a2");
    window.events();
    window.later(DELAY / 2);
    assert_eq!(window.state("a1"), "loaded");
    assert_eq!(window.events(), []);
    window.later(DELAY / 2);
    assert_eq!(window.state("a1"), "unloaded");
}

/// While the memory pressure level is warn, the window unloads one hidden tab without a protection at a time, least recently shown
/// first, without waiting for `recent`, until no candidate remains, which is `workbench.tab.unload.skipped` with the seq of the
/// report; a report of another form shows its error ([memory saver](../../../docs/spec/plugins.md#memory-saver),
/// [memory pressure](../../../docs/spec/hosts.md#memory-pressure)).
#[gpui_kit::test]
fn a_pressure_report_unloads_the_least_recently_shown_tabs(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.later(Duration::from_secs(1));
    window.select("a3");
    window.events();
    window.pressure(json!({"level": "warn", "seq": 1}));
    assert_eq!(window.state("a1"), "unloaded");
    assert_eq!(window.state("a2"), "unloaded");
    assert_eq!(
        window.events(),
        [
            (
                "workbench.tab.unloaded".to_string(),
                json!({"tab": "a1", "plugin": "keeper", "trigger": "pressure"})
            ),
            (
                "workbench.tab.unloaded".to_string(),
                json!({"tab": "a2", "plugin": "keeper", "trigger": "pressure"})
            ),
            (
                "workbench.tab.unload.skipped".to_string(),
                json!({"trigger": "pressure", "seq": 1, "reasons": ["shown", "undeclared"]})
            ),
        ]
    );
    window.pressure(json!({"level": "high", "seq": 2}));
    assert!(
        window.failures().contains(&(
            "memory-pressure".to_string(),
            r#"memory pressure report {"level":"high","seq":2} is not {level, seq}"#.to_string()
        )),
        "{:?}",
        window.failures()
    );
}

/// A normal report ends the pressure: a later hide unloads nothing before its deadline.
#[gpui_kit::test]
fn a_normal_report_ends_the_pressure(app: &mut TestAppContext) {
    let mut window = open(app);
    window.pressure(json!({"level": "warn", "seq": 1}));
    window.pressure(json!({"level": "normal", "seq": 2}));
    window.select("a2");
    window.events();
    window.later(Duration::from_secs(1));
    assert_eq!(window.state("a1"), "loaded");
    assert_eq!(window.events(), []);
}

/// A query of a region that fails protects the tab with `media-unknown` and is written to the log without a shown error; a later
/// decision that finds no media unloads the tab ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[gpui_kit::test]
fn a_failed_region_query_protects_its_tab_as_media_unknown(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.attach("a1", "lost");
    window.events();
    window.queries();
    assert_eq!(
        window.update(|shell, cx| shell.unload_tab("a1", "pressure", cx)),
        Ok(())
    );
    assert_eq!(
        window.queries(),
        [json!({"surface": "a1", "document": "lost"})]
    );
    assert_eq!(window.state("a1"), "loaded");
    assert!(window.reasons("a1").contains(&"media-unknown"));
    assert_eq!(window.failures(), []);
    let skipped: Vec<(String, Value)> = window
        .events()
        .into_iter()
        .filter(|(name, _)| name == "workbench.tab.unload.skipped")
        .collect();
    assert_eq!(
        skipped,
        [(
            "workbench.tab.unload.skipped".to_string(),
            json!({"trigger": "pressure", "seq": 0, "reasons": ["media-unknown"]})
        )]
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
