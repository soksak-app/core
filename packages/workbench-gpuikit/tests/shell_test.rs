//! The shell is the root view of a window of the workbench: it composes the screens of the window from the components of the
//! component set, and its elements run the declared commands on the model of the window
//! ([gpuikit workbench](../../../docs/spec/hosts.md#gpuikit-workbench)).

#[path = "support/roles.rs"]
mod roles;

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, Role, TestAppContext, VisualTestContext, base::test_support, size};
use serde_json::{Map, Value, json};
use soksak_host::{
    arguments::decode, debug, documents, exposure, file_place, projects, sidecars, surfaces, theme,
    windows, workspace,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Facts},
    declarations::declarations,
    host_calls::{Calls, HOST_CALLS},
    plugin_state::Release,
    program_state::page_text,
    registry::{
        Changed, FAILED, INVALID_PARAMS, Refusal, UNKNOWN_METHOD, UNKNOWN_NAME, UNREGISTERED,
        answer,
    },
    shell::{Applied, Model, Project, Screen, Shell},
    surfaces::{FrameLayout, Slot},
};

/// written returns value as a client reads it from the text that the workbench writes, each number as JSON.stringify writes it
/// ([relay](../../../docs/spec/exposure.md#relay)).
fn written(value: Value) -> Value {
    serde_json::from_str(&page_text(&value)).expect("the page text reads as JSON")
}

/// project returns a project of two spaces whose first space holds the cards a, with the tabs a1 and a2, and b beside it.
fn project(id: &str, pinned: bool) -> Project {
    let card = |card: &str, tabs: &[&str]| {
        json!({
            "card": card,
            "data": {
                "activeId": tabs[0],
                "tabs": tabs
                    .iter()
                    .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "role": null}))
                    .collect::<Vec<Value>>(),
            },
        })
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", &["a1", "a2"])},
        {"share": 0.5, "node": card("b", &["b1"])},
    ]}});
    Project {
        id: id.to_string(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": state, "leader": "a", "lastCard": 1}},
                {"id": "s2", "title": "space 2", "layout": {"state": {"root": card("c", &["c1"])}, "leader": "c", "lastCard": 1}},
            ],
        }),
    }
}

/// plugins_state returns the answer of `pluginsState` whose installation holds the enabled plugin alpha and the disabled plugin beta.
fn plugins_state() -> Value {
    let plugin = |enabled: bool| json!({"version": "1.0.0", "path": "/plugins/x/1.0.0", "enabled": enabled, "sidecars": {}});
    json!({"core": "1.0.0", "registry": null, "index": null, "folders": 2, "firstRun": false, "starter": null, "held": [],
           "installed": {"format": 3, "plugins": {"alpha": plugin(true), "beta": plugin(false)}, "sidecars": {}}})
}

/// PROJECTS is the folder that holds the folders of the projects of the workspace of the tests.
const PROJECTS: &str = "/projects/";

/// checks_folder returns whether the host call name with argument checks the folder of a project of the workspace.
fn checks_folder(name: &str, argument: &Value) -> bool {
    name == "projectFolder"
        && argument
            .as_str()
            .is_some_and(|root| root.starts_with(PROJECTS))
}

/// decoded decodes the argument of the host call name as the handler of the table HOST_CALLS decodes it, with the request types of
/// the host library, and refuses an argument of another form with the wording of the host library, so that a call that the test
/// host answers is a call that the host takes ([workbench](../../../docs/spec/hosts.md#workbench)).
fn decoded(name: &str, argument: &Value) -> Result<(), String> {
    match name {
        "workspace" => decode::<workspace::Request>("request", argument).map(drop),
        "projectFolder" => decode::<String>("root", argument).map(drop),
        "projectOpen" => decode::<windows::OpenProject>("request", argument).map(drop),
        "projectShown" => decode::<windows::ProjectShown>("request", argument).map(drop),
        "projectRelease" | "projectRemoveAsk" => decode::<String>("id", argument).map(drop),
        "folderChoose" if argument.is_null() => Ok(()),
        "appearance" | "appUpdateState" | "pluginsState" | "sidecarsOutdated" | "windowControls"
            if argument.is_null() =>
        {
            Ok(())
        }
        "folderSave" => decode::<file_place::FolderSaveRequest>("request", argument).map(drop),
        "filePlace" => decode::<file_place::FilePlaceRequest>("request", argument).map(drop),
        "projectCreate" => decode::<projects::CreateProject>("request", argument).map(drop),
        "projectClone" => decode::<projects::CloneProject>("request", argument).map(drop),
        "exposureReply" => decode::<String>("request", argument).map(drop),
        "debugRecord" => decode::<debug::RecordRequest>("request", argument).map(drop),
        "debugFiles" | "windowState" if argument.is_null() => Ok(()),
        "exposureChanged" => decode::<exposure::Changed>("request", argument).map(drop),
        "exposureRegister" => decode::<exposure::Register>("request", argument).map(drop),
        "exposureForward" => decode::<exposure::Forward>("request", argument).map(drop),
        "viewReply" => decode::<documents::ViewReply>("request", argument).map(drop),
        "viewEvent" => decode::<documents::ViewEventRequest>("request", argument).map(drop),
        // The host library decodes the argument of viewReload as a request of the one member surface, a text.
        "viewReload" => match argument.as_object() {
            Some(members) if members.len() == 1 && members["surface"].is_string() => Ok(()),
            _ => Err(format!("viewReload takes {{surface}}, not {argument}")),
        },
        "compositionDeclare" => {
            decode::<surfaces::CompositionDeclareRequest>("request", argument).map(drop)
        }
        "setTheme" => decode::<theme::Theme>("theme", argument).map(drop),
        "setDialogBackground" => {
            decode::<soksak_host::modals::DialogBackground>("request", argument).map(drop)
        }
        "syncSurfaces" => decode::<surfaces::SyncRequest>("request", argument).map(drop),
        "setTheme" => decode::<soksak_host::theme::Theme>("theme", argument).map(drop),
        "presentSurfaces" => decode::<surfaces::PresentRequest>("request", argument).map(drop),
        "cancelSurfaces" => decode::<surfaces::CancelRequest>("request", argument).map(drop),
        "log" | "performance" => {
            decode::<serde_json::Map<String, Value>>("request", argument).map(drop)
        }
        // The data file calls take the params of the view call with the surface of the view
        // ([data files](../../../docs/spec/native-surfaces.md#data-files)), which the replay of the shared case compares member by member.
        "dataFileAppend" | "dataFileRead" | "dataFileRemove" => {
            decode::<serde_json::Map<String, Value>>("request", argument).map(drop)
        }
        "sidecarsRetain" => match argument.as_object() {
            Some(members) if members.len() == 1 => {
                decode::<Vec<sidecars::RetainedSurface>>("surfaces", &members["surfaces"]).map(drop)
            }
            _ => Err(format!("sidecarsRetain takes {{surfaces}}, not {argument}")),
        },
        _ => Err(format!(
            "the test host decodes no argument {argument} of {name}"
        )),
    }
}

/// Host stands in for the host of a window: it records each host call of the shell with its argument, and answers a call that the
/// table HOST_CALLS names with the answer that `answers` holds for its name or null, or with the error that `refused` holds for its
/// name, and another name with the refusal of the table. `projectOpen` answers that this window owns the project and staged it,
/// `appearance` answers the dark appearance of the system, `appUpdateState` answers a core without a candidate,
/// `sidecarsOutdated` answers no outdated sidecar, and `workspace rolesStatus` answers a host without roles. A
/// `workspace add` stores its project in `stored`, or answers the stored project of the same root, and the snapshot of `workspace`
/// gives the stored projects. `workspace tabState` answers the answer of the name `tabState` or null, and each `workspace
/// tabStatePut` answers the size 120. `recorded` holds the fields `{where, text}` of each record `workbench.record.error` of the
/// batches of the event writer.
#[derive(Clone)]
struct Host {
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    recorded: Arc<Mutex<Vec<Value>>>,
    refused: Arc<Mutex<HashMap<String, String>>>,
    answers: Arc<Mutex<HashMap<String, Value>>>,
    stored: Arc<Mutex<Vec<Value>>>,
    missing: Arc<Mutex<HashMap<String, String>>>,
}

impl Default for Host {
    fn default() -> Self {
        let host = Self {
            calls: Arc::default(),
            recorded: Arc::default(),
            refused: Arc::default(),
            answers: Arc::default(),
            stored: Arc::default(),
            missing: Arc::default(),
        };
        host.answer("projectOpen", json!({"local": true, "staged": true}));
        host.answer("appearance", json!({"mode": "dark"}));
        host.answer(
            "appUpdateState",
            json!({"version": "1.0.0", "available": null}),
        );
        host.answer("pluginsState", plugins_state());
        host.answer("sidecarsOutdated", json!([]));
        host.answer(
            "syncSurfaces",
            json!({"ticket": 4, "placements": [], "chrome": {"controls": null, "row": 38}}),
        );
        host
    }
}

impl Host {
    /// calls returns the calls of a shell that this host answers.
    fn calls(&self) -> Calls {
        let host = self.clone();
        Arc::new(move |name, argument| {
            // The event writer of the workbench delivers its batches through log, which the host answers with null; events_test
            // checks them, so the calls of the host leave them out and keep the policies that the window sends.
            if name == "log" && argument["action"] != "policy" {
                let events = argument["events"].as_array().cloned();
                host.recorded.lock().expect("the recorded errors").extend(
                    events
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|event| event["event"] == "workbench.record.error")
                        .map(|event| {
                            json!({"where": event["fields"]["where"], "text": event["fields"]["text"]})
                        }),
                );
                return decoded(name, &argument).map(|()| Value::Null);
            }
            host.calls
                .lock()
                .expect("the calls of the host")
                .push((name.to_string(), argument.clone()));
            if !HOST_CALLS.iter().any(|(entry, _)| *entry == name) {
                return Err(format!("unknown host call: {name}"));
            }
            decoded(name, &argument)?;
            // The folder of a project of the workspace is readable unless the test made it missing.
            if let Some(root) = argument.as_str().filter(|root| root.starts_with(PROJECTS))
                && name == "projectFolder"
            {
                return match host.missing.lock().expect("the missing folders").get(root) {
                    Some(error) => Err(error.clone()),
                    None => Ok(json!({"root": root, "identity": "1:1"})),
                };
            }
            // The role status that the shell reads when the window opens is that of a host without roles.
            if roles::is_read(name, &argument) {
                return Ok(roles::status());
            }
            if let Some(error) = host.refused.lock().expect("the refusals").get(name) {
                return Err(error.clone());
            }
            let mut stored = host.stored.lock().expect("the stored projects");
            match (name, argument["kind"].as_str()) {
                ("workspace", Some("add")) => {
                    let project = argument["project"].clone();
                    let known = stored.iter().find(|known| known["root"] == project["root"]);
                    if let Some(known) = known {
                        return Ok(known.clone());
                    }
                    stored.push(project.clone());
                    return Ok(project);
                }
                ("workspace", Some("snapshot")) => {
                    return Ok(json!({"projects": *stored, "common": {}, "pluginData": {}}));
                }
                ("workspace", Some("tabStatePut")) => return Ok(json!(120)),
                // The folders of tab files: the listing answers the answer of the name `tabFiles` or `[]`, and a removal null.
                ("workspace", Some("tabFiles")) => {
                    let answers = host.answers.lock().expect("the answers");
                    return Ok(answers.get("tabFiles").cloned().unwrap_or(json!([])));
                }
                ("workspace", Some("tabFilesRemove")) => return Ok(Value::Null),
                ("workspace", Some("tabState")) => {
                    let answers = host.answers.lock().expect("the answers");
                    return Ok(answers.get("tabState").cloned().unwrap_or(Value::Null));
                }
                _ => {}
            }
            let answers = host.answers.lock().expect("the answers");
            Ok(answers.get(name).cloned().unwrap_or(Value::Null))
        })
    }

    /// answer makes the host answer each later call name with value.
    fn answer(&self, name: &str, value: Value) {
        self.answers
            .lock()
            .expect("the answers")
            .insert(name.to_string(), value);
    }

    /// diagnostics returns the host calls that told the diagnostic settings, the log policies and the switches of the trace, in
    /// their order.
    fn diagnostics(&self) -> Vec<(String, Value)> {
        self.all()
            .into_iter()
            .filter(|(name, _)| name == "log" || name == "performance")
            .collect()
    }

    /// settings returns the host calls that wrote the settings, in their order.
    fn settings(&self) -> Vec<(String, Value)> {
        self.made()
            .into_iter()
            .filter(|(name, argument)| name == "workspace" && argument["kind"] == "settings")
            .collect()
    }

    /// made returns the host calls that the shell made for its commands, in their order: every call but the reads of the appearance
    /// of the system, of the application update, of the plugin state, of the window controls, of the notification state, of the role status, of the tab
    /// state store and of the folders of the tab files and the theme placement that the shell makes when the window opens, the tellings of the diagnostic settings, the
    /// layout requests of the frames, which a shown error changes too because an error toast is an item of the top layer
    /// ([top layer](../../../docs/spec/native-surfaces.md#top-layer)) and which [placed](Self::placed) returns, and the checks of the
    /// folders of the projects of the workspace, which the project home makes each time it is shown.
    fn made(&self) -> Vec<(String, Value)> {
        self.all()
            .into_iter()
            .filter(|(name, argument)| {
                name != "appearance"
                    && name != "appUpdateState"
                    // The window theme and the notification state are synced when the window opens, not by the remove path.
                    && name != "setTheme"
                    && name != "notificationState"
                    && name != "pluginsState"
                    && name != "sidecarsOutdated"
                    && name != "windowControls"
                    && name != "notificationState"
                    && name != "setTheme"
                    && name != "log"
                    && name != "performance"
                    && !name.ends_with("Surfaces")
                    && !roles::is_read(name, argument)
                    && !(name == "workspace" && argument["kind"] == "tabState")
                    && !(name == "workspace" && argument["kind"] == "tabFiles")
                    && !checks_folder(name, argument)
            })
            .collect()
    }

    /// placed returns the layout requests of the frames and the declarations of the compositions, in their order.
    fn placed(&self) -> Vec<(String, Value)> {
        self.all()
            .into_iter()
            .filter(|(name, _)| name.ends_with("Surfaces") || name == "compositionDeclare")
            .collect()
    }

    /// lose makes the host answer each later check of the folder root with the error message.
    fn lose(&self, root: &str, message: &str) {
        self.missing
            .lock()
            .expect("the missing folders")
            .insert(root.to_string(), message.to_string());
    }

    /// all returns every host call that the shell made, in their order.
    fn all(&self) -> Vec<(String, Value)> {
        self.calls.lock().expect("the calls of the host").clone()
    }

    /// refuse makes the host refuse each later call name with error.
    fn refuse(&self, name: &str, error: &str) {
        self.refused
            .lock()
            .expect("the refusals")
            .insert(name.to_string(), error.to_string());
    }
}

/// open opens a window of 1200 by 800 whose shell shows model and calls a host that answers each call with null, draws a frame and
/// returns the binder, the shell and the window.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    open_on(app, model, &Host::default())
}

/// open_on opens the window of open whose shell calls host.
fn open_on<'a>(
    app: &'a mut TestAppContext,
    model: Model,
    host: &Host,
) -> (Rc<Binder>, Entity<Shell>, &'a mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls = host.calls();
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    (binder, shell, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

/// count returns the number of the elements of name in the last frame.
fn count(binder: &Binder, name: &str) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == name)
        .count()
}

/// press clicks the element of name at index in the last frame through the binder and draws the next frame.
fn press(binder: &Binder, cx: &mut VisualTestContext, name: &str, index: usize) {
    let pressed = cx.update(|window, cx| {
        answer(
            binder,
            "element.act",
            &json!({"name": name, "index": index, "action": "click"}),
            window,
            cx,
        )
    });
    assert!(pressed.is_ok(), "{name} {index}: {pressed:?}");
    redraw(cx);
}

/// declared returns the declared model of an environment whose new space holds the card main with one tab of notes.
fn declared() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    Model::declared("main", &environment, &[]).expect("the declared model")
}

/// workspace returns the declared model with the projects p and q, p pinned, and p shown.
fn workspace() -> Model {
    let mut model = declared();
    model.projects = vec![project("p", true), project("q", false)];
    model
}

#[test]
fn the_model_of_a_window_holds_the_name_of_its_window_and_refuses_an_empty_name() {
    assert_eq!(declared().window, "main");
    let environment = json!({"workspace": {"grid": {"root": {"card": "main", "tabs": []}}}});
    assert_eq!(
        Model::declared("", &environment, &[]).map(drop),
        Err("the model names no window".to_string())
    );
}

#[test]
fn a_frame_of_the_shell_commits_the_tree_of_that_frame() {
    let mut app = TestAppContext::single();
    let (binder, _, cx) = open(&mut app, declared());
    binder.begin();
    binder.record(
        "core.card.tab".into(),
        "".into(),
        None,
        None,
        None,
        None,
        None,
        false,
        Facts::default(),
    );
    binder.commit();
    redraw(cx);
    assert_eq!(
        count(&binder, "core.tab"),
        0,
        "the shell kept the tree of an earlier frame"
    );
}

#[test]
fn a_window_without_a_shown_project_shows_the_project_home_with_its_projects() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().screen()),
        Screen::Home
    );
    for name in [
        "core.chrome.bar",
        "core.chrome.projects",
        "core.chrome.settings",
        "core.chrome.notices",
        "core.home.search",
        "core.home.add",
        "core.home.status.projects",
    ] {
        assert_eq!(count(&binder, name), 1, "{name}");
    }
    assert_eq!(
        count(&binder, "core.home.open"),
        2,
        "a row for each project"
    );
    assert_eq!(
        count(&binder, "core.card"),
        0,
        "the project home shows no card"
    );
}

#[test]
fn opening_a_project_shows_its_tab_its_spaces_and_the_cards_of_its_active_space() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().screen()),
        Screen::Work
    );
    assert_eq!(
        count(&binder, "core.project-tab"),
        1,
        "the tab of the opened project"
    );
    assert_eq!(count(&binder, "core.space-tab"), 2, "a tab for each space");
    assert_eq!(
        count(&binder, "core.space-tab.close"),
        2,
        "two spaces can close"
    );
    assert_eq!(count(&binder, "core.card"), 2, "the cards a and b");
    assert_eq!(count(&binder, "core.card.tab"), 3, "the tabs a1, a2 and b1");
    assert_eq!(
        count(&binder, "core.chrome.left"),
        1,
        "the switches of the window sidebars"
    );
    assert_eq!(count(&binder, "core.statusbar.cards"), 1);
}

/// A frame that draws the views of a project declares the composition of each view and then sends the preparation of its lines
/// and the presentation of the preparation that the host answered, one after the other
/// ([native views](../../../docs/spec/hosts.md#native-views)).
#[test]
fn a_frame_that_draws_views_declares_them_and_prepares_and_presents_their_placement() {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    shown.record["spaces"][1]["layout"]["state"]["root"]["data"]["tabs"][0]["origin"] =
        json!({"directory": null});
    model.projects = vec![shown];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, _, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    let placed = host.placed();
    let names: Vec<&str> = placed.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "compositionDeclare",
            "compositionDeclare",
            "compositionDeclare",
            "compositionDeclare",
            "syncSurfaces",
            "presentSurfaces"
        ],
        "{placed:?}"
    );
    assert_eq!(placed[0].1["surface"], json!("a1"));
    assert_eq!(placed[1].1["surface"], json!("b1"));
    // The hidden tabs of a plugin without surface.unload mount with the project
    // ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    let ids: Vec<&Value> = placed[4].1["surfaces"]
        .as_array()
        .expect("the surfaces of the preparation")
        .iter()
        .map(|surface| &surface["id"])
        .collect();
    assert_eq!(ids, [&json!("a1"), &json!("b1"), &json!("a2"), &json!("c1")]);
    assert_eq!(
        placed[5].1,
        json!({"ticket": 4, "placements": [], "settled": true}),
        "the presentation of the answered preparation"
    );
}

/// Layout stands in for the host side of the frames of a window: it opens the layout transaction with the ticket 9 and places
/// every slot.
struct Layout;

impl FrameLayout for Layout {
    fn open(&self) -> Result<u64, String> {
        Ok(9)
    }

    fn place(&self, _: &Slot) -> Result<(), String> {
        Ok(())
    }
}

/// A frame that draws other lines opens the layout transaction of its window, and a placement of those lines that sends no
/// preparation, because the views of the lines are refused as before, cancels that transaction
/// ([layout transaction](../../../docs/spec/native-surfaces.md#layout-transaction)).
#[test]
fn a_placement_that_sends_no_preparation_cancels_the_transaction_that_its_frame_opened() {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    // The tabs have no origin, so the view of each tab is refused.
    model.projects = vec![project("p", true)];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    cx.update(|_, cx| shell.read(cx).surfaces().connect(Rc::new(Layout)));
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    let placed = |host: &Host| -> Vec<(String, Value)> {
        host.placed()
            .into_iter()
            .filter(|(name, _)| name.ends_with("Surfaces"))
            .collect()
    };
    let opened = placed(&host);
    // The first lines are placed, and the refusals of the views of the two shown and the two hidden tabs show error toasts, of which
    // a window shows three ([toasts](../../../docs/spec/notifications.md#toasts)): items of the top layer, which the next layout
    // request carries ([top layer](../../../docs/spec/native-surfaces.md#top-layer)).
    assert_eq!(
        opened
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        [
            "syncSurfaces",
            "presentSurfaces",
            "syncSurfaces",
            "presentSurfaces"
        ],
        "the first lines are placed, then the toasts: {opened:?}"
    );
    assert_eq!(opened[0].1.get("topLayer"), None, "{opened:?}");
    let toasts: Vec<&Value> = opened[2].1["topLayer"]
        .as_array()
        .expect("the items of the top layer")
        .iter()
        .map(|item| &item["id"])
        .collect();
    assert_eq!(toasts.len(), 3, "{opened:?}");
    assert!(
        toasts
            .iter()
            .all(|id| id.as_str().is_some_and(|id| id.starts_with("toast "))),
        "{opened:?}"
    );
    press(&binder, cx, "core.card.tab", 1);
    cx.run_until_parked();
    assert_eq!(
        placed(&host)[opened.len()..],
        [("cancelSurfaces".to_string(), json!({"ticket": 9}))],
        "the lines a2 and b1 change no preparation"
    );
}

/// A view call of the window is answered through `viewReply` with the start of the window, the surface, the generation and the id
/// of the call: `tab.params` stores the params with the tab and writes the layout, a core command runs as `command.run` runs it, a
/// core command that the declaration does not hold is refused, and a call that the window does not serve is refused
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_view_call_is_answered_through_view_reply() {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"},
            "params": {"type": "object", "properties": {"file": {"type": "string"}}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    model.projects = vec![project("p", true)];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    let before = host.made().len();
    let call = |id: u64, command: &str, params: Value| json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": id, "command": command, "params": params});
    for (id, command, params) in [
        (1, "tab.params", json!({"params": {"file": "a.md"}})),
        (2, "core.sidebar.toggle", json!({"side": "left"})),
        (3, "core.absent", json!({})),
        (4, "runtime.theme", Value::Null),
    ] {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.view_call(&call(id, command, params), cx)
            })
        });
        redraw(cx);
    }
    cx.run_until_parked();
    let made = host.made()[before..].to_vec();
    let replies: Vec<Value> = made
        .iter()
        .filter(|(name, _)| name == "viewReply")
        .map(|(_, argument)| {
            let mut reply = argument.clone();
            assert!(
                reply["page"].as_str().is_some_and(|page| page.len() == 36),
                "the start of the window is a UUID: {reply}"
            );
            reply["page"] = json!("start");
            reply
        })
        .collect();
    let answer = |id: u64, member: &str, value: Value| json!({"page": "start", "surface": "a1", "generation": 2, "id": id, member: value});
    assert_eq!(
        replies,
        [
            answer(1, "result", Value::Null),
            answer(2, "result", Value::Null),
            answer(
                3,
                "error",
                json!({"code": UNREGISTERED, "message": "command core.absent is not registered"})
            ),
            answer(
                4,
                "error",
                json!({"code": FAILED, "message": "view call runtime.theme is not served"})
            ),
        ]
    );
    let written = made
        .iter()
        .find(|(name, argument)| name == "workspace" && argument["kind"] == "patch")
        .expect("the layout write of tab.params");
    assert_eq!(
        written.1["patch"]["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["tabs"]
            [0]["params"],
        json!({"file": "a.md"}),
        "{written:?}"
    );
    assert!(
        host.settings()
            .iter()
            .any(|(_, argument)| argument.to_string().contains("left")),
        "the core command of the view wrote its setting: {:?}",
        host.settings()
    );
}

