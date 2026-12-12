//! The shared cases of the commands of the settings tab and of the sidebar choices (`docs/spec/cases/settings-tab-commands.json`):
//! `core.settings-tab.browse` and `core.settings-tab.search` keep the choices of the tab and refuse a request with the code and the
//! text of [browse](../../../docs/spec/settings.md#browse), `core.settings.link` stores the links of the scope and refuses with the
//! texts of [sidebar choices](../../../docs/spec/settings.md#sidebar-choices), and a change shows the undo toast only while the tab is
//! open in front ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)), and the commands of the tab need the open tab
//! ([opening and closing](../../../docs/spec/settings.md#opening-and-closing)). The page, the workbench of the mygo host, and gpuikit
//! run the same cases.

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    settings_controls, settings_tab_view,
    shell::{Model, Project, Shell},
};

/// cases returns the shared cases of the commands of the settings tab.
fn cases() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/settings-tab-commands.json"
    ))
    .expect("the shared cases of the commands of the settings tab");
    serde_json::from_str(&text).expect("the cases are JSON")
}

/// manifest returns the plugin acme with a surface.
fn manifest() -> Value {
    json!({
        "id": "acme",
        "name": "Acme",
        "mark": "A",
        "icon": "<path d=\"M1 1h14\"/>",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
    })
}

/// model returns the model of a window that loaded acme and shows the project p, whose common settings hold the sets of the cases, no
/// link and dim false.
fn model(cases: &Value) -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[manifest()]).expect("the model");
    let card = json!({"card": "a", "data": {"activeId": "a1",
        "tabs": [{"id": "a1", "plugin": "acme", "title": "a1", "role": null, "origin": {"directory": null}}]}});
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
    model.common.insert("sets".into(), cases["sets"].clone());
    model.common.insert("links".into(), json!([]));
    model.common.insert("dim".into(), json!(false));
    model
}

/// Window is a window of the tests: its shell, the replies of its exposure requests and the number of the next request.
struct Window<'a> {
    shell: Entity<Shell>,
    replies: Arc<Mutex<Vec<Value>>>,
    next: u64,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 900 whose host stores every settings write and answers every other call with null.
fn open<'a>(app: &'a mut TestAppContext, cases: &Value) -> Window<'a> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let replies = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = {
        let replies = replies.clone();
        Arc::new(move |name, argument| match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "exposureReply" => {
                let text = argument.as_str().ok_or("the reply is no text")?;
                let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
                replies.lock().expect("the replies").push(reply);
                Ok(Value::Null)
            }
            _ => Ok(Value::Null),
        })
    };
    let model = model(cases);
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(900.)));
    redraw(cx);
    Window {
        shell,
        replies,
        next: 1,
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
    /// send sends the exposure request method with params from core, runs the window until it rests and returns the result, or the
    /// refusal `{code, message}` of its reply as the cases state it.
    fn send(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let id = self.next;
        self.next += 1;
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
            Some(error) => Err(json!({"code": error["code"], "message": error["message"]})),
            None => Ok(reply["result"].clone()),
        }
    }

    /// run runs the command name with params through `command.run` and returns null, or the refusal of its reply.
    fn run(&mut self, name: &str, params: Value) -> Value {
        match self.send("command.run", json!({"name": name, "params": params})) {
            Ok(_) => Value::Null,
            Err(refusal) => refusal,
        }
    }

    /// apply runs the command name with params, which must run.
    fn apply(&mut self, name: &str, params: Value) {
        let refusal = self.run(name, params.clone());
        assert_eq!(refusal, Value::Null, "{name} {params}");
    }

    /// status reads the status `core.settings-tab`.
    fn status(&mut self) -> Value {
        self.send("status.get", json!({"name": "core.settings-tab"}))
            .expect("the status core.settings-tab")
    }

    /// choices returns the member browse of the status `core.settings-tab` without the number of the shown rows.
    fn choices(&mut self) -> Value {
        let mut browse = self.status()["browse"].clone();
        if let Some(browse) = browse.as_object_mut() {
            browse.remove("shown");
        }
        browse
    }

    /// links returns the common links of the window.
    fn links(&mut self) -> Value {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .common
                .get("links")
                .cloned()
                // default: common settings without links hold none.
                .unwrap_or(Value::Null)
        })
    }
}

// contract: settings-tab.browse.keeps-the-choices
#[test]
fn each_shared_browse_and_search_case_keeps_the_choices_or_is_refused() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    window.apply("core.settings.open", json!({}));
    for item in cases["browse"].as_array().expect("the browse cases") {
        let before = window.choices();
        let refusal = window.run("core.settings-tab.browse", item["params"].clone());
        assert_eq!(refusal, item["error"], "{}", item["name"]);
        assert_eq!(window.status()["page"], "browse", "{}", item["name"]);
        let want = match item["error"].is_null() {
            true => item["browse"].clone(),
            false => before,
        };
        assert_eq!(window.choices(), want, "{}", item["name"]);
    }
    for item in cases["search"].as_array().expect("the search cases") {
        let before = window.status()["query"].clone();
        let refusal = window.run("core.settings-tab.search", item["params"].clone());
        assert_eq!(refusal, item["error"], "{}", item["name"]);
        let want = match item["error"].is_null() {
            true => item["query"].clone(),
            false => before,
        };
        assert_eq!(window.status()["query"], want, "{}", item["name"]);
    }
}

