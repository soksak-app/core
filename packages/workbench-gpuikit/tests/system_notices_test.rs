//! The notices of the views of the gpuikit workbench and its system notifications
//! ([tab reports](../../../docs/spec/plugins.md#tab-reports), [plugin notices](../../../docs/spec/notifications.md#plugin-notices)):
//! `tab.notify` gives the card of the tab a notice that `tab.progress` and `tab.done` run, a notice with `system: true` of a tab that
//! is not visible is posted through the host call `notify` and removed through `notificationRemove` when its tab shows or a later
//! notice of the tab replaces it, `core.notices.add {plugin}` with `system` keeps its notice under the plugin, and
//! `core.notifications` follows the notification center: its state, the tabs that it accepted and the last failure. A pressed
//! notification selects its tab. While the permission is denied, the tooltip of a tab whose system notice the window keeps and of the
//! tab list button of its card ends with the denied line.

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
    system_notices::{DENIED_LINE, Kept},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// card returns the stored card node id with a tab of plain for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({"card": id, "data": {
        "activeId": tabs[0],
        "tabs": tabs.iter().map(|tab| json!({"id": tab, "plugin": "plain", "title": format!("tab {tab}"), "origin": {"directory": null}}))
            .collect::<Vec<Value>>(),
    }})
}

/// model returns the model of a window that shows the project p, whose space s1 holds the focused card main, with the tab
/// tab-aaaaa1, and the card side, with the tab tab-bbbbb1, both of plain, and that loaded the plugin acme, which no tab shows.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "acme", "name": "Acme", "mark": "A", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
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

/// open opens a window of 1200 by 800 that shows model, records each host call, answers `notificationState` with the
/// authorization authorized and `notify` with posted, and draws its frames.
fn open(
    app: &mut TestAppContext,
    posted: Result<Value, String>,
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
            "notificationState" => Ok(json!({"authorization": "authorized", "error": null})),
            "notify" => posted.clone(),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
}

/// settle draws frames until the calls of the window have run.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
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

/// notifications returns `core.notifications`, or null while the window does not serve it.
fn notifications(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status(
                "status.get",
                &json!({ "name": "core.notifications" }),
                &changed,
            )
        })
    })
    .unwrap_or(Value::Null)
}

/// view_call sends the view call command with params from the view of tab of plugin as call id, and returns its answer: the result,
/// or the message of its error.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    (tab, plugin): (&str, &str),
    (id, command, params): (u64, &str, Value),
) -> Result<Value, String> {
    let payload = json!({"surface": tab, "plugin": plugin, "generation": 1, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&payload, cx)));
    settle(cx);
    let reply = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument.clone())
        .unwrap_or_else(|| panic!("no reply to the view call {id}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().unwrap_or_default().to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// event delivers the event name of the notification center with payload.
fn event(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str, payload: Value) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.notification_event(name, &payload, cx)));
    settle(cx);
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

/// entry returns the entry id of `core.notices`.
fn entry(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &Value) -> Value {
    read(shell, cx, "core.notices")["entries"]
        .as_array()
        .expect("the entries of core.notices")
        .iter()
        .find(|entry| entry["id"] == *id)
        .cloned()
        .unwrap_or(Value::Null)
}

/// focused returns the id of the card that `core.grid` reports focused.
fn focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    read(shell, cx, "core.grid")["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .find(|card| card["focused"] == true)
        .map(|card| card["id"].clone())
        .unwrap_or(Value::Null)
}

