//! `core.card.get {card}`, the one query of the state of a card ([status and queries](../../../docs/spec/groups.md#status-and-queries)):
//! a content card with its active tab, its tabs with the summary statuses of their views and its group path, a group card with its
//! group path, the focus level and its group, and the refusals of a window sidebar and of an id that is no card.

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
    view_calls::Registration,
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// card returns the stored content card id with a tab of notes for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({
        "card": id,
        "data": {
            "activeId": tabs[0],
            "tabs": tabs
                .iter()
                .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "origin": {"directory": null}}))
                .collect::<Vec<Value>>(),
        },
    })
}

/// model returns the window main that shows the project p, whose active space holds the group card g (titled with the fixture title) with the cards a and b
/// inside it, a leading and focused, beside the card c; the common settings link a set to the left side, so the window holds the
/// window sidebar left. The plugin notes declares the status notes.state with summary true, and registered holds the registrations of
/// the views.
fn model(registered: &[(&str, &str, &str)]) -> Model {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"status": [
            {"name": "notes.state", "description": "The state.", "schema": {"type": "object"}, "summary": true},
            {"name": "notes.lines", "description": "The lines.", "schema": {"type": "array"}},
        ]},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert(
        "sets".into(),
        json!([{"id": "s1", "title": "Files", "sections": [], "layout": "tabs"}]),
    );
    model.common.insert(
        "links".into(),
        json!([{"place": "left", "plugin": null, "set": "s1"}]),
    );
    let layout = json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.6, "node": {"box": "g", "data": {"name": "작업", "leader": "a"}, "inner": {"cut": "y", "kids": [
                {"share": 0.5, "node": card("a", &["a1", "a2"])},
                {"share": 0.5, "node": card("b", &["b1"])},
            ]}}},
            {"share": 0.4, "node": card("c", &["c1"])},
        ]}},
        "leader": "g", "lastCard": 3, "focusedId": "a",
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
    model.registrations = registered
        .iter()
        .map(|(surface, kind, name)| Registration {
            surface: surface.to_string(),
            generation: 1,
            kind: kind.to_string(),
            name: name.to_string(),
        })
        .collect();
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record and draws a frame. A
/// view answers the forward of `exposure.snapshot` with snapshot; the host answers every other call with null.
fn open(
    app: &mut TestAppContext,
    model: Model,
    snapshot: Value,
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
            "exposureForward" if argument["method"] == "exposure.snapshot" => {
                Ok(json!({"result": snapshot.clone()}))
            }
            // The host answers a layout preparation with its ticket and placements, which the placement needs to hold the surfaces.
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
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
}

/// get sends the exposure request `command.run` id of `core.card.get {card}` to the window, draws the frames that follow it, and
/// returns the reply that the window sent for it through `exposureReply`, or None while the request waits.
fn get(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    id: u64,
    card: &str,
) -> Option<Value> {
    let request = json!({"id": id, "method": "command.run", "params": {
        "name": "core.card.get", "params": {"card": card}, "caller": {"kind": "outside"},
    }});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    settle(cx);
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| name == "exposureReply")
        .find_map(|(_, sent)| {
            let reply: Value = serde_json::from_str(sent.as_str()?).ok()?;
            (reply["id"] == json!(id)).then_some(reply)
        })
}

/// A content card answers its active tab, its tabs in tab order with the empty status of views that registered no summary status, and
/// its group path from the outermost group card; a card of the root level has the empty path.
#[test]
fn a_content_card_answers_its_active_tab_its_tabs_and_its_group_path() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&[]), json!({}));
    assert_eq!(
        get(&shell, cx, &record, 7, "a").map(|reply| reply["result"].clone()),
        Some(
            json!({"card": "a", "activeTab": "a1", "groups": [{"card": "g", "name": "작업"}], "tabs": [
                {"tab": "a1", "plugin": "notes", "status": {}},
                {"tab": "a2", "plugin": "notes", "status": {}},
            ]})
        )
    );
    assert_eq!(
        get(&shell, cx, &record, 8, "c").map(|reply| reply["result"].clone()),
        Some(
            json!({"card": "c", "activeTab": "c1", "groups": [], "tabs": [
                {"tab": "c1", "plugin": "notes", "status": {}},
            ]})
        )
    );
}

/// A group card answers its group path, the number of levels from the focused card up to it and its group with the level, the leader
/// and the members of its level.
#[test]
fn a_group_card_answers_its_path_its_focus_level_and_its_group() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&[]), json!({}));
    assert_eq!(
        get(&shell, cx, &record, 7, "g").map(|reply| reply["result"].clone()),
        Some(json!({"card": "g", "groups": [], "focus": 1,
            "group": {"name": "작업", "level": 1, "leader": "a", "members": ["a", "b"]}}))
    );
}

/// A window sidebar and an id that is no card of the shown space are refused with the texts of the specification.
#[test]
fn a_window_sidebar_and_an_id_that_is_no_card_are_refused() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model(&[]), json!({}));
    assert_eq!(
        get(&shell, cx, &record, 7, "left").map(|reply| reply["error"]["message"].clone()),
        Some(json!("card left is a window sidebar"))
    );
    assert_eq!(
        get(&shell, cx, &record, 8, "card-9").map(|reply| reply["error"]["message"].clone()),
        Some(json!("card card-9 is not in the layout of window main"))
    );
}

/// A tab whose view registered a status that its plugin declares with summary true carries the value that its view answers in the
/// window snapshot; a status without summary stays out ([entry fields](../../../docs/spec/exposure.md#entry-fields)).
#[test]
fn a_tab_carries_the_summary_statuses_that_its_view_answers() {
    let mut app = TestAppContext::single();
    let snapshot = json!({"status": [
        {"name": "notes.state", "description": "The state.", "summary": true, "value": {"rows": 3}},
        {"name": "notes.lines", "description": "The lines.", "value": ["x"]},
    ], "commands": [], "element": []});
    let registered = [
        ("c1", "status", "notes.state"),
        ("c1", "status", "notes.lines"),
    ];
    let (shell, cx, record) = open(&mut app, model(&registered), snapshot);
    assert_eq!(
        get(&shell, cx, &record, 7, "c").map(|reply| reply["result"].clone()),
        Some(
            json!({"card": "c", "activeTab": "c1", "groups": [], "tabs": [
                {"tab": "c1", "plugin": "notes", "status": {"notes.state": {"rows": 3}}},
            ]})
        )
    );
}