// contract: settings.link.refusals
#[test]
fn each_shared_link_case_stores_the_links_or_is_refused() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    for item in cases["link"].as_array().expect("the link cases") {
        let before = window.links();
        let mut params = item["params"].clone();
        params["scope"] = json!("common");
        let refusal = window.run("core.settings.link", params);
        assert_eq!(refusal, item["error"], "{}", item["name"]);
        let want = match item["error"].is_null() {
            true => item["links"].clone(),
            false => before,
        };
        assert_eq!(window.links(), want, "{}", item["name"]);
    }
}

// contract: settings-tab.undo.only-in-front
#[test]
fn each_shared_undo_case_shows_the_toast_only_while_the_tab_is_in_front() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    for item in cases["undo"].as_array().expect("the undo cases") {
        match item["tab"].as_str() {
            Some("closed") => window.apply("core.settings.close", json!({})),
            Some("behind") => {
                window.apply("core.settings.open", json!({}));
                window.apply("core.projects.browse", json!({}));
            }
            Some("front") => window.apply("core.settings.open", json!({})),
            other => panic!("{}: unknown tab state {other:?}", item["name"]),
        }
        window.apply(
            "core.settings.change",
            json!({"key": "dim", "value": item["value"], "scope": "common"}),
        );
        window.apply("core.settings.open", json!({}));
        assert_eq!(window.status()["undo"], item["undo"], "{}", item["name"]);
    }
}

// contract: settings-tab.commands.need-the-tab
#[test]
fn each_shared_closed_case_refuses_the_command_of_a_closed_tab() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    for item in cases["closed"].as_array().expect("the closed cases") {
        let command = item["command"].as_str().expect("the command of the case");
        let refusal = window.run(command, item["params"].clone());
        assert_eq!(refusal, item["error"], "{}", item["name"]);
        assert_eq!(window.status(), Value::Null, "{}", item["name"]);
    }
}

// contract: settings-tab.status.reports-the-tab-behind
#[test]
fn each_shared_behind_case_runs_the_command_and_the_status_reports_it() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    window.apply("core.settings.open", json!({}));
    window.apply("core.projects.browse", json!({}));
    for item in cases["behind"].as_array().expect("the behind cases") {
        let command = item["command"].as_str().expect("the command of the case");
        window.apply(command, item["params"].clone());
        let status = window.status();
        assert_ne!(status, Value::Null, "{}", item["name"]);
        let member = item["member"].as_str().expect("the member of the case");
        assert_eq!(status[member], item["value"], "{}", item["name"]);
    }
}

/// The members of `core.settings-tab` that list the elements of the page list them while the tab stands behind the project home as
/// the page shows them when the tab comes to the front: `controls` comes from the page of the tab, not from the frame of the home
/// ([status](../../../docs/spec/settings.md#status)). On the project home no project is selected, so the page shows no scope control
/// there, in front or behind ([page head](../../../docs/spec/settings.md#page-head)).
#[test]
fn the_tab_behind_the_home_reports_the_controls_that_it_shows_in_front() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    window.apply("core.settings.open", json!({}));
    window.apply("core.projects.browse", json!({}));
    let behind = window.status()["controls"].clone();
    window.apply("core.settings.open", json!({}));
    let front = window.status()["controls"].clone();
    let page = |controls: &Value| {
        controls
            .as_array()
            .is_some_and(|controls| controls.iter().any(|control| control["name"] == "core.settings-tab.nav"))
    };
    assert!(page(&front), "the page in front shows its menu: {front}");
    assert_eq!(behind, front);
}

/// The menu lists its controls from the page model: its find field, then each item of each group with the dot of an enabled plugin
/// or the badge of a disabled one, which are the controls that the drawn menu names
/// ([menu](../../../docs/spec/settings.md#menu), [status](../../../docs/spec/settings.md#status)).
#[test]
fn the_menu_model_lists_the_controls_that_the_menu_shows() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    window.apply("core.settings.open", json!({}));
    let menu = [
        "core.settings-tab.find",
        "core.settings-tab.nav",
        "core.settings-tab.plugin-item",
        "core.settings-tab.dot",
        "core.settings-tab.badge",
    ];
    let shown: Vec<Value> = window.status()["controls"]
        .as_array()
        .expect("the controls")
        .iter()
        .filter(|control| menu.contains(&control["name"].as_str().unwrap_or_default()))
        .cloned()
        .collect();
    let shell = window.shell.clone();
    let listed = window.cx.update(|_, cx| {
        settings_controls::status(&settings_tab_view::menu_controls(shell.read(cx).model()))
    });
    assert!(!listed.is_empty(), "the menu lists controls");
    assert_eq!(listed, shown);
}

// contract: settings-tab.undo.follows-the-shown-values
#[test]
fn each_shared_toasts_case_shows_the_toast_of_a_change_by_any_command() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, &cases);
    window.apply("core.settings.open", json!({}));
    for item in cases["toasts"].as_array().expect("the toasts cases") {
        let command = item["command"].as_str().expect("the command of the case");
        window.apply(command, item["params"].clone());
        assert_eq!(window.status()["undo"], item["undo"], "{}", item["name"]);
    }
}
