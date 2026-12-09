//! The data components of a plugin page ([declarations](../../../docs/spec/settings.md#declarations)): a Badge, a Chip with `source`
//! and a Status of the plugin notes read its status notes.state, which the view of the tab a1 registers and sends, while the plugin
//! page is shown. A value outside the form of the component shows its error through the error display path and draws as no value;
//! the shared cases of `docs/spec/cases/source-refusals.json` and `docs/spec/cases/number-texts.json` run here as on the page and on
//! mygo.

#[path = "support/cases.rs"]
#[allow(dead_code)]
mod cases;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    registry,
    settings_sources::chip_key,
    shell::{Model, Project, Shell},
};

/// Host is the host of a test window: its calls in order with their arguments.
#[derive(Default)]
struct Host {
    calls: Vec<(String, Value)>,
}

type Shared = Arc<Mutex<Host>>;

/// answer answers the call name of the window with argument from host: it opens a project in this window from a readable folder,
/// answers a preparation of the views with no placement and every other call with null.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().map_err(|error| error.to_string())?;
    host.calls.push((name.to_string(), argument.clone()));
    match name {
        "projectOpen" => Ok(json!({"local": true, "staged": true})),
        "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
        "syncSurfaces" => {
            Ok(json!({"ticket": 4, "placements": [], "chrome": {"controls": null, "row": 38}}))
        }
        _ => Ok(Value::Null),
    }
}

/// manifest returns the plugin notes with a view, the status notes.state, the commands notes.drop `{value}` and notes.fix `{id}`, and
/// one settings page whose one section holds item.
fn manifest(item: Value) -> Value {
    json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {
            "status": [{"name": "notes.state"}],
            "commands": [
                {"name": "notes.drop", "params": {"type": "object", "properties": {"value": {}}}},
                {"name": "notes.fix", "params": {"type": "object", "properties": {"id": {"type": "string"}}}},
            ],
        },
        "settings": [{
            "id": "main",
            "label": "노트",
            "description": "노트 설정.",
            "sections": [{"id": "data", "label": "데이터", "items": [item]}],
        }],
    })
}

/// item returns the item of component that reads notes.state: a Chip is removable and runs notes.drop, and a Status runs notes.fix.
fn item(component: &str) -> Value {
    match component {
        "Chip" => {
            json!({"component": "Chip", "label": "폴더", "source": "notes.state", "remove": true,
                         "command": "notes.drop"})
        }
        "Status" => json!({"component": "Status", "label": "연결", "source": "notes.state",
                           "commands": ["notes.fix"]}),
        _ => json!({"component": component, "label": "상태", "source": "notes.state"}),
    }
}

/// project returns the project p whose one space holds the card a with the tab a1 of notes, whose view starts with the project.
fn project() -> Project {
    let card = json!({"card": "a", "data": {"activeId": "a1", "tabs": [
        {"id": "a1", "plugin": "notes", "title": "tab a1", "role": null, "origin": {"directory": null}},
    ]}});
    Project {
        id: "p".to_string(),
        title: "project p".to_string(),
        root: "/projects/p".to_string(),
        pinned: true,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {"state": {"root": card}, "leader": "a", "lastCard": 1}}],
        }),
    }
}

/// Window is a test window: its shell, its binder, its host and the id of the next view call.
struct Window<'a> {
    shell: Entity<Shell>,
    binder: Rc<Binder>,
    host: Shared,
    cx: &'a mut VisualTestContext,
    next: u64,
}

/// open opens a window of 1200 by 2000 that loads notes with item, opens the project p, lets the view of a1 register notes.state and
/// the commands notes.drop and notes.fix, and shows the plugin page of notes.
fn open(app: &mut TestAppContext, item: Value) -> Window<'_> {
    app.update(gpui_kit::init);
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &[manifest(item)]).expect("the declared model");
    model.projects = vec![project()];
    let host = Shared::default();
    let binder = Rc::new(Binder::default());
    let calls: Calls = {
        let host = host.clone();
        Arc::new(move |name, argument| answer(&host, name, argument))
    };
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(2000.)));
    let mut window = Window {
        shell,
        binder,
        host,
        cx,
        next: 1,
    };
    window.redraw();
    window.act("core.home.open", 0);
    for (kind, name) in [
        ("status", "notes.state"),
        ("command", "notes.drop"),
        ("command", "notes.fix"),
    ] {
        let registered = window.native("registered", json!({"kind": kind, "name": name}));
        assert_eq!(registered, Ok(Value::Null), "the registration of {name}");
    }
    window.run("core.settings.open", json!({}));
    window.run("core.settings-tab.plugin", json!({"plugin": "notes"}));
    window.redraw();
    window
}