/// `tab.notify` gives the card of the tab of the view a notice with the tab as its source and answers its id; `tab.progress` sets
/// the progress of that progress notice and `tab.done` ends it; a field that `tab.notify` refuses fails the call
/// ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
#[test]
fn a_tab_notice_gives_its_card_a_notice_that_progress_and_done_run() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Ok(Value::Null));
    let tab = ("tab-bbbbb1", "plain");
    let given = view_call(
        &shell,
        cx,
        &record,
        tab,
        (
            1,
            "tab.notify",
            json!({"kind": "progress", "title": "빌드"}),
        ),
    );
    assert!(
        matches!(&given, Ok(Value::String(id)) if !id.is_empty()),
        "tab.notify answers the id of the notice: {given:?}"
    );
    let id = given.unwrap_or_default();
    let notice = entry(&shell, cx, &id);
    assert_eq!(
        (&notice["kind"], &notice["title"], &notice["source"]),
        (
            &json!("progress"),
            &json!("빌드"),
            &json!({"kind": "card", "card": "side", "tab": "tab-bbbbb1", "plugin": "plain", "label": "tab tab-bbbbb1"})
        )
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            tab,
            (2, "tab.progress", json!({"id": id, "progress": 0.5}))
        ),
        Ok(Value::Null)
    );
    assert_eq!(entry(&shell, cx, &id)["progress"], json!(0.5));
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            tab,
            (
                3,
                "tab.done",
                json!({"id": id, "kind": "success", "title": "빌드 끝"})
            )
        ),
        Ok(Value::Null)
    );
    let done = entry(&shell, cx, &id);
    assert_eq!(
        (&done["kind"], &done["title"]),
        (&json!("success"), &json!("빌드 끝"))
    );
    assert!(
        view_call(
            &shell,
            cx,
            &record,
            tab,
            (4, "tab.notify", json!({"kind": "loud", "title": "x"}))
        )
        .is_err(),
        "a kind that tab.notify refuses fails the call"
    );
}

/// A system notice of a tab that is not the active tab of the focused card is posted with the label of the tab as its title and the
/// text of the notice as its body; the accepted notification is reported in `core.notifications`, and showing the tab removes it
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_system_notice_of_a_hidden_tab_posts_a_notification_that_showing_the_tab_removes() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Ok(Value::Null));
    assert_eq!(
        notifications(&shell, cx),
        json!({"authorization": "authorized", "error": null, "posted": []})
    );
    let fields =
        json!({"kind": "warning", "title": "확인", "text": "입력이 필요합니다", "system": true});
    let given = view_call(
        &shell,
        cx,
        &record,
        ("tab-bbbbb1", "plain"),
        (1, "tab.notify", fields),
    );
    assert!(given.is_ok(), "{given:?}");
    assert_eq!(
        called(&record, "notify"),
        [json!({"surface": "tab-bbbbb1", "title": "tab tab-bbbbb1", "body": "입력이 필요합니다"})]
    );
    event(
        &shell,
        cx,
        "notification-posted",
        json!({"surface": "tab-bbbbb1"}),
    );
    assert_eq!(notifications(&shell, cx)["posted"], json!(["tab-bbbbb1"]));
    run(&shell, cx, "core.card.focus", json!({"card": "side"}));
    assert_eq!(
        called(&record, "notificationRemove"),
        [json!({"surface": "tab-bbbbb1"})]
    );
    assert_eq!(notifications(&shell, cx)["posted"], json!([]));
    assert_eq!(
        called(&record, "notify").len(),
        1,
        "nothing is posted again"
    );
}