/// data_window opens the project p in a window whose plugin notes declares the project data keys note, a text with the default
/// `none`, and count, a number of format 2, the status notes.state and the command notes.save, and whose tabs have an origin, so
/// their views start with the project p, and returns the shell and the window.
fn data_window<'a>(
    app: &'a mut TestAppContext,
    host: &Host,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    data_window_of(app, host, false)
}

/// data_window_of opens the window of data_window, whose plugin notes declares surface.unload when unload is true, so its view keeps
/// tab files ([data files](../../../docs/spec/native-surfaces.md#data-files)).
fn data_window_of<'a>(
    app: &'a mut TestAppContext,
    host: &Host,
    unload: bool,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
    "surface": {"composition": {"kind": "view", "page": "index.html"}},
    "data": {
        "note": {"schema": {"type": "string"}, "default": "none"},
        "count": {"schema": {"type": "number"}, "default": 0, "format": 2},
    },
    "exposes": {"status": [{"name": "notes.state"}], "commands": [{"name": "notes.save", "params": {}}]}});
    let mut notes = notes;
    if unload {
        notes["surface"]["unload"] = json!({"format": 1, "maxBytes": 1024});
    }
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    // The hidden tab of the other space mounts at startup too, so it records its origin as every stored view tab does.
    shown.record["spaces"][1]["layout"]["state"]["root"]["data"]["tabs"][0]["origin"] =
        json!({"directory": null});
    model.projects = vec![shown];
    let (binder, shell, cx) = open_on(app, model, host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    (shell, cx)
}

/// dependency_window opens the window of data_window whose plugin notes lists the package of the plugin agents in `dependencies`,
/// which declares the project data key mode, a text with the default `auto`, and whose tab b1 of the project p is a view of agents.
/// The plugin other is loaded and is no dependency of notes.
fn dependency_window<'a>(
    app: &'a mut TestAppContext,
    host: &Host,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let view = json!({"composition": {"kind": "view", "page": "index.html"}});
    let icon = "<path d=\"M0 0h16v16H0z\"/>";
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": icon, "surface": view,
        "dependencies": {"@scope/plugin-agents": "^1.0.0"},
        "data": {"note": {"schema": {"type": "string"}, "default": "none"}}});
    let agents = json!({"id": "agents", "name": "Agents", "mark": "A", "icon": icon, "surface": view,
        "data": {"mode": {"schema": {"type": "string"}, "default": "auto"}}});
    let other = json!({"id": "other", "name": "Other", "mark": "O", "icon": icon, "surface": view,
        "data": {"mode": {"schema": {"type": "string"}, "default": "auto"}}});
    let mut model =
        Model::declared("main", &environment, &[notes, agents, other]).expect("the declared model");
    for (id, package) in [
        ("notes", "@scope/plugin-notes"),
        ("agents", "@scope/plugin-agents"),
        ("other", "@scope/plugin-other"),
    ] {
        model.releases.insert(
            id.to_string(),
            Release {
                package: package.to_string(),
                version: "1.0.0".to_string(),
            },
        );
    }
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
            if tab["id"] == "b1" {
                tab["plugin"] = json!("agents");
            }
        }
    }
    model.projects = vec![shown];
    let (binder, shell, cx) = open_on(app, model, host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    (shell, cx)
}

/// view_call sends the view call command with params and the id of the view a1 of notes, of generation 2, runs the window until it
/// rests and returns the result or the error message of the reply of that call.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Host,
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    call_from(shell, cx, host, ("a1", "notes"), id, command, params)
}

/// call_from sends the view call command with params and the id of the view of the surface and the plugin of view, of generation 2,
/// runs the window until it rests and returns the result or the error message of the reply of that call.
fn call_from(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Host,
    (surface, plugin): (&str, &str),
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": surface, "plugin": plugin, "generation": 2, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    redraw(cx);
    cx.run_until_parked();
    redraw(cx);
    let reply = host
        .made()
        .into_iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument)
        .unwrap_or_else(|| panic!("no reply to the view call {id} {command}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// overlay_call sends the view call command with params from the view of the tab overlay lens.gui over the tab a1, runs the window
/// until it rests and returns the result or the error message of its reply.
fn overlay_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Host,
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": "overlay/a1/lens.gui", "plugin": "lens", "generation": 1, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    redraw(cx);
    cx.run_until_parked();
    redraw(cx);
    let reply = host
        .made()
        .into_iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument)
        .unwrap_or_else(|| panic!("no reply to the view call {id} {command}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// puts returns the tab state writes `{tab, entry}` that the window sent, in their order.
fn puts(host: &Host) -> Vec<Value> {
    host.made()
        .into_iter()
        .filter(|(name, argument)| name == "workspace" && argument["kind"] == "tabStatePut")
        .map(|(_, argument)| json!({"tab": argument["tab"], "entry": argument["entry"]}))
        .collect()
}

/// A tab overlay that declares `state` reads the stored state of its surface, which the window reads once from the tab state store
/// before it answers; its writes answer null at once and the store writes the entry of the overlay surface one second after the
/// first write that it did not take, with the last value and the other fields of the entry
/// ([overlay state](../../../docs/spec/plugins.md#overlay-state)).
// contract: tab-overlay.keeps-its-state
#[test]
fn a_tab_overlay_keeps_its_state_in_the_tab_state_store() {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}, "categories": ["terminal"]});
    let lens = json!({"id": "lens", "name": "Lens", "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"},
        "state": {"format": 2, "maxBytes": 16}, "composition": {"kind": "view", "page": "gui.html"}}]});
    let mut model =
        Model::declared("main", &environment, &[notes, lens]).expect("the declared model");
    model.projects = vec![project("p", true)];
    let host = Host::default();
    host.answer(
        "tabState",
        json!({"format": 1, "tabs": {
            "a1": {"kept": true},
            "overlay/a1/lens.gui": {"state": {"format": 2, "value": {"zoom": 1}}, "label": "GUI"},
        }}),
    );
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    assert_eq!(
        overlay_call(&shell, cx, &host, 1, "overlay.state.read", Value::Null),
        Ok(json!({"zoom": 1})),
        "the first read answers the stored state"
    );
    let reads = host
        .all()
        .iter()
        .filter(|(name, argument)| name == "workspace" && argument["kind"] == "tabState")
        .count();
    assert_eq!(reads, 1, "the window reads the store once");
    for (id, value) in [(2, json!({"zoom": 2})), (3, json!({"zoom": 3}))] {
        assert_eq!(
            overlay_call(&shell, cx, &host, id, "overlay.state.write", value),
            Ok(Value::Null)
        );
    }
    assert_eq!(
        overlay_call(
            &shell,
            cx,
            &host,
            4,
            "overlay.state.write",
            json!({"zoom": "a long text"})
        ),
        Err("tab overlay overlay/a1/lens.gui state of 22 bytes exceeds 16".to_string())
    );
    assert_eq!(
        overlay_call(&shell, cx, &host, 5, "overlay.state.read", Value::Null),
        Ok(json!({"zoom": 3})),
        "a refused write keeps the stored state"
    );
    assert_eq!(
        overlay_call(&shell, cx, &host, 6, "tab.state.read", Value::Null),
        Err("view call tab.state.read is not served to a tab overlay".to_string())
    );
    assert_eq!(
        puts(&host),
        Vec::<Value>::new(),
        "no write before the delay"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(
        puts(&host),
        [
            json!({"tab": "overlay/a1/lens.gui", "entry": {"state": {"format": 2, "value": {"zoom": 3}}, "label": "GUI"}})
        ],
        "one write of the entry of the overlay, beside the entry of its tab"
    );
    let call = json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": 7, "command": "overlay.state.read", "params": null});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    redraw(cx);
    cx.run_until_parked();
    let refused = host
        .made()
        .into_iter()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(7))
        .map(|(_, argument)| argument["error"]["message"].clone());
    assert_eq!(
        refused,
        Some(json!(
            "view call overlay.state.read is served to a tab overlay only"
        ))
    );
}

/// A view of a plugin with `surface.unload` writes its tab state, which the window answers at once and stores one second later in
/// the entry of its tab, and reads it back ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn a_tab_writes_its_tab_state_into_the_tab_state_store() {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}, "unload": {"format": 2, "maxBytes": 64}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    model.projects = vec![project("p", true)];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    assert_eq!(
        view_call(&shell, cx, &host, 1, "tab.state.write", json!({"page": 3})),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &host, 2, "tab.state.read", Value::Null),
        Ok(json!({"page": 3}))
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(
        puts(&host),
        [json!({"tab": "a1", "entry": {"state": {"format": 2, "value": {"page": 3}}}})]
    );
}

/// patches returns the members `plugins` of the workspace patches of the project p that the window sent, in their order.
fn patches(host: &Host) -> Vec<Value> {
    host.made()
        .into_iter()
        .filter(|(name, argument)| {
            name == "workspace"
                && argument["kind"] == "patch"
                && argument["patch"].get("plugins").is_some()
        })
        .map(|(_, argument)| argument["patch"]["plugins"].clone())
        .collect()
}

/// A view reads the default of a key, writes it and reads the value back; each write is a patch of the member plugins of its
/// project that carries the writes before it, and the store answers it before the view
/// ([project data](../../../docs/spec/plugins.md#project-data)).
// contract: project-data.write.keeps-the-keys-before-it
#[test]
fn a_view_reads_and_writes_the_project_data_of_its_plugin() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.data.get",
            json!({"key": "note"})
        ),
        Ok(json!("none"))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.data.set",
            json!({"key": "note", "value": "kept"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "runtime.data.set",
            json!({"key": "count", "value": 3})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            4,
            "runtime.data.get",
            json!({"key": "note"})
        ),
        Ok(json!("kept"))
    );
    assert_eq!(
        patches(&host),
        [
            json!({"notes": {"note": {"format": 1, "value": "kept"}}}),
            json!({"notes": {"note": {"format": 1, "value": "kept"}, "count": {"format": 2, "value": 3}}}),
        ]
    );
    assert_eq!(
        view_call(&shell, cx, &host, 5, "runtime.data.set", json!({"key": "count", "value": "three"})),
        Err("view call runtime.data.set count: the value \"three\" does not match the schema of the key".to_string())
    );
    assert_eq!(patches(&host).len(), 2, "a refused value writes nothing");
}

/// Two replaces from one read: the first stores its value and answers true, and the second stores nothing and answers false; a
/// replace without base is refused ([project data](../../../docs/spec/plugins.md#project-data)).
// contract: project-data.replace.changed-value-writes-nothing, project-data.replace.requires-base
#[test]
fn a_replace_stores_only_while_the_key_holds_its_base() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let read = view_call(
        &shell,
        cx,
        &host,
        1,
        "runtime.data.get",
        json!({"key": "note"}),
    )
    .expect("the read");
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.data.replace",
            json!({"key": "note", "base": read, "value": "first"})
        ),
        Ok(json!(true))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "runtime.data.replace",
            json!({"key": "note", "base": read, "value": "second"})
        ),
        Ok(json!(false))
    );
    assert_eq!(
        patches(&host),
        [json!({"notes": {"note": {"format": 1, "value": "first"}}})]
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            4,
            "runtime.data.replace",
            json!({"key": "note", "value": "third"})
        ),
        Err("view call runtime.data.replace requires base".to_string())
    );
}

/// A write or a replace that the store refuses answers the view with the reason of the store and leaves the value of the key
/// ([project data](../../../docs/spec/plugins.md#project-data)).
// contract: project-data.write.refusal-answers-the-view, project-data.replace.refusal-answers-the-view
#[test]
fn a_refused_write_answers_the_view_and_leaves_the_value() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    host.refuse("workspace", "the disk is full");
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.data.set",
            json!({"key": "note", "value": "lost"})
        ),
        Err("the disk is full".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.data.replace",
            json!({"key": "note", "base": "none", "value": "lost"})
        ),
        Err("the disk is full".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "runtime.data.get",
            json!({"key": "note"})
        ),
        Ok(json!("none"))
    );
}

/// A view that follows the project data of its plugin receives the event data {key} after the store accepted a write, and the
/// refusals of the project data name the key, the plugin and the dependency
/// ([project data](../../../docs/spec/plugins.md#project-data)).
// contract: project-data.dependency.refusals
#[test]
fn a_view_that_follows_the_project_data_receives_each_stored_key() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    assert_eq!(
        view_call(&shell, cx, &host, 1, "runtime.data.on", Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &host, 2, "runtime.data.on", Value::Null),
        Ok(Value::Null)
    );
    view_call(
        &shell,
        cx,
        &host,
        3,
        "runtime.data.set",
        json!({"key": "note", "value": "seen"}),
    )
    .expect("the write");
    let events: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "viewEvent")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        events,
        [json!({"surface": "a1", "generation": 2, "event": "data", "data": {"key": "note"}})],
        "one event for the follow that the view registered once"
    );
    for (command, params, error) in [
        (
            "runtime.data.get",
            json!({"key": "secret"}),
            "view call runtime.data.get secret is not a data key of notes",
        ),
        (
            "runtime.data.get",
            json!({"key": ""}),
            "view call runtime.data.get requires a non-empty key",
        ),
        (
            "runtime.data.get",
            json!({"key": "note", "plugin": "notes"}),
            "view call runtime.data.get notes is not a dependency of notes",
        ),
        (
            "runtime.data.on",
            json!({"plugin": "notes"}),
            "view call runtime.data.on notes is not a dependency of notes",
        ),
        (
            "runtime.data.set",
            json!({"key": "note", "value": "x", "plugin": "other"}),
            "view call runtime.data.set other is read-only for notes: a view changes only the project data of its own plugin",
        ),
    ] {
        assert_eq!(
            view_call(&shell, cx, &host, 9, command, params),
            Err(error.to_string()),
            "{command}"
        );
    }
}

/// A view reads the project data of a plugin that its plugin lists in `dependencies` by the plugin id of that package, the stored
/// value or the default, and a view that follows it receives the event `data:<plugin>` `{key}` after a write of that plugin is stored;
/// a loaded plugin that the plugin does not list is no dependency ([project data](../../../docs/spec/plugins.md#project-data)).
// contract: project-data.dependency.reads-and-follows
#[test]
fn a_view_reads_and_follows_the_project_data_of_a_dependency() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = dependency_window(&mut app, &host);
    let mode = json!({"key": "mode", "plugin": "agents"});
    assert_eq!(
        view_call(&shell, cx, &host, 1, "runtime.data.get", mode.clone()),
        Ok(json!("auto"))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.data.on",
            json!({"plugin": "agents"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call_from(
            &shell,
            cx,
            &host,
            ("b1", "agents"),
            3,
            "runtime.data.set",
            json!({"key": "mode", "value": "manual"})
        ),
        Ok(Value::Null)
    );
    let events: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "viewEvent")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        events,
        [
            json!({"surface": "a1", "generation": 2, "event": "data:agents", "data": {"key": "mode"}})
        ]
    );
    assert_eq!(
        view_call(&shell, cx, &host, 4, "runtime.data.get", mode),
        Ok(json!("manual"))
    );
    for command in ["runtime.data.get", "runtime.data.on"] {
        assert_eq!(
            view_call(
                &shell,
                cx,
                &host,
                5,
                command,
                json!({"key": "mode", "plugin": "other"})
            ),
            Err(format!(
                "view call {command} other is not a dependency of notes"
            ))
        );
    }
}

/// A view registers a declared status and a core document command through `runtime.native.call registered`: the window passes each
/// to the host with `exposureRegister` once, and refuses a plugin command, an undeclared entry and another host call; the end of the
/// view process ends its entries, so the restarted view registers them again
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_view_registers_its_declared_entries_through_the_host() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let registered = |kind: &str, name: &str| json!({"name": "registered", "payload": {"kind": kind, "name": name}});
    let registers = |host: &Host| -> Vec<Value> {
        host.made()
            .into_iter()
            .filter(|(name, _)| name == "exposureRegister")
            .map(|(_, argument)| argument)
            .collect()
    };
    for id in [1, 2] {
        assert_eq!(
            view_call(
                &shell,
                cx,
                &host,
                id,
                "runtime.native.call",
                registered("status", "notes.state")
            ),
            Ok(Value::Null)
        );
    }
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "runtime.native.call",
            registered("command", "core.surface.hit")
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        registers(&host),
        [
            json!({"surface": "a1", "kind": "status", "name": "notes.state"}),
            json!({"surface": "a1", "kind": "command", "name": "core.surface.hit"}),
        ],
        "each entry passes to the host once"
    );
    for (params, error) in [
        (
            registered("command", "notes.save"),
            "view call registered: command notes.save is registered through runtime.command.register",
        ),
        (
            registered("status", "notes.other"),
            "view call registered: status notes.other is not declared for notes",
        ),
        (
            registered("menu", "notes.state"),
            "unknown exposure kind menu",
        ),
        (
            json!({"name": "compositionPlace", "payload": {}}),
            "view call runtime.native.call compositionPlace is not served: a view operates its regions through its composition",
        ),
        (
            json!({"name": ""}),
            "view call runtime.native.call requires a non-empty name",
        ),
    ] {
        assert_eq!(
            view_call(&shell, cx, &host, 9, "runtime.native.call", params.clone()),
            Err(error.to_string()),
            "{params}"
        );
    }
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.view_ended(&json!({"surface": "a1", "generation": 2}), cx)
        })
    });
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            10,
            "runtime.native.call",
            registered("status", "notes.state")
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        registers(&host).len(),
        3,
        "the restarted view registers its entry again"
    );
}

/// A request for a status that a view registered goes to that view through `exposureForward` with the request as its origin and is
/// answered with the reply of the view; the host delivers the forwarded request back to the window, which passes it to the view
/// that subscribed to `exposure-request` and refuses it for a view that did not; the view replies and sends the values of its
/// status through `runtime.native.call` ([relay](../../../docs/spec/exposure.md#relay)).
#[test]
fn a_request_for_an_entry_of_a_view_goes_to_the_view_and_returns_its_reply() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let native = |name: &str, payload: Value| json!({"name": name, "payload": payload});
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.native.call",
            native(
                "registered",
                json!({"kind": "status", "name": "notes.state"})
            )
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.native.on",
            json!({"name": "exposure-request"})
        ),
        Ok(Value::Null)
    );
    host.answer("exposureForward", json!({"result": "saved"}));
    deliver(
        &shell,
        cx,
        json!({"id": 11, "method": "status.get", "params": {"name": "notes.state"}}),
    );
    let forwards: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "exposureForward")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        forwards,
        [
            json!({"surface": "a1", "method": "status.get", "params": {"name": "notes.state"}, "origin": 11})
        ]
    );
    assert_eq!(
        sent(&host),
        [(
            "exposureReply".to_string(),
            json!({"id": 11, "result": "saved"})
        )]
    );
    deliver(
        &shell,
        cx,
        json!({"id": 12, "method": "status.get", "params": {"name": "notes.state", "surface": "b1"}}),
    );
    assert_eq!(
        sent(&host)[1],
        (
            "exposureReply".to_string(),
            json!({"id": 12, "error": {"code": UNREGISTERED, "message": "surface b1 has not registered status notes.state"}})
        )
    );
    deliver(
        &shell,
        cx,
        json!({"id": 3, "method": "status.get", "params": {"name": "notes.state"}, "surface": "a1"}),
    );
    deliver(
        &shell,
        cx,
        json!({"id": 4, "method": "status.get", "params": {"name": "notes.state"}, "surface": "a2"}),
    );
    let events: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "viewEvent")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        events,
        [
            json!({"surface": "a1", "generation": 2, "event": "exposure-request",
            "data": {"id": 3, "surface": "a1", "method": "status.get", "params": {"name": "notes.state"}}})
        ]
    );
    assert_eq!(
        sent(&host)[2],
        (
            "exposureReply".to_string(),
            json!({"id": 4, "surface": "a2", "error": {"code": FAILED,
                "message": "the view of surface a2 has not subscribed to exposure-request"}})
        )
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            5,
            "runtime.native.call",
            native("exposureReply", json!({"id": 3, "result": "saved"}))
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            6,
            "runtime.native.call",
            native(
                "changed",
                json!({"name": "notes.state", "value": "kept", "version": 1})
            )
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        sent(&host)[3..],
        [
            (
                "exposureReply".to_string(),
                json!({"id": 3, "surface": "a1", "result": "saved"})
            ),
            (
                "exposureChanged".to_string(),
                json!({"name": "notes.state", "surface": "a1", "value": "kept"})
            ),
        ]
    );
}

/// A request for a status that a service registered on a spec surface carries `served`, which the view receives as the host sent it,
/// and the window shows no error for it ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: view.exposure.request-reaches-the-view-with-served
#[test]
fn a_request_reaches_the_view_with_served() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.native.on",
            json!({"name": "exposure-request"})
        ),
        Ok(Value::Null)
    );
    let request = json!({"id": 5, "surface": "a1", "method": "status.get", "params": {"name": "notes.state"}});
    let mut served = request.clone();
    served["served"] = json!("spec-tab");
    deliver(&shell, cx, request.clone());
    deliver(&shell, cx, served.clone());
    let data: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "viewEvent")
        .map(|(_, argument)| argument["data"].clone())
        .collect();
    assert_eq!(data, [request, served]);
    assert_eq!(recorded_errors(&host), Vec::<Value>::new());
}

/// A status of a spec tab is registered by the service of its plugin with `served`, and the spec tab has no view of its own. A
/// view that watches that status on the spec tab is followed through the service: the window forwards `status.watch` to the service
/// with `served`, the same as a request of a client, and the host refuses no missing surface
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: service.records-spec-statuses-with-the-service
#[test]
fn a_watch_of_a_status_of_a_spec_tab_is_forwarded_to_its_service() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "spec", "ui": "main"}},
        "ui": {"surfaces": {"main": {"spec": "ui/main.json", "state": {}}}},
        "service": {"page": "service.html"},
        "exposes": {"status": [{"name": "notes.members"}]}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    model.projects = vec![shown];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    let service = ("service/main/notes", "notes");
    assert_eq!(
        call_from(
            &shell,
            cx,
            &host,
            service,
            1,
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "status", "name": "notes.members", "surface": "a1"}})
        ),
        Ok(Value::Null)
    );
    host.answer("exposureForward", json!({"result": null}));
    assert_eq!(
        call_from(
            &shell,
            cx,
            &host,
            service,
            2,
            "runtime.status.watch",
            json!({"name": "notes.members", "surface": "a1"})
        ),
        Ok(Value::Null)
    );
    redraw(cx);
    cx.run_until_parked();
    let watches: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, argument)| name == "exposureForward" && argument["method"] == "status.watch")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        watches,
        [json!({"surface": "service/main/notes", "served": "a1", "method": "status.watch",
                "params": {"name": "notes.members", "surface": "a1"}})],
        "the watch of the spec tab goes to the service that registered its status"
    );
    let status_errors: Vec<Value> = recorded_errors(&host)
        .into_iter()
        .filter(|error| error["where"] == "status notes.members")
        .collect();
    assert_eq!(status_errors, Vec::<Value>::new());
}

