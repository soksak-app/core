//! The program state of a tab comes from the value that the watch of the program status of the surface of the tab delivers, or from
//! the event `program.state` of the background session of the tab while no surface of it is mounted: the shell checks each value,
//! shows a refused value as an error with the source `program <tab>` until a valid value or the end of its source, and writes the
//! overlays that a change offers to a tab through the host as a layout change ([program state](../../../docs/spec/program-state.md),
//! [tab overlays](../../../docs/spec/plugins.md#tab-overlays), [persistence](../../../docs/spec/projects.md#persistence)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// PROBLEM is the text of a refused program value after the JSON text of the value.
const PROBLEM: &str = " is not null or an object with only the members state, pid and app, where state is one of idle, working, blocked, pid is a positive integer or null and app is a text of 1 to 64 characters or null";

/// The plugins of the window: termprobe serves the category terminal and declares its program status termprobe.program,
/// otherprobe serves the category edit and declares none, and guiprobe declares the overlay gui on every terminal tab and the
/// overlay log on terminal tabs whose program is claude.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "termprobe", "name": "Termprobe", "mark": "T", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}, "program": "termprobe.program"},
               "categories": ["terminal"]}),
        json!({"id": "otherprobe", "name": "Otherprobe", "mark": "O", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}, "categories": ["edit"]}),
        json!({"id": "guiprobe", "name": "Guiprobe", "tabOverlays": [
            {"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "gui.html"}},
            {"id": "log", "label": "Log", "on": {"category": "terminal", "apps": ["claude"]},
             "composition": {"kind": "view", "page": "log.html"}},
        ]}),
    ]
}

/// model returns the model of a window that loaded the plugins of manifests and shows the project p, whose active space s1 holds
/// the card a with the terminal tabs t1, active, and t2, and the card b with the edit tab e1.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "termprobe", "title": "Terminal"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    let card = |card: &str, tabs: Value| json!({"card": card, "data": {"activeId": tabs[0]["id"], "tabs": tabs}});
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", json!([
            {"id": "t1", "plugin": "termprobe", "title": "t1", "origin": {"directory": null}},
            {"id": "t2", "plugin": "termprobe", "title": "t2", "origin": {"directory": null}},
        ]))},
        {"share": 0.5, "node": card("b", json!([{"id": "e1", "plugin": "otherprobe", "title": "e1", "origin": {"directory": null}}]))},
    ]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 1,
            "spaces": [{"id": "s1", "title": "space 1", "layout": {"state": state, "leader": "a", "lastCard": 2, "focusedId": "a"}}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Window is a window of the tests: its shell and the arguments of each `workspace` call that the host received.
struct Window<'a> {
    shell: Entity<Shell>,
    writes: Arc<Mutex<Vec<Value>>>,
    logged: Arc<Mutex<Vec<Value>>>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 800 whose shell shows the model of the tests and whose host answers the appearance dark, stores
/// each `workspace` patch and answers true, keeps each event of the batches of `log`, and draws a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let writes = Arc::new(Mutex::new(Vec::new()));
    let logged = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = app.add_window_view({
        let (writes, logged) = (writes.clone(), logged.clone());
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "pluginsState" | "sidecarsOutdated" => {
                    plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
                }
                "appearance" => Ok(json!({"mode": "dark"})),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                // The tab state store that the window reads when it opens is empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                // The tab files that the window lists when it opens are none.
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
                "workspace" if argument["kind"] == "patch" => {
                    writes.lock().expect("the writes").push(argument);
                    Ok(json!(true))
                }
                "compositionDeclare" | "presentSurfaces" | "surfaceFocus" | "setTheme" => {
                    Ok(Value::Null)
                }
                "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
                // A tab that leaves its last layout sends the retain snapshot of the layouts.
                "sidecarsRetain" => Ok(json!({"closed": 0})),
                // The event writer of the workbench delivers its batches through log, which the host answers with null.
                "log" => {
                    let events = argument["request"]["events"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    logged.lock().expect("the logged events").extend(events);
                    Ok(Value::Null)
                }
                _ => Err(format!("the tests call no host call {name} {argument}")),
            });
            Shell::new(binder, model(), calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    Window {
        shell,
        writes,
        logged,
        cx,
    }
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

impl Window<'_> {
    /// status delivers value, the value of the program status `termprobe.program` of the surface of tab.
    fn status(&mut self, tab: &str, value: Value) {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.program_status(tab, "termprobe.program", &value, cx)
            })
        });
        redraw(self.cx);
    }

    /// late returns the fields of each event `workbench.status.late` that the host received through `log`.
    fn late(&mut self) -> Vec<Value> {
        self.logged
            .lock()
            .expect("the logged events")
            .iter()
            .filter(|event| event["event"] == "workbench.status.late")
            .map(|event| event["fields"].clone())
            .collect()
    }

    /// event delivers value, the program of the event `program.state` that the sidecar sends for the background session of tab.
    fn event(&mut self, tab: &str, sidecar: &str, value: Value) {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.program_event(tab, sidecar, &value, cx)
            })
        });
        redraw(self.cx);
    }

    /// end ends the background session of tab.
    fn end(&mut self, tab: &str) {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.program_end(tab, cx)));
        redraw(self.cx);
    }

    /// perform runs command with params as an element of the window runs it.
    fn perform(&mut self, command: &str, params: Value) {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
        redraw(self.cx);
    }

    /// program returns the program of the tab id that `core.grid` reports.
    fn program(&mut self, id: &str) -> Value {
        let changed: Changed = Rc::new(|_, _| {});
        let shell = self.shell.clone();
        let grid = self
            .cx
            .update(|_, cx| {
                shell.update(cx, |shell, _| {
                    shell.status("status.get", &json!({"name": "core.grid"}), &changed)
                })
            })
            .expect("the status core.grid");
        grid["cards"]
            .as_array()
            .expect("the cards of core.grid")
            .iter()
            .flat_map(|card| card["tabs"].as_array().expect("the tabs of a card").clone())
            .find(|tab| tab["tab"] == id)
            .unwrap_or_else(|| panic!("core.grid reports no tab {id}: {grid}"))["program"]
            .clone()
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

    /// writes returns the `workspace` calls that the host received.
    fn writes(&self) -> Vec<Value> {
        self.writes.lock().expect("the writes").clone()
    }
}

