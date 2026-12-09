//! The sidebar notices of the gpuikit workbench ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)): the notice of a
//! card sidebar shows on the status line of that sidebar with its close control and as a toast with 카드로 가기 while its card does not
//! have the focus, the notice of a window sidebar shows in the notice center only, a notice merges only with a shown notice of the
//! same sidebar, and the refused save of a section surface shows as the error notice of its sidebar
//! ([tab reports](../../../docs/spec/plugins.md#tab-reports)).

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    notices::SideNotice,
    registry::Changed,
    shell::{Model, Project, Shell},
    tab_errors,
    toasts::Toast,
};

/// MARKS is the fill section with a caption of the set `fixture-list`.
const MARKS: &str = "fixture-parts.marks";

/// SAVE is the command that fixture-parts declares as `surface.save`.
const SAVE: &str = "fixture-parts.save";

/// card returns the stored card node id with a tab of plain for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({"card": id, "data": {
        "activeId": tabs[0],
        "tabs": tabs.iter().map(|tab| json!({"id": tab, "plugin": "plain", "title": format!("tab {tab}"), "origin": {"directory": null}}))
            .collect::<Vec<Value>>(),
    }})
}

/// model returns the model of a window that shows the project p, whose space s1 holds the focused card main, with the tab
/// tab-aaaaa1, and the card side, with the tab tab-bbbbb1, and whose common settings hold the set fixture-list of the section of
/// fixture-parts, which declares its save command.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "fixture-parts", "name": "fixture-parts",
        "surface": {"composition": {"kind": "view", "page": "index.html"}, "save": SAVE},
        "exposes": {"commands": [{"name": SAVE, "params": {}}]},
        "sections": [
            {"id": MARKS, "name": "표시", "composition": {"kind": "view", "page": "ui/marks.html"}, "height": "fill", "caption": true},
        ]}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert(
        "sets".into(),
        json!([{"id": "fixture-list", "title": "Fixture list", "sections": [MARKS], "layout": "list"}]),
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

/// open opens a window of 1200 by 800 that shows model, whose host answers each call `exposureForward` with forward, and returns
/// its binder.
fn open(
    app: &mut TestAppContext,
    forward: Value,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Binder>) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let bound = binder.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
        "projectOpen" => Ok(json!({"local": true, "staged": false})),
        "exposureForward" => Ok(forward.clone()),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(bound, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, binder)
}

/// settle draws frames until the questions and the calls of the window have run.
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

/// drawn returns the elements name that the last frame drew with a place.
fn drawn(binder: &Binder, name: &str) -> Vec<Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name && element.bounds.is_some())
        .collect()
}

/// statuses returns the texts of the status lines of the card sidebars that the last frame drew.
fn statuses(binder: &Binder) -> Vec<Option<String>> {
    drawn(binder, "core.card.sidebar.status")
        .into_iter()
        .map(|element| element.facts.text)
        .collect()
}

/// entries returns the entries of the notice center in `core.notices`.
fn entries(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Value> {
    read(shell, cx, "core.notices")["entries"]
        .as_array()
        .expect("the entries of core.notices")
        .clone()
}

/// toasts returns the toasts that the window shows, the newest first.
fn toasts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Toast> {
    cx.update(|_, cx| shell.read(cx).model().toasts())
}

/// side_notice returns the notice of kind with the title 표시 and the text text of the sidebar sidebar of the card card, null for a
/// window sidebar.
fn side_notice(sidebar: &str, card: Option<&str>, kind: &str, text: &str) -> SideNotice {
    SideNotice {
        sidebar: sidebar.to_string(),
        card: card.map(str::to_string),
        plugin: "fixture-parts".to_string(),
        kind: kind.to_string(),
        title: "표시".to_string(),
        text: text.to_string(),
        actions: Vec::new(),
        cause: None,
    }
}

/// A save of a section that its plugin refuses shows its error as an error notice of the sidebar of the section, titled with the
/// name of the section, on the status line of that card sidebar with its close control and not in the error display of the window;
/// it is a toast with the card only while that card does not have the focus, and closing it drops it from the status line and the
/// toasts and keeps its entry ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
#[test]
fn a_refused_section_save_shows_its_error_on_the_status_line_of_its_card_sidebar() {
    let mut app = TestAppContext::single();
    let (shell, cx, binder) = open(
        &mut app,
        json!({"error": {"code": 1, "message": "disk full"}}),
    );
    run(
        &shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": "fixture-list"}),
    );
    let before = statuses(&binder);
    assert_eq!(
        before.len(),
        1,
        "the open left side of main ends in a status line"
    );
    let surface = format!("s1/main:left/{MARKS}");
    let payload = json!({"surface": surface, "plugin": "fixture-parts", "generation": 1, "id": 7, "command": "tab.modified", "params": true});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&payload, cx)));
    settle(cx);
    assert_eq!(
        run(&shell, cx, "core.card.close", json!({"card": "main"})),
        json!({"closed": false})
    );
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(read(&shell, cx, "core.picker")["open"], false);
    let text = tab_errors::save_failed(SAVE, "disk full").text;
    assert!(
        toasts(&shell, cx).is_empty(),
        "the focused card shows no toast and the window shows no error"
    );
    let notices = entries(&shell, cx);
    assert_eq!(notices.len(), 1, "{notices:?}");
    let entry = &notices[0];
    assert_eq!(
        (
            &entry["kind"],
            &entry["title"],
            &entry["text"],
            &entry["source"],
            &entry["count"]
        ),
        (
            &json!("error"),
            &json!("표시"),
            &json!(text),
            &json!({"kind": "sidebar", "sidebar": "main:left", "card": "main", "plugin": "fixture-parts"}),
            &json!(1)
        )
    );
    let id = entry["id"]
        .as_str()
        .expect("the id of the entry")
        .to_string();
    assert_eq!(statuses(&binder), [Some(format!("표시 · {text}"))]);
    let status = drawn(&binder, "core.card.sidebar.status")[0]
        .bounds
        .expect("the place of the status line");
    let closes = drawn(&binder, "core.notices.close");
    assert_eq!(closes.len(), 1, "the status line draws the close control");
    let close = closes[0].bounds.expect("the place of the close control");
    assert!(
        close.origin.y >= status.origin.y
            && close.origin.y + close.size.height <= status.origin.y + status.size.height,
        "the close control lies in the status line: {close:?} in {status:?}"
    );
    run(&shell, cx, "core.card.focus", json!({"card": "side"}));
    assert_eq!(
        toasts(&shell, cx),
        [Toast {
            id: id.clone(),
            kind: "error".to_string(),
            title: "표시".to_string(),
            text: text.clone(),
            count: 1,
            card: Some("main".to_string()),
        }],
        "a card sidebar notice is a toast with its card while the card does not have the focus"
    );
    run(&shell, cx, "core.notices.close", json!({"id": id}));
    assert!(toasts(&shell, cx).is_empty());
    assert_eq!(statuses(&binder), before);
    let kept: Vec<Value> = entries(&shell, cx)
        .into_iter()
        .map(|entry| entry["id"].clone())
        .collect();
    assert_eq!(kept, [json!(id)], "closing keeps the entry");
}