/// A system notice of the visible tab posts nothing, a later notice of a tab replaces its kept system notice, and a system notice of
/// a plugin is kept under the plugin, titled with its name, while no surface of the plugin is visible
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports), [plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
#[test]
fn a_visible_tab_posts_nothing_and_a_plugin_keeps_its_own_system_notice() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Ok(Value::Null));
    let system = json!({"kind": "info", "title": "끝", "system": true});
    let shown = view_call(
        &shell,
        cx,
        &record,
        ("tab-aaaaa1", "plain"),
        (1, "tab.notify", system.clone()),
    );
    assert!(shown.is_ok(), "{shown:?}");
    assert!(
        called(&record, "notify").is_empty(),
        "the visible tab posts nothing"
    );
    let hidden = view_call(
        &shell,
        cx,
        &record,
        ("tab-bbbbb1", "plain"),
        (2, "tab.notify", system),
    );
    assert!(hidden.is_ok(), "{hidden:?}");
    assert_eq!(
        called(&record, "notify"),
        [json!({"surface": "tab-bbbbb1", "title": "tab tab-bbbbb1", "body": "끝"})],
        "a notice without a text posts its title as the body"
    );
    let later = view_call(
        &shell,
        cx,
        &record,
        ("tab-bbbbb1", "plain"),
        (3, "tab.notify", json!({"kind": "info", "title": "다시"})),
    );
    assert!(later.is_ok(), "{later:?}");
    assert_eq!(
        called(&record, "notificationRemove"),
        [json!({"surface": "tab-bbbbb1"})]
    );
    run(
        &shell,
        cx,
        "core.notices.add",
        json!({"plugin": "acme", "kind": "info", "title": "동기화", "text": "끝났습니다", "system": true}),
    );
    assert_eq!(
        called(&record, "notify").last(),
        Some(&json!({"surface": "acme", "title": "Acme", "body": "끝났습니다"}))
    );
}

/// A pressed notification selects its tab, a refused post shows in `core.notifications` with its operation, and the event
/// `notification-state` gives the authorization ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn an_activated_notification_selects_its_tab_and_the_center_reports_its_state_and_failure() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, Err("center down".to_string()));
    assert_eq!(focused(&shell, cx), json!("main"));
    event(
        &shell,
        cx,
        "notification-activated",
        json!({"surface": "tab-bbbbb1"}),
    );
    assert_eq!(focused(&shell, cx), json!("side"));
    run(&shell, cx, "core.card.focus", json!({"card": "main"}));
    let given = view_call(
        &shell,
        cx,
        &record,
        ("tab-bbbbb1", "plain"),
        (
            1,
            "tab.notify",
            json!({"kind": "error", "title": "실패", "system": true}),
        ),
    );
    assert!(given.is_ok(), "{given:?}");
    assert_eq!(
        notifications(&shell, cx)["error"],
        json!("post: center down")
    );
    event(
        &shell,
        cx,
        "notification-state",
        json!({"authorization": "denied", "error": null}),
    );
    assert_eq!(
        notifications(&shell, cx),
        json!({"authorization": "denied", "error": null, "posted": []})
    );
}

/// While the permission is denied, the tooltip of a tab whose system notice the window keeps ends with the denied line, and so does the
/// tooltip of the tab list button of a card that holds such a tab; a tab without a kept notice and any tab while the permission is not
/// denied show the name alone ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_denied_permission_ends_the_tooltips_of_a_tab_with_a_kept_notice_with_the_denied_line() {
    let mut model = model();
    model.system_notices.kept.insert(
        "tab-bbbbb1".to_string(),
        Kept {
            title: "tab tab-bbbbb1".to_string(),
            body: "the build ended".to_string(),
        },
    );
    let tips = |model: &Model| {
        (
            model.tab_tip("tab-bbbbb1", "tab tab-bbbbb1"),
            model.tab_tip("tab-aaaaa1", "tab tab-aaaaa1"),
            model.tab_list_tip(&["tab-bbbbb1".to_string()], "탭 목록"),
            model.tab_list_tip(&["tab-aaaaa1".to_string()], "탭 목록"),
        )
    };
    model.system_notices.authorization = "denied".to_string();
    assert_eq!(
        tips(&model),
        (
            format!("tab tab-bbbbb1\n{DENIED_LINE}"),
            "tab tab-aaaaa1".to_string(),
            format!("탭 목록\n{DENIED_LINE}"),
            "탭 목록".to_string(),
        )
    );
    assert_eq!(
        DENIED_LINE,
        "System notifications are turned off for this application."
    );
    model.system_notices.authorization = "authorized".to_string();
    assert_eq!(
        tips(&model),
        (
            "tab tab-bbbbb1".to_string(),
            "tab tab-aaaaa1".to_string(),
            "탭 목록".to_string(),
            "탭 목록".to_string(),
        ),
        "the tooltips name the tab alone while the permission is not denied"
    );
}