impl Window<'_> {
    /// redraw runs the pending work of the window and draws the next frame.
    fn redraw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
        self.cx.run_until_parked();
    }

    /// act clicks the element of name at index in the last frame and draws the next frame.
    fn act(&mut self, name: &str, index: usize) {
        let binder = self.binder.clone();
        let fields = json!({"name": name, "index": index, "action": "click"});
        self.cx
            .update(|window, cx| registry::answer(&binder, "element.act", &fields, window, cx))
            .unwrap_or_else(|refusal| panic!("{name} {index}: {refusal:?}"));
        self.redraw();
    }

    /// run runs command with params as a press does.
    fn run(&mut self, command: &str, params: Value) {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
        self.cx.run_until_parked();
    }

    /// native sends `runtime.native.call {name, payload}` from the view of a1, of generation 2, draws the next frame and returns the
    /// result or the error message of its reply.
    fn native(&mut self, name: &str, payload: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let call = json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": id,
                          "command": "runtime.native.call", "params": {"name": name, "payload": payload}});
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
        self.redraw();
        let reply = self
            .host
            .lock()
            .expect("the host")
            .calls
            .iter()
            .rev()
            .find(|(called, argument)| called == "viewReply" && argument["id"] == json!(id))
            .map(|(_, argument)| argument.clone())
            .unwrap_or_else(|| panic!("no reply to the view call {id} {name}"));
        match reply.get("error") {
            Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
            None => Ok(reply["result"].clone()),
        }
    }

    /// send sends text, a JSON text, as the value of notes.state at version.
    fn send(&mut self, text: &str, version: u64) {
        let value: Value = serde_json::from_str(text).expect("the sent JSON text");
        let sent = self.native(
            "changed",
            json!({"name": "notes.state", "value": value, "version": version}),
        );
        assert_eq!(sent, Ok(Value::Null), "the value {text}");
    }

    /// errors returns the errors that the window shows, each `<place>: <text>`.
    fn errors(&mut self) -> Vec<String> {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| format!("{}: {}", failure.place, failure.text))
                .collect()
        })
    }

    /// named returns the elements of name in the last frame.
    fn named(&self, name: &str) -> Vec<Element> {
        self.binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            .collect()
    }

    /// texts returns the texts of the elements of name in the last frame.
    fn texts(&self, name: &str) -> Vec<String> {
        self.named(name)
            .into_iter()
            .map(|element| element.facts.text.unwrap_or_default())
            .collect()
    }

    /// forwards returns the commands that the window forwarded to a view with `command.run`, each `{name, params}`.
    fn forwards(&self) -> Vec<Value> {
        self.host
            .lock()
            .expect("the host")
            .calls
            .iter()
            .filter(|(called, argument)| {
                called == "exposureForward" && argument["method"] == "command.run"
            })
            .map(|(_, argument)| argument["params"].clone())
            .collect()
    }
}

/// read_cases returns the cases of the shared case file path.
fn read_cases(path: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(cases::folder().join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"));
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    file["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{path} holds no cases"))
        .clone()
}

/// The source of each case of source-refusals.json, sent as the value of notes.state to a data component of the plugin page of
/// notes, shows the error of the case at the place `settings source notes.state`, which writes the value as JSON.stringify writes it,
/// and the component draws no value of it.
// contract: settings.source-refusals-by-the-shared-cases
#[test]
fn a_source_refusal_writes_the_value_as_the_web_host_does_for_each_case() {
    let cases = read_cases("source-refusals.json");
    assert!(
        cases.len() >= 3,
        "source-refusals.json holds fewer than three cases"
    );
    for case in cases {
        let (name, component) = (
            case["name"].as_str().expect("a name"),
            case["component"].as_str().expect("a component"),
        );
        let mut app = TestAppContext::single();
        let mut window = open(&mut app, item(component));
        window.send(case["sent"].as_str().expect("a sent text"), 1);
        let want = format!(
            "settings source notes.state: plugin notes status notes.state: {}",
            case["error"].as_str().expect("an error")
        );
        let errors = window.errors();
        assert!(
            errors.contains(&want),
            "{name}: no shown error {want:?} in {errors:?}"
        );
        for drawn in [
            "core.settings-tab.value-chip",
            "core.settings-tab.status-row",
        ] {
            assert!(
                window.named(drawn).is_empty(),
                "{name}: the {component} draws {drawn}"
            );
        }
    }
}