/// The shared cases of the tab error and the tab notices that a service gives a mounted spec surface of its plugin
/// (docs/spec/cases/service-tab-reports.json): `tab.error {surface, text}` and `tab.notify {surface, ...}` of the service do for the
/// spec tab what the calls of a view do for its own tab, and a surface that is not a mounted spec surface of the plugin is refused
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: service.serves-its-spec-surfaces
#[test]
fn the_service_tab_report_cases() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/spec/cases/service-tab-reports.json");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the case file")).expect("the case JSON");
    for key in file.as_object().expect("the case file").keys() {
        assert!(["description", "cases"].contains(&key.as_str()), "unknown member {key}");
    }
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "spec", "ui": "main"}},
        "ui": {"surfaces": {"main": {"spec": "ui/main.json", "state": {}}}},
        "service": {"page": "service.html"}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    model.projects = vec![shown];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    let service = ("service/main/notes", "notes");
    let spec = "a1";
    let mut id = 0;
    for case in file["cases"].as_array().expect("the cases") {
        let name = case["name"].as_str().expect("the case name");
        for key in case.as_object().expect("a case").keys() {
            assert!(["name", "steps", "tabError", "notice"].contains(&key.as_str()), "{name}: unknown member {key}");
        }
        let mut last = None;
        for step in case["steps"].as_array().expect("the steps") {
            let command = step["call"].as_str().expect("the call");
            let params: Value = serde_json::from_str(&step["params"].to_string().replace("\"$spec\"", &format!("\"{spec}\"")))
                .expect("the params");
            id += 1;
            let reply = call_from(&shell, cx, &host, service, id, command, params);
            if let Some(error) = step.get("error").and_then(Value::as_str) {
                assert_eq!(reply, Err(error.replace("<plugin>", "notes")), "{name}: {command}");
            } else if step.get("refused") == Some(&json!(true)) {
                assert!(reply.is_err(), "{name}: {command} replied {reply:?}, want a refusal");
            } else if step["result"] == json!("$id") {
                let given = reply.unwrap_or_else(|error| panic!("{name}: {command} refused: {error}"));
                assert!(given.as_str().is_some_and(|text| !text.is_empty()), "{name}: {command} replied {given}");
                last = Some(given);
            } else {
                assert_eq!(reply, Ok(step["result"].clone()), "{name}: {command}");
            }
        }
        let grid = grid(&shell, cx);
        let error = grid["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .flat_map(|card| card["tabs"].as_array().expect("the tabs").iter())
            .find(|tab| tab["tab"] == spec)
            .map(|tab| tab["error"].clone())
            .expect("the spec tab in core.grid");
        assert_eq!(error, case["tabError"], "{name}: the error of the spec tab");
        if case["notice"].is_null() {
            continue;
        }
        let (changed, _) = receiver();
        let notices = request(&shell, cx, "status.get", json!({"name": "core.notices"}), &changed)
            .expect("the status core.notices");
        let entry = notices["entries"]
            .as_array()
            .expect("the entries")
            .iter()
            .find(|entry| Some(&entry["id"]) == last.as_ref())
            .unwrap_or_else(|| panic!("{name}: no notice {last:?} in {notices}"));
        assert_eq!(
            json!({"kind": entry["kind"], "title": entry["title"], "tab": entry["source"]["tab"]}),
            json!({"kind": case["notice"]["kind"], "title": case["notice"]["title"], "tab": spec}),
            "{name}: the notice of the spec tab"
        );
    }
}

/// A view reports through `tab.modified` whether its tab holds changes that are not saved, which `core.grid` reports for the tab, and
/// a value that is not true or false is refused and changes nothing ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_view_reports_its_tab_modified_and_clean_and_another_value_is_refused() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let modified = |shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64| -> Value {
        deliver(
            shell,
            cx,
            json!({"id": id, "method": "status.get", "params": {"name": "core.grid"}}),
        );
        let (_, reply) = sent(&host).pop().expect("the reply of core.grid");
        reply["result"]["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .flat_map(|card| card["tabs"].as_array().expect("the tabs").iter())
            .find(|tab| tab["tab"] == "a1")
            .unwrap_or_else(|| panic!("no tab a1 in {reply}"))["modified"]
            .clone()
    };
    assert_eq!(modified(&shell, cx, 1), json!(false));
    assert_eq!(
        view_call(&shell, cx, &host, 1, "tab.modified", json!(true)),
        Ok(Value::Null)
    );
    assert_eq!(modified(&shell, cx, 2), json!(true));
    assert_eq!(
        view_call(&shell, cx, &host, 2, "tab.modified", json!("yes")),
        Err("view call tab.modified requires true or false, not \"yes\"".to_string())
    );
    assert_eq!(modified(&shell, cx, 3), json!(true));
    assert_eq!(
        view_call(&shell, cx, &host, 3, "tab.modified", json!(false)),
        Ok(Value::Null)
    );
    assert_eq!(modified(&shell, cx, 4), json!(false));
}

/// `exposure.snapshot` answers the layout of the shown space with frames in window points, the loaded plugins, the group of core
/// with the values of its statuses and the items of its elements, the group of each surface, which a view that registered entries
/// answers to a forward with its items moved into the window, and the declared entries that no owner registered; `surface` keeps
/// only the group of that surface, and a view whose document ended is listed with the error 1003 and no entries
/// ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).
// contract: endpoint.exposure-snapshot.groups-the-window, endpoint.exposure-snapshot.surface-parts, layout.tree.splits-carry-frames
#[test]
fn the_window_answers_its_snapshot_with_the_layout_and_a_group_per_owner() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "status", "name": "notes.state"}})
        ),
        Ok(Value::Null)
    );
    let snapshot = |shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64, params: Value| {
        deliver(
            shell,
            cx,
            json!({"id": id, "method": "exposure.snapshot", "params": params}),
        );
        cx.run_until_parked();
        let (_, reply) = sent(&host).pop().expect("the reply of exposure.snapshot");
        assert_eq!(reply["id"], json!(id), "{reply}");
        reply
    };
    deliver(
        &shell,
        cx,
        json!({"id": 1, "method": "status.get", "params": {"name": "core.surfaces"}}),
    );
    let (_, surfaces) = sent(&host).pop().expect("the reply of core.surfaces");
    let applied = &surfaces["result"][0]["applied"];
    let origin = (
        applied["x"].as_f64().expect("x"),
        applied["y"].as_f64().expect("y"),
    );
    host.answer(
        "exposureForward",
        json!({"result": {
            "status": [{"name": "notes.state", "value": "draft"}],
            "commands": [],
            "element": [{"name": "core.surface.document", "items": [
                {"index": 0, "role": null, "rect": {"x": 3, "y": 4, "width": 10, "height": 5, "document": {"x": 0, "y": 0}}},
            ]}],
        }}),
    );
    let reply = snapshot(&shell, cx, 2, json!({}));
    let result = &reply["result"];
    let members: Vec<&String> = result.as_object().expect("the snapshot").keys().collect();
    assert_eq!(members, ["layout", "plugins", "groups", "unregistered"]);
    let forwards: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "exposureForward")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        forwards,
        [json!({"surface": "a1", "method": "exposure.snapshot", "params": {}, "origin": 2})]
    );
    // The layout is the row of the cards a and b, whose frame holds the frames of both.
    let layout = &result["layout"];
    let root = &layout["root"];
    assert_eq!(
        (&root["direction"], &root["size"]),
        (&json!("row"), &written(json!(1.0)))
    );
    let frame = |node: &Value| -> (f64, f64, f64, f64) {
        let number = |member: &str| node["frame"][member].as_f64().expect("a frame member");
        (number("x"), number("y"), number("width"), number("height"))
    };
    let (a, b) = (&root["children"][0], &root["children"][1]);
    assert_eq!((&a["card"], &b["card"]), (&json!("a"), &json!("b")));
    let (whole, left, right) = (frame(root), frame(a), frame(b));
    assert_eq!(
        whole,
        (
            left.0,
            left.1.min(right.1),
            right.0 + right.2 - left.0,
            (left.1 + left.3).max(right.1 + right.3) - left.1.min(right.1)
        )
    );
    assert!(left.2 > 0. && left.3 > 0., "{a}");
    assert_eq!(
        a["tabs"][0],
        json!({"tab": "a1", "plugin": "notes", "title": "tab a1", "active": true, "params": null})
    );
    assert_eq!((a.get("parent"), &a["leader"]), (None, &json!(true)));
    assert_eq!(b.get("leader"), None, "{b}");
    assert_eq!(layout["groups"], json!([]));
    assert_eq!(
        result["plugins"],
        json!([{"plugin": "notes", "name": "Notes", "description": null, "surface": {"params": null, "opens": []}}])
    );
    // The group of core holds the registered entries of core with the values and the items, then one group per surface.
    let groups = result["groups"].as_array().expect("the groups");
    let owners: Vec<(&Value, &Value)> = groups
        .iter()
        .map(|group| (&group["owner"], &group["surface"]))
        .collect();
    assert_eq!(
        owners,
        [
            (&json!("core"), &Value::Null),
            (&json!("surface"), &json!("a1")),
            (&json!("surface"), &json!("b1")),
            (&json!("surface"), &json!("a2")),
            (&json!("surface"), &json!("c1"))
        ]
    );
    let entry = |group: &Value, member: &str, name: &str| -> Value {
        group[member]
            .as_array()
            .expect("the entries")
            .iter()
            .find(|entry| entry["name"] == name)
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert!(entry(&groups[0], "status", "core.grid")["value"]["cards"].is_array());
    assert!(entry(&groups[0], "status", "core.tab.memory").is_object());
    assert!(entry(&groups[0], "commands", "core.card.focus").is_object());
    assert_eq!(
        entry(&groups[0], "commands", "core.window.new"),
        Value::Null
    );
    let card = entry(&groups[0], "element", "core.card");
    let items = card["items"].as_array().expect("the items of core.card");
    assert_eq!(items.len(), 2, "{card}");
    assert_eq!(
        (
            &items[0]["index"],
            &items[0]["inert"],
            items[0]["rect"]["width"].is_number()
        ),
        (&json!(0), &json!(false), true)
    );
    // A tab of a card runs core.tab.select with its tab, the command and the params of its press.
    let tab = &entry(&groups[0], "element", "core.card.tab")["items"][0];
    assert_eq!(
        (&tab["command"], &tab["params"]),
        (&json!("core.tab.select"), &json!({"tab": "a1"})),
        "{tab}"
    );
    assert_eq!(
        groups[1],
        json!({
            "owner": "surface", "surface": "a1", "plugin": "notes", "kind": "tab", "state": "loaded", "visible": true,
            "status": [{"name": "notes.state", "value": "draft"}],
            "commands": [],
            "element": [{"name": "core.surface.document", "items": [
                {"index": 0, "role": null, "rect": {"x": (3. + origin.0) as i64, "y": (4. + origin.1) as i64, "width": 10, "height": 5}, "inert": false},
            ]}],
        })
    );
    assert_eq!(
        (
            &groups[2]["status"],
            &groups[2]["commands"],
            &groups[2]["element"]
        ),
        (&json!([]), &json!([]), &json!([]))
    );
    let unregistered = result["unregistered"]
        .as_array()
        .expect("the unregistered entries");
    for (kind, name) in [("command", "core.window.new"), ("command", "notes.save")] {
        assert!(
            unregistered.contains(&json!({"kind": kind, "name": name})),
            "{kind} {name} in {unregistered:?}"
        );
    }
    assert!(!unregistered.contains(&json!({"kind": "status", "name": "notes.state"})));
    // The window registers the status core.tab.memory itself, so no owner leaves it unregistered.
    assert!(!unregistered.contains(&json!({"kind": "status", "name": "core.tab.memory"})));
    // With surface the groups hold only that group.
    let only = snapshot(&shell, cx, 3, json!({"surface": "b1"}));
    let only_groups = only["result"]["groups"].as_array().expect("the groups");
    assert_eq!(only_groups.len(), 1);
    assert_eq!(only_groups[0]["surface"], json!("b1"));
    assert_eq!(
        snapshot(&shell, cx, 4, json!({"surface": "z9"})),
        json!({"id": 4, "error": {"code": INVALID_PARAMS, "message": "surface z9 is not a surface of this window"}})
    );
    assert_eq!(
        snapshot(&shell, cx, 5, json!({"owner": "core"})),
        json!({"id": 5, "error": {"code": INVALID_PARAMS, "message": "exposure.snapshot takes no params or {surface}, not {\"owner\":\"core\"}"}})
    );
    // A view whose document ended before it answered is listed with the error and no entries.
    host.answer(
        "exposureForward",
        json!({"error": {"code": 1003, "message": "the document of surface a1 ended"}}),
    );
    let ended = snapshot(&shell, cx, 6, json!({"surface": "a1"}));
    assert_eq!(
        ended["result"]["groups"],
        json!([{
            "owner": "surface", "surface": "a1", "plugin": "notes", "kind": "tab", "state": "loaded", "visible": true,
            "status": [], "commands": [], "element": [],
            "error": {"code": 1003, "message": "the document of surface a1 ended"},
        }])
    );
}

/// A view reports through `tab.directory` the working directory of its surface, an absolute path or null, and another value is
/// refused. A tab that `+` or a split creates beside a card takes as the directory of its origin the directory that the active tab of
/// that card reported at that moment, or null ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_new_tab_beside_a_card_takes_the_directory_that_the_active_tab_of_the_card_reported() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    fn stored_tab(node: &Value, id: &str) -> Option<Value> {
        match node {
            Value::Object(members) if members.get("id") == Some(&json!(id)) => Some(node.clone()),
            Value::Object(members) => members.values().find_map(|value| stored_tab(value, id)),
            Value::Array(items) => items.iter().find_map(|value| stored_tab(value, id)),
            _ => None,
        }
    }
    let origin = |shell: &Entity<Shell>,
                  cx: &mut VisualTestContext,
                  command: &str,
                  params: Value|
     -> Value {
        let answered = cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)))
            .unwrap_or_else(|error| panic!("{command} {params}: {error}"));
        let tab = answered["tab"].as_str().expect("the tab of the answer");
        let layout = cx.update(|_, cx| shell.read(cx).model().projects[0].record.clone());
        stored_tab(&layout, tab).unwrap_or_else(|| panic!("no tab {tab} in {layout}"))["origin"]
            .clone()
    };
    assert_eq!(
        view_call(&shell, cx, &host, 1, "tab.directory", json!("/work/inbox")),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &host, 2, "tab.directory", json!("relative")),
        Err("a tab directory must be an absolute path".to_string())
    );
    assert_eq!(
        origin(
            &shell,
            cx,
            "core.card.split",
            json!({"card": "a", "side": "right", "plugin": "notes"})
        ),
        json!({"directory": "/work/inbox"}),
        "a split of a takes the directory of its active tab a1"
    );
    assert_eq!(
        origin(
            &shell,
            cx,
            "core.card.add-tab",
            json!({"card": "b", "plugin": "notes"})
        ),
        json!({"directory": null}),
        "the active tab b1 of b reported no directory"
    );
    assert_eq!(
        view_call(&shell, cx, &host, 3, "tab.directory", Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(
        origin(
            &shell,
            cx,
            "core.card.add-tab",
            json!({"card": "a", "plugin": "notes"})
        ),
        json!({"directory": null}),
        "tab.directory(null) removed the directory of a1"
    );
}

/// `core.surfaces` lists the surface of each view of the placement with its frames in window points and the entries that it
/// registered, and the rectangle that a view answers to a forwarded `element.rect` moves by the applied origin of its view
/// ([plugin processes](../../../docs/spec/exposure.md#plugin-processes), [methods](../../../docs/spec/exposure.md#methods)).
#[test]
fn the_surfaces_status_lists_the_views_and_an_element_rectangle_of_a_view_is_in_window_points() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "status", "name": "notes.state"}})
        ),
        Ok(Value::Null)
    );
    redraw(cx);
    cx.run_until_parked();
    deliver(
        &shell,
        cx,
        json!({"id": 1, "method": "status.get", "params": {"name": "core.surfaces"}}),
    );
    let (_, reply) = sent(&host).pop().expect("the reply of core.surfaces");
    let surfaces = reply["result"].as_array().expect("the surfaces").clone();
    let ids: Vec<&str> = surfaces
        .iter()
        .filter_map(|entry| entry["surface"].as_str())
        .collect();
    assert_eq!(
        ids,
        ["a1", "b1", "a2", "c1"],
        "the active tab of each card, then the hidden tabs: {reply}"
    );
    let a1 = &surfaces[0];
    assert_eq!(a1["exposes"], json!(["status notes.state"]));
    assert_eq!(
        (
            &a1["kind"],
            &a1["plugin"],
            &a1["visible"],
            &a1["state"],
            &a1["status"]
        ),
        (
            &json!("tab"),
            &json!("notes"),
            &json!(true),
            &json!("loaded"),
            &json!({"phase": "ready", "error": null})
        )
    );
    assert!(
        a1["applied"]["w"].as_f64().is_some_and(|width| width > 0.)
            && a1["declared"]["h"]
                .as_f64()
                .is_some_and(|height| height > 0.),
        "{a1}"
    );
    assert_eq!(surfaces[1]["exposes"], json!([]));
    let origin = (
        a1["applied"]["x"].as_f64().expect("x"),
        a1["applied"]["y"].as_f64().expect("y"),
    );
    host.answer(
        "exposureForward",
        json!({"result": {"x": 3, "y": 4, "width": 10, "height": 5, "zoom": 1, "role": null}}),
    );
    deliver(
        &shell,
        cx,
        json!({"id": 2, "method": "element.rect", "params": {"name": "core.modal.close", "surface": "a1"}}),
    );
    let (_, reply) = sent(&host).pop().expect("the reply of element.rect");
    assert_eq!(
        reply,
        json!({"id": 2, "error": {"code": UNREGISTERED, "message": "surface a1 has not registered element core.modal.close"}})
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "element", "name": "core.modal.close"}})
        ),
        Ok(Value::Null)
    );
    deliver(
        &shell,
        cx,
        json!({"id": 3, "method": "element.rect", "params": {"name": "core.modal.close", "surface": "a1"}}),
    );
    let (_, reply) = sent(&host).pop().expect("the reply of element.rect");
    assert_eq!(
        reply,
        written(
            json!({"id": 3, "result": {"x": 3. + origin.0, "y": 4. + origin.1, "width": 10, "height": 5, "zoom": 1,
            "role": null, "document": {"x": 0, "y": 0}}})
        )
    );
}

/// The window answers `exposure.list` with the declared entries of core and of its plugins: a status that it serves, an element
/// that the last frame drew and a core command that it runs are registered, and an entry of a surface document or of a plugin is registered
/// once a view registered it ([methods](../../../docs/spec/exposure.md#methods)).
#[test]
fn the_window_lists_its_declared_entries_with_their_registration() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let listed = |shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64| -> Value {
        deliver(
            shell,
            cx,
            json!({"id": id, "method": "exposure.list", "params": {}}),
        );
        let (_, reply) = sent(&host).pop().expect("the reply of exposure.list");
        assert_eq!(reply["id"], json!(id), "{reply}");
        reply["result"].clone()
    };
    let registered = |listed: &Value, member: &str, name: &str| -> Value {
        listed[member]
            .as_array()
            .expect("the entries")
            .iter()
            .find(|entry| entry["name"] == name)
            .unwrap_or_else(|| panic!("no {member} {name} in {listed}"))["registered"]
            .clone()
    };
    let before = listed(&shell, cx, 1);
    for (member, name, answer) in [
        ("status", "core.grid", true),
        ("status", "core.surfaces", true),
        ("status", "core.surface.document", false),
        ("status", "notes.state", false),
        ("commands", "core.home.open", true),
        ("commands", "core.card.focus", true),
        ("commands", "core.window.new", false),
        ("commands", "notes.save", false),
        ("element", "core.card", true),
        ("element", "core.home.search", false),
        ("element", "core.modal.close", false),
    ] {
        assert_eq!(
            registered(&before, member, name),
            json!(answer),
            "{member} {name}"
        );
    }
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "status", "name": "notes.state"}})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        registered(&listed(&shell, cx, 2), "status", "notes.state"),
        json!(true)
    );
    deliver(
        &shell,
        cx,
        json!({"id": 3, "method": "exposure.list", "params": {"owner": "core"}}),
    );
    assert_eq!(
        sent(&host).pop(),
        Some((
            "exposureReply".to_string(),
            json!({"id": 3, "error": {"code": INVALID_PARAMS,
                "message": "exposure.list of a window takes no params, not {\"owner\":\"core\"}"}})
        ))
    );
}

/// The active tab of each card of a plugin with a surface shows that surface through the native view element of the surface, whose
/// id is the id of the tab, in the body of its card between the head and the status line
/// ([native views](../../../docs/spec/hosts.md#native-views)).
#[test]
fn the_active_tab_of_a_plugin_with_a_surface_records_its_slot_in_the_body_of_its_card() {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    model.projects = vec![project("p", true)];
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model);
    press(&binder, cx, "core.home.open", 0);
    let lines = cx.update(|_, cx| shell.read(cx).surfaces().lines());
    let surfaces: Vec<String> = lines.iter().map(|slot| slot.surface.to_string()).collect();
    assert_eq!(
        surfaces,
        ["a1", "b1"],
        "the slots of the active tabs in workbench order"
    );
    for (index, slot) in lines.iter().enumerate() {
        let element = |name: &str| {
            binder
                .tree()
                .into_iter()
                .filter(|element| element.name == name)
                .nth(index)
                .and_then(|element| element.bounds)
                .unwrap_or_else(|| panic!("the {name} of card {index}"))
        };
        let (card, head, status) = (
            element("core.card"),
            element("core.card.header"),
            element("core.card.status"),
        );
        assert!(
            slot.bounds.size.width > gpui_kit::px(0.),
            "slot {index} has no width"
        );
        assert_eq!(
            slot.bounds.top(),
            head.bottom(),
            "slot {index} starts below the head of its card"
        );
        assert_eq!(
            slot.bounds.bottom(),
            status.top(),
            "slot {index} ends above the status line"
        );
        assert!(
            slot.bounds.left() >= card.left() && slot.bounds.right() <= card.right(),
            "slot {index} lies inside its card"
        );
    }
}

#[test]
fn the_head_of_each_card_reports_its_tools_from_the_layout_of_its_space() {
    let mut app = TestAppContext::single();
    let (binder, _, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    let names = |card: &str| {
        let acts = binder
            .reported("core.card.header", card)
            .unwrap_or_else(|| panic!("the head of the card {card} reported its acts"));
        let tools = |member: &str| {
            (
                acts[member]["enabled"].clone(),
                acts[member]["title"].clone(),
            )
        };
        (
            acts.as_object()
                .map(|acts| acts.keys().cloned().collect::<Vec<_>>()),
            tools("close"),
            tools("leader"),
        )
    };
    let declared = declarations();
    let members = |leader: bool| {
        let mut members = vec!["add", "split-x", "split-y", "group-x", "group-y"];
        members.extend(leader.then_some("leader"));
        members.extend(["fullscreen", "close", "fit", "tools", "overlays"]);
        Some(members.into_iter().map(str::to_string).collect::<Vec<_>>())
    };
    let (keys, close, leader) = names("a");
    assert_eq!(keys, members(true), "the root level of a and b leads");
    assert_eq!(close, (json!(true), json!(declared.card_tool("close"))));
    assert_eq!(leader, (json!(true), json!(declared.card_tool("leader"))));
    assert_eq!(
        count(&binder, "core.card.leader"),
        2,
        "the leader tools of a and b"
    );
    press(&binder, cx, "core.space-tab", 1);
    let (keys, close, _) = names("c");
    assert_eq!(
        keys,
        members(false),
        "a level of one card has no leader tool"
    );
    assert_eq!(
        close,
        (json!(false), json!(declared.card_tool("close-refused"))),
        "the one card of the space cannot close"
    );
}

#[test]
fn pressing_a_space_tab_and_a_card_tab_changes_the_shown_space_and_the_active_tab() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    press(&binder, cx, "core.card.tab", 1);
    let active = cx.update(|_, cx| {
        shell.read(cx).model().projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]
            ["node"]["data"]["activeId"]
            .clone()
    });
    assert_eq!(active, json!("a2"));
    press(&binder, cx, "core.space-tab", 1);
    assert_eq!(count(&binder, "core.card"), 1, "the card c of the space s2");
}

