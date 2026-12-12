//! The activities in a window of the GPUI test platform: the window takes the value of each status that declares activity on the
//! surface of a tab, or the event `activity` of the background session of a tab, derives the activities of the tabs, the cards, the
//! group cards and the spaces of its projects, publishes those of the spaces of each project with `projectActivity`, reports
//! `core.activity` and draws the icon of each activity before the name of its tab, group header, space tab and project tab
//! ([activity](../../../docs/spec/activity.md)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, point, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// The text of a value that is not an activity after the JSON text of the value.
const NOT_AN_ACTIVITY: &str = " is not one of attention, running, failed, idle";

/// The plugins of the window: termprobe declares the statuses termprobe.activity and termprobe.prompt with activity and the status
/// termprobe.title without it, and otherprobe declares none.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "termprobe", "name": "Termprobe", "mark": "T", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"status": [
            {"name": "termprobe.activity", "activity": true},
            {"name": "termprobe.title"},
            {"name": "termprobe.prompt", "activity": true},
        ]}}),
        json!({"id": "otherprobe", "name": "Otherprobe", "mark": "O", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ]
}

/// model returns the model of a window that loaded the plugins of manifests and shows the project p, whose active space s1 holds the
/// group card g of the card a with the terminal tabs t1, active, and t2 and the card b with the edit tab e1, and beside it the card c
/// with the terminal tab t3; its space s2 holds the card d with the terminal tab t4.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "termprobe", "title": "Terminal"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    let card = |card: &str, tabs: Value| json!({"card": card, "data": {"activeId": tabs[0]["id"], "tabs": tabs}});
    let tab = |id: &str, plugin: &str| json!({"id": id, "plugin": plugin, "title": id, "origin": {"directory": null}});
    let s1 = json!({"root": {"cut": "x", "kids": [
        {"share": 0.6, "node": {"box": "g", "data": {"name": "group g", "leader": "a"}, "inner": {"cut": "y", "kids": [
            {"share": 0.5, "node": card("a", json!([tab("t1", "termprobe"), tab("t2", "termprobe")]))},
            {"share": 0.5, "node": card("b", json!([tab("e1", "otherprobe")]))},
        ]}}},
        {"share": 0.4, "node": card("c", json!([tab("t3", "termprobe")]))},
    ]}});
    let s2 = json!({"root": card("d", json!([tab("t4", "termprobe")]))});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 2,
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": s1, "leader": "g", "lastCard": 3, "focusedId": "a"}},
                {"id": "s2", "title": "space 2", "layout": {"state": s2, "leader": "d", "lastCard": 1, "focusedId": "d"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Window is a window of the tests: its binder, its shell and the arguments of each `projectActivity` call that the host received.
struct Window<'a> {
    binder: Rc<Binder>,
    shell: Entity<Shell>,
    published: Arc<Mutex<Vec<Value>>>,
    logged: Arc<Mutex<Vec<Value>>>,
    forwards: Arc<Mutex<Vec<Value>>>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 800 whose shell shows the model of the tests and whose host answers the appearance dark, keeps
/// each `projectActivity` call, each `exposureForward` call, which it answers with the result null, and each event of the batches of
/// `log`, answers null to every other call, and draws a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let published = Arc::new(Mutex::new(Vec::new()));
    let logged = Arc::new(Mutex::new(Vec::new()));
    let forwards = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = app.add_window_view({
        let (binder, published, logged, forwards) = (
            binder.clone(),
            published.clone(),
            logged.clone(),
            forwards.clone(),
        );
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                // The tab state store that the window reads when it opens is empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                // The tab files that the window lists when it opens are none.
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                "projectActivity" => {
                    published.lock().expect("the publications").push(argument);
                    Ok(Value::Null)
                }
                // The event writer of the workbench delivers its batches as `log {action: "batch", events}`
                // ([writers](../../../docs/spec/logging.md#writers)).
                "log" => {
                    let events = argument["events"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    logged.lock().expect("the logged events").extend(events);
                    Ok(Value::Null)
                }
                "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
                // A view answers each status request that the window forwards to it.
                "exposureForward" => {
                    forwards.lock().expect("the forwards").push(argument);
                    Ok(json!({"result": null}))
                }
                _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
            });
            Shell::new(binder, model(), calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    Window {
        binder,
        shell,
        published,
        logged,
        forwards,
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
    /// update runs change on the shell and draws the next frame.
    fn update(&mut self, change: impl FnOnce(&mut Shell, &mut gpui_kit::Context<Shell>)) {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| shell.update(cx, change));
        redraw(self.cx);
    }

    /// status delivers value, the value of the status status of the surface of tab.
    fn status(&mut self, tab: &str, status: &str, value: Value) {
        self.update(|shell, cx| shell.activity_status(tab, status, &value, cx));
    }

    /// native sends the view call `runtime.native.call` of the host call name with payload from the view of the surface of tab, a
    /// tab of termprobe, as the view of a tab sends it ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    fn native(&mut self, tab: &str, id: u64, name: &str, payload: Value) {
        let call = json!({"surface": tab, "plugin": "termprobe", "generation": 1, "id": id,
            "command": "runtime.native.call", "params": {"name": name, "payload": payload}});
        self.update(|shell, cx| shell.view_call(&call, cx));
        redraw(self.cx);
    }

    /// forwarded takes the arguments of the `exposureForward` calls that the host received since the last take.
    fn forwarded(&self) -> Vec<Value> {
        std::mem::take(&mut *self.forwards.lock().expect("the forwards"))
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

    /// record delivers record, the event `project-activity` of the host.
    fn record(&mut self, record: Value) {
        self.update(|shell, cx| shell.project_activity(&record, cx));
    }

    /// activity returns the value of `core.activity`.
    fn activity(&mut self) -> Value {
        let changed: Changed = Rc::new(|_, _| {});
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| {
                shell.update(cx, |shell, _| {
                    shell.status("status.get", &json!({"name": "core.activity"}), &changed)
                })
            })
            .expect("the status core.activity")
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

    /// published takes the `projectActivity` calls that the host received since the last take.
    fn published(&self) -> Vec<Value> {
        std::mem::take(&mut *self.published.lock().expect("the publications"))
    }

    /// icons returns the number of the drawn elements of the name name.
    fn icons(&self, name: &str) -> usize {
        self.binder
            .tree()
            .iter()
            .filter(|element| element.name == name && element.bounds.is_some())
            .count()
    }
}

/// The spaces of the project p while t1 runs: the card a, the group card g around it and the space s1 run.
fn running_spaces() -> Value {
    json!({"s1": {"activity": "running", "cards": {"a": "running"}, "groups": {"g": "running"}}})
}

/// A value of a status that declares activity derives the activities of the tab, its card, its group card and its space: the
/// window publishes the spaces of the project, reports the tab in `core.activity` and draws its icon before the name of the tab, and
/// draws the icons of the project, the space and the group card from the record that the host sends back.
#[gpui_kit::test]
fn a_status_value_gives_the_activities_that_the_window_publishes_reports_and_draws(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    assert_eq!(
        window.published(),
        Vec::<Value>::new(),
        "no tab has an activity"
    );
    assert_eq!(window.activity(), json!({"projects": {}, "tabs": {}}));
    window.status("t1", "termprobe.activity", json!("running"));
    assert_eq!(
        window.published(),
        [json!({"id": "p", "spaces": running_spaces()})]
    );
    assert_eq!(
        window.activity(),
        json!({"projects": {}, "tabs": {"t1": "running"}})
    );
    assert_eq!(window.icons("core.activity.tab"), 1);
    assert_eq!(window.icons("core.activity.group"), 0);
    let projects = json!({"p": {"activity": "running", "spaces": running_spaces()}});
    window.record(json!({"revision": 1, "projects": projects}));
    assert_eq!(
        window.activity(),
        json!({"projects": projects, "tabs": {"t1": "running"}})
    );
    for name in [
        "core.activity.project",
        "core.activity.space",
        "core.activity.group",
        "core.activity.tab",
    ] {
        assert_eq!(window.icons(name), 1, "the window draws one {name}");
    }
    window.record(json!({"revision": 1, "projects": {}}));
    assert_eq!(
        window.activity()["projects"],
        projects,
        "a record of a revision that is not higher stays unread"
    );
    assert_eq!(window.published(), Vec::<Value>::new(), "nothing changed");
}

/// The highest activity of the statuses of a tab is its activity, a status of another space gives its own space an activity, and a
/// project whose spaces have no activity left publishes empty spaces.
#[gpui_kit::test]
fn the_highest_activity_of_the_statuses_holds_and_an_ended_activity_is_withdrawn(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    window.status("t1", "termprobe.activity", json!("idle"));
    window.status("t1", "termprobe.prompt", json!("attention"));
    window.status("t4", "termprobe.activity", json!("failed"));
    let published = window.published();
    assert_eq!(
        published.last(),
        Some(&json!({"id": "p", "spaces": {
            "s1": {"activity": "attention", "cards": {"a": "attention"}, "groups": {"g": "attention"}},
            "s2": {"activity": "failed", "cards": {"d": "failed"}, "groups": {}},
        }}))
    );
    for (tab, status) in [
        ("t1", "termprobe.activity"),
        ("t1", "termprobe.prompt"),
        ("t4", "termprobe.activity"),
    ] {
        window.status(tab, status, Value::Null);
    }
    assert_eq!(
        window.published().last(),
        Some(&json!({"id": "p", "spaces": {}}))
    );
    assert_eq!(window.activity()["tabs"], json!({}));
}

/// A value that is neither an activity nor null gives no activity and shows its error with the source `activity <tab>` until the
/// statuses of the tab report valid values again; a value of a status that the window does not follow on the tab shows that.
#[gpui_kit::test]
fn a_value_that_is_no_activity_shows_its_error_until_a_valid_value(app: &mut TestAppContext) {
    let mut window = open(app);
    window.status("t1", "termprobe.activity", json!("busy"));
    assert_eq!(
        window.failures(),
        [(
            "activity t1".to_string(),
            format!(
                "termprobe exposes termprobe.activity on tab t1: activity value \"busy\"{NOT_AN_ACTIVITY}"
            )
        )]
    );
    assert_eq!(window.activity()["tabs"], json!({}));
    window.status("t1", "termprobe.prompt", json!(3));
    assert_eq!(
        window.failures(),
        [(
            "activity t1".to_string(),
            format!(
                "termprobe exposes termprobe.activity on tab t1: activity value \"busy\"{NOT_AN_ACTIVITY}"
            )
        )],
        "the first status in the order of the declaration gives the text"
    );
    window.status("t1", "termprobe.activity", json!("running"));
    window.status("t1", "termprobe.prompt", Value::Null);
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    assert_eq!(window.activity()["tabs"], json!({"t1": "running"}));
    // A value of a status that the window does not follow on the tab crossed the end of its follow: the window drops it, shows no
    // error and records workbench.status.late.
    window.status("t1", "termprobe.title", json!("running"));
    window.status("e1", "termprobe.activity", json!("running"));
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    assert_eq!(window.activity()["tabs"], json!({"t1": "running"}));
    assert_eq!(
        window.late(),
        [
            json!({"tab": "t1", "status": "termprobe.title"}),
            json!({"tab": "e1", "status": "termprobe.activity"}),
        ]
    );
}

/// The event `activity` of the background session of a tab gives the tab its activity while no status of its surface gives one, a
/// value that is no activity shows its error, and the end of the session ends both.
#[gpui_kit::test]
fn a_background_session_gives_its_tab_an_activity_until_it_ends(app: &mut TestAppContext) {
    let mut window = open(app);
    window.update(|shell, cx| shell.activity_event("t3", "@scope/vt", &json!("attention"), cx));
    assert_eq!(window.activity()["tabs"], json!({"t3": "attention"}));
    assert_eq!(
        window.published(),
        [
            json!({"id": "p", "spaces": {"s1": {"activity": "attention", "cards": {"c": "attention"}, "groups": {}}}})
        ]
    );
    window.status("t3", "termprobe.activity", json!("idle"));
    assert_eq!(
        window.activity()["tabs"],
        json!({"t3": "idle"}),
        "a status of the surface gives the activity before the session"
    );
    window.update(|shell, cx| shell.activity_event("t3", "@scope/vt", &json!("busy"), cx));
    assert_eq!(
        window.failures(),
        [(
            "background activity t3".to_string(),
            format!(
                "@scope/vt reports activity on tab t3: activity value \"busy\"{NOT_AN_ACTIVITY}"
            )
        )]
    );
    window.update(|shell, cx| shell.activity_end("t3", cx));
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    assert_eq!(window.activity()["tabs"], json!({"t3": "idle"}));
}

/// The error of the statuses of the surface of a tab and the error of the event `activity` of its background session are two errors:
/// the first takes the source `activity <tab>` and the second `background activity <tab>`, so a valid value of one sender withdraws
/// only its own error ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
#[gpui_kit::test]
fn the_errors_of_the_statuses_and_of_the_background_session_of_a_tab_are_separate(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    let surface = (
        "activity t3".to_string(),
        format!(
            "termprobe exposes termprobe.activity on tab t3: activity value \"busy\"{NOT_AN_ACTIVITY}"
        ),
    );
    let session = (
        "background activity t3".to_string(),
        format!("@scope/vt reports activity on tab t3: activity value \"late\"{NOT_AN_ACTIVITY}"),
    );
    window.status("t3", "termprobe.activity", json!("busy"));
    window.update(|shell, cx| shell.activity_event("t3", "@scope/vt", &json!("late"), cx));
    assert_eq!(window.failures(), [surface.clone(), session.clone()]);
    window.update(|shell, cx| shell.activity_event("t3", "@scope/vt", &json!("idle"), cx));
    assert_eq!(
        window.failures(),
        std::slice::from_ref(&surface),
        "a valid value of the session keeps the error of the statuses"
    );
    window.update(|shell, cx| shell.activity_event("t3", "@scope/vt", &json!("late"), cx));
    window.status("t3", "termprobe.activity", json!("running"));
    assert_eq!(
        window.failures(),
        [session],
        "a valid value of the statuses keeps the error of the session"
    );
    window.update(|shell, cx| shell.activity_end("t3", cx));
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
}

/// A record of another form shows as an error of the window and leaves the record as it was.
#[gpui_kit::test]
fn a_record_of_another_form_shows_its_error(app: &mut TestAppContext) {
    let mut window = open(app);
    window.record(json!({"revision": 1}));
    assert_eq!(
        window.failures(),
        [(
            "project-activity".to_string(),
            "project-activity: the event is not {revision, projects}: {\"revision\":1}".to_string()
        )]
    );
    assert_eq!(window.activity()["projects"], json!({}));
}

/// A tab that leaves the window ends its values and withdraws the error of its values.
#[gpui_kit::test]
fn a_tab_that_leaves_the_window_ends_its_activity(app: &mut TestAppContext) {
    let mut window = open(app);
    window.status("t3", "termprobe.activity", json!("running"));
    window.status("t2", "termprobe.activity", json!("busy"));
    window.published();
    window.update(|shell, cx| shell.perform("core.tab.close", &json!({"tab": "t3"}), cx));
    window.update(|shell, cx| shell.perform("core.tab.close", &json!({"tab": "t2"}), cx));
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    assert_eq!(window.activity()["tabs"], json!({}));
    assert_eq!(
        window.published().last(),
        Some(&json!({"id": "p", "spaces": {}}))
    );
}

/// A group card with a running tab shows the icon of its activity in its header, immediately before its name, once the record of
/// the host holds the activity that the window derived and published; the icon goes when the record withdraws it
/// ([drawing](../../../docs/spec/activity.md#drawing)).
#[gpui_kit::test]
fn a_group_with_a_running_tab_shows_the_icon_in_its_header(app: &mut TestAppContext) {
    let mut window = open(app);
    window.status("t1", "termprobe.activity", json!("running"));
    let published = window.published();
    assert_eq!(published, [json!({"id": "p", "spaces": running_spaces()})]);
    window.record(json!({"revision": 1, "projects": {
        "p": {"activity": "running", "spaces": published[0]["spaces"]},
    }}));
    let drawn = |name: &str| {
        let drawn: Vec<_> = window
            .binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            .filter_map(|element| element.bounds)
            .collect();
        assert_eq!(drawn.len(), 1, "the window draws one {name}");
        drawn[0]
    };
    let (header, icon, name) = (
        drawn("core.group.header"),
        drawn("core.activity.group"),
        drawn("core.group.name"),
    );
    assert!(
        header.contains(&icon.origin)
            && header.contains(&(icon.bottom_right() - point(px(1.), px(1.)))),
        "the icon {icon:?} stands in the header {header:?}"
    );
    let gap = name.left() - icon.right();
    assert!(
        gap >= px(0.) && gap <= icon.size.width,
        "the icon {icon:?} stands immediately before the name {name:?}"
    );
    window.status("t1", "termprobe.activity", Value::Null);
    window.record(json!({"revision": 2, "projects": {}}));
    assert_eq!(window.icons("core.activity.group"), 0);
}

/// The window follows each status that declares activity on the surface of each tab of its projects: when the view of a tab
/// registers such a status, the window forwards `status.watch` of it to that view, and each value that the view sends is the value
/// of the status on the tab, which the window reports in `core.activity`, publishes and draws before the tab, the space tab and the
/// project tab ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab), [drawing](../../../docs/spec/activity.md#drawing)).
#[gpui_kit::test]
fn the_window_follows_the_activity_status_that_the_surface_of_a_tab_registers(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    window.forwarded();
    window.native(
        "t1",
        1,
        "registered",
        json!({"kind": "status", "name": "termprobe.activity"}),
    );
    assert_eq!(
        window.forwarded(),
        [json!({"surface": "t1", "method": "status.watch",
            "params": {"name": "termprobe.activity", "surface": "t1"}})],
        "the window watches the registered activity status on the surface of the tab"
    );
    window.native(
        "t1",
        2,
        "changed",
        json!({"name": "termprobe.activity", "value": "idle", "version": 1}),
    );
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    assert_eq!(
        window.activity(),
        json!({"projects": {}, "tabs": {"t1": "idle"}})
    );
    let spaces = json!({"s1": {"activity": "idle", "cards": {"a": "idle"}, "groups": {"g": "idle"}}});
    assert_eq!(
        window.published(),
        [json!({"id": "p", "spaces": spaces})]
    );
    window.record(json!({"revision": 1, "projects": {
        "p": {"activity": "idle", "spaces": spaces},
    }}));
    for name in [
        "core.activity.project",
        "core.activity.space",
        "core.activity.tab",
    ] {
        assert_eq!(window.icons(name), 1, "the window draws one {name}");
    }
}
