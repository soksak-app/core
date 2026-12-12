//! The tab sessions of the gpuikit workbench, `tab-sessions/<tab>.json` ([memory saver](../../../docs/spec/plugins.md#memory-saver),
//! [persistence](../../../docs/spec/projects.md#persistence)): a navigation commit of a document region writes the session history of
//! its tab within one second, an unload and the close of the window read the `interactionState` of each region before the regions
//! close, a document region of a restored tab attaches once with the session that the file stores, and a region that refuses its
//! session ends the restore with `workbench.tab.restore.failed` and attaches again without it.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    shell::{Model, Project, Shell},
};

/// STORED is the session that the file of a tab stores for its region page, and READ the `interactionState` that the host reads
/// from a region.
const STORED: &str = "c3RhdGU=";
const READ: &str = "c2Vzc2lvbg==";

/// model returns the model of a window that loaded keeper, whose surface declares `surface.unload`, and shows the project p, whose
/// space s1 holds the card a with the keeper tabs a1, active, and a2. The tab state store is open and empty.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "keeper", "title": "Keeper"}]},
    }}});
    let manifests = [json!({
        "id": "keeper", "name": "Keeper", "mark": "K", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html", "regions": [{"name": "page", "kind": "document"}]},
            "unload": {"format": 1, "maxBytes": 4096}},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str| json!({"id": id, "plugin": "keeper", "title": id, "origin": {"directory": null}});
    let card = json!({"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1"), tab("a2")]}});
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

/// Host is what the host of a test window received: the name and the argument of each host call in their order. The session file of
/// a2 stores [STORED] for its region page, the file of another tab holds the regions of its last put, every file is refused while
/// unreadable is set, each
/// `documentInteractionState` reads [READ], a put answers the size 42, and an attach with an interactionState is refused while
/// refuse is set.
#[derive(Default)]
struct Host {
    calls: Mutex<Vec<(String, Value)>>,
    refuse: AtomicBool,
    files: Mutex<BTreeMap<String, Value>>,
    unreadable: AtomicBool,
}