#[test]
fn the_settings_tab_shows_its_menu_and_the_page_that_its_menu_chooses() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.chrome.settings", 0);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().screen()),
        Screen::Settings
    );
    for name in [
        "core.settings-tab.pane",
        "core.settings-tab.find",
        "core.settings-tab.chip",
    ] {
        assert_eq!(count(&binder, name), 1, "{name}");
    }
    assert_eq!(
        count(&binder, "core.chrome.settings"),
        0,
        "the tab shows no settings button"
    );
    let pages = declarations().settings_pages().len();
    assert_eq!(
        count(&binder, "core.settings-tab.nav"),
        pages,
        "an item for each page"
    );
    let last = declarations()
        .settings_menu()
        .last()
        .and_then(|group| group["pages"].as_array())
        .and_then(|pages| pages.last())
        .and_then(Value::as_str)
        .expect("the last page of the menu")
        .to_string();
    press(&binder, cx, "core.settings-tab.nav", pages - 1);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().settings.page.clone()),
        last
    );
}

/// The diagnostic switch of the diagnostics page, an item without a setting key, is the switch `core.settings-tab.debug`: it shows
/// whether the trace is on and every class of the log policy is at trace, and its press runs `core.settings.debug {on}`, which writes
/// `diagnostics.performance` and `diagnostics.log` to the common settings and no setting of its own
/// ([diagnostic switch](../../../docs/spec/settings.md#diagnostic-switch)).
#[test]
fn the_diagnostic_switch_runs_its_command_and_writes_the_two_diagnostic_settings() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open", 0);
    press(&binder, cx, "core.chrome.settings", 0);
    let diag = declarations()
        .settings_menu()
        .iter()
        .flat_map(|group| group["pages"].as_array().cloned().unwrap_or_default())
        .position(|page| page == "diag")
        .expect("the menu holds the diagnostics page");
    press(&binder, cx, "core.settings-tab.nav", diag);
    let switch = |cx: &mut VisualTestContext| {
        let shown: Vec<Option<bool>> = cx.update(|window, _| {
            test_support::snapshots(window)
                .into_iter()
                .filter(|snapshot| {
                    snapshot.role() == Some(Role::Switch) && snapshot.label() == Some("디버그 기록")
                })
                .map(|snapshot| snapshot.checked())
                .collect()
        });
        shown
    };
    assert_eq!(count(&binder, "core.settings-tab.debug"), 1);
    assert_eq!(
        switch(cx),
        [Some(false)],
        "the switch while the trace is off"
    );
    press(&binder, cx, "core.settings-tab.debug", 0);
    let trace: Map<String, Value> = soksak_host::log_policy::LogPolicy::default()
        .classes()
        .into_iter()
        .map(|(class, _)| (class, json!("trace")))
        .collect();
    assert_eq!(switch(cx), [Some(true)], "the switch after its press");
    press(&binder, cx, "core.settings-tab.debug", 0);
    assert_eq!(
        switch(cx),
        [Some(false)],
        "the switch after its second press"
    );
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.settings(),
        [
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"diagnostics.performance": true, "diagnostics.log": trace}})
            ),
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"diagnostics.performance": false, "diagnostics.log": {}}})
            ),
        ]
    );
}

/// The window tells the host the diagnostic settings once it has read the stored settings and at each change of either: the log
/// policy of `diagnostics.log`, every class that the setting does not name at the default level, through `log {action: "policy",
/// classes}`, and the switch of the trace of `diagnostics.performance` through `performance {action}`; a change of another setting
/// tells nothing. `core.diagnostics` is true while the trace is on and every class is at `trace`
/// ([logging policy](../../../docs/spec/logging.md#policy), [diagnostic switch](../../../docs/spec/settings.md#diagnostic-switch)).
#[test]
fn the_diagnostic_settings_take_effect_through_the_host_and_core_diagnostics_reports_them() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    // The window loads no plugin, so its installation enables none: an enabled plugin that the window did not load is a change
    // of the installed plugins, which the window applies once it has read its projects.
    let mut state = plugins_state();
    state["installed"]["plugins"]["alpha"]["enabled"] = json!(false);
    host.answer("pluginsState", state);
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let changed: Changed = Rc::new(|_, _| {});
    let diagnostics = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.diagnostics"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.diagnostics")
    };
    let run = |cx: &mut VisualTestContext, command: &str, params: Value| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
        redraw(cx);
    };
    assert_eq!(
        host.diagnostics(),
        [],
        "the window told the settings before it read them"
    );
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.read_workspace(cx)));
    redraw(cx);
    let policy = |level: &str| {
        let classes: Map<String, Value> = soksak_host::log_policy::LogPolicy::default()
            .classes()
            .into_iter()
            .map(|(class, _)| (class, json!(level)))
            .collect();
        (
            "log".to_string(),
            json!({"action": "policy", "classes": classes}),
        )
    };
    let trace = |action: &str| ("performance".to_string(), json!({ "action": action }));
    assert_eq!(host.diagnostics(), [policy("error"), trace("off")]);
    assert_eq!(diagnostics(cx), json!(false));
    run(cx, "core.settings.debug", json!({"on": true}));
    assert_eq!(
        host.diagnostics(),
        [policy("error"), trace("off"), policy("trace"), trace("on")]
    );
    assert_eq!(diagnostics(cx), json!(true));
    run(
        cx,
        "core.settings.change",
        json!({"key": "focusInd", "value": "corner", "scope": "common"}),
    );
    run(cx, "core.settings.debug", json!({"on": false}));
    assert_eq!(
        host.diagnostics(),
        [
            policy("error"),
            trace("off"),
            policy("trace"),
            trace("on"),
            policy("error"),
            trace("off")
        ],
        "a change of another setting told the diagnostic settings"
    );
    assert_eq!(diagnostics(cx), json!(false));
    assert_eq!(failures(&shell, cx), []);
}

#[test]
fn a_command_without_a_handler_shows_its_error_as_a_toast_that_closes() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(
        count(&binder, "core.notices.close"),
        0,
        "no toast without an error"
    );
    press(&binder, cx, "core.home.status.new", 0);
    let failures = cx.update(|_, cx| shell.read(cx).model().failures.clone());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].place, "core.window.new");
    assert_eq!(
        count(&binder, "core.notices.close"),
        1,
        "the toast of the error"
    );
    press(&binder, cx, "core.notices.close", 0);
    assert_eq!(count(&binder, "core.notices.close"), 0, "the closed toast");
}

#[test]
fn the_bell_opens_the_notice_center_and_the_debug_view_opens_over_the_window() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.chrome.notices", 0);
    assert_eq!(count(&binder, "core.notices.panel"), 1);
    press(&binder, cx, "core.notices.toggle", 0);
    assert_eq!(count(&binder, "core.notices.panel"), 0);
    perform(&shell, cx, "core.debug.open", json!({}));
    assert_eq!(count(&binder, "core.debug.card"), 1);
    press(&binder, cx, "core.debug.close", 0);
    assert_eq!(count(&binder, "core.debug.card"), 0);
}

/// The open notice center follows the window and the frame text factor (F1987-42.11, docs/spec/notifications.md#notice-center):
/// after a resize of the window and a change of the text size while the center is open, the popover and the drawer still start
/// below the bell of the grown title bar row, the drawer ends at the bottom of the window and the popover inside it.
#[test]
fn the_open_notice_center_follows_the_window_and_the_text_size() {
    for style in ["popover", "drawer"] {
        let mut app = TestAppContext::single();
        let (binder, shell, cx) = open(&mut app, workspace());
        perform(
            &shell,
            cx,
            "core.settings.set",
            json!({"patch": {"noticeCenterStyle": style}, "scope": "common"}),
        );
        redraw(cx);
        press(&binder, cx, "core.chrome.notices", 0);
        let height = 520.;
        cx.simulate_resize(size(gpui_kit::px(900.), gpui_kit::px(height as f32)));
        perform(
            &shell,
            cx,
            "core.settings.set",
            json!({"patch": {"textSize": 2}, "scope": "common"}),
        );
        redraw(cx);
        let (_, bell_y, _, bell_h) = bounds(&binder, "core.chrome.notices", 0);
        let (_, y, _, h) = bounds(&binder, "core.notices.panel", 0);
        assert!(
            y >= bell_y + bell_h,
            "the {style} starts at {y}, above the bottom {} of the bell of the grown row",
            bell_y + bell_h
        );
        if style == "drawer" {
            assert!(
                (y + h - height).abs() <= 0.5,
                "the drawer ends at {}, the window at {height}",
                y + h
            );
        }
        assert!(
            y + h <= height + 0.5,
            "the {style} ends at {}, below the window at {height}",
            y + h
        );
    }
}

/// type_into enters text into the element name, as typing the text does, and draws the next frame.
fn type_into(binder: &Binder, cx: &mut VisualTestContext, name: &str, text: &str) {
    let typed = cx.update(|window, cx| {
        answer(
            binder,
            "element.act",
            &json!({"name": name, "action": "input", "value": text}),
            window,
            cx,
        )
    });
    assert!(typed.is_ok(), "{name} {text}: {typed:?}");
    redraw(cx);
}

/// The home search runs `core.home.search {query}` with the typed text, and the list keeps each project whose name or path holds
/// the query without its surrounding spaces, in any letter case; a query that matches no project shows the line of its form
/// ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn typing_in_the_home_search_filters_the_home_by_name_and_path() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    type_into(&binder, cx, "core.home.search", " Project Q ");
    assert_eq!(count(&binder, "core.home.open"), 1, "the row of q");
    type_into(&binder, cx, "core.home.search", "/PROJECTS/P");
    assert_eq!(count(&binder, "core.home.open"), 1, "the row of p");
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().shown.clone()),
        Some("p".to_string()),
        "the path matched the row of p"
    );
    press(&binder, cx, "core.statusbar.home", 0);
    for (query, line) in [
        ("zeta", "core.home.no-results"),
        ("~/elsewhere", "core.home.path"),
        ("git@host:repo.git", "core.home.clone"),
    ] {
        type_into(&binder, cx, "core.home.search", query);
        assert_eq!(count(&binder, "core.home.open"), 0, "{query}: no row");
        assert_eq!(count(&binder, line), 1, "{query}: the line {line}");
    }
    type_into(&binder, cx, "core.home.search", "");
    assert_eq!(
        count(&binder, "core.home.open"),
        2,
        "an empty query keeps every row"
    );
    assert_eq!(count(&binder, "core.home.no-results"), 0);
}

/// `core.home.search.focus` and `core.home.import` give the keyboard to the search field of the project home, where a query or the
/// address of a Git repository is typed, and fail while the project home is not shown; the status line of the home is the element
/// `core.home.status` and the status bar of the work screen the element `core.statusbar`
/// ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn the_search_focus_and_the_import_give_the_keyboard_to_the_home_search() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(count(&binder, "core.home.status"), 1);
    let query =
        |cx: &mut VisualTestContext| cx.update(|_, cx| shell.read(cx).model().query.clone());
    for (command, typed) in [
        ("core.home.search.focus", "zeta"),
        ("core.home.import", "git@host:repo.git"),
    ] {
        cx.update(|window, cx| window.blur(cx));
        redraw(cx);
        cx.simulate_input("x");
        assert_eq!(query(cx), "", "{command}: no field holds the keyboard");
        perform(&shell, cx, command, json!({}));
        cx.simulate_input(typed);
        redraw(cx);
        assert_eq!(
            query(cx),
            typed,
            "{command}: the search takes the typed text"
        );
        type_into(&binder, cx, "core.home.search", "");
    }
    assert_eq!(failures(&shell, cx), []);
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(count(&binder, "core.home.status"), 0);
    assert_eq!(
        count(&binder, "core.statusbar"),
        1,
        "the status bar of the work screen"
    );
    perform(&shell, cx, "core.home.search.focus", json!({}));
    perform(&shell, cx, "core.home.import", json!({}));
    assert_eq!(
        failures(&shell, cx),
        [
            (
                "core.home.search.focus".to_string(),
                "the project home is not shown".to_string()
            ),
            (
                "core.home.import".to_string(),
                "the project home is not shown".to_string()
            ),
        ]
    );
}

/// home reads the status `core.home` of the window.
fn home(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let (changed, _) = receiver();
    request(
        shell,
        cx,
        "status.get",
        json!({"name": "core.home"}),
        &changed,
    )
    .expect("the status core.home")
}

/// The project home asks the host for the folder of each project each time it is shown: a folder that the host cannot read marks its
/// row, shows the reason of the message of the host as the error of the place `home project <root>`, fails the open of its project
/// with the message, and is reported under `folderErrors` of `core.home`; a project whose stored active layout fails shows its error
/// once as the error of the place `home layout <root>` and is reported under `previewErrors`
/// ([persistence](../../../docs/spec/projects.md#persistence)).
#[test]
fn the_home_checks_the_folder_and_the_layout_of_each_project() {
    let mut app = TestAppContext::single();
    let mut model = workspace();
    model.projects[1].record["spaces"][0]["layout"]["edgeWidth"] = json!(200);
    let host = Host::default();
    let missing = "project directory does not exist: /projects";
    host.lose("/projects/p", missing);
    host.lose("/projects/q", missing);
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    redraw(cx);
    let checked = |host: &Host| {
        host.all()
            .into_iter()
            .filter(|(name, _)| name == "projectFolder")
            .filter_map(|(_, root)| root.as_str().map(str::to_string))
            .collect::<std::collections::BTreeSet<String>>()
    };
    assert_eq!(
        checked(&host),
        ["/projects/p".to_string(), "/projects/q".to_string()].into()
    );
    let count = |host: &Host| {
        host.all()
            .iter()
            .filter(|(name, argument)| checks_folder(name, argument))
            .count()
    };
    assert_eq!(
        home(&shell, cx),
        json!({
            "query": "", "selected": "p", "rows": ["p", "q"],
            "previewErrors": {"q": "obsolete window sidebar state"},
            "folderErrors": {"p": missing, "q": missing},
            "projects": 2, "open": 0, "plugins": {"enabled": 1, "installed": 2},
        })
    );
    let mut shown = failures(&shell, cx);
    // The checks answer in any order, so the errors are compared in the order of their places.
    shown.sort();
    assert_eq!(
        shown,
        [
            (
                "home layout /projects/q".to_string(),
                "obsolete window sidebar state".to_string()
            ),
            (
                "home project /projects/p".to_string(),
                "폴더가 없습니다.".to_string()
            ),
            (
                "home project /projects/q".to_string(),
                "폴더가 없습니다.".to_string()
            ),
        ]
    );
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        failures(&shell, cx).last(),
        Some(&("core.home.open".to_string(), missing.to_string())),
        "the open of a project whose folder is missing fails with the message"
    );
    assert_eq!(count(&host), 2, "the home asks once while it is shown");

    host.missing.lock().expect("the missing folders").clear();
    perform(&shell, cx, "core.settings.open", json!({}));
    perform(&shell, cx, "core.settings.close", json!({}));
    assert_eq!(
        count(&host),
        4,
        "the home asks again when it is shown again"
    );
    assert_eq!(home(&shell, cx)["folderErrors"], json!({}));
    assert_eq!(
        failures(&shell, cx),
        [
            (
                "home layout /projects/q".to_string(),
                "obsolete window sidebar state".to_string()
            ),
            ("core.home.open".to_string(), missing.to_string())
        ],
        "a readable folder removes the error of its folder, and the layout error shows once"
    );
    host.answer("projectRemoveAsk", json!(true));
    perform(&shell, cx, "core.home.remove", json!({"project": "q"}));
    assert_eq!(
        failures(&shell, cx),
        [("core.home.open".to_string(), missing.to_string())],
        "a project that leaves the registry removes the error of its layout"
    );
}

/// The window reads the plugin state through `pluginsState` when it opens: the status line of the project home shows the enabled and
/// the installed plugins, and `core.home` reports them; a read that fails shows no counts, and `core.home` reports its error
/// ([status bar](../../../docs/spec/external-sidebars.md#status-bar)).
#[test]
fn the_status_line_of_the_home_counts_the_enabled_and_the_installed_plugins() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(
        home(&shell, cx)["plugins"],
        json!({"enabled": 1, "installed": 2})
    );
    assert_eq!(count(&binder, "core.home.status.plugins"), 1);
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.refuse("pluginsState", "the installation is unreadable");
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(
        home(&shell, cx)["plugins"],
        json!({"error": "the installation is unreadable"})
    );
    assert_eq!(count(&binder, "core.home.status.plugins"), 0);
}

/// switches returns the on state of each window sidebar switch of the last frame from the accessibility tree, in the order of the
/// sides.
fn switches(cx: &mut VisualTestContext) -> Vec<Option<bool>> {
    let buttons = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Button))
            .map(|snapshot| (snapshot.label().map(str::to_string), snapshot.checked()))
            .collect::<Vec<_>>()
    });
    ["왼쪽", "오른쪽", "위", "아래"]
        .iter()
        .map(|side| {
            let label = format!("{side} 사이드바 보이기");
            let found = buttons
                .iter()
                .find(|(text, _)| text.as_deref() == Some(label.as_str()))
                .unwrap_or_else(|| panic!("no switch {label} in {buttons:?}"));
            found.1
        })
        .collect()
}

/// A window sidebar switch shows the applied value of its side: the project value while the shown project overrides the side, else
/// the stored common value, else the declared default; so each switch is on exactly when its sidebar shows
/// ([window tools](../../../docs/spec/external-sidebars.md#window-tools)).
#[test]
fn each_sidebar_switch_is_on_exactly_when_its_applied_setting_shows_the_sidebar() {
    let mut app = TestAppContext::single();
    let mut model = workspace();
    model.common.insert("left".into(), json!(false));
    model.common.insert("top".into(), json!(true));
    model.projects[0]
        .settings
        .insert("right".into(), json!(false));
    model.projects[0]
        .settings
        .insert("bottom".into(), json!(true));
    let (binder, _, cx) = open(&mut app, model);
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        switches(cx),
        [Some(false), Some(false), Some(true), Some(true)],
        "the switches of p, which overrides right and bottom"
    );
    press(&binder, cx, "core.statusbar.home", 0);
    press(&binder, cx, "core.home.open", 1);
    assert_eq!(
        switches(cx),
        [Some(false), Some(true), Some(true), Some(false)],
        "the switches of q, which overrides no side"
    );
}

/// screen returns the screen in front and the project that the window shows.
fn screen(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Screen, Option<String>) {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        (model.screen(), model.shown.clone())
    })
}

/// `core.home.open` opens the project through the host ([project opening](../../../docs/spec/projects.md#project-opening)):
/// `projectOpen` records the ownership of the project, `projectShown` commits it as the shown project of this window, and the
/// open stores its time as the last-opened time of the project.
#[test]
fn opening_a_project_runs_project_open_and_project_shown_and_stores_its_open_time() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let mut model = workspace();
    model.common.insert("projectOpening".into(), json!("tabs"));
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(screen(&shell, cx), (Screen::Work, Some("p".to_string())));
    let made = host.made();
    assert_eq!(
        made[..2],
        [
            (
                "projectOpen".to_string(),
                json!({"id": "p", "root": "/projects/p", "separate": false, "geometry": null})
            ),
            (
                "projectShown".to_string(),
                json!({"project": {"id": "p", "root": "/projects/p", "title": "project p"}})
            ),
        ]
    );
    assert_eq!(made.len(), 3, "{made:?}");
    let (name, stamp) = &made[2];
    assert_eq!(name, "workspace");
    assert_eq!(stamp["kind"], "patch");
    assert_eq!(stamp["id"], "p");
    let at = stamp["patch"]["lastOpened"].clone();
    assert!(at.is_number(), "{stamp}");
    let stored = cx.update(|_, cx| shell.read(cx).model().projects[0].record["lastOpened"].clone());
    assert_eq!(stored, at, "the model holds the stored open time");
}

/// Before an open of another project the window stores its geometry as the geometry of the project that it shows, once for an
/// unchanged geometry, and in the opening mode `tabs` it keeps the shown project ([project opening](../../../docs/spec/projects.md#project-opening)).
#[test]
fn an_open_stores_the_geometry_of_the_shown_project_and_tabs_keep_it() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let geometry = json!({"x": 10, "y": 20, "width": 900, "height": 700});
    host.answer("windowState", geometry.clone());
    let mut model = workspace();
    model.common.insert("projectOpening".into(), json!("tabs"));
    let (_, shell, cx) = open_on(&mut app, model, &host);
    perform(&shell, cx, "core.project.activate", json!({"id": "p"}));
    let before = host.made().len();
    perform(&shell, cx, "core.project.activate", json!({"id": "q"}));
    perform(&shell, cx, "core.project.activate", json!({"id": "p"}));
    assert_eq!(failures(&shell, cx), []);
    let made = host.made()[before..].to_vec();
    let names: Vec<&str> = made.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "windowState",
            "workspace",
            "projectOpen",
            "projectShown",
            "workspace",
            "windowState",
            "workspace",
            "projectOpen",
            "projectShown",
            "workspace",
        ],
        "{made:?}"
    );
    assert_eq!(
        made[1].1,
        json!({"kind": "patch", "id": "p", "patch": {"geometry": geometry}})
    );
    assert_eq!(
        made[6].1,
        json!({"kind": "patch", "id": "q", "patch": {"geometry": geometry}})
    );
    let held = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        (
            model.open.clone(),
            model.projects[0].record["geometry"].clone(),
        )
    });
    assert_eq!(held, (vec!["p".to_string(), "q".to_string()], geometry));
    perform(&shell, cx, "core.project.activate", json!({"id": "q"}));
    let made = host.made();
    assert_eq!(made[made.len() - 4].0, "windowState", "{made:?}");
    assert_eq!(
        made[made.len() - 3].0,
        "projectOpen",
        "an unchanged geometry is stored once: {made:?}"
    );
}

/// An open in the opening mode `replace` releases the project that the window showed, which leaves the window and stays in the
/// registry ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn an_open_in_the_replace_mode_releases_the_shown_project() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let mut model = workspace();
    model
        .common
        .insert("projectOpening".into(), json!("replace"));
    let (_, shell, cx) = open_on(&mut app, model, &host);
    perform(&shell, cx, "core.project.activate", json!({"id": "p"}));
    let before = host.made().len();
    perform(&shell, cx, "core.project.activate", json!({"id": "q"}));
    assert_eq!(failures(&shell, cx), []);
    let made = host.made()[before..].to_vec();
    let names: Vec<&str> = made.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "windowState",
            "projectOpen",
            "projectRelease",
            "projectShown",
            "workspace"
        ],
        "{made:?}"
    );
    assert_eq!(made[2].1, json!("p"));
    let held = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        (
            model.open.clone(),
            model.shown.clone(),
            model.projects.len(),
        )
    });
    assert_eq!(held, (vec!["q".to_string()], Some("q".to_string()), 2));
}