/// stored_overlays returns the member `overlays` of the tab id of the first card of the layout that write stores.
fn stored_overlays(write: &Value, id: &str) -> Value {
    write["patch"]["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["tabs"]
        .as_array()
        .expect("the tabs of the card a")
        .iter()
        .find(|tab| tab["id"] == id)
        .unwrap_or_else(|| panic!("the write stores no tab {id}: {write}"))
        .get("overlays")
        .cloned()
        .unwrap_or(Value::Null)
}

/// A value of the program status of the surface of a tab gives the program of the tab, and the overlays that it offers the tab are
/// stored on the tab and written through the host once, as the page writes the layout after it stores them; a value that offers
/// nothing new writes nothing ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[test]
fn a_program_status_value_stores_the_offered_overlays_through_the_host() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    let claude = json!({"state": "working", "pid": 7, "app": "claude"});
    window.status("t1", claude.clone());
    assert_eq!(window.program("t1"), claude);
    assert_eq!(window.failures(), []);
    let writes = window.writes();
    assert_eq!(writes.len(), 1, "one layout write: {writes:?}");
    assert_eq!(writes[0]["kind"], "patch");
    assert_eq!(writes[0]["id"], "p");
    assert_eq!(
        stored_overlays(&writes[0], "t1"),
        json!(["guiprobe.gui", "guiprobe.log"])
    );
    assert_eq!(
        stored_overlays(&writes[0], "t2"),
        json!(["guiprobe.gui"]),
        "the overlay gui matches every terminal tab"
    );
    window.status("t1", claude);
    window.status("t1", Value::Null);
    assert_eq!(window.program("t1"), Value::Null);
    assert_eq!(
        window.writes().len(),
        1,
        "the overlays that matched t1 stay, so nothing is written again"
    );
}

