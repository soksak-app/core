//! The commands of the settings tab that keep its state and the status `core.settings-tab`: `core.settings-tab.search` keeps the
//! installed-plugin search, `core.settings-tab.browse` keeps the state of Browse and opens it, a change that the tab makes shows the
//! undo toast for 5 seconds, `core.settings-tab.undo` restores the old value through the command of the change, and the status
//! reports the state of the tab ([saving and undo](../../../docs/spec/settings.md#saving-and-undo),
//! [browse](../../../docs/spec/settings.md#browse), [status](../../../docs/spec/settings.md#status)).

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use jiff::{SignedDuration, ZonedDateTime};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    commands::ModelCommand,
    host_calls::Calls,
    notices::Clock,
    settings_tab_state::BROWSE_PAGE,
    shell::{Model, Project, Shell},
};

/// NOW is the time of the window of the tests.
const NOW: &str = "2026-12-09T10:00:00+09:00[+09:00]";

/// PASSED is the milliseconds that a test lets pass since [NOW]; only the test of the time of the toast changes it.
static PASSED: AtomicI64 = AtomicI64::new(0);

/// now returns [NOW] and the time that passed since.
fn now() -> ZonedDateTime {
    let start: ZonedDateTime = NOW.parse().expect("the time of the tests");
    start
        .checked_add(SignedDuration::from_millis(PASSED.load(Ordering::SeqCst)))
        .expect("the time of the test")
}

/// model returns the model of a window at the time of [now] that shows the project p without overrides, whose settings tab is open
/// in front.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[]).expect("the declared model");
    model.clock = Clock(now);
    let card = json!({"card": "a", "data": {"activeId": null, "tabs": []}});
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
        .run(ModelCommand::SettingsOpen, &json!({}))
        .expect("the settings tab opens");
    model
}

/// change applies the change of `core.settings.change` with params to model, as the window applies it after the host stored it.
fn change(model: &mut Model, params: Value) {
    let change = model.setting_change(&params).expect("the change");
    model.apply_setting(change).expect("the applied change");
}

/// `core.settings-tab.search` keeps the text of the installed-plugin search and refuses a query that is no text.
#[test]
fn the_search_keeps_the_query() {
    let mut model = model();
    model
        .run(ModelCommand::SettingsTabSearch, &json!({"query": "note"}))
        .expect("the search");
    assert_eq!(model.settings.query, "note");
    assert_eq!(
        model.run(ModelCommand::SettingsTabSearch, &json!({"query": 1})),
        Err("query must be a string".to_string())
    );
    assert_eq!(model.settings.query, "note");
}

/// `core.settings-tab.browse` sets each member it names, shows the first 30 rows again, adds 30 rows for `more`, opens Browse with no
/// plugin page and no menu search, and refuses a member of another form with the text of the page.
#[test]
fn the_browse_keeps_its_state_and_opens_browse() {
    let mut model = model();
    model
        .run(ModelCommand::SettingsTabFind, &json!({"query": "x"}))
        .expect("the find");
    model
        .run(ModelCommand::SettingsTabBrowse, &json!({"more": true}))
        .expect("more rows");
    assert_eq!(model.settings.browse.limit, 2 * BROWSE_PAGE);
    assert_eq!(model.settings.page, "browse");
    assert_eq!(model.settings.plugin, None);
    assert_eq!(model.settings.find, "");
    model
        .run(
            ModelCommand::SettingsTabBrowse,
            &json!({"query": "git", "hideInstalled": true, "maker": "official", "category": "web", "sort": "name"}),
        )
        .expect("the browse");
    let browse = &model.settings.browse;
    assert_eq!(
        (
            browse.query.as_str(),
            browse.hide_installed,
            browse.maker.as_str(),
            browse.category.as_str(),
            browse.sort.as_str(),
            browse.limit
        ),
        ("git", true, "official", "web", "name", BROWSE_PAGE)
    );
    for (params, error) in [
        (json!({"query": 1}), "query must be a string"),
        (
            json!({"hideInstalled": "yes"}),
            "hideInstalled must be a boolean",
        ),
        (
            json!({"maker": "acme"}),
            "maker must be one of all, official, community",
        ),
        (
            json!({"category": "games"}),
            "category must be one of all, agent, terminal, edit, web, git, lang, data, side, theme, tool",
        ),
        (
            json!({"sort": "stars"}),
            "sort must be one of installs, updated, name",
        ),
        (json!({"more": false}), "more must be true"),
    ] {
        assert_eq!(
            model.run(ModelCommand::SettingsTabBrowse, &params),
            Err(error.to_string()),
            "{params}"
        );
    }
    assert_eq!(
        model.settings.browse.query, "git",
        "a refused browse changes nothing"
    );
}