/// `core.space.add` adds a space with the layout of a new space to the shown project, named by the next number of its space
/// counter, shows it, writes the layout through the host and answers its id and title; a window that shows no project refuses it
/// ([persistence](../../../docs/spec/projects.md#persistence)).
#[test]
fn a_space_add_shows_a_new_space_and_answers_its_id_and_title() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let add = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.answer("core.space.add", &json!({}), cx)
            })
        })
    };
    assert_eq!(
        add(&shell, cx),
        Err("core.space.add: the window shows no project".to_string())
    );
    perform(&shell, cx, "core.project.activate", json!({"id": "p"}));
    let before = host.made().len();
    let answer = add(&shell, cx).expect("the answer of core.space.add");
    redraw(cx);
    assert_eq!(failures(&shell, cx), []);
    let id = answer["id"]
        .as_str()
        .expect("the id of the space")
        .to_string();
    assert!(id.starts_with("spc-"), "{answer}");
    assert_eq!(answer["title"], "SPACE1");
    let record = cx.update(|_, cx| shell.read(cx).model().opened().expect("p").record.clone());
    assert_eq!(record["activeSpaceId"], json!(id));
    assert_eq!(record["named"], 1);
    let spaces = record["spaces"].as_array().expect("the spaces");
    assert_eq!(spaces.len(), 3);
    let layout = &spaces[2]["layout"];
    assert_eq!(layout["focusedId"], "main");
    assert_eq!(layout["state"]["root"]["card"], "main");
    assert_eq!(
        layout["state"]["root"]["data"]["tabs"][0]["plugin"],
        "notes"
    );
    let made = host.made()[before..].to_vec();
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].0, "workspace");
    assert_eq!(made[0].1["patch"]["activeSpaceId"], json!(id));
    assert_eq!(made[0].1["patch"]["named"], 1);
}

/// An open asks the host for the folder of the stored root first, and a folder whose identity differs from the stored identity
/// fails the open with `Project directory has changed: <root>` before `projectOpen` ([project
/// opening](../../../docs/spec/projects.md#project-opening)).
#[test]
fn an_open_of_a_folder_whose_identity_changed_fails_before_the_window_opens() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let mut model = workspace();
    model.projects[1].record["identity"] = json!("2:2");
    let (_, shell, cx) = open_on(&mut app, model, &host);
    perform(&shell, cx, "core.project.activate", json!({"id": "p"}));
    assert_eq!(failures(&shell, cx), []);
    let before = host.made().len();
    perform(&shell, cx, "core.project.activate", json!({"id": "q"}));
    // made leaves out the folder checks of the projects of the workspace, so the refused open makes no other host call.
    let made = host.made()[before..].to_vec();
    assert_eq!(
        made,
        [],
        "the refused open stores no geometry and opens no window"
    );
    assert!(
        failures(&shell, cx)
            .iter()
            .any(|(_, text)| text == "Project directory has changed: /projects/q"),
        "{:?}",
        failures(&shell, cx)
    );
    let shown = cx.update(|_, cx| shell.read(cx).model().shown.clone());
    assert_eq!(shown, Some("p".to_string()));
}

/// An open in the opening mode `windows`, the declared default, asks for a separate window, and an open that another window takes
/// leaves this window on the project home ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn an_open_that_another_window_takes_keeps_the_project_home() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer("projectOpen", json!({"local": false, "staged": false}));
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(screen(&shell, cx), (Screen::Home, None));
    let made = host.made();
    assert_eq!(made[0].1["separate"], json!(true));
    assert_eq!(
        made.iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["projectOpen", "workspace"],
        "no projectShown for a project of another window"
    );
}

/// A refused open, a refused commit and a project whose settings file the host refused show their error and leave the window on
/// the project home; a refused commit releases the owner that the open staged.
#[test]
fn a_refused_open_shows_its_error_and_keeps_the_project_home() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let mut model = workspace();
    model.projects[1].record["settingsError"] =
        json!("/projects/q/.soksak/settings.json: projectOpening is global");
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    host.refuse(
        "projectOpen",
        "project directory does not exist: /projects/p",
    );
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.home.open".to_string(),
            "project directory does not exist: /projects/p".to_string()
        )]
    );
    press(&binder, cx, "core.notices.close", 0);
    press(&binder, cx, "core.home.open", 1);
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.home.open".to_string(),
            "/projects/q/.soksak/settings.json: projectOpening is global".to_string()
        )]
    );
    press(&binder, cx, "core.notices.close", 0);
    assert_eq!(host.made().len(), 1, "the refused settings call no host");
    host.refused.lock().expect("the refusals").clear();
    host.refuse("projectShown", "the window has closed");
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.home.open".to_string(),
            "the window has closed".to_string()
        )]
    );
    assert_eq!(screen(&shell, cx), (Screen::Home, None));
    let made = host.made();
    assert_eq!(
        made.last(),
        Some(&("projectRelease".to_string(), json!("p")))
    );
}

/// `core.home.open-path {path}` checks the folder through the host, stores it with `workspace add` as a project of issued ids whose
/// title is the last element of its root, with one space SPACE1 and no settings, reads it back from the snapshot of the workspace and
/// opens it; the same folder again opens the stored project and adds none
/// ([project folder](../../../docs/spec/projects.md#project-folder)).
#[test]
fn opening_a_path_adds_its_folder_as_a_project_and_opens_it() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer(
        "projectFolder",
        json!({"root": "/work/zeta", "identity": "7:7"}),
    );
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    perform(
        &shell,
        cx,
        "core.home.open-path",
        json!({"path": " ~/zeta "}),
    );
    assert_eq!(failures(&shell, cx), []);
    let made = host.made();
    assert_eq!(made[0], ("projectFolder".to_string(), json!("~/zeta")));
    let record = made[1].1["project"].clone();
    assert_eq!(made[1].1["kind"], "add");
    let id = record["id"].as_str().expect("the project id").to_string();
    let space = record["activeSpaceId"].as_str().expect("the space id");
    let issued = |id: &str, prefix: &str| {
        id.strip_prefix(prefix).is_some_and(|body| {
            body.len() == 6
                && body
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte))
        })
    };
    assert!(issued(&id, "prj-") && issued(space, "spc-"), "{record}");
    assert_eq!(
        (
            &record["root"],
            &record["identity"],
            &record["title"],
            &record["color"],
            &record["named"],
            &record["settings"]
        ),
        (
            &json!("/work/zeta"),
            &json!("7:7"),
            &json!("zeta"),
            &json!("#ffb36b"),
            &json!(1),
            &json!({})
        )
    );
    assert_eq!(record["spaces"][0]["id"], json!(space));
    assert_eq!(record["spaces"][0]["title"], "SPACE1");
    assert_eq!(
        made[2],
        ("workspace".to_string(), json!({"kind": "snapshot"}))
    );
    // The open checks the identity of the folder of the stored project before projectOpen
    // (docs/spec/projects.md#project-opening).
    assert_eq!(made[3], ("projectFolder".to_string(), json!("/work/zeta")));
    assert_eq!(made[4].0, "projectOpen");
    assert_eq!(screen(&shell, cx), (Screen::Work, Some(id.clone())));
    let titles = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        model
            .projects
            .iter()
            .map(|project| project.title.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(titles, ["project p", "project q", "zeta"]);
    perform(
        &shell,
        cx,
        "core.home.open-path",
        json!({"path": "/work/zeta"}),
    );
    assert_eq!(failures(&shell, cx), []);
    let count = cx.update(|_, cx| shell.read(cx).model().projects.len());
    assert_eq!(count, 3, "the same folder adds no project");
    assert_eq!(host.stored.lock().expect("the stored projects").len(), 1);
}

/// An empty path and a folder that the host refuses add nothing and show their error.
#[test]
fn a_refused_path_shows_its_error_and_adds_nothing() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    perform(&shell, cx, "core.home.open-path", json!({"path": "  "}));
    host.refuse(
        "projectFolder",
        "project directory does not exist: /work/none",
    );
    perform(
        &shell,
        cx,
        "core.home.open-path",
        json!({"path": "/work/none"}),
    );
    assert_eq!(
        failures(&shell, cx),
        [
            (
                "core.home.open-path".to_string(),
                "core.home.open-path: the parameter path is no path".to_string()
            ),
            (
                "core.home.open-path".to_string(),
                "project directory does not exist: /work/none".to_string()
            ),
        ]
    );
    assert_eq!(
        host.made(),
        [("projectFolder".to_string(), json!("/work/none"))]
    );
    assert_eq!(screen(&shell, cx), (Screen::Home, None));
}

/// ids returns the ids of the projects of the model of the window, in their saved order, each with its pin.
fn ids(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        model
            .projects
            .iter()
            .map(|project| (project.id.clone(), project.pinned))
            .collect()
    })
}

/// `core.project.open {root, color?}` adds the folder of root as a project of the color, `#ffb36b` when it names none, opens it and
/// answers the stored project; an empty root fails with `Project directory is empty` and calls no host, as the page and mygo run it.
#[test]
fn core_project_open_adds_the_folder_of_its_root_and_answers_the_project() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer(
        "projectFolder",
        json!({"root": "/work/zeta", "identity": "7:7"}),
    );
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "core.project.open",
            json!({"root": "  "})
        ),
        Err("Project directory is empty".to_string())
    );
    assert_eq!(names(&host), ["viewReply"]);
    let answer = view_call(
        &shell,
        cx,
        &host,
        2,
        "core.project.open",
        json!({"root": "/work/zeta", "color": "#7aa2f7"}),
    )
    .expect("the opened project");
    let stored = host.stored.lock().expect("the stored projects").clone();
    assert_eq!(stored.len(), 1);
    assert_eq!(answer, stored[0]);
    assert_eq!(
        (&answer["root"], &answer["title"], &answer["color"]),
        (&json!("/work/zeta"), &json!("zeta"), &json!("#7aa2f7"))
    );
    let made = host.made();
    assert_eq!(made[1], ("projectFolder".to_string(), json!("/work/zeta")));
    let id = answer["id"].as_str().expect("the project id").to_string();
    assert_eq!(screen(&shell, cx), (Screen::Work, Some(id)));
    assert_eq!(failures(&shell, cx), []);

    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer(
        "projectFolder",
        json!({"root": "/work/eta", "identity": "8:8"}),
    );
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let answer = view_call(
        &shell,
        cx,
        &host,
        1,
        "core.project.open",
        json!({"root": "/work/eta"}),
    )
    .expect("the opened project");
    assert_eq!(answer["color"], "#ffb36b");
}

/// `core.project.move {id, delta}` moves the project in the saved order through `workspace move` and the window takes the order when
/// the host answers; a move past either end moves nothing, and a move that the host refuses answers its error
/// ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn core_project_move_moves_the_project_in_the_saved_order() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "core.project.move",
            json!({"id": "p", "delta": 1})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        host.made()[0],
        (
            "workspace".to_string(),
            json!({"kind": "move", "id": "p", "delta": 1})
        )
    );
    assert_eq!(
        ids(&shell, cx),
        [("q".to_string(), false), ("p".to_string(), true)]
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "core.project.move",
            json!({"id": "q", "delta": -1})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        ids(&shell, cx),
        [("q".to_string(), false), ("p".to_string(), true)]
    );
    host.refuse("workspace", "Unknown project: z");
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "core.project.move",
            json!({"id": "z", "delta": 1})
        ),
        Err("Unknown project: z".to_string())
    );
}

/// `core.project.pin {id, pinned}` stores the pin through `workspace patch` and the window takes it when the host answers.
#[test]
fn core_project_pin_stores_the_pin_of_the_project() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "core.project.pin",
            json!({"id": "q", "pinned": true})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "core.project.pin",
            json!({"id": "p", "pinned": false})
        ),
        Ok(Value::Null)
    );
    let patches: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "workspace")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        patches,
        [
            json!({"kind": "patch", "id": "q", "patch": {"pinned": true}}),
            json!({"kind": "patch", "id": "p", "patch": {"pinned": false}}),
        ]
    );
    assert_eq!(
        ids(&shell, cx),
        [("p".to_string(), false), ("q".to_string(), true)]
    );
}

/// names returns the names of the host calls that host took, in their order.
fn names(host: &Host) -> Vec<String> {
    host.made().into_iter().map(|(name, _)| name).collect()
}

/// `core.home.open-folder` adds the folder that the system folder dialog chooses as a project and opens it, and a cancelled dialog
/// adds nothing ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn opening_a_folder_adds_the_chosen_folder_as_a_project() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open-folder", 0);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(names(&host), ["folderChoose"], "a cancelled dialog");
    host.answer("folderChoose", json!("/work/omega"));
    host.answer(
        "projectFolder",
        json!({"root": "/work/omega", "identity": "8:8"}),
    );
    press(&binder, cx, "core.home.open-folder", 0);
    assert_eq!(failures(&shell, cx), []);
    let made = host.made();
    assert_eq!(made[1], ("folderChoose".to_string(), Value::Null));
    assert_eq!(made[2], ("projectFolder".to_string(), json!("/work/omega")));
    assert_eq!(made[3].1["project"]["root"], "/work/omega");
    let shown = cx.update(|_, cx| shell.read(cx).model().opened().map(|p| p.title.clone()));
    assert_eq!(shown.as_deref(), Some("omega"));
}

/// `core.home.add` asks the save panel of the host for the full path of a new folder, creates the folder with `projectCreate` in
/// its parent and opens it as a project; a cancelled panel creates nothing, and a refused folder shows its error and adds nothing
/// ([project folder](../../../docs/spec/projects.md#project-folder)).
#[test]
fn a_new_project_creates_the_folder_that_the_save_panel_names_and_opens_it() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.add", 0);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.made(),
        [(
            "folderSave".to_string(),
            json!({"suggestedName": "my-project"})
        )],
        "a cancelled panel"
    );
    host.answer("folderSave", json!("/home/someone/Projects/new one"));
    host.refuse("projectCreate", "File exists (os error 17)");
    press(&binder, cx, "core.home.add", 0);
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.home.add".to_string(),
            "File exists (os error 17)".to_string()
        )]
    );
    assert_eq!(names(&host), ["folderSave", "folderSave", "projectCreate"]);
    press(&binder, cx, "core.notices.close", 0);
    host.refused.lock().expect("the refusals").clear();
    let created = json!({"root": "/home/someone/Projects/new one", "identity": "9:9"});
    host.answer("projectCreate", created.clone());
    host.answer("projectFolder", created);
    press(&binder, cx, "core.home.add", 0);
    assert_eq!(failures(&shell, cx), []);
    let made = host.made();
    assert_eq!(
        made[4],
        (
            "projectCreate".to_string(),
            json!({"parent": "/home/someone/Projects", "name": "new one"})
        )
    );
    assert_eq!(made[5].1["kind"], "add");
    let shown = cx.update(|_, cx| shell.read(cx).model().opened().map(|p| p.title.clone()));
    assert_eq!(shown.as_deref(), Some("new one"));
}

/// `core.home.clone {address}` clones nothing when the folder dialog is cancelled, and a clone that the host refuses shows its
/// error and adds no project ([project folder](../../../docs/spec/projects.md#project-folder)).
#[test]
fn a_cancelled_or_refused_clone_adds_nothing() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let address = json!({"address": "https://example.com/acme/widget.git"});
    perform(&shell, cx, "core.home.clone", address.clone());
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(names(&host), ["folderChoose"], "a cancelled dialog");
    host.answer("folderChoose", json!("/chosen/"));
    host.refuse("projectClone", "/chosen/widget already exists");
    perform(&shell, cx, "core.home.clone", address);
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.home.clone".to_string(),
            "/chosen/widget already exists".to_string()
        )]
    );
    assert_eq!(
        host.made()[2],
        (
            "projectClone".to_string(),
            json!({"address": "https://example.com/acme/widget.git", "target": "/chosen/widget"})
        )
    );
    assert_eq!(host.made().len(), 3, "no add after a refused clone");
    perform(&shell, cx, "core.home.clone", json!({"address": 5}));
    assert_eq!(
        failures(&shell, cx)[1],
        (
            "core.home.clone".to_string(),
            "invalid params for core.home.clone".to_string()
        )
    );
}

/// perform runs the declared command command with params on the shell, as a request runs it, and draws the next frame after the host
/// calls of the command have answered.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(command, &params, cx);
            cx.notify();
        })
    });
    redraw(cx);
}

/// failures returns the place and the text of each error that the window shows.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    })
}

/// A sidebar switch runs `core.settings.change` with the negated applied value of its side and the scope that the value comes from;
/// the change writes the value to that scope through the host call `workspace`, and the switch then shows it
/// ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
#[test]
fn a_sidebar_switch_writes_the_negated_value_to_the_scope_of_its_applied_value() {
    let mut app = TestAppContext::single();
    let mut model = workspace();
    model.projects[0]
        .settings
        .insert("right".into(), json!(false));
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    press(&binder, cx, "core.chrome.left", 0);
    press(&binder, cx, "core.chrome.right", 0);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.settings(),
        [
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"left": false}})
            ),
            (
                "workspace".to_string(),
                json!({"kind": "settings", "id": "p", "patch": {"right": true}})
            ),
        ]
    );
    assert_eq!(
        switches(cx),
        [Some(false), Some(true), Some(false), Some(false)],
        "the switches after the two changes"
    );
    let (common, project) = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        (model.common.clone(), model.projects[0].settings.clone())
    });
    assert_eq!(common.get("left"), Some(&json!(false)));
    assert_eq!(project.get("right"), Some(&json!(true)));
}

/// `core.sidebar.toggle {side}` negates the applied value of the side and writes it to the scope of that value, as its switch does; the
/// project home has no window sidebars, so the command refuses it there
/// ([window tools](../../../docs/spec/external-sidebars.md#window-tools)). The switches of the four sides carry their element names.
#[test]
fn the_sidebar_toggle_writes_the_negated_value_and_refuses_the_project_home() {
    let mut app = TestAppContext::single();
    let mut model = workspace();
    model.projects[0]
        .settings
        .insert("right".into(), json!(false));
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    perform(&shell, cx, "core.sidebar.toggle", json!({"side": "left"}));
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.sidebar.toggle".to_string(),
            "the work screen is not shown".to_string()
        )]
    );
    press(&binder, cx, "core.home.open", 0);
    for side in ["left", "right", "top", "bottom"] {
        assert_eq!(count(&binder, &format!("core.chrome.{side}")), 1, "{side}");
    }
    perform(&shell, cx, "core.sidebar.toggle", json!({"side": "left"}));
    perform(&shell, cx, "core.sidebar.toggle", json!({"side": "right"}));
    assert_eq!(
        failures(&shell, cx).len(),
        1,
        "the two toggles add no error"
    );
    assert_eq!(
        host.settings(),
        [
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"left": false}})
            ),
            (
                "workspace".to_string(),
                json!({"kind": "settings", "id": "p", "patch": {"right": true}})
            ),
        ]
    );
    assert_eq!(
        switches(cx),
        [Some(false), Some(true), Some(false), Some(false)]
    );
}

// contract: status.values.chrome-controls-width-is-the-window-button-end
#[test]
fn the_chrome_status_tracks_the_window_controls_the_host_answers() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/status-values.json"
    ))
    .expect("the shared status values");
    let file: Value = serde_json::from_str(&text).expect("status values are JSON");
    let kase = file["cases"]
        .as_array()
        .expect("the status cases")
        .iter()
        .find(|kase| kase["status"] == "core.chrome" && kase["scenario"] == "one-card")
        .expect("the case of core.chrome");
    let expected: Value = serde_json::from_str(kase["value"].as_str().expect("the value"))
        .expect("the value is JSON");
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer("windowControls", json!({"controls": {"x": 7, "y": 13, "w": 52, "h": 14}, "row": 40}));
    host.answer("syncSurfaces", json!({"ticket": 4, "placements": [], "chrome": {"controls": {"x": 12, "y": 13, "w": 0, "h": 14}, "row": 40}}));
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let (changed, _) = receiver();
    let got = request(&shell, cx, "status.get", json!({"name": "core.chrome"}), &changed)
        .expect("the core.chrome status");
    assert_eq!(
        got["controlsWidth"].as_f64(),
        expected["controlsWidth"].as_f64(),
        "{kase}"
    );
    assert_eq!(got["projectTabs"], expected["projectTabs"], "{kase}");
}

/// `core.chrome` reports the width that the window controls keep at the start of the chrome and the applied place of the project tabs.
#[test]
fn the_chrome_status_reports_the_controls_width_and_the_place_of_the_project_tabs() {
    let mut app = TestAppContext::single();
    let mut model = workspace();
    model.controls_width = 72.;
    model.common.insert("projectTabs".into(), json!("bottom"));
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, model, &host);
    let (changed, _) = receiver();
    assert_eq!(
        request(
            &shell,
            cx,
            "status.get",
            json!({"name": "core.chrome"}),
            &changed
        ),
        Ok(json!({"controlsWidth": 72.0, "projectTabs": "bottom"}))
    );
}

/// A request `command.run` of `core.settings.change` or `core.settings.set` with a global key in the project scope is refused as
/// invalid params, -32602, with the error of the check, and calls no host ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn a_global_key_in_the_project_scope_is_refused_as_invalid_params() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    perform(&shell, cx, "core.project.activate", json!({"id": "p"}));
    let core = json!({"kind": "core"});
    let run = |id: u64, name: &str, params: Value| json!({"id": id, "method": "command.run", "params": {"name": name, "params": params, "caller": core}});
    deliver(
        &shell,
        cx,
        run(
            1,
            "core.settings.change",
            json!({"key": "projectOpening", "value": "tabs", "scope": "project"}),
        ),
    );
    deliver(
        &shell,
        cx,
        run(
            2,
            "core.settings.set",
            json!({"patch": {"projectOpening": "tabs"}, "scope": "project"}),
        ),
    );
    redraw(cx);
    cx.run_until_parked();
    let replies: Vec<Value> = sent(&host)
        .into_iter()
        .filter(|(name, _)| name == "exposureReply")
        .map(|(_, reply)| reply)
        .collect();
    let refused = |id: u64| json!({"id": id, "error": {"code": INVALID_PARAMS, "message": "projectOpening is global"}});
    assert_eq!(replies, [refused(1), refused(2)]);
    assert_eq!(host.settings(), [], "a refused change calls no host");
}

/// `core.settings.change` takes a value of the form of its setting, or the text of a control, which becomes the boolean or the number
/// that the setting declares; a value of another form, an unknown key and a global key in the project scope fail with their error and
/// change nothing, and so does a write that the host refuses ([values](../../../docs/spec/settings.md#values)).
#[test]
fn a_setting_change_converts_the_text_of_a_control_and_refuses_another_form() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open", 0);
    for (params, error) in [
        (
            json!({"key": "left", "value": "yes"}),
            "Invalid setting left: \"yes\" is not a boolean",
        ),
        (
            json!({"key": "gap", "value": "40"}),
            "Invalid setting gap: 40 is not an integer from 0 to 32",
        ),
        (
            json!({"key": "radius", "value": 2.5}),
            "Invalid setting radius: 2.5 is not an integer from 0 to 20",
        ),
        (
            json!({"key": "mode", "value": "dim"}),
            "Invalid setting mode: \"dim\" is not one of \"dark\", \"light\", \"system\"",
        ),
        (
            json!({"key": "textSize", "value": 1.3}),
            "Invalid setting textSize: 1.3 is not one of 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3",
        ),
        (
            json!({"key": "sidebarOrder", "value": ["left", "left", "top", "bottom"]}),
            "Invalid setting sidebarOrder: [\"left\",\"left\",\"top\",\"bottom\"] is not an order of \"left\", \"right\", \"top\", \"bottom\"",
        ),
        (
            json!({"key": "projectsFolder", "value": "Projects"}),
            "Invalid setting projectsFolder: \"Projects\" is not an absolute path or a path that starts with ~/",
        ),
        (
            json!({"key": "memorySaverDelay", "value": 4}),
            "Invalid setting memorySaverDelay: 4",
        ),
        (
            json!({"key": "diagnostics.log", "value": {"call": "loud"}}),
            "Invalid setting diagnostics.log: the level \"loud\" of the class call is not one of off, error, warn, info, debug, trace",
        ),
        (
            json!({"key": "nowhere", "value": true}),
            "Unknown setting: nowhere",
        ),
        (
            json!({"key": "projectOpening", "value": "tabs", "scope": "project"}),
            "projectOpening is global",
        ),
        (
            // The declared schema of the command takes the scopes common and project.
            json!({"key": "left", "value": true, "scope": "window"}),
            "invalid params for core.settings.change",
        ),
    ] {
        perform(&shell, cx, "core.settings.change", params.clone());
        assert_eq!(
            failures(&shell, cx),
            [("core.settings.change".to_string(), error.to_string())],
            "{params}"
        );
        press(&binder, cx, "core.notices.close", 0);
    }
    assert_eq!(host.settings(), [], "no refused change calls the host");
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "left", "value": "false"}),
    );
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "gap", "value": " 8 ", "scope": "project"}),
    );
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.settings(),
        [
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"left": false}})
            ),
            (
                "workspace".to_string(),
                json!({"kind": "settings", "id": "p", "patch": {"gap": 8}})
            ),
        ]
    );
    host.refuse("workspace", "settings.json: no store");
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "left", "value": true}),
    );
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.settings.change".to_string(),
            "settings.json: no store".to_string()
        )]
    );
    let left = cx.update(|_, cx| shell.read(cx).model().common.get("left").cloned());
    assert_eq!(left, Some(json!(false)), "a refused write changes nothing");
}

