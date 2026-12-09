//! The questions of the modified section surfaces of the gpuikit workbench ([tab reports](../../../docs/spec/plugins.md#tab-reports)):
//! a removal asks about the section surfaces of the shown space after its tabs, and a card close asks about the sections of the sides
//! of the card after its tabs. Before each question the window shows the section: it opens a folded side and selects the section in
//! a `tabs` set, and asks at the section that the next frame draws.

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// MARKS and NOTES are the sections of the sets `fixture-list` and `fixture-tabs`, and of `fixture-turned` in the other order: a
/// fill section with a caption and a section of 80 points without one.
const MARKS: &str = "fixture-parts.marks";
const NOTES: &str = "fixture-parts.notes";

/// card returns the stored card node id with a tab of plain for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({"card": id, "data": {
        "activeId": tabs[0],
        "tabs": tabs.iter().map(|tab| json!({"id": tab, "plugin": "plain", "title": format!("tab {tab}"), "origin": {"directory": null}}))
            .collect::<Vec<Value>>(),
    }})
}

/// model returns the model of a window that shows the project p, whose space s1 holds the cards main, with the tab tab-aaaaa1, and
/// side, with the tab tab-bbbbb1, and whose common settings hold the sets of the sections of fixture-parts.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "fixture-parts", "name": "fixture-parts", "sections": [
            {"id": MARKS, "name": "표시", "composition": {"kind": "view", "page": "ui/marks.html"}, "height": "fill", "caption": true},
            {"id": NOTES, "name": "메모", "composition": {"kind": "view", "page": "ui/notes.html"}, "height": 80},
        ]}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert(
        "sets".into(),
        json!([
            {"id": "fixture-list", "title": "Fixture list", "sections": [MARKS, NOTES], "layout": "list"},
            {"id": "fixture-tabs", "title": "Fixture tabs", "sections": [MARKS, NOTES], "layout": "tabs"},
            {"id": "fixture-turned", "title": "Fixture turned", "sections": [NOTES, MARKS], "layout": "list"},
        ]),
    );
    model.common.insert("links".into(), json!([]));
    let layout = json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": card("main", &["tab-aaaaa1"])},
            {"share": 0.5, "node": card("side", &["tab-bbbbb1"])},
        ]}},
        "leader": "main", "lastCard": 2, "focusedId": "main",
    });
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": layout}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 that shows model, records each host call, allows each removal that it asks and draws its
/// frames.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    open_with(app, model())
}

/// open_with opens the window of [open] that shows model.
fn open_with(
    app: &mut TestAppContext,
    model: Model,
) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
            "projectOpen" => Ok(json!({"local": true, "staged": false})),
            "projectRemoveAsk" => Ok(json!(true)),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
}

/// settle draws frames until the questions and the calls of the window have run: a question shows its section in one frame and
/// asks at it after the frame that draws it.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..6 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
}

/// run runs command with params as a press of the window does and draws the frames that follow it.
fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) -> Value {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    settle(cx);
    answered.unwrap_or_else(|error| panic!("{command} {params}: {error}"))
}

/// read returns the value of the status name.
fn read(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({ "name": name }), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
}

/// question returns the open state and the title of the selection layer of the window.
fn question(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, Value) {
    let picker = read(shell, cx, "core.picker");
    (picker["open"] == true, picker["title"].clone())
}

/// asked returns the open question about the modified section named name.
fn asked(name: &str) -> (bool, Value) {
    (
        true,
        json!(format!("{name} 섹션에 저장하지 않은 변경이 있습니다")),
    )
}

/// report_modified sends the view call `tab.modified` true from the view of surface of plugin.
fn report_modified(shell: &Entity<Shell>, cx: &mut VisualTestContext, surface: &str, plugin: &str) {
    let payload = json!({"surface": surface, "plugin": plugin, "generation": 1, "id": 7, "command": "tab.modified", "params": true});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&payload, cx)));
    settle(cx);
}

/// left returns the entry of the left side of the card main in `core.sidebars`, or null without one.
fn left(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    read(shell, cx, "core.sidebars")
        .as_array()
        .expect("core.sidebars is a list")
        .iter()
        .find(|sidebar| sidebar["sidebar"] == "main:left")
        .cloned()
        .unwrap_or(Value::Null)
}