/// A refused value of the program status of a surface gives the tab no program state and shows its text with the source
/// `program <tab>` once, until the status reports a valid value ([value](../../../docs/spec/program-state.md#value)).
#[test]
fn a_refused_program_status_value_shows_its_error_until_a_valid_value() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    window.status("t1", json!({"state": "idle", "pid": 7, "app": "claude"}));
    let busy = json!({"state": "busy", "pid": 7, "app": "claude"});
    window.status("t1", busy.clone());
    window.status("t1", busy);
    assert_eq!(window.program("t1"), Value::Null);
    assert_eq!(
        window.failures(),
        [(
            "program t1".to_string(),
            format!(
                r#"termprobe exposes termprobe.program on tab t1: program value {{"app":"claude","pid":7,"state":"busy"}}{PROBLEM}"#
            )
        )]
    );
    window.status("t1", json!({"state": "blocked", "pid": null, "app": null}));
    assert_eq!(
        window.program("t1"),
        json!({"state": "blocked", "pid": null, "app": null})
    );
    assert_eq!(window.failures(), [], "the valid value withdraws the error");
}

/// The event `program.state` of the background session of a tab gives the program of the tab while no status of a surface gives
/// one, a refused value shows its text with the source `program <tab>`, and the end of the session ends its program state and
/// withdraws its error ([background sessions](../../../docs/spec/program-state.md#background-sessions)).
#[test]
fn the_event_of_a_background_session_gives_the_program_until_the_session_ends() {
    let sidecar = "@scope/termprobe-sidecar";
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    let codex = json!({"state": "idle", "pid": 9, "app": "codex"});
    window.event("t2", sidecar, codex.clone());
    assert_eq!(window.program("t2"), codex);
    let claude = json!({"state": "working", "pid": 11, "app": "claude"});
    window.status("t2", claude.clone());
    assert_eq!(
        window.program("t2"),
        claude,
        "the status of the surface is the source before the session"
    );
    window.status("t2", Value::Null);
    assert_eq!(window.program("t2"), codex);
    window.event("t2", sidecar, json!("working"));
    assert_eq!(window.program("t2"), Value::Null);
    assert_eq!(
        window.failures(),
        [(
            "program t2".to_string(),
            format!(
                r#"@scope/termprobe-sidecar reports program.state on tab t2: program value "working"{PROBLEM}"#
            )
        )]
    );
    window.end("t2");
    assert_eq!(window.program("t2"), Value::Null);
    assert_eq!(
        window.failures(),
        [],
        "the end of the session withdraws its error"
    );
}

/// A tab that leaves the window ends its program state and withdraws the error of its program value
/// ([value](../../../docs/spec/program-state.md#value)).
#[test]
fn a_tab_that_leaves_the_window_withdraws_its_program_error() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    window.status("t2", json!({"state": "idle"}));
    assert_eq!(window.failures().len(), 1);
    window.perform("core.tab.close", json!({"tab": "t2"}));
    assert_eq!(window.failures(), [], "the tab t2 left the window");
}

/// A value for a tab whose plugin declares no program status, or for a tab that left the window, crossed the end of the follow of its
/// status: the window drops it, shows no error, keeps no program state and records `workbench.status.late`
/// ([following](../../../docs/spec/program-state.md#following)).
#[test]
fn a_value_after_the_end_of_its_follow_is_late() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    window.status("e1", json!({"state": "idle", "pid": 3, "app": null}));
    window.perform("core.tab.close", json!({"tab": "t2"}));
    window.status("t2", json!({"state": "working", "pid": 4, "app": null}));
    assert_eq!(window.program("e1"), Value::Null);
    assert_eq!(window.failures(), [], "a late value shows no error");
    assert_eq!(
        window.late(),
        [
            json!({"tab": "e1", "status": "termprobe.program"}),
            json!({"tab": "t2", "status": "termprobe.program"}),
        ]
    );
}