impl Host {
    /// answer answers the host call name with argument.
    fn answer(&self, name: &str, argument: &Value) -> Result<Value, String> {
        self.calls
            .lock()
            .expect("the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            _ if roles::is_read(name, argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "workspace"
                if argument["kind"] == "tabSession" && self.unreadable.load(Ordering::SeqCst) =>
            {
                Err("the file is unreadable".to_string())
            }
            "workspace" if argument["kind"] == "tabSession" => Ok(match argument["tab"].as_str() {
                Some("a2") => json!({"format": 1, "regions": {"page": {"session": STORED}}}),
                // default: a tab without a put has no file.
                Some(tab) => self.files.lock().expect("the files").get(tab).map_or(
                    Value::Null,
                    |regions| json!({"format": 1, "regions": regions}),
                ),
                None => Value::Null,
            }),
            "workspace" if argument["kind"] == "tabSessionPut" => {
                if let Some(tab) = argument["tab"].as_str() {
                    self.files
                        .lock()
                        .expect("the files")
                        .insert(tab.to_string(), argument["regions"].clone());
                }
                Ok(json!(42))
            }
            "documentInteractionState" => Ok(json!(READ)),
            "documentAttach"
                if argument.get("interactionState").is_some()
                    && self.refuse.load(Ordering::SeqCst) =>
            {
                Err("the history is refused".to_string())
            }
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    }

    /// taken takes the argument of each host call name since the last take of any call.
    fn taken(&self, name: &str) -> Vec<Value> {
        std::mem::take(&mut *self.calls.lock().expect("the calls"))
            .into_iter()
            .filter(|(called, _)| called == name)
            .map(|(_, argument)| argument)
            .collect()
    }

    /// names returns the names of the host calls since the last take, in their order.
    fn names(&self) -> Vec<String> {
        self.calls
            .lock()
            .expect("the calls")
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// position returns the index of the first host call since the last take that is name, or the workspace operation name, in the
    /// order of the calls.
    fn position(&self, name: &str) -> Option<usize> {
        self.calls
            .lock()
            .expect("the calls")
            .iter()
            .position(|(called, argument)| {
                called == name || (called == "workspace" && argument["kind"] == name)
            })
    }

    /// puts takes the argument of each `tabSessionPut` since the last take of any call.
    fn puts(&self) -> Vec<Value> {
        self.taken("workspace")
            .into_iter()
            .filter(|argument| argument["kind"] == "tabSessionPut")
            .collect()
    }

    /// records returns the fields of each logged record `workbench.record.error`.
    fn records(&self) -> Vec<Value> {
        self.calls
            .lock()
            .expect("the calls")
            .iter()
            .filter(|(name, _)| name == "log")
            .flat_map(|(_, argument)| {
                argument["events"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
            })
            .filter(|event| event["event"] == "workbench.record.error")
            .map(|event| event["fields"].clone())
            .collect()
    }

    /// events returns the name and the fields of each logged event of the tab sessions and the memory saver.
    fn events(&self) -> Vec<(String, Value)> {
        self.calls
            .lock()
            .expect("the calls")
            .iter()
            .filter(|(name, _)| name == "log")
            .flat_map(|(_, argument)| {
                argument["events"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
            })
            .filter_map(|event| {
                let name = event["event"].as_str()?.to_string();
                name.starts_with("workbench.tab.")
                    .then(|| (name, event["fields"].clone()))
            })
            .collect()
    }
}

/// Window is a window of the tests: its shell and its host.
struct Window<'a> {
    shell: Entity<Shell>,
    host: Arc<Host>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 800 whose shell shows the model of the tests, and draws a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    app.update(gpui_kit::init);
    let host = Arc::new(Host::default());
    let (shell, cx) = app.add_window_view({
        let host = host.clone();
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| host.answer(name, &argument));
            Shell::new(Rc::new(Binder::default()), model(), calls, window, cx)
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
    /// update runs change on the shell and draws the next frame.
    fn update(&mut self, change: impl FnOnce(&mut Shell, &mut gpui_kit::Context<Shell>)) {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| shell.update(cx, change));
        redraw(self.cx);
    }

    /// select selects the tab tab of the shown project.
    fn select(&mut self, tab: &str) {
        let params = json!({"tab": tab});
        self.update(|shell, cx| shell.perform("core.tab.select", &params, cx));
    }

    /// attach attaches the document region page of the view of the tab tab with the view call `document.attach` of the id id and
    /// returns the result of its reply.
    fn attach(&mut self, tab: &str, id: u64) -> Value {
        let call = json!({"surface": tab, "plugin": "keeper", "generation": 1, "id": id, "command": "document.attach", "params": {"name": "page"}});
        self.update(|shell, cx| shell.view_call(&call, cx));
        let calls = self.host.calls.lock().expect("the calls");
        let reply = calls
            .iter()
            .rev()
            .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
            .map(|(_, argument)| argument.clone())
            .unwrap_or_else(|| panic!("no reply to the attach {id}"));
        reply["result"].clone()
    }

    /// navigated sends the document state of the region page of the tab tab whose history holds the addresses urls at index.
    fn navigated(&mut self, tab: &str, urls: &[&str], index: usize) {
        let entries: Vec<Value> = urls
            .iter()
            .map(|url| json!({"url": url, "title": url}))
            .collect();
        let state = json!({"surface": tab, "document": "page", "state": {"url": urls[index], "history": {"entries": entries, "index": index}}});
        self.update(|shell, cx| shell.region_event("document-state", &state, cx));
    }

    /// later moves the clock of the window by one second and runs the work that it started.
    fn later(&mut self) {
        self.cx.executor().advance_clock(Duration::from_secs(1));
        redraw(self.cx);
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

/// The first show of a tab after a restart attaches its document region once with the session that the file of the tab stores and
/// answers `{history: true}`; a later attach of the region attaches without it and answers `{history: false}`.
#[gpui_kit::test]
fn a_restored_region_attaches_once_with_its_stored_session(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.host.taken("");
    assert_eq!(window.attach("a2", 1), json!({"history": true}));
    assert_eq!(window.attach("a2", 2), json!({"history": false}));
    assert_eq!(
        window.host.taken("documentAttach"),
        [
            json!({"surface": "a2", "document": "page", "interactionState": STORED}),
            json!({"surface": "a2", "document": "page"}),
        ]
    );
}

/// A region that refuses its stored session ends the restore with `workbench.tab.restore.failed` through the error display and
/// attaches again without the session, so the tab keeps its document and loses only its history.
#[gpui_kit::test]
fn a_refused_session_attaches_the_region_again_without_it(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.host.refuse.store(true, Ordering::SeqCst);
    window.host.taken("");
    assert_eq!(window.attach("a2", 1), json!({"history": false}));
    let events = window.host.events();
    assert_eq!(
        window.host.taken("documentAttach"),
        [
            json!({"surface": "a2", "document": "page", "interactionState": STORED}),
            json!({"surface": "a2", "document": "page"}),
        ]
    );
    assert!(
        events.contains(&(
            "workbench.tab.restore.failed".to_string(),
            json!({"tab": "a2", "plugin": "keeper", "reason": "document region page: the history is refused"})
        )),
        "{events:?}"
    );
    assert!(
        window.failures().contains(&(
            "memory saver".to_string(),
            "tab a2: restore failed: document region page: the history is refused".to_string()
        )),
        "{:?}",
        window.failures()
    );
}

/// A navigation commit, a changed index or address list in the document state of a region, writes the session of its tab within
/// one second from the `interactionState` of each region; a state whose history did not change writes nothing.
#[gpui_kit::test]
fn a_navigation_commit_writes_the_session_of_its_tab(app: &mut TestAppContext) {
    let mut window = open(app);
    window.attach("a1", 1);
    window.navigated("a1", &["https://a.test/"], 0);
    window.host.taken("");
    window.navigated("a1", &["https://a.test/", "https://b.test/"], 1);
    assert_eq!(
        window
            .host
            .names()
            .iter()
            .filter(|name| *name == "documentInteractionState")
            .count(),
        0
    );
    window.later();
    let events = window.host.events();
    let names = window.host.names();
    let reads = names
        .iter()
        .filter(|name| *name == "documentInteractionState")
        .count();
    assert_eq!(
        window.host.puts(),
        [json!({"kind": "tabSessionPut", "tab": "a1", "regions": {"page": {"session": READ}}})]
    );
    assert_eq!(reads, 1);
    assert!(
        events.contains(&(
            "workbench.tab.session.stored".to_string(),
            json!({"tab": "a1", "bytes": 42})
        )),
        "{events:?}"
    );
    window.navigated("a1", &["https://a.test/", "https://b.test/"], 1);
    window.later();
    assert_eq!(window.host.puts(), Vec::<Value>::new());
}

/// An unload writes the session of the tab from the `interactionState` of each region before the placement that leaves its surface
/// out, so the host closes the regions after their history is stored.
#[gpui_kit::test]
fn an_unload_writes_the_session_before_the_regions_close(app: &mut TestAppContext) {
    let mut window = open(app);
    window.attach("a1", 1);
    window.select("a2");
    window.host.taken("");
    window.update(|shell, cx| {
        shell
            .unload_tab("a1", "command", cx)
            .expect("the unload begins")
    });
    let (put, placed) = (
        window.host.position("tabSessionPut"),
        window.host.position("syncSurfaces"),
    );
    assert!(
        put.is_some() && placed.is_some() && put < placed,
        "the session is stored before the placement: {:?}",
        window.host.names()
    );
    assert_eq!(
        window.host.taken("documentInteractionState"),
        [json!({"surface": "a1", "document": "page"})]
    );
}

/// The close of the window writes the session of each tab with document regions before it answers `windowClose`.
#[gpui_kit::test]
fn a_close_writes_the_sessions_before_the_window_closes(app: &mut TestAppContext) {
    let mut window = open(app);
    window.attach("a1", 1);
    window.host.taken("");
    window.update(|shell, cx| shell.close_request(cx));
    let (put, closed) = (
        window.host.position("tabSessionPut"),
        window.host.position("windowClose"),
    );
    assert!(
        put.is_some() && closed.is_some() && put < closed,
        "the session is stored before the close: {:?}",
        window.host.names()
    );
}

/// The restore of an unloaded tab whose file stores a session reads the file when the restore begins, and the end of its mount emits
/// `workbench.tab.restored` with `history: true`; the first attach of its region then takes that session once.
#[gpui_kit::test]
fn a_restore_with_a_stored_session_reports_its_history(app: &mut TestAppContext) {
    let mut window = open(app);
    window.attach("a1", 1);
    window.select("a2");
    window.update(|shell, cx| {
        shell
            .unload_tab("a1", "command", cx)
            .expect("the unload begins")
    });
    window.host.taken("");
    window.select("a1");
    let events = window.host.events();
    assert!(
        events.contains(&(
            "workbench.tab.restored".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "history": true})
        )),
        "{events:?}"
    );
    assert_eq!(window.attach("a1", 2), json!({"history": true}));
    assert_eq!(
        window.host.taken("documentAttach"),
        [json!({"surface": "a1", "document": "page", "interactionState": READ})]
    );
}

/// The restore of an unloaded tab whose file stores nothing emits `workbench.tab.restored` with `history: false`.
#[gpui_kit::test]
fn a_restore_without_a_stored_session_reports_no_history(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.update(|shell, cx| {
        shell
            .unload_tab("a1", "command", cx)
            .expect("the unload begins")
    });
    window.host.taken("");
    window.select("a1");
    let events = window.host.events();
    assert!(
        events.contains(&(
            "workbench.tab.restored".to_string(),
            json!({"tab": "a1", "plugin": "keeper", "history": false})
        )),
        "{events:?}"
    );
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
}

/// A read of the file of a tab that fails is written to the log and not shown, as the page and mygo report it, and the region
/// attaches without a session.
#[gpui_kit::test]
fn an_unreadable_file_is_logged_and_attaches_without_a_session(app: &mut TestAppContext) {
    let mut window = open(app);
    window.select("a2");
    window.host.unreadable.store(true, Ordering::SeqCst);
    window.host.taken("");
    assert_eq!(window.attach("a2", 1), json!({"history": false}));
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    assert_eq!(
        window.host.records(),
        [
            json!({"where": "memory saver", "text": "tab a2: session read failed: the file is unreadable"})
        ]
    );
    assert_eq!(
        window.host.taken("documentAttach"),
        [json!({"surface": "a2", "document": "page"})]
    );
}