/// chrome_height returns the height of the chrome bar of the last frame.
fn chrome_height(binder: &Binder) -> f32 {
    let bar = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.chrome.bar")
        .and_then(|element| element.bounds)
        .expect("the chrome bar of the last frame");
    f32::from(bar.size.height)
}

/// A change of `textSize` scales the frame chrome of the window at once, as the text size scales the frame chrome and every card
/// ([text size](../../../docs/spec/text-size.md)).
#[test]
fn a_change_of_the_text_size_scales_the_chrome_of_the_window() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    let before = chrome_height(&binder);
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "textSize", "value": "2"}),
    );
    assert_eq!(failures(&shell, cx), []);
    let after = chrome_height(&binder);
    assert!(
        after > before,
        "the chrome bar is {after} high at the text size 2 and {before} at 1"
    );
}

/// The shell reads the appearance of the system through the host call `appearance` when the window opens, as the page reads it when
/// its settings connect ([theme](../../../docs/spec/settings.md#theme)), and the candidate of the application update through
/// `appUpdateState` ([application update](../../../docs/spec/installation.md#application-update)), and the plugin state through
/// `pluginsState` and the outdated sidecars through `sidecarsOutdated` for the plugin state
/// ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)), and the role status through
/// `workspace rolesStatus` ([role status](../../../docs/spec/agent-roles.md#role-status)), the window controls through `windowControls`
/// for `core.chrome` ([hosts](../../../docs/spec/hosts.md)), and the tab state store through `workspace
/// tabState` and the folders of the tab files through `workspace tabFiles`, which the reconcile at load reads
/// ([persistence](../../../docs/spec/projects.md#persistence)).
#[test]
fn the_shell_reads_the_appearance_of_the_system_when_the_window_opens() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(failures(&shell, cx), []);
    // The reads run in orders of their own, so no order between them is stated.
    let mut calls = host
        .all()
        .into_iter()
        // The theme that the window places at its start is checked by the theme tests.
        .filter(|(name, argument)| name != "setTheme" && !checks_folder(name, argument))
        .collect::<Vec<_>>();
    calls.sort_by_key(|(name, argument)| (name.clone(), argument.to_string()));
    assert_eq!(
        calls,
        [
            ("appUpdateState".to_string(), Value::Null),
            ("appearance".to_string(), Value::Null),
            ("notificationState".to_string(), Value::Null),
            ("pluginsState".to_string(), Value::Null),
            ("sidecarsOutdated".to_string(), Value::Null),
            ("windowControls".to_string(), Value::Null),
            ("workspace".to_string(), json!({"kind": "rolesStatus"})),
            ("workspace".to_string(), json!({"kind": "tabFiles"})),
            ("workspace".to_string(), json!({"kind": "tabState"})),
        ],
        "the host calls of the shell of an opened window"
    );
}

/// look returns the look that the applied settings give the window of shell.
fn look(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<Applied> {
    cx.update(|_, cx| shell.read(cx).model().look())
        .expect("the look of the applied settings")
}

/// applied returns the look of theme, mode, scheme and text size with the gap, the radius, the font and the size of the default
/// settings, the shape of the default theme midnight.
fn applied(theme: &str, mode: &str, scheme: &str, text_size: f32) -> Option<Applied> {
    Some(Applied {
        theme: theme.to_string(),
        mode: mode.to_string(),
        scheme: scheme.to_string(),
        text_size,
        gap: 12.,
        radius: 10.,
        font: "mono-system".to_string(),
        size: 13.,
    })
}

/// A change of `theme`, `mode` and `textSize` changes the look of the window: the project value while the window shows the project,
/// also behind its settings tab, and the common value on the project home ([theme](../../../docs/spec/settings.md#theme),
/// [scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
#[test]
fn the_look_follows_the_applied_theme_mode_and_text_size() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(look(&shell, cx), applied("midnight", "dark", "dark", 1.));
    press(&binder, cx, "core.home.open", 0);
    for params in [
        json!({"key": "theme", "value": "nord"}),
        json!({"key": "mode", "value": "light", "scope": "project"}),
        json!({"key": "textSize", "value": 1.5}),
    ] {
        perform(&shell, cx, "core.settings.change", params);
    }
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(look(&shell, cx), applied("nord", "light", "light", 1.5));
    perform(&shell, cx, "core.settings.open", json!({}));
    assert_eq!(
        look(&shell, cx),
        applied("nord", "light", "light", 1.5),
        "the settings tab of a project window has the project of its window"
    );
    perform(&shell, cx, "core.projects.browse", json!({}));
    assert_eq!(
        look(&shell, cx),
        applied("nord", "dark", "dark", 1.5),
        "the project home applies the common settings"
    );
}

/// `core.settings.theme` writes the theme, the mode and the shape of the theme in one host write of its scope, the stored mode of the
/// scope when the request names none, and the look of the window then takes them; an unknown theme fails with its error and writes
/// nothing ([values](../../../docs/spec/settings.md#values)).
#[test]
fn choosing_a_theme_writes_the_theme_its_mode_and_its_shape_in_one_write() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open", 0);
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "gap", "value": 20, "scope": "project"}),
    );
    perform(
        &shell,
        cx,
        "core.settings.theme",
        json!({"name": "ember", "scope": "project"}),
    );
    perform(
        &shell,
        cx,
        "core.settings.theme",
        json!({"name": "forest", "mode": "light"}),
    );
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        host.settings()[1..],
        [
            (
                "workspace".to_string(),
                json!({"kind": "settings", "id": "p", "patch": {
                    "theme": "ember", "mode": "dark", "gap": 8, "radius": 4, "font": "mono-jet", "size": 13,
                }})
            ),
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {
                    "theme": "forest", "mode": "light", "gap": 12, "radius": 14, "font": "sans-system", "size": 13,
                }})
            ),
        ]
    );
    assert_eq!(
        look(&shell, cx),
        Some(Applied {
            theme: "ember".to_string(),
            mode: "dark".to_string(),
            scheme: "dark".to_string(),
            text_size: 1.,
            gap: 8.,
            radius: 4.,
            font: "mono-jet".to_string(),
            size: 13.,
        }),
        "the project window applies the theme of its project"
    );
    perform(&shell, cx, "core.settings.theme", json!({"name": "dusk"}));
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.settings.theme".to_string(),
            "unknown theme: dusk".to_string()
        )]
    );
    assert_eq!(host.settings().len(), 3, "a refused theme writes nothing");
}

/// The mode `system` takes the appearance that the host reported, and each appearance that the host publishes while it is the
/// applied mode; a published appearance of another form shows as an error and changes nothing
/// ([theme](../../../docs/spec/settings.md#theme)).
#[test]
fn the_mode_system_takes_the_reported_and_each_published_appearance() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer("appearance", json!({"mode": "light"}));
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(look(&shell, cx), applied("midnight", "dark", "dark", 1.));
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "mode", "value": "system"}),
    );
    assert_eq!(look(&shell, cx), applied("midnight", "system", "light", 1.));
    let publish = |cx: &mut VisualTestContext, published: Value| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.appearance(&published, cx)));
        redraw(cx);
    };
    publish(cx, json!({"mode": "dark"}));
    assert_eq!(look(&shell, cx), applied("midnight", "system", "dark", 1.));
    publish(cx, json!({"mode": "dim"}));
    assert_eq!(
        failures(&shell, cx),
        [(
            "appearance".to_string(),
            "the system appearance is not dark or light: {\"mode\":\"dim\"}".to_string()
        )]
    );
    assert_eq!(look(&shell, cx), applied("midnight", "system", "dark", 1.));
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "mode", "value": "light"}),
    );
    publish(cx, json!({"mode": "dark"}));
    assert_eq!(
        look(&shell, cx),
        applied("midnight", "light", "light", 1.),
        "a published appearance changes no stored mode"
    );
}

/// The status `core.appearance` answers the appearance of the system that the host reported and each one that it publishes, as
/// `{mode}`, and its read fails while the host has reported none ([theme](../../../docs/spec/settings.md#theme)).
#[test]
fn the_appearance_status_answers_the_reported_and_each_published_appearance() {
    let read = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        let (changed, _) = receiver();
        request(
            shell,
            cx,
            "status.get",
            json!({"name": "core.appearance"}),
            &changed,
        )
        .map_err(|refusal| refusal.message)
    };
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer("appearance", json!({"mode": "light"}));
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(read(&shell, cx), Ok(json!({"mode": "light"})));
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.appearance(&json!({"mode": "dark"}), cx)
        })
    });
    redraw(cx);
    assert_eq!(read(&shell, cx), Ok(json!({"mode": "dark"})));
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.refuse("appearance", "appearance: the application is not started");
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    assert_eq!(
        read(&shell, cx),
        Err(
            "status core.appearance: the system appearance is read before the host reported it"
                .to_string()
        )
    );
}

/// A window whose applied mode is `system` draws nothing while the appearance of the system is not known, and the refusal of the
/// read is an error of the window ([theme](../../../docs/spec/settings.md#theme)).
#[test]
fn a_window_of_the_mode_system_draws_nothing_before_the_appearance_is_known() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.refuse("appearance", "appearance: the application is not started");
    let mut model = workspace();
    model.common.insert("mode".into(), json!("system"));
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    assert_eq!(look(&shell, cx), None);
    assert_eq!(
        count(&binder, "core.chrome.bar"),
        0,
        "the window drew its chrome"
    );
    assert_eq!(
        failures(&shell, cx),
        [(
            "appearance".to_string(),
            "appearance: the application is not started".to_string()
        )]
    );
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.appearance(&json!({"mode": "light"}), cx)
        })
    });
    redraw(cx);
    assert_eq!(look(&shell, cx), applied("midnight", "system", "light", 1.));
    assert_eq!(count(&binder, "core.chrome.bar"), 1);
}

/// Received holds the values that a receiver of watched statuses received, with their status names, in their order.
type Received = Rc<RefCell<Vec<(String, Value)>>>;

/// receiver returns a receiver of watched statuses and what it receives.
fn receiver() -> (Changed, Received) {
    let received: Received = Rc::default();
    let changed: Changed = {
        let received = received.clone();
        Rc::new(move |name, value| {
            received
                .borrow_mut()
                .push((name.to_string(), value.clone()))
        })
    };
    (changed, received)
}

/// request answers the status request method with params on the shell, with changed as the receiver of a watch.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    method: &str,
    params: Value,
    changed: &Changed,
) -> Result<Value, Refusal> {
    cx.update(|_, cx| shell.update(cx, |shell, _| shell.status(method, &params, changed)))
}

/// grid reads the status `core.grid` of the window.
fn grid(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let (changed, _) = receiver();
    request(
        shell,
        cx,
        "status.get",
        json!({"name": "core.grid"}),
        &changed,
    )
    .expect("the status core.grid")
}

/// bounds returns the rectangle of the element of name at index in the last frame as `{x, y, w, h}` in window points.
fn bounds(binder: &Binder, name: &str, index: usize) -> (f64, f64, f64, f64) {
    let element = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .nth(index)
        .unwrap_or_else(|| panic!("the element {name} {index}"));
    let bounds = element
        .bounds
        .unwrap_or_else(|| panic!("the element {name} {index} has no bounds"));
    let number = |pixels: gpui_kit::Pixels| f64::from(f32::from(pixels));
    (
        number(bounds.origin.x),
        number(bounds.origin.y),
        number(bounds.size.width),
        number(bounds.size.height),
    )
}

/// rect returns the members x, y, w and h of value.
fn rect(value: &Value) -> (f64, f64, f64, f64) {
    let number = |key: &str| {
        value[key]
            .as_f64()
            .unwrap_or_else(|| panic!("{key} of {value} is no number"))
    };
    (number("x"), number("y"), number("w"), number("h"))
}

/// tab returns the entry of `core.grid` of the tab id of a project of `project`, active or not, of which no surface reported
/// anything.
fn tab(id: &str, active: bool) -> Value {
    json!({
        "tab": id, "plugin": "notes", "title": format!("tab {id}"), "active": active, "params": null,
        "label": null, "footer": null, "modified": false, "error": null, "program": null, "overlays": [],
        "layer": false, "visible": active, "notice": null,
    })
}

/// `core.grid` reports the cards of the shown space at the rectangles that the window draws them, each with its tabs, its active
/// tab, the text of its status line, its place in its level and the `acts` that its head reported, which give it its pane
/// ([card tools](../../../docs/spec/example-model.md#card-tools), [status and queries](../../../docs/spec/groups.md#status-and-queries)).
#[test]
fn core_grid_reports_the_cards_of_the_shown_space_with_their_tabs_and_acts() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    assert_eq!(grid(&shell, cx), Value::Null, "the window shows no project");
    press(&binder, cx, "core.home.open", 0);
    let value = grid(&shell, cx);
    let plane = bounds(&binder, "core.plane", 0);
    assert_eq!(rect(&value["plane"]), plane, "the plane in the window");
    assert_eq!(
        (value["width"].as_f64(), value["height"].as_f64()),
        (Some(plane.2), Some(plane.3))
    );
    assert_eq!(
        (&value["fullscreen"], &value["groups"]),
        (&Value::Null, &json!([]))
    );
    let lines = |axis: &str| {
        value["lines"][axis]
            .as_array()
            .map(|lines| lines.iter().filter_map(Value::as_f64).collect::<Vec<_>>())
    };
    assert_eq!(lines("y"), Some(vec![0., plane.3]));
    let x = lines("x").expect("the lines of x");
    assert_eq!(
        (x.len(), x[0], x[2]),
        (3, 0., plane.2),
        "a line between a and b"
    );
    let cards = value["cards"].as_array().expect("the cards");
    assert_eq!(cards.len(), 2, "the cards a and b: {value}");
    for (index, (card, tabs, active)) in [
        ("a", json!([tab("a1", true), tab("a2", false)]), "a1"),
        ("b", json!([tab("b1", true)]), "b1"),
    ]
    .into_iter()
    .enumerate()
    {
        let entry = &cards[index];
        assert_eq!(entry["id"], card);
        assert_eq!(entry["tabs"], tabs, "the tabs of {card}");
        assert_eq!(
            (&entry["active"], &entry["status"], &entry["notice"]),
            (&json!(active), &json!(""), &Value::Null),
            "the active tab of {card} and the empty status line of a tab without a footer"
        );
        let acts = binder
            .reported("core.card.header", card)
            .unwrap_or_else(|| panic!("the head of {card} reported its acts"));
        assert_eq!(entry["acts"], acts, "the acts of {card}");
        assert_eq!(entry["pane"], json!(index), "the pane of {card}");
        assert_eq!(
            (&entry["parent"], &entry["leader"], &entry["fullscreen"]),
            (&Value::Null, &json!(card == "a"), &json!(false)),
            "the level of {card}"
        );
        let (x, y, w, h) = rect(entry);
        assert_eq!(
            (x + plane.0, y + plane.1, w, h),
            bounds(&binder, "core.card", index),
            "the drawn rectangle of {card}"
        );
    }
}

/// A watch of `core.grid` receives the current value, then the value after each frame that changed it, and nothing after its end;
/// while the project home stands in front of the plane, the plane is empty and no card has a pane or acts.
#[test]
fn a_watch_of_core_grid_receives_each_change_after_the_frame_that_draws_it() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    let (changed, received) = receiver();
    let watch = |cx: &mut VisualTestContext, method: &str| {
        request(&shell, cx, method, json!({"name": "core.grid"}), &changed)
    };
    assert_eq!(watch(cx, "status.watch"), Ok(Value::Null));
    assert_eq!(received.borrow().len(), 1, "the current value");
    assert_eq!(received.borrow()[0], ("core.grid".into(), grid(&shell, cx)));
    redraw(cx);
    assert_eq!(received.borrow().len(), 1, "a frame that changed nothing");
    press(&binder, cx, "core.card.tab", 1);
    assert_eq!(received.borrow().len(), 2, "the selected tab a2");
    assert_eq!(received.borrow()[1].1["cards"][0]["active"], "a2");
    perform(&shell, cx, "core.home.show", json!({}));
    let home = received.borrow().last().cloned().expect("a value").1;
    assert_eq!(received.borrow().len(), 3, "the project home in front");
    assert_eq!(rect(&home["plane"]), (0., 0., 0., 0.));
    for card in home["cards"].as_array().expect("the cards") {
        assert_eq!((&card["pane"], &card["acts"]), (&Value::Null, &Value::Null));
    }
    assert_eq!(
        home["width"],
        received.borrow()[1].1["width"],
        "the plane keeps its size"
    );
    assert_eq!(watch(cx, "status.unwatch"), Ok(Value::Null));
    press(&binder, cx, "core.home.open", 0);
    assert_eq!(received.borrow().len(), 3, "an ended watch");
}

/// A status request is refused as the page refuses it: an unknown method, a request without a name, an undeclared status, a
/// declared status that the gpuikit workbench does not register, a surface, which registers no status of the workbench, and a
/// surface that is no text; a refused watch keeps no receiver ([errors](../../../docs/spec/exposure.md#errors)).
#[test]
fn a_status_request_is_refused_as_the_page_refuses_it() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, workspace());
    let (changed, received) = receiver();
    let mut refused = |method: &str, params: Value| {
        request(&shell, cx, method, params, &changed)
            .map_err(|refusal| (refusal.code, refusal.message))
    };
    assert_eq!(
        refused("status.list", json!({"name": "core.grid"})),
        Err((UNKNOWN_METHOD, "unknown method status.list".into()))
    );
    assert_eq!(
        refused("status.get", json!({})),
        Err((INVALID_PARAMS, "status.get requires name".into()))
    );
    assert_eq!(
        refused("status.get", json!({"name": "core.nothing"})),
        Err((UNKNOWN_NAME, "unknown status core.nothing".into()))
    );
    assert_eq!(
        refused("status.watch", json!({"name": "core.tab.memory"})),
        Ok(Value::Null)
    );
    assert_eq!(
        refused("status.get", json!({"name": "core.grid", "surface": "t1"})),
        Err((
            UNREGISTERED,
            "surface t1 has not registered status core.grid".into()
        ))
    );
    assert_eq!(
        refused("status.get", json!({"name": "core.grid", "surface": 1})),
        Err((INVALID_PARAMS, "surface must be a string".into()))
    );
    // The watch of core.tab.memory is served, so the window sends its current value once through changed, as status.watch
    // does in docs/spec/exposure.md.
    assert_eq!(
        received
            .borrow()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["core.tab.memory"],
        "the served watch sends its current value once"
    );
}

/// deliver gives the shell request, the value of the event `exposure-request` of the host, and runs the work that it starts.
fn deliver(shell: &Entity<Shell>, cx: &mut VisualTestContext, request: Value) {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    cx.run_until_parked();
}

/// sent returns the host calls `exposureChanged` and `exposureReply` of the shell in their order, each with the value that its text
/// holds: `{name, value}` of a change, with the surface of a change of a view, and `{id, result}` or `{id, error}` of a reply, with
/// the surface of a reply to a request that the window forwarded to a view.
fn sent(host: &Host) -> Vec<(String, Value)> {
    let parsed = |text: &Value| -> Value {
        serde_json::from_str(text.as_str().expect("the text of a value")).expect("JSON text")
    };
    host.made()
        .into_iter()
        .filter_map(|(name, argument)| match name.as_str() {
            "exposureReply" => Some((name, parsed(&argument))),
            "exposureChanged" => {
                let mut change =
                    json!({"name": argument["name"], "value": parsed(&argument["value"])});
                if let Some(surface) = argument.get("surface") {
                    change["surface"] = surface.clone();
                }
                Some((name, change))
            }
            _ => None,
        })
        .collect()
}

/// The host sends the status requests of a window to its shell as the event `exposure-request`, and the shell answers each through
/// the host call `exposureReply` with the value of the status or the refusal of the page; a watch sends the current value through
/// the host call `exposureChanged` before its reply, then the value after each frame that changed it, and nothing after its end
/// ([relay](../../../docs/spec/exposure.md#relay), [gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)).
#[test]
fn the_shell_answers_the_status_requests_of_the_host_through_the_host_calls() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open", 0);
    let request = |id: u64, method: &str, name: &str| json!({"id": id, "method": method, "params": {"name": name}});
    deliver(&shell, cx, request(1, "status.get", "core.grid"));
    let value = grid(&shell, cx);
    assert_eq!(
        sent(&host),
        vec![(
            "exposureReply".into(),
            written(json!({"id": 1, "result": value}))
        )]
    );
    deliver(&shell, cx, request(2, "status.get", "core.nothing"));
    assert_eq!(
        sent(&host)[1],
        (
            "exposureReply".into(),
            json!({"id": 2, "error": {"code": UNKNOWN_NAME, "message": "unknown status core.nothing"}})
        )
    );
    deliver(&shell, cx, request(3, "status.watch", "core.grid"));
    assert_eq!(
        sent(&host)[2..],
        [
            (
                "exposureChanged".into(),
                written(json!({"name": "core.grid", "value": value}))
            ),
            ("exposureReply".into(), json!({"id": 3, "result": null})),
        ],
        "the current value before the reply"
    );
    redraw(cx);
    assert_eq!(sent(&host).len(), 4, "a frame that changed nothing");
    press(&binder, cx, "core.card.tab", 1);
    let changes = sent(&host);
    assert_eq!(changes.len(), 5, "the selected tab a2");
    assert_eq!(changes[4].0, "exposureChanged");
    assert_eq!(changes[4].1["value"], written(grid(&shell, cx)));
    assert_eq!(changes[4].1["value"]["cards"][0]["active"], "a2");
    deliver(&shell, cx, request(4, "status.unwatch", "core.grid"));
    press(&binder, cx, "core.card.tab", 0);
    assert_eq!(
        sent(&host)[5..],
        [("exposureReply".into(), json!({"id": 4, "result": null}))],
        "an ended watch"
    );
    assert!(
        failures(&shell, cx).is_empty(),
        "{:?}",
        failures(&shell, cx)
    );
}

/// The shell answers the element requests of the host through the registry of the last frame and the host call `exposureReply`:
/// `element.rect` with the rectangle of the element, `element.act` with null after its action ran on the window, and a refusal with
/// its code and its message ([gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)).
#[test]
fn the_shell_answers_the_element_requests_of_the_host_through_the_host_calls() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.open", 0);
    deliver(
        &shell,
        cx,
        json!({"id": 5, "method": "element.rect", "params": {"name": "core.plane"}}),
    );
    let (x, y, width, height) = bounds(&binder, "core.plane", 0);
    let replies = sent(&host);
    assert_eq!(replies.len(), 1, "{replies:?}");
    let result = &replies[0].1["result"];
    assert_eq!(replies[0].1["id"], 5);
    assert_eq!(
        json!([
            &result["x"],
            &result["y"],
            &result["width"],
            &result["height"]
        ]),
        written(json!([x, y, width, height]))
    );
    deliver(
        &shell,
        cx,
        json!({"id": 6, "method": "element.act",
            "params": {"name": "core.card.tab", "index": 1, "action": "click"}}),
    );
    redraw(cx);
    assert_eq!(
        sent(&host)[1],
        ("exposureReply".into(), json!({"id": 6, "result": null}))
    );
    assert_eq!(grid(&shell, cx)["cards"][0]["active"], "a2");
    deliver(
        &shell,
        cx,
        json!({"id": 7, "method": "element.rect", "params": {"name": "core.nothing"}}),
    );
    assert_eq!(
        sent(&host)[2].1,
        json!({"id": 7, "error": {"code": UNKNOWN_NAME, "message": "unknown element core.nothing"}})
    );
}