/// A change of one setting that the tab makes in front shows the toast `<label>: <old> → <new>` with the labels of the choices, and
/// its undo writes the old value to the scope of the tab without a toast of its own; a change while the tab is not in front shows
/// none.
#[test]
fn a_change_in_front_shows_the_undo_toast() {
    let mut model = model();
    change(
        &mut model,
        json!({"key": "toastStyle", "value": "line", "scope": "common"}),
    );
    let undo = model
        .settings
        .undo
        .clone()
        .expect("the toast of the change");
    assert_eq!(
        (undo.key.as_str(), undo.label.as_str(), undo.text.as_str()),
        ("toastStyle", "토스트 모양", "토스트 모양: 카드 → 한 줄")
    );
    assert_eq!((undo.old, undo.new), (json!("card"), json!("line")));
    assert_eq!(undo.command, "core.settings.change");
    assert_eq!(
        undo.params,
        json!({"key": "toastStyle", "value": "card", "scope": "common"})
    );

    model.settings.front = false;
    model.settings.undo = None;
    change(
        &mut model,
        json!({"key": "toastStyle", "value": "deck", "scope": "common"}),
    );
    assert_eq!(
        model.settings.undo, None,
        "a change outside the tab shows no toast"
    );
}

/// A side switch names its side, and in the project scope the undo of a value that the project did not override removes it.
#[test]
fn the_undo_of_a_new_project_value_resets_it() {
    let mut model = model();
    model
        .run(ModelCommand::SettingsTabScope, &json!({"scope": "project"}))
        .expect("the project scope");
    change(
        &mut model,
        json!({"key": "left", "value": false, "scope": "project"}),
    );
    let undo = model
        .settings
        .undo
        .clone()
        .expect("the toast of the change");
    assert_eq!(
        (undo.label.as_str(), undo.text.as_str()),
        ("왼쪽 사이드바 보이기", "왼쪽 사이드바 보이기: 켬 → 끔")
    );
    assert_eq!(undo.command, "core.settings.reset");
    assert_eq!(undo.params, json!({"keys": ["left"], "scope": "project"}));
}

/// The toast leaves the tab when 5 seconds passed, and the window runs its timer until then.
#[test]
fn the_toast_ends_after_five_seconds() {
    let mut model = model();
    change(
        &mut model,
        json!({"key": "toastStyle", "value": "line", "scope": "common"}),
    );
    assert_eq!(model.next_timer_end(), Some(5000));
    PASSED.store(4999, Ordering::SeqCst);
    assert!(!model.end_timers());
    assert!(model.settings.undo.is_some());
    PASSED.store(5000, Ordering::SeqCst);
    assert!(model.end_timers());
    assert_eq!(model.settings.undo, None);
    assert_eq!(model.next_timer_end(), None);
    PASSED.store(0, Ordering::SeqCst);
}

/// Window is a window of the tests: its shell, its binder, the writes `workspace` that its host received and the replies of its
/// exposure requests.
struct Window<'a> {
    shell: Entity<Shell>,
    binder: Rc<Binder>,
    writes: Arc<Mutex<Vec<Value>>>,
    replies: Arc<Mutex<Vec<Value>>>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 900 that shows the settings tab of model in front on the page whose title is at workbench.json:1877.
fn open(app: &mut TestAppContext) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let writes = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = {
        let (writes, replies) = (writes.clone(), replies.clone());
        Arc::new(move |name, argument| match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "workspace" if argument["kind"] == "settings" => {
                writes.lock().expect("the writes").push(argument);
                Ok(Value::Null)
            }
            "exposureReply" => {
                let text = argument.as_str().ok_or("the reply is no text")?;
                let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
                replies.lock().expect("the replies").push(reply);
                Ok(Value::Null)
            }
            _ => Ok(Value::Null),
        })
    };
    let mut model = model();
    model
        .run(ModelCommand::SettingsTabNav, &json!({"page": "behavior"}))
        .expect("the page 동작");
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    redraw(cx);
    Window {
        shell,
        binder,
        writes,
        replies,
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
    /// send sends the exposure request method id with params from core, runs the window until it rests and returns the result or the
    /// code and the message of the error of its reply.
    fn send(&mut self, id: u64, method: &str, params: Value) -> Result<Value, (i64, String)> {
        let mut params = params;
        params["caller"] = json!({"kind": "core"});
        let request = json!({"id": id, "method": method, "params": params});
        let shell = self.shell.clone();
        self.cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
        });
        redraw(self.cx);
        redraw(self.cx);
        let reply = self
            .replies
            .lock()
            .expect("the replies")
            .iter()
            .find(|reply| reply["id"] == json!(id))
            .cloned()
            .unwrap_or_else(|| panic!("no reply to the request {id} {method}"));
        match reply.get("error") {
            Some(error) => Err((
                error["code"].as_i64().expect("a code"),
                error["message"].as_str().expect("a message").to_string(),
            )),
            None => Ok(reply["result"].clone()),
        }
    }

    /// run runs the command name with params through `command.run`.
    fn run(&mut self, id: u64, name: &str, params: Value) -> Result<Value, (i64, String)> {
        self.send(id, "command.run", json!({"name": name, "params": params}))
    }

    /// status reads the status `core.settings-tab`.
    fn status(&mut self, id: u64) -> Value {
        self.send(id, "status.get", json!({"name": "core.settings-tab"}))
            .expect("the status core.settings-tab")
    }

    /// texts returns the text of each element of the name name in the last frame.
    fn texts(&self, name: &str) -> Vec<String> {
        self.binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            // default: an element that states no text shows the empty text.
            .map(|element| element.facts.text.unwrap_or_default())
            .collect()
    }
}