/// folded returns whether the left side of the card main is folded in `core.grid`.
fn folded(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    let grid = read(shell, cx, "core.grid");
    let main = grid["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .find(|card| card["id"] == "main")
        .cloned()
        .expect("the card main");
    main["sidebars"]["left"]["collapsed"] == true
}

/// called returns the arguments of the host calls name in their order.
fn called(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(called, _)| called == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// side_of sets the left side of the card main to set and folds it.
fn side_of(shell: &Entity<Shell>, cx: &mut VisualTestContext, set: &str) {
    run(
        shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": set}),
    );
    run(
        shell,
        cx,
        "core.card.sidebar.toggle",
        json!({"card": "main", "side": "left"}),
    );
    assert!(folded(shell, cx), "the left side of main is folded");
}

/// A removal asks about the modified section surfaces of the shown space after its modified tabs: the window opens the folded side
/// that holds the section, selects the section in its `tabs` set and asks at it, and the removal runs after the last answer
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_removal_asks_about_a_section_of_a_folded_side_after_the_tabs() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    side_of(&shell, cx, "fixture-tabs");
    report_modified(&shell, cx, "tab-aaaaa1", "plain");
    report_modified(
        &shell,
        cx,
        &format!("s1/main:left/{NOTES}"),
        "fixture-parts",
    );
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(
        question(&shell, cx),
        (
            true,
            json!("tab tab-aaaaa1 탭에 저장하지 않은 변경이 있습니다")
        )
    );
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(question(&shell, cx), asked("메모"));
    assert!(!folded(&shell, cx), "the question opened the folded side");
    assert_eq!(left(&shell, cx)["tab"], json!(NOTES));
    assert!(called(&record, "projectRemoveAsk").is_empty());
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert!(!question(&shell, cx).0);
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("p")]);
}

/// A card close asks about the modified section surfaces of the sides of the card after its tabs: Do not close keeps the card, and
/// Close without saving closes it ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_card_close_asks_about_the_sections_of_its_folded_side() {
    let mut app = TestAppContext::single();
    let (shell, cx, _) = open(&mut app);
    side_of(&shell, cx, "fixture-list");
    report_modified(
        &shell,
        cx,
        &format!("s1/main:left/{MARKS}"),
        "fixture-parts",
    );
    assert_eq!(
        run(&shell, cx, "core.card.close", json!({"card": "main"})),
        json!({"closed": false})
    );
    assert_eq!(question(&shell, cx), asked("표시"));
    assert!(!folded(&shell, cx), "the question opened the folded side");
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    assert!(!question(&shell, cx).0);
    let cards = |shell: &Entity<Shell>, cx: &mut VisualTestContext| -> Vec<Value> {
        read(shell, cx, "core.grid")["cards"]
            .as_array()
            .expect("the cards of core.grid")
            .iter()
            .map(|card| card["id"].clone())
            .collect()
    };
    assert_eq!(cards(&shell, cx), [json!("main"), json!("side")]);
    run(&shell, cx, "core.card.close", json!({"card": "main"}));
    assert_eq!(question(&shell, cx), asked("표시"));
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert!(!question(&shell, cx).0);
    assert_eq!(cards(&shell, cx), [json!("side")]);
}

/// A section of a window sidebar whose switch is off is asked about after the window turns the switch on, as its tool does, and
/// stores the setting once ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_removal_turns_on_a_hidden_window_sidebar_to_ask_about_its_section() {
    let mut app = TestAppContext::single();
    let mut hidden = model();
    hidden.common.insert(
        "links".into(),
        json!([{"place": "left", "plugin": null, "set": "fixture-list"}]),
    );
    hidden.common.insert("left".into(), json!(false));
    let (shell, cx, record) = open_with(&mut app, hidden);
    let window_left = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        read(shell, cx, "core.sidebars")
            .as_array()
            .expect("core.sidebars is a list")
            .iter()
            .any(|sidebar| sidebar["sidebar"] == "left")
    };
    assert!(!window_left(&shell, cx), "the left window sidebar is off");
    report_modified(&shell, cx, &format!("s1/left/{MARKS}"), "fixture-parts");
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(question(&shell, cx), asked("표시"));
    assert!(
        window_left(&shell, cx),
        "the question turned the left window sidebar on"
    );
    let switched: Vec<Value> = called(&record, "workspace")
        .into_iter()
        .filter(|request| request["kind"] == "settings")
        .collect();
    assert_eq!(
        switched,
        [json!({"kind": "settings", "patch": {"left": true}})]
    );
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("p")]);
}

/// A card that presents across the plane hides the side of another card, so the question about a section of that side restores the
/// arrangement first ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_removal_restores_a_fullscreen_card_that_hides_the_side_of_a_section() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    run(
        &shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "side", "side": "left", "set": "fixture-list"}),
    );
    report_modified(
        &shell,
        cx,
        &format!("s1/side:left/{MARKS}"),
        "fixture-parts",
    );
    run(&shell, cx, "core.card.fullscreen", json!({"card": "main"}));
    assert_eq!(read(&shell, cx, "core.grid")["fullscreen"], json!("main"));
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(question(&shell, cx), asked("표시"));
    assert_eq!(read(&shell, cx, "core.grid")["fullscreen"], Value::Null);
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("p")]);
}

/// The sections of one sidebar are asked about in the order of its set, whatever their ids
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_removal_asks_about_the_sections_of_a_sidebar_in_the_order_of_its_set() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    run(
        &shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": "fixture-turned"}),
    );
    for section in [MARKS, NOTES] {
        report_modified(
            &shell,
            cx,
            &format!("s1/main:left/{section}"),
            "fixture-parts",
        );
    }
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(question(&shell, cx), asked("메모"));
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(question(&shell, cx), asked("표시"));
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("p")]);
}