/// A request of another method is refused as an unknown method, and a value that is no request, which names no request to answer,
/// shows as an error of the window.
#[test]
fn the_shell_refuses_another_method_and_shows_a_value_that_is_no_request() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    deliver(
        &shell,
        cx,
        json!({"id": 8, "method": "status.list", "params": {"name": "core.grid"}}),
    );
    assert_eq!(
        sent(&host),
        vec![(
            "exposureReply".into(),
            json!({"id": 8, "error": {"code": UNKNOWN_METHOD, "message": "unknown method status.list"}})
        )]
    );
    deliver(&shell, cx, json!({"method": "status.get", "params": {}}));
    assert_eq!(sent(&host).len(), 1, "no reply without an id");
    let shown = failures(&shell, cx);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].0, "exposure request");
    assert!(shown[0].1.contains("missing field `id`"), "{shown:?}");
}

/// project_ids returns the ids of the projects of the shell, in their order.
fn project_ids(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        model
            .projects
            .iter()
            .map(|project| project.id.clone())
            .collect()
    })
}

/// confirming returns the project id of the row of the project home in its removal confirm state.
fn confirming(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| shell.read(cx).model().confirming.clone())
}

/// The × button of a row runs `core.home.confirm {project, answer: ask}` with the declared parameter project, so the row shows its
/// confirm state with the cancel and remove buttons in place of its × button, and cancel restores the row and removes nothing
/// ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn the_remove_button_of_a_row_asks_and_its_cancel_restores_the_row() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.remove-ask", 1);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(confirming(&shell, cx), Some("q".to_string()));
    assert_eq!(count(&binder, "core.home.confirm"), 2, "취소 and 빼기");
    assert_eq!(
        count(&binder, "core.home.remove-ask"),
        1,
        "the × button of the other row"
    );
    press(&binder, cx, "core.home.confirm", 0);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(confirming(&shell, cx), None);
    assert_eq!(count(&binder, "core.home.confirm"), 0);
    assert_eq!(project_ids(&shell, cx), ["p", "q"]);
    assert_eq!(host.made(), [], "the answers ask and no call no host call");
}

/// The remove button of a row in its confirm state runs `core.home.confirm {project, answer: yes}`, which removes the project through the host
/// as `core.home.remove` does: `projectRemoveAsk`, `projectRelease` and `workspace remove`, which deletes the record and leaves the
/// folder, and then the retain snapshot `sidecarsRetain` of the remaining layouts; a kept tab keeps the project
/// ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn the_remove_of_the_confirm_state_removes_the_project_through_the_host() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer("projectRemoveAsk", json!(false));
    let (binder, shell, cx) = open_on(&mut app, workspace(), &host);
    press(&binder, cx, "core.home.remove-ask", 1);
    press(&binder, cx, "core.home.confirm", 1);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        project_ids(&shell, cx),
        ["p", "q"],
        "a kept tab keeps the project"
    );
    assert_eq!(host.made(), [("projectRemoveAsk".to_string(), json!("q"))]);
    host.answer("projectRemoveAsk", json!(true));
    press(&binder, cx, "core.home.remove-ask", 1);
    press(&binder, cx, "core.home.confirm", 1);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(project_ids(&shell, cx), ["p"]);
    assert_eq!(confirming(&shell, cx), None);
    let retained = ["a1", "a2", "b1", "c1"]
        .map(|tab| json!({"surface": tab, "root": "/projects/p", "plugin": "notes"}));
    assert_eq!(
        host.made()[1..],
        [
            ("projectRemoveAsk".to_string(), json!("q")),
            ("projectRelease".to_string(), json!("q")),
            (
                "workspace".to_string(),
                json!({"kind": "remove", "id": "q"})
            ),
            (
                "sidecarsRetain".to_string(),
                json!({ "surfaces": retained })
            ),
        ],
        "the retain of the layouts of p follows the removal of q"
    );
    assert_eq!(
        count(&binder, "core.home.open"),
        1,
        "the row of the removed project"
    );
}

/// The removal of the shown project opens the next project that the window holds, and the removal of the last one shows the project
/// home ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn removing_the_shown_project_shows_the_next_held_project_or_the_project_home() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer("projectRemoveAsk", json!(true));
    let mut model = workspace();
    model.open = vec!["p".into(), "q".into()];
    model.shown = Some("p".into());
    let (_, shell, cx) = open_on(&mut app, model, &host);
    let remove = |id: &str, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.perform("core.home.remove", &json!({"project": id}), cx)
            })
        });
        redraw(cx);
    };
    remove("p", cx);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(screen(&shell, cx), (Screen::Work, Some("q".to_string())));
    let made: Vec<String> = host.made().into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        made,
        [
            "projectRemoveAsk",
            "projectRelease",
            "workspace",
            "projectOpen",
            "projectShown",
            "workspace",
            "sidecarsRetain"
        ],
        "the retain follows the removal"
    );
    assert_eq!(
        host.made()[3].1["separate"],
        json!(false),
        "the window holds the next project"
    );
    remove("q", cx);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(screen(&shell, cx), (Screen::Home, None));
    assert_eq!(project_ids(&shell, cx), Vec::<String>::new());
    remove("q", cx);
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.home.remove".to_string(),
            "core.home.remove: no project q".to_string()
        )]
    );
}

/// selected returns the project id of the selected row of the project home.
fn selected(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .selected_row()
            .map(|project| project.id.clone())
    })
}

/// The keys ↓ and ↑ of the project home run `core.home.select` with the step of their row of `shortcuts.json`, and Enter runs
/// `core.home.open`, which opens the selected row; the search field takes the focus when the home is shown and holds the keyboard
/// while the keys run ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn the_arrow_keys_and_enter_of_the_home_select_a_row_and_open_it() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let mut model = workspace();
    model.common.insert("projectOpening".into(), json!("tabs"));
    let (_, shell, cx) = open_on(&mut app, model, &host);
    assert_eq!(selected(&shell, cx), Some("p".to_string()));
    let keys = |key: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(key);
        redraw(cx);
        selected(&shell, cx)
    };
    assert_eq!(keys("down", cx), Some("q".to_string()));
    assert_eq!(keys("down", cx), Some("p".to_string()), "the step wraps");
    assert_eq!(keys("up", cx), Some("q".to_string()), "the step wraps");
    keys("enter", cx);
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(screen(&shell, cx), (Screen::Work, Some("q".to_string())));
}

/// `core.home.pin` refuses a project that the workspace does not hold and a member that its schema does not declare, and a pin
/// that the host refuses to store shows its error and keeps the pin of the project ([project home](../../../docs/spec/projects.md#project-home)).
#[test]
fn a_refused_pin_shows_its_error_and_keeps_the_pin() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    // The host refuses the writes after the window opened, so the reads of the start, the tab state store and the tab files among them,
    // succeed; a store that fails to open shows its own error at `tab state` ([persistence](../../../docs/spec/projects.md#persistence)).
    host.refuse("workspace", "the disk is full");
    perform(&shell, cx, "core.home.pin", json!({"project": "x"}));
    perform(&shell, cx, "core.home.pin", json!({"id": "q"}));
    perform(&shell, cx, "core.home.pin", json!({"project": "q"}));
    assert_eq!(
        failures(&shell, cx),
        [
            (
                "core.home.pin".to_string(),
                "core.home.pin: no project x".to_string()
            ),
            (
                "core.home.pin".to_string(),
                "command core.home.pin: unknown parameter id".to_string()
            ),
            ("core.home.pin".to_string(), "the disk is full".to_string()),
        ]
    );
    let pinned = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .project("q")
            .map(|project| project.pinned)
    });
    assert_eq!(pinned, Some(false));
    // The pin writes the store once; the window draws its error toasts through the surface calls, which the pin does not make.
    assert_eq!(
        host.made()
            .into_iter()
            .filter(|(name, _)| name == "workspace")
            .collect::<Vec<_>>(),
        [(
            "workspace".to_string(),
            json!({"kind": "patch", "id": "q", "patch": {"pinned": true}})
        )]
    );
}

/// A change of `gap` sets the gap between the cards of the plane at once: `core.grid` reports it, and the cards stand that far apart
/// ([values](../../../docs/spec/settings.md#values)).
#[test]
fn a_change_of_the_gap_sets_the_gap_between_the_cards() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, workspace());
    press(&binder, cx, "core.home.open", 0);
    for gap in [20., 7.] {
        perform(
            &shell,
            cx,
            "core.settings.change",
            json!({"key": "gap", "value": gap}),
        );
        assert_eq!(failures(&shell, cx), []);
        let (a, b) = (
            bounds(&binder, "core.card", 0),
            bounds(&binder, "core.card", 1),
        );
        assert_eq!(
            (grid(&shell, cx)["gap"].as_f64(), b.0 - (a.0 + a.2)),
            (Some(gap), gap),
            "the gap of core.grid and the distance between the cards a and b at the gap {gap}"
        );
    }
}

/// The settings `radius` and `size` set the radius of a card and the base text size of the look that the window draws with, and the
/// text size factor `textSize` scales the text of the frame chrome and of the content once
/// ([values](../../../docs/spec/settings.md#values), [rendering](../../../docs/spec/text-size.md#rendering)).
#[test]
fn the_radius_and_the_size_set_the_look_that_the_text_size_scales_once() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, workspace());
    for (key, value) in [("radius", 4.), ("size", 16.), ("textSize", 2.)] {
        perform(
            &shell,
            cx,
            "core.settings.change",
            json!({"key": key, "value": value}),
        );
    }
    assert_eq!(failures(&shell, cx), []);
    let applied = look(&shell, cx).expect("the look of a window of the mode dark");
    let (frame, content) = (
        applied.frame().expect("the frame look"),
        applied.content().expect("the content look"),
    );
    let d = declarations();
    let control = 16. * d.number("text-control-at-base") / d.number("text-base") * 2.;
    assert_eq!(
        (
            f32::from(frame.palette.r),
            f32::from(content.palette.r),
            f32::from(frame.text("text-control-at-base")),
            content.size,
        ),
        (4., 4., control, 32.),
        "the radius of the frame and the content, the control text of the frame and the base text size of the content"
    );
}

/// The shell runs a request `command.run` of the host after the checks of the page, which refuse it at once, and answers it through
/// the host call `exposureReply` after the next frame that the window draws: with the answer of the command, with the failure of its
/// handler, which the window does not show, and for a command that calls the host, after the host answered, with the failure of
/// the host ([registration](../../../docs/spec/exposure.md#registration), [gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)).
#[test]
fn the_shell_runs_the_command_requests_of_the_host_and_answers_after_the_next_frame() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    host.answer(
        "debugRecord",
        json!({"path": "logs/state-20261206T050000Z.json"}),
    );
    host.answer("debugFiles", json!([]));
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let core = json!({"kind": "core"});
    let run = |id: u64, params: Value| json!({"id": id, "method": "command.run", "params": params});
    let refused = |id: u64, code: i32, message: &str| {
        (
            "exposureReply".to_string(),
            json!({"id": id, "error": {"code": code, "message": message}}),
        )
    };
    deliver(
        &shell,
        cx,
        run(1, json!({"name": "core.debug.open", "params": {}})),
    );
    deliver(&shell, cx, run(2, json!({"params": {}, "caller": core})));
    deliver(
        &shell,
        cx,
        run(
            3,
            json!({"name": "core.nothing", "params": {}, "caller": core}),
        ),
    );
    deliver(
        &shell,
        cx,
        run(
            4,
            json!({"name": "core.debug.open", "params": [], "caller": core}),
        ),
    );
    deliver(
        &shell,
        cx,
        run(
            5,
            json!({"name": "core.debug.open", "params": {}, "caller": core, "cids": [""]}),
        ),
    );
    assert_eq!(
        sent(&host),
        [
            refused(
                1,
                INVALID_PARAMS,
                "command.run for core.debug.open requires a caller"
            ),
            refused(2, INVALID_PARAMS, "command.run requires name"),
            refused(3, UNKNOWN_NAME, "unknown command core.nothing"),
            refused(
                4,
                INVALID_PARAMS,
                "command.run for core.debug.open requires params"
            ),
            refused(
                5,
                INVALID_PARAMS,
                "command.run for core.debug.open: command cids must be an array of non-empty strings without a quote, a backslash or a control character"
            ),
        ]
    );
    deliver(
        &shell,
        cx,
        run(
            6,
            json!({"name": "core.debug.open", "params": {}, "caller": core, "cids": ["c1"]}),
        ),
    );
    redraw(cx);
    assert_eq!(
        sent(&host)[5..],
        [(
            "exposureReply".to_string(),
            json!({"id": 6, "result": null})
        )]
    );
    assert!(
        cx.update(|_, cx| shell.read(cx).model().debug.open),
        "the open debug view"
    );
    deliver(
        &shell,
        cx,
        run(
            7,
            json!({"name": "core.window.new", "params": {}, "caller": core}),
        ),
    );
    redraw(cx);
    assert_eq!(
        sent(&host)[6..],
        [refused(
            7,
            UNREGISTERED,
            "command core.window.new is not registered"
        )]
    );
    let change = json!({"name": "core.settings.change", "params": {"key": "left", "value": true}, "caller": core});
    deliver(&shell, cx, run(8, change.clone()));
    redraw(cx);
    host.refuse("workspace", "settings.json: no store");
    deliver(&shell, cx, run(9, change));
    redraw(cx);
    assert_eq!(
        sent(&host)[7..],
        [
            (
                "exposureReply".to_string(),
                json!({"id": 8, "result": null})
            ),
            refused(9, FAILED, "settings.json: no store"),
        ]
    );
    assert_eq!(
        host.settings(),
        [
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"left": true}})
            ),
            (
                "workspace".to_string(),
                json!({"kind": "settings", "patch": {"left": true}})
            ),
        ]
    );
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.settings.change".to_string(),
            "settings.json: no store".to_string()
        )],
        "only the failure of the host shows"
    );
}

/// services returns the start values of the service of relay in each preparation `syncSurfaces` that the shell sent and the
/// surfaces of each host call `viewReload`, in their order, as `("sync", <project of the start values>)` and `("reload", <surface>)`.
fn services(host: &Host) -> Vec<(String, Value)> {
    host.all()
        .into_iter()
        .filter_map(|(name, argument)| match name.as_str() {
            "syncSurfaces" => argument["surfaces"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|surface| surface["id"] == "service/main/relay")
                .and_then(|surface| surface.get("start"))
                .map(|start| ("sync".to_string(), start["project"].clone())),
            "viewReload" => Some(("reload".to_string(), argument["surface"].clone())),
            _ => None,
        })
        .collect()
}

/// A window places the service of a plugin with `service` without a tab of it, with the project of the window, places it again
/// with the start values of the project that the window shows and then restarts it with `viewReload`; `core.service.reload`
/// restarts it and answers its surface, and a plugin without a service in the window is refused
/// ([services](../../../docs/spec/plugins.md#services)).
// contract: service.reload, service.follows-the-project
#[test]
fn a_service_is_placed_without_a_tab_follows_the_shown_project_and_reloads_on_its_command() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let relay = json!({"id": "relay", "name": "Relay", "service": {"page": "service.html"}});
    let mut model = Model::declared("main", &environment, &[relay]).expect("the declared model");
    model.projects = vec![project("p", true)];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    cx.run_until_parked();
    assert_eq!(
        services(&host),
        [("sync".to_string(), Value::Null)],
        "the window without a project places the service with the project null"
    );
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    redraw(cx);
    cx.run_until_parked();
    let service = json!("service/main/relay");
    assert_eq!(
        services(&host),
        [
            ("sync".to_string(), Value::Null),
            (
                "sync".to_string(),
                json!({"id": "p", "root": "/projects/p"})
            ),
            ("reload".to_string(), service.clone()),
        ],
        "the shown project places the service again and restarts it"
    );
    let core = json!({"kind": "core"});
    let run = |id: u64, plugin: &str| json!({"id": id, "method": "command.run", "params": {"name": "core.service.reload", "params": {"plugin": plugin}, "caller": core}});
    for (id, plugin) in [(1, "relay"), (2, "notes")] {
        deliver(&shell, cx, run(id, plugin));
        redraw(cx);
        cx.run_until_parked();
    }
    assert_eq!(
        services(&host)[3..],
        [("reload".to_string(), service.clone())]
    );
    assert_eq!(
        sent(&host),
        [
            (
                "exposureReply".to_string(),
                json!({"id": 1, "result": {"surface": service}})
            ),
            (
                "exposureReply".to_string(),
                json!({"id": 2, "error": {"code": FAILED, "message": "plugin notes has no service in this window"}})
            ),
        ]
    );
}

/// `core.tab.reload {tab}` restarts the view of an open tab through the host call `viewReload {surface: tab}` and answers `{tab}`,
/// and refuses a tab without a view record with an error that names it
/// ([tab memory](../../../docs/spec/exposure.md#tab-memory), [view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_tab_reload_restarts_the_view_of_the_tab() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    model.projects = vec![shown];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    let core = json!({"kind": "core"});
    let run = |id: u64, tab: &str| json!({"id": id, "method": "command.run", "params": {"name": "core.tab.reload", "params": {"tab": tab}, "caller": core}});
    for (id, tab) in [(1, "a1"), (2, "zz")] {
        deliver(&shell, cx, run(id, tab));
        redraw(cx);
        cx.run_until_parked();
    }
    let reloads: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "viewReload")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(reloads, [json!({"surface": "a1"})]);
    assert_eq!(
        sent(&host),
        [
            (
                "exposureReply".to_string(),
                json!({"id": 1, "result": {"tab": "a1"}})
            ),
            (
                "exposureReply".to_string(),
                json!({"id": 2, "error": {"code": FAILED, "message": "tab zz has no view"}})
            ),
        ]
    );
}

/// A right click on a view runs the view call `surface.menu {x, y}`: the window opens the `surface.menu` of the plugin of the surface
/// in the selection layer, titled with the plugin name, and answers true; `core.surface.menu` opens it at a point of the window and
/// refuses a surface that the window did not place. A pick runs the command of the item on that surface without parameters, which
/// the window forwards to the view through `exposureForward` without an origin
/// ([plugin.json](../../../docs/spec/plugins.md#pluginjson), [view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_surface_menu_opens_the_declared_items_and_runs_the_pick_on_the_surface() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"},
                    "menu": [{"command": "notes.clear", "title": "지우기"}, {"command": "notes.save", "title": "저장"}]},
        "exposes": {"commands": [{"name": "notes.clear", "params": {}}, {"name": "notes.save", "params": {}}]}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    model.projects = vec![shown];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    // The view answers each command that the window runs on it.
    host.answer("exposureForward", json!({"result": null}));
    let opened = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            shell.read(cx).model().picker.as_ref().map(|picker| {
                let names: Vec<String> =
                    picker.items.iter().map(|item| item.name.clone()).collect();
                (picker.title.clone(), names)
            })
        })
    };
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            7,
            "surface.menu",
            json!({"x": 10, "y": 20})
        ),
        Ok(json!(true))
    );
    assert_eq!(
        opened(&shell, cx),
        Some((
            "Notes".to_string(),
            vec!["지우기".to_string(), "저장".to_string()]
        ))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            8,
            "surface.menu",
            json!({"x": "a", "y": 20})
        ),
        Err("view call surface.menu requires x and y as finite numbers".to_string())
    );
    let core = json!({"kind": "core"});
    let run = |id: u64, name: &str, params: Value| json!({"id": id, "method": "command.run", "params": {"name": name, "params": params, "caller": core}});
    deliver(&shell, cx, run(1, "core.picker.pick", json!({"index": 1})));
    redraw(cx);
    cx.run_until_parked();
    assert_eq!(opened(&shell, cx), None, "the pick closes the menu");
    let forwards: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, argument)| name == "exposureForward" && argument["method"] == "command.run")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        forwards,
        [json!({"surface": "a1", "method": "command.run",
                "params": {"name": "notes.save", "params": {}, "caller": {"kind": "core"}}})]
    );
    deliver(
        &shell,
        cx,
        run(
            2,
            "core.surface.menu",
            json!({"surface": "b1", "x": 300, "y": 40}),
        ),
    );
    redraw(cx);
    assert_eq!(
        opened(&shell, cx).map(|(title, _)| title),
        Some("Notes".to_string())
    );
    deliver(
        &shell,
        cx,
        run(
            3,
            "core.surface.menu",
            json!({"surface": "zz", "x": 0, "y": 0}),
        ),
    );
    let replies: Vec<Value> = sent(&host)
        .into_iter()
        .filter(|(name, _)| name == "exposureReply")
        .map(|(_, reply)| reply)
        .filter(|reply| reply["id"] == 2 || reply["id"] == 3)
        .collect();
    assert_eq!(
        replies,
        [
            json!({"id": 2, "result": null}),
            json!({"id": 3, "error": {"code": FAILED, "message": "surface zz is not placed in this window"}}),
        ]
    );
}

/// `core.file.place {name}` asks the host through `filePlace({name})` where to save a new document of the project and answers
/// `{path}` with the file relative to the project root, `{path: null}` for a cancel, and the refusal of the host as its error
/// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)); a view runs it as the page-wire case `view-calls-core-file-place` does.
/// `core.folder.create {parent, name}` creates the folder through `projectCreate` and answers the root and the identity of the host.
#[test]
fn a_file_place_and_a_folder_create_answer_the_host() {
    let mut app = TestAppContext::single();
    let host = Host::default();
    let (_, shell, cx) = open_on(&mut app, workspace(), &host);
    let core = json!({"kind": "core"});
    let run = |id: u64, name: &str, params: Value| json!({"id": id, "method": "command.run", "params": {"name": name, "params": params, "caller": core}});
    host.answer("filePlace", json!({"path": "notes/a.txt"}));
    deliver(
        &shell,
        cx,
        run(1, "core.file.place", json!({"name": "a.txt"})),
    );
    redraw(cx);
    host.answer("filePlace", json!({"path": null}));
    deliver(
        &shell,
        cx,
        run(2, "core.file.place", json!({"name": "b.txt"})),
    );
    redraw(cx);
    host.refuse("filePlace", "file place: the window shows no project");
    deliver(
        &shell,
        cx,
        run(3, "core.file.place", json!({"name": "c.txt"})),
    );
    redraw(cx);
    host.answer(
        "projectCreate",
        json!({"root": "/projects/new", "identity": "1:9"}),
    );
    deliver(
        &shell,
        cx,
        run(
            4,
            "core.folder.create",
            json!({"parent": "/projects", "name": "new"}),
        ),
    );
    redraw(cx);
    let made: Vec<(String, Value)> = host
        .made()
        .into_iter()
        .filter(|(name, _)| name == "filePlace" || name == "projectCreate")
        .collect();
    assert_eq!(
        made,
        [
            ("filePlace".to_string(), json!({"name": "a.txt"})),
            ("filePlace".to_string(), json!({"name": "b.txt"})),
            ("filePlace".to_string(), json!({"name": "c.txt"})),
            (
                "projectCreate".to_string(),
                json!({"parent": "/projects", "name": "new"})
            ),
        ]
    );
    let replies: Vec<Value> = sent(&host)
        .into_iter()
        .filter(|(name, _)| name == "exposureReply")
        .map(|(_, reply)| reply)
        .collect();
    assert_eq!(
        replies,
        [
            json!({"id": 1, "result": {"path": "notes/a.txt"}}),
            json!({"id": 2, "result": {"path": null}}),
            json!({"id": 3, "error": {"code": FAILED, "message": "file place: the window shows no project"}}),
            json!({"id": 4, "result": {"root": "/projects/new", "identity": "1:9"}}),
        ]
    );
}