/// A request refuses a search text and a member of Browse of another form with -32602 and the text of the parameter check, which runs
/// before the command ([browse](../../../docs/spec/settings.md#browse)), and the status reports the state that the commands keep.
#[test]
fn the_requests_refuse_invalid_params_and_the_status_reports_the_state() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    assert_eq!(
        window.run(1, "core.settings-tab.search", json!({"query": 2})),
        Err((
            -32602,
            "invalid params for core.settings-tab.search".to_string()
        ))
    );
    assert_eq!(
        window.run(2, "core.settings-tab.browse", json!({"sort": "stars"})),
        Err((
            -32602,
            "invalid params for core.settings-tab.browse".to_string()
        ))
    );
    let status = window.status(3);
    assert_eq!(status["page"], "behavior");
    assert_eq!(status["scope"], "common");
    assert_eq!(status["undo"], Value::Null);
    assert_eq!(status["results"], Value::Null);
    // A JSON number has one value whether serde_json holds it as an integer or a float.
    assert_eq!(status["scroll"].as_f64(), Some(0.0));
    assert_eq!(
        status["browse"],
        json!({"query": "", "hideInstalled": false, "maker": "all", "category": "all", "sort": "installs", "shown": 0})
    );
    let toggles: Vec<&Value> = status["controls"]
        .as_array()
        .expect("the controls")
        .iter()
        .filter(|control| control["name"] == "core.settings-tab.set")
        .collect();
    assert!(!toggles.is_empty(), "the page 동작 holds its controls");

    assert_eq!(
        window.run(4, "core.settings-tab.search", json!({"query": "git"})),
        Ok(Value::Null)
    );
    assert_eq!(
        window.run(
            5,
            "core.settings-tab.browse",
            json!({"query": "term", "maker": "community"})
        ),
        Ok(Value::Null)
    );
    let status = window.status(6);
    assert_eq!(status["query"], "git");
    assert_eq!(status["page"], "browse");
    assert_eq!(status["browse"]["query"], "term");
    assert_eq!(status["browse"]["maker"], "community");
}

/// A change on the tab draws the toast with the undo button (label at settings_tab_view.rs:218) in the foot and the status reports it; `core.settings-tab.undo`
/// writes the old value, removes the toast and shows none of its own, and without a toast it changes nothing.
#[test]
fn the_undo_button_restores_the_old_value() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    assert_eq!(
        window.run(
            1,
            "core.settings.change",
            json!({"key": "toastStyle", "value": "line", "scope": "common"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        window.texts("core.settings-tab.toast"),
        ["토스트 모양: 카드 → 한 줄"]
    );
    assert_eq!(window.texts("core.settings-tab.undo"), ["되돌리기"]);
    assert_eq!(
        window.status(2)["undo"],
        json!({"key": "toastStyle", "label": "토스트 모양", "old": "card", "new": "line"})
    );

    assert_eq!(
        window.run(3, "core.settings-tab.undo", json!({})),
        Ok(Value::Null)
    );
    let writes = window.writes.lock().expect("the writes").clone();
    assert_eq!(
        writes.last().map(|write| write["patch"].clone()),
        Some(json!({"toastStyle": "card"}))
    );
    assert!(window.texts("core.settings-tab.toast").is_empty());
    assert_eq!(window.status(4)["undo"], Value::Null);
    let common = window.cx.update(|_, cx| {
        window
            .shell
            .read(cx)
            .model()
            .common
            .get("toastStyle")
            .cloned()
    });
    assert_eq!(common, Some(json!("card")));

    let count = window.writes.lock().expect("the writes").len();
    assert_eq!(
        window.run(5, "core.settings-tab.undo", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(window.writes.lock().expect("the writes").len(), count);
}

/// After the settings tab is closed, the work screen shows the closed hint (components_settings.rs:4233) with the reopen button (label of core.settings-tab.reopen), the element
/// `core.settings-tab.reopen`, whose press runs `core.settings.open`; the open tab hides the hint
/// ([opening and closing](../../../docs/spec/settings.md#opening-and-closing)).
#[test]
fn the_closed_tab_leaves_the_hint_that_opens_it_again() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    assert!(window.texts("core.settings-tab.reopen").is_empty());
    window
        .run(1, "core.settings.close", json!({}))
        .expect("the close");
    assert_eq!(window.texts("core.settings-tab.reopen"), ["설정 열기"]);
    let press = window
        .binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.settings-tab.reopen")
        .and_then(|element| element.press)
        .expect("the press of the hint button");
    window.cx.update(|window, cx| press(window, cx));
    redraw(window.cx);
    assert_ne!(window.status(2), Value::Null);
    assert!(window.texts("core.settings-tab.reopen").is_empty());
}