/// A chip of a number value is keyed by the text that JavaScript gives the number, the key of the web host, for each case of the
/// number texts, and the Chip draws one chip of each value with its label.
// contract: settings.number-texts-are-the-javascript-texts
#[test]
fn a_chip_of_a_number_is_keyed_by_the_text_of_javascript() {
    let cases = read_cases("number-texts.json");
    assert!(
        cases.len() >= 8,
        "number-texts.json holds fewer than eight cases"
    );
    let mut entries = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let sent = case["sent"].as_str().expect("a sent text");
        let value: Value = serde_json::from_str(sent).expect("the number of the case");
        assert_eq!(
            chip_key(&value).as_deref(),
            case["text"].as_str(),
            "the key of the chip of {sent}"
        );
        entries.push(format!(r#"{{"value": {sent}, "label": "수 {index}"}}"#));
    }
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, item("Chip"));
    window.send(&format!("[{}]", entries.join(",")), 1);
    let labels: Vec<String> = (0..cases.len())
        .map(|index| format!("수 {index}"))
        .collect();
    assert_eq!(window.texts("core.settings-tab.value-chip"), labels);
    assert_eq!(window.errors(), Vec::<String>::new());
}

/// A Chip with source draws nothing before a value arrives, one chip of each {value, label} after it, and its × runs the item command
/// with the value of its chip as it was sent ([controls](../../../docs/spec/settings.md#controls)).
#[test]
fn a_chip_with_source_draws_the_sent_values_and_its_remove_runs_its_command() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, item("Chip"));
    assert!(window.named("core.settings-tab.value-chip").is_empty());
    window.send(
        r#"[{"value": "src", "label": "소스"}, {"value": 7, "label": "일곱"}]"#,
        1,
    );
    assert_eq!(
        window.texts("core.settings-tab.value-chip"),
        ["소스", "일곱"]
    );
    window.act("core.settings-tab.row-act", 1);
    assert_eq!(
        window.forwards(),
        [json!({"name": "notes.drop", "params": {"value": 7}})]
    );
}

/// A Badge draws one badge of each {label, tone} of its source, and a value outside its form shows its error and draws no badge until
/// a value of the form withdraws the error.
#[test]
fn a_badge_draws_its_source_and_a_value_of_its_form_withdraws_the_error() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, item("Badge"));
    let before = window.named("core.settings-tab.badge").len();
    window.send(
        r#"[{"label": "켜짐", "tone": "ok"}, {"label": "느림", "tone": "warn"}]"#,
        1,
    );
    let badges = window.texts("core.settings-tab.badge");
    assert_eq!(badges[before..], ["켜짐", "느림"]);
    window.send(r#"[{"label": "켜짐", "tone": "red"}]"#, 2);
    let place = "settings source notes.state: ";
    assert_eq!(
        window.errors(),
        [format!(
            "{place}plugin notes status notes.state: the Badge reads [{{label, tone}}] with a tone of ok, warn, err, acc or neutral, it has [{{\"label\":\"켜짐\",\"tone\":\"red\"}}]"
        )]
    );
    assert_eq!(window.named("core.settings-tab.badge").len(), before);
    window.send(r#"[{"label": "꺼짐", "tone": "neutral"}]"#, 3);
    assert_eq!(window.errors(), Vec::<String>::new());
    assert_eq!(window.texts("core.settings-tab.badge")[before..], ["꺼짐"]);
}

/// A Status draws one row of each {id, label, path, state} of its source with the badge of its state, and the button 고치기 of a row
/// whose state is not ok runs the first item command with the id of the row.
#[test]
fn a_status_draws_its_rows_and_the_fix_of_a_row_runs_its_command() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, item("Status"));
    window.send(
        r#"[{"id": "a", "label": "첫째", "path": "/one/a.json", "state": "ok"},
            {"id": "b", "label": "둘째", "path": "/one/b.json", "state": "missing"}]"#,
        1,
    );
    assert_eq!(window.named("core.settings-tab.status-row").len(), 2);
    let badges = window.texts("core.settings-tab.badge");
    assert!(
        badges.ends_with(&["설치됨".to_string(), "없음".to_string()]),
        "the badges {badges:?}"
    );
    let buttons = window.texts("core.settings-tab.button");
    let fixes: Vec<usize> = (0..buttons.len())
        .filter(|index| buttons[*index] == "고치기")
        .collect();
    assert_eq!(fixes.len(), 1, "the buttons {buttons:?}");
    window.act("core.settings-tab.button", fixes[0]);
    assert_eq!(
        window.forwards(),
        [json!({"name": "notes.fix", "params": {"id": "b"}})]
    );
}