/// status_events returns the data of each view event `status` that the shell sent to the view a1 of generation 2, in their order.
fn status_events(host: &Host) -> Vec<Value> {
    host.made()
        .into_iter()
        .filter(|(name, argument)| name == "viewEvent" && argument["event"] == "status")
        .map(|(_, argument)| {
            assert_eq!(argument["surface"], "a1", "{argument}");
            assert_eq!(argument["generation"], 2, "{argument}");
            argument["data"].clone()
        })
        .collect()
}

/// status_forwards returns the forwards of `status.watch` and `status.unwatch` that the window sent to the views, in their order.
fn status_forwards(host: &Host) -> Vec<Value> {
    host.made()
        .into_iter()
        .filter(|(name, argument)| {
            name == "exposureForward"
                && matches!(
                    argument["method"].as_str(),
                    Some("status.watch" | "status.unwatch")
                )
        })
        .map(|(_, argument)| argument)
        .collect()
}

/// recorded_errors returns the fields `{where, text}` of each record `workbench.record.error` that the shell sent to the writer of
/// the host.
fn recorded_errors(host: &Host) -> Vec<Value> {
    host.recorded.lock().expect("the recorded errors").clone()
}

/// A view watches a core status with `runtime.status.watch`: the window delivers the current value as the view event `status` and
/// then each value that differs, until `runtime.status.unwatch` ends the watch; a second watch registers nothing
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_view_watches_a_core_status_until_it_unwatches_it() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let watch = json!({"name": "core.grid"});
    assert_eq!(
        view_call(&shell, cx, &host, 1, "runtime.status.watch", watch.clone()),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &host, 2, "runtime.status.watch", watch.clone()),
        Ok(Value::Null)
    );
    let modified = |events: &[Value], index: usize| -> Value {
        assert_eq!(events[index]["name"], "core.grid", "{}", events[index]);
        events[index]["value"]["cards"][0]["tabs"][0]["modified"].clone()
    };
    let events = status_events(&host);
    assert_eq!(
        events.len(),
        1,
        "one watch delivers the value once: {events:?}"
    );
    assert_eq!(modified(&events, 0), json!(false));
    assert_eq!(
        view_call(&shell, cx, &host, 3, "tab.modified", json!(true)),
        Ok(Value::Null)
    );
    let events = status_events(&host);
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(modified(&events, 1), json!(true));
    assert_eq!(
        view_call(&shell, cx, &host, 4, "runtime.status.unwatch", watch),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &host, 5, "tab.modified", json!(false)),
        Ok(Value::Null)
    );
    assert_eq!(
        status_events(&host).len(),
        2,
        "an ended watch delivers nothing"
    );
}

/// A watch names a status of the core, of the plugin of the view or of its dependencies, which its owner declares, and a surface of
/// the owner that the window holds; each refusal writes `surface <surface> status <name>: <text>` to the application log and
/// registers nothing. An unwatch of a status that the view does not watch replies null
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_status_watch_of_a_view_refuses_an_undeclared_status_and_a_foreign_surface() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let refusals = [
        (
            json!({}),
            "view call runtime.status.watch requires a non-empty name",
            "",
        ),
        (
            json!({"name": ""}),
            "view call runtime.status.watch requires a non-empty name",
            "",
        ),
        (
            json!({"name": "other.state"}),
            "view call runtime.status.watch other.state is neither a core status nor a status of notes or of its dependencies",
            "other.state",
        ),
        (
            json!({"name": "notes.missing"}),
            "view call runtime.status.watch notes.missing is not a declared status",
            "notes.missing",
        ),
        (
            json!({"name": "core.missing"}),
            "view call runtime.status.watch core.missing is not a declared status",
            "core.missing",
        ),
        (
            json!({"name": "notes.state", "surface": "zz"}),
            "view call runtime.status.watch surface zz is not a surface of notes",
            "notes.state",
        ),
        (
            json!({"name": "core.grid", "surface": "zz"}),
            "view call runtime.status.watch surface zz is not a surface of notes",
            "core.grid",
        ),
    ];
    for (id, (params, refusal, _)) in (1..).zip(&refusals) {
        assert_eq!(
            view_call(
                &shell,
                cx,
                &host,
                id,
                "runtime.status.watch",
                params.clone()
            ),
            Err(refusal.to_string()),
            "{params}"
        );
    }
    let expected: Vec<Value> = refusals
        .iter()
        .map(|(_, refusal, name)| {
            json!({"where": format!("surface a1 status {name}"), "text": refusal})
        })
        .collect();
    let recorded: Vec<Value> = recorded_errors(&host)
        .into_iter()
        .filter(|record| {
            record["where"]
                .as_str()
                .is_some_and(|place| place.starts_with("surface a1 status"))
        })
        .collect();
    assert_eq!(recorded, expected);
    assert!(
        status_events(&host).is_empty(),
        "a refused watch delivers nothing"
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            20,
            "runtime.status.unwatch",
            json!({"name": "other.state"})
        ),
        Err(
            "view call runtime.status.unwatch other.state is neither a core status nor a status of notes or of its dependencies"
                .to_string()
        )
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            21,
            "runtime.status.unwatch",
            json!({"name": "notes.state", "surface": "zz"})
        ),
        Ok(Value::Null)
    );
}

/// A view follows a status of its plugin on the surface that registered it: the value is null while no surface registers it, then
/// the window forwards `status.watch` to that view without an origin and delivers each value that the view sends with a newer
/// version, without passing it to the host. A client of the exposure that watches the same status receives the values through the
/// host, its unwatch leaves the follow of the window, and the unwatch of the view ends the follow
/// ([relay](../../../docs/spec/exposure.md#relay)).
#[test]
fn a_view_follows_a_status_of_its_plugin_on_the_surface_that_registered_it() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let native = |name: &str, payload: Value| json!({"name": name, "payload": payload});
    let changed = |version: u64, value: &str| {
        native(
            "changed",
            json!({"name": "notes.state", "value": value, "version": version}),
        )
    };
    let watch = json!({"name": "notes.state"});
    assert_eq!(
        view_call(&shell, cx, &host, 1, "runtime.status.watch", watch.clone()),
        Ok(Value::Null)
    );
    assert_eq!(
        status_events(&host),
        [json!({"name": "notes.state", "value": null})]
    );
    assert!(
        status_forwards(&host).is_empty(),
        "no surface registered the status"
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.native.call",
            native(
                "registered",
                json!({"kind": "status", "name": "notes.state"})
            )
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        status_forwards(&host),
        [
            json!({"surface": "a1", "method": "status.watch", "params": {"name": "notes.state", "surface": "a1"}})
        ]
    );
    for (id, version, value) in [(3, 1, "kept"), (4, 1, "stale"), (5, 2, "next")] {
        assert_eq!(
            view_call(
                &shell,
                cx,
                &host,
                id,
                "runtime.native.call",
                changed(version, value)
            ),
            Ok(Value::Null)
        );
    }
    assert_eq!(
        status_events(&host)[1..],
        [
            json!({"name": "notes.state", "value": "kept"}),
            json!({"name": "notes.state", "value": "next"}),
        ]
    );
    assert!(
        sent(&host).is_empty(),
        "the values of a follow of the window stay in the window"
    );
    host.answer("exposureForward", json!({"result": null}));
    deliver(
        &shell,
        cx,
        json!({"id": 30, "method": "status.watch", "params": {"name": "notes.state"}}),
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            6,
            "runtime.native.call",
            changed(3, "last")
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        sent(&host),
        [
            (
                "exposureReply".to_string(),
                json!({"id": 30, "result": null})
            ),
            (
                "exposureChanged".to_string(),
                json!({"name": "notes.state", "surface": "a1", "value": "last"})
            ),
        ]
    );
    assert_eq!(
        status_events(&host).last(),
        Some(&json!({"name": "notes.state", "value": "last"}))
    );
    deliver(
        &shell,
        cx,
        json!({"id": 31, "method": "status.unwatch", "params": {"name": "notes.state"}}),
    );
    assert_eq!(
        sent(&host)[2],
        (
            "exposureReply".to_string(),
            json!({"id": 31, "result": null})
        )
    );
    assert_eq!(
        status_forwards(&host).len(),
        2,
        "the watch of the client goes to the view, and its unwatch does not"
    );
    assert_eq!(
        view_call(&shell, cx, &host, 7, "runtime.status.unwatch", watch),
        Ok(Value::Null)
    );
    assert_eq!(
        status_forwards(&host)[2],
        json!({"surface": "a1", "method": "status.unwatch", "params": {"name": "notes.state", "surface": "a1"}})
    );
}

/// A view of a plugin follows a status that a plugin of its `dependencies` declares in `exposes.status`, null while no surface of
/// that plugin registers it, and a watch of a status that the dependency does not declare or that names a surface of another plugin
/// is refused; a status of a plugin that is no dependency is refused
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_view_follows_a_declared_status_of_a_dependency() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "dependencies": {"@example/board": "^1.0.0"},
        "exposes": {"status": [{"name": "notes.state"}]}});
    let board = json!({"id": "board", "name": "Board",
        "exposes": {"status": [{"name": "board.state"}, {"name": "board.size"}]}});
    let lone =
        json!({"id": "lone", "name": "Lone", "exposes": {"status": [{"name": "lone.state"}]}});
    let mut model =
        Model::declared("main", &environment, &[notes, board, lone]).expect("the declared model");
    model.packages = [
        ("notes", "@example/notes"),
        ("board", "@example/board"),
        ("lone", "@example/lone"),
    ]
    .into_iter()
    .map(|(id, package)| (id.to_string(), package.to_string()))
    .collect();
    model.projects = vec![project("p", true)];
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.status.watch",
            json!({"name": "board.state"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        status_events(&host),
        [json!({"name": "board.state", "value": null})]
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "runtime.status.watch",
            json!({"name": "board.other"})
        ),
        Err("view call runtime.status.watch board.other is not a declared status".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "runtime.status.watch",
            json!({"name": "board.size", "surface": "a1"})
        ),
        Err("view call runtime.status.watch surface a1 is not a surface of board".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            4,
            "runtime.status.watch",
            json!({"name": "lone.state"})
        ),
        Err(
            "view call runtime.status.watch lone.state is neither a core status nor a status of notes or of its dependencies"
                .to_string()
        )
    );
}

/// The host sends the files dropped on a window as the event `files-dropped` with the JSON text of `{urls, x, y}`, the point in
/// window points. The window runs the `surface.drop` command of the plugin of the view under the point on that view with `{urls}`,
/// through `exposureForward` without an origin, and `core.drop` reports the last drop as `{urls, x, y, surface, command, error}`; a
/// text that is no such object, a point under no view and a plugin without a drop command set `error`, run nothing and show the
/// error at `drop` ([input over native views](../../../docs/spec/native-surfaces.md#input-over-native-views)). The page-wire case
/// `file-drop-records` states the same errors for the page.
#[test]
fn a_file_drop_runs_the_drop_command_of_the_view_under_the_point() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}, "drop": "notes.take"},
        "exposes": {"commands": [{"name": "notes.take", "params": {}}]}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let mut shown = project("p", true);
    for card in shown.record["spaces"][0]["layout"]["state"]["root"]["kids"]
        .as_array_mut()
        .expect("the cards")
    {
        for tab in card["node"]["data"]["tabs"]
            .as_array_mut()
            .expect("the tabs")
        {
            tab["origin"] = json!({"directory": null});
        }
    }
    model.projects = vec![shown];
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open_on(&mut app, model, &host);
    press(&binder, cx, "core.home.open", 0);
    cx.run_until_parked();
    // The view answers each command that the window runs on it.
    host.answer("exposureForward", json!({"result": null}));
    deliver(
        &shell,
        cx,
        json!({"id": 1, "method": "status.get", "params": {"name": "core.surfaces"}}),
    );
    let (_, surfaces) = sent(&host).pop().expect("the reply of core.surfaces");
    let applied = surfaces["result"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["surface"] == "a1"))
        .map(|entry| entry["applied"].clone())
        .expect("the applied frame of a1");
    let (x, y) = (
        applied["x"].as_f64().expect("x") + 5.,
        applied["y"].as_f64().expect("y") + 5.,
    );
    let drop = |shell: &Entity<Shell>, cx: &mut VisualTestContext, text: &str| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.files_dropped(&json!(text), cx)));
        redraw(cx);
    };
    let last = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        let changed: Changed = Rc::new(|_, _| {});
        cx.update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.drop"}), &changed)
            })
        })
        .expect("the status core.drop")
    };
    let urls = json!(["file:///home/a.txt"]);
    drop(
        &shell,
        cx,
        &json!({"urls": urls, "x": x, "y": y}).to_string(),
    );
    assert_eq!(
        last(&shell, cx),
        json!({"urls": urls, "x": x, "y": y, "surface": "a1", "command": "notes.take", "error": null})
    );
    let forwards: Vec<Value> = host
        .made()
        .into_iter()
        .filter(|(name, argument)| name == "exposureForward" && argument["method"] == "command.run")
        .map(|(_, argument)| argument)
        .collect();
    assert_eq!(
        forwards,
        [json!({"surface": "a1", "method": "command.run",
                "params": {"name": "notes.take", "params": {"urls": urls}, "caller": {"kind": "core"}}})]
    );
    for (text, record) in [
        (
            "not json".to_string(),
            json!({"urls": null, "x": null, "y": null, "surface": null, "command": null,
                   "error": "the application sent an invalid file drop"}),
        ),
        (
            r#"{"urls":[],"x":1,"y":2}"#.to_string(),
            json!({"urls": [], "x": 1.0, "y": 2.0, "surface": null, "command": null,
                   "error": "the application sent an invalid file drop"}),
        ),
        (
            json!({"urls": urls, "x": -50, "y": -50}).to_string(),
            json!({"urls": urls, "x": -50.0, "y": -50.0, "surface": null, "command": null,
                   "error": "no surface is under the drop point"}),
        ),
    ] {
        drop(&shell, cx, &text);
        assert_eq!(last(&shell, cx), record, "{text}");
    }
    let shown: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .filter(|failure| failure.place == "drop")
            .map(|failure| failure.text.clone())
            .collect()
    });
    assert_eq!(
        shown,
        [
            "the application sent an invalid file drop",
            "the application sent an invalid file drop",
            "no surface is under the drop point",
        ]
    );
    assert_eq!(
        host.made()
            .into_iter()
            .filter(|(name, _)| name == "exposureForward")
            .count(),
        1,
        "a refused drop runs nothing"
    );
    // A refusal of the drop command by the view sets the error of the drop and shows it.
    host.answer(
        "exposureForward",
        json!({"error": {"code": FAILED, "message": "notes.take: the disk is full"}}),
    );
    drop(
        &shell,
        cx,
        &json!({"urls": urls, "x": x, "y": y}).to_string(),
    );
    assert_eq!(
        last(&shell, cx),
        json!({"urls": urls, "x": x, "y": y, "surface": "a1", "command": "notes.take",
               "error": "notes.take: the disk is full"})
    );
}

/// Each view call of the shared case of the data files (`docs/spec/cases/page-wire/view-calls-data-file.json`) reaches the host as
/// its host call with the request of the case and the surface of the view, and the view gets the answer of the host, or the refusal
/// of the workbench before any host call, as the page and the mygo workbench answer it
/// ([data files](../../../docs/spec/native-surfaces.md#data-files)).
#[test]
fn each_shared_data_file_call_reaches_the_host() {
    replay_data_file_case("view-calls-data-file", false, 6);
}

/// A view of a plugin that declares surface.unload reaches the tab files of its surface with tab true, as the page does.
#[test]
fn each_shared_tab_file_call_reaches_the_host() {
    replay_data_file_case("view-calls-data-file-tab", true, 4);
}

/// A view of a plugin that declares no surface.unload keeps no tab files, as the page refuses them.
#[test]
fn a_shared_tab_file_call_of_a_plugin_without_tab_state_is_refused() {
    replay_data_file_case("view-calls-data-file-tab-refused", false, 2);
}

/// replay_data_file_case replays the view calls of the shared case name, of which there are count, on the view a1 of the plugin notes,
/// which declares surface.unload when unload is true.
fn replay_data_file_case(name: &str, unload: bool, count: usize) {
    let path = format!(
        "{}/../../docs/spec/cases/page-wire/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let shared: Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    let steps = shared["steps"].as_array().expect("the steps of the case");
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window_of(&mut app, &host, unload);
    let mut replayed = 0;
    let mut index = 0;
    while index < steps.len() {
        let notice = &steps[index]["notice"];
        index += 1;
        if notice["event"] != "view-call" {
            continue;
        }
        let case_surface = notice["payload"]["surface"].clone();
        let case_plugin = notice["payload"]["plugin"].as_str().expect("the plugin");
        let id = notice["payload"]["id"].clone();
        let command = notice["payload"]["command"].as_str().expect("the command");
        // The host calls of the view call, each with its answer, up to the reply of the view.
        let mut wanted = Vec::new();
        let reply = loop {
            let call = &steps[index]["call"];
            index += 1;
            if call["name"] == "viewReply" {
                index += 1;
                break call["payload"].clone();
            }
            let answer = steps[index]["reply"].clone();
            index += 1;
            let mut request = call["payload"].clone();
            if request["surface"] == case_surface {
                request["surface"] = json!("a1");
            }
            wanted.push((
                call["name"].as_str().expect("the name").to_string(),
                request,
                answer,
            ));
        };
        for (name, _, answer) in &wanted {
            host.refused.lock().expect("the refusals").remove(name);
            match answer["error"].as_str() {
                Some(error) => host.refuse(name, error),
                None => host.answer(name, answer["result"].clone()),
            }
        }
        let before = host.made().len();
        let call = json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": id,
            "command": command, "params": notice["payload"]["params"]});
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
        redraw(cx);
        cx.run_until_parked();
        redraw(cx);
        let made: Vec<(String, Value)> = host.made().into_iter().skip(before).collect();
        let calls: Vec<(String, Value)> = made
            .iter()
            .filter(|(name, _)| name.starts_with("dataFile"))
            .map(|(name, argument)| (name.clone(), argument.clone()))
            .collect();
        let wanted_calls: Vec<(String, Value)> = wanted
            .iter()
            .map(|(name, request, _)| (name.clone(), request.clone()))
            .collect();
        assert_eq!(
            calls, wanted_calls,
            "the host calls of the view call {id} {command}"
        );
        let replies: Vec<&Value> = made
            .iter()
            .filter(|(name, argument)| name == "viewReply" && argument["id"] == id)
            .map(|(_, argument)| argument)
            .collect();
        assert_eq!(
            replies.len(),
            1,
            "the replies of the view call {id} {command}: {made:?}"
        );
        let got = replies[0];
        assert_eq!(got["surface"], json!("a1"), "{got}");
        match reply.get("error") {
            Some(error) => assert_eq!(
                (&got["error"]["code"], &got["error"]["message"]),
                (
                    &error["code"],
                    &json!(
                        error["message"]
                            .as_str()
                            .expect("a message")
                            .replace(&format!("plugin {case_plugin} "), "plugin notes ")
                    )
                ),
                "the reply of the view call {id} {command}"
            ),
            None => {
                assert_eq!(
                    got.get("error"),
                    None,
                    "the reply of the view call {id} {command}"
                );
                assert_eq!(
                    got["result"], reply["result"],
                    "the reply of the view call {id} {command}"
                );
            }
        }
        replayed += 1;
    }
    assert_eq!(replayed, count, "the view calls of the case {name}");
}

/// The tab files of a surface live as long as its tab state ([data files](../../../docs/spec/native-surfaces.md#data-files),
/// [persistence](../../../docs/spec/projects.md#persistence)): the start removes the folders of the surfaces that no layout keeps, and the
/// close of a tab removes the folders of the tab and of its tab overlays after the layout write, as the page does.
#[test]
fn the_start_and_the_close_of_a_tab_remove_its_tab_files() {
    let host = Host::default();
    host.answer(
        "tabFiles",
        json!([
            "a1",
            "a2",
            "overlay/a1/lens.gui",
            "overlay/tab-gone/lens.gui",
            "tab-gone"
        ]),
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let removed = |host: &Host| {
        let mut removed: Vec<Value> = host
            .made()
            .into_iter()
            .filter(|(name, argument)| name == "workspace" && argument["kind"] == "tabFilesRemove")
            .map(|(_, argument)| argument["tab"].clone())
            .collect();
        removed.sort_by_key(|tab| tab.to_string());
        removed
    };
    assert_eq!(
        removed(&host),
        [json!("overlay/tab-gone/lens.gui"), json!("tab-gone")],
        "the start removes the folders of the surfaces in no layout"
    );
    host.answer("tabFiles", json!(["a1", "a2", "overlay/a1/lens.gui"]));
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.close", &json!({"tab": "a1"}), cx)
        })
    });
    assert!(closed.is_ok(), "core.tab.close: {closed:?}");
    redraw(cx);
    cx.run_until_parked();
    assert_eq!(
        removed(&host),
        [
            json!("a1"),
            json!("overlay/a1/lens.gui"),
            json!("overlay/tab-gone/lens.gui"),
            json!("tab-gone")
        ],
        "the close of a1 removes its folder and the folder of its tab overlay"
    );
}

/// The entry of a tab in the tab state store lives as long as its tab ([persistence](../../../docs/spec/projects.md#persistence),
/// [overlay state](../../../docs/spec/plugins.md#overlay-state)): the start removes the entries that the layouts do not keep, and the
/// close of a tab removes the entries of the tab and of its tab overlays after the layout write, as the page and mygo do (F2049).
#[test]
fn the_start_and_the_close_of_a_tab_remove_its_tab_state() {
    let host = Host::default();
    host.answer(
        "tabState",
        json!({"format": 1, "tabs": {
            "a1": {"kept": true},
            "overlay/a1/lens.gui": {"label": "GUI"},
            "a2": {"kept": true},
            "tab-gone": {"kept": true},
            "overlay/tab-gone/lens.gui": {"label": "GUI"},
        }}),
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    let removed = |host: &Host| {
        let mut removed: Vec<Value> = puts(host)
            .into_iter()
            .filter(|put| put["entry"].is_null())
            .map(|put| put["tab"].clone())
            .collect();
        removed.sort_by_key(|tab| tab.to_string());
        removed
    };
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(
        removed(&host),
        [json!("overlay/tab-gone/lens.gui"), json!("tab-gone")],
        "the start removes the entries of the surfaces in no layout"
    );
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.close", &json!({"tab": "a1"}), cx)
        })
    });
    assert!(closed.is_ok(), "core.tab.close: {closed:?}");
    redraw(cx);
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(
        removed(&host),
        [
            json!("a1"),
            json!("overlay/a1/lens.gui"),
            json!("overlay/tab-gone/lens.gui"),
            json!("tab-gone")
        ],
        "the close of a1 removes its entry and the entry of its tab overlay"
    );
}

/// A tab view does not register an element of the layer head through `registered`: core registers it for the view with
/// `core.exposure.register`, under the surface of the view, and refuses any other core element
/// ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
#[test]
fn core_registers_the_layer_head_elements_of_a_tab_view() {
    let host = Host::default();
    let mut app = TestAppContext::single();
    let (shell, cx) = data_window(&mut app, &host);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            1,
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "element", "name": "core.layer.chip"}})
        ),
        Err("core element core.layer.chip must be registered by core".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            2,
            "core.exposure.register",
            json!({"kind": "element", "name": "core.layer.chip"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &host,
            3,
            "core.exposure.register",
            json!({"kind": "element", "name": "core.card"})
        ),
        Err("invalid params for core.exposure.register".to_string())
    );
    deliver(
        &shell,
        cx,
        json!({"id": 1, "method": "status.get", "params": {"name": "core.surfaces"}}),
    );
    let (_, reply) = sent(&host).pop().expect("the reply of core.surfaces");
    let a1 = reply["result"]
        .as_array()
        .expect("the surfaces")
        .iter()
        .find(|entry| entry["surface"] == "a1")
        .cloned()
        .expect("the surface a1");
    assert_eq!(a1["exposes"], json!(["element core.layer.chip"]), "{reply}");
}