/// The notice of a window sidebar shows in the notice center only, so it never merges; the notice of a card sidebar merges with the
/// shown notice of the same kind and title of that sidebar only, and a withdrawal drops it from the status line and keeps its entry.
/// The log line of an error holds the full cause of a cut text
/// ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
#[test]
fn a_window_sidebar_notice_stays_in_the_center_and_a_card_sidebar_notice_merges_within_its_sidebar()
{
    let mut model = model();
    model.projects.clear();
    model.open.clear();
    model.shown = None;
    let window = model
        .give_sidebar_notice(side_notice("left", None, "error", "a"))
        .expect("the notice of the window sidebar");
    assert_eq!(
        model
            .notices
            .entry(&window)
            .map(|entry| entry.source.clone()),
        Some(
            json!({"kind": "sidebar", "sidebar": "left", "card": null, "plugin": "fixture-parts"})
        )
    );
    assert!(
        !model.notice_shown(&window),
        "a window sidebar has no status line"
    );
    assert!(
        model.toasts().is_empty(),
        "a window sidebar notice is never a toast"
    );
    let again = model
        .give_sidebar_notice(side_notice("left", None, "error", "b"))
        .expect("the second notice of the window sidebar");
    assert_ne!(
        again, window,
        "a notice that no place shows merges with none"
    );

    let mut cut = side_notice("main:left", Some("main"), "error", "cut…");
    cut.cause = Some("the full cause".to_string());
    let first = model
        .give_sidebar_notice(cut)
        .expect("the notice of the card sidebar");
    let line = model.sidebar_line("main:left").map(|(line, entry)| {
        (
            line.sidebar.clone(),
            line.card.clone(),
            entry.id.clone(),
            entry.count,
        )
    });
    assert_eq!(
        line,
        Some((
            "main:left".to_string(),
            "main".to_string(),
            first.clone(),
            1
        ))
    );
    let logged: Vec<Value> = model
        .events
        .iter()
        .map(|event| event.fields.clone())
        .collect();
    assert!(
        logged.contains(
            &json!({"where": "sidebar main:left", "text": "표시: cut…; full cause: the full cause"})
        ),
        "{logged:?}"
    );
    let merged = model
        .give_sidebar_notice(side_notice("main:left", Some("main"), "error", "again"))
        .expect("the second notice of the card sidebar");
    assert_eq!(
        merged, first,
        "a notice merges with the shown notice of its sidebar"
    );
    assert_eq!(
        model.notices.entry(&first).map(|entry| entry.count),
        Some(2)
    );
    let other = model
        .give_sidebar_notice(side_notice("side:left", Some("side"), "error", "c"))
        .expect("the notice of another card sidebar");
    assert_ne!(other, first, "a notice merges only within its sidebar");
    let cards: Vec<Option<String>> = model.toasts().into_iter().map(|toast| toast.card).collect();
    assert_eq!(
        cards,
        [Some("side".to_string()), Some("main".to_string())],
        "each card sidebar error is a toast with its card, the newest first"
    );

    assert!(
        model.withdraw_card_notice(&first),
        "the status line showed the notice"
    );
    assert!(model.sidebar_line("main:left").is_none());
    assert!(
        model.notices.entry(&first).is_some(),
        "a withdrawal keeps the entry"
    );
}
