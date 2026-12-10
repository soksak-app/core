//! The moves of cards and boundaries on the shown space ([commands](../../../docs/spec/groups.md#commands)): `core.card.move` moves
//! a card beside a target or into a group card and answers the vacated slot of the card, exchanges two content cards and answers the
//! card, joins the tabs of a card to the tab strip of another, and focuses the moved card when the layout changes; `core.boundary.move`
//! and `core.boundary.center` move one line of the grid and answer where it stands. The page and the workbench of the mygo host run
//! the same cases ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// card returns the stored card node id with a tab of plain for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({
        "card": id,
        "data": {
            "activeId": tabs[0],
            "tabs": tabs
                .iter()
                .map(|tab| json!({"id": tab, "plugin": "plain", "title": format!("tab {tab}")}))
                .collect::<Vec<Value>>(),
        },
    })
}

/// model returns the model of the window main that shows the project p, whose active space s1 holds the cut root of the cards main
/// and side.
fn model(root: Value) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = [
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": root}, "leader": "main", "lastCard": 2, "focusedId": null,
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// two returns the x-cut of the cards main, with the tab tab-aaaaaa, and side, with the tabs tab-bbbbbb and tab-cccccc.
fn two() -> Value {
    json!({"cut": "x", "kids": [
        {"share": 0.5, "node": card("main", &["tab-aaaaaa"])},
        {"share": 0.5, "node": card("side", &["tab-bbbbbb", "tab-cccccc"])},
    ]})
}

/// open opens a window of 1200 by 800 whose shell shows model and calls a host that answers every call with null, and draws a frame.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// answer runs command with params as a request of the endpoint does, draws the next frame and returns the answer.
fn answer(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    redraw(cx);
    answered
}

/// apply runs command with params and returns its answer, which must be no error.
fn apply(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) -> Value {
    answer(shell, cx, command, params.clone())
        .unwrap_or_else(|error| panic!("{command} {params}: {error}"))
}

/// layout returns the stored layout of the active space s1 of the shown project.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

// contract: layout.move.focuses-the-moved-card
#[test]
fn a_card_move_focuses_the_moved_card_and_a_move_that_changes_nothing_keeps_the_focus() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(two()));
    let created = apply(
        &shell,
        cx,
        "core.group.create",
        json!({"card": "main", "side": "bottom", "plugin": "plain"}),
    );
    let group = created["group"]
        .as_str()
        .expect("the group card")
        .to_string();
    let added = created["card"]
        .as_str()
        .expect("the added card")
        .to_string();
    let focus = |shell: &Entity<Shell>, cx: &mut VisualTestContext, card: &str| {
        apply(shell, cx, "core.card.focus", json!({"card": card}));
    };
    let focused =
        |shell: &Entity<Shell>, cx: &mut VisualTestContext| layout(shell, cx)["focusedId"].clone();
    focus(&shell, cx, "side");
    let move_added = json!({"card": added, "target": "side", "side": "bottom"});
    let moved = apply(&shell, cx, "core.card.move", move_added.clone());
    assert_eq!(moved["card"], json!(added));
    assert_eq!(
        focused(&shell, cx),
        json!(added),
        "the move focuses the moved card"
    );
    let stored = layout(&shell, cx)["state"].clone();
    focus(&shell, cx, "main");
    assert_eq!(
        apply(&shell, cx, "core.card.move", move_added),
        moved,
        "the repeat answers the same"
    );
    assert_eq!(
        layout(&shell, cx)["state"],
        stored,
        "the repeat changes nothing"
    );
    assert_eq!(
        focused(&shell, cx),
        json!("main"),
        "a move that changes nothing keeps the focus"
    );
    // The move answers the vacated slot of the card, so a repeat with the reply is no change.
    assert_eq!(apply(&shell, cx, "core.card.move", moved.clone()), moved);
    assert_eq!(layout(&shell, cx)["state"], stored);

    let grouped = apply(
        &shell,
        cx,
        "core.group.create",
        json!({"card": "side", "side": "bottom", "plugin": "plain"}),
    );
    let outer = grouped["group"]
        .as_str()
        .expect("the second group card")
        .to_string();
    focus(&shell, cx, "main");
    let moved = apply(
        &shell,
        cx,
        "core.card.move",
        json!({"card": outer, "target": "main", "side": "bottom"}),
    );
    assert_eq!(moved["card"], json!(outer));
    assert_eq!(
        focused(&shell, cx),
        json!("side"),
        "the move of a group card focuses the first content card inside it"
    );
    assert_ne!(group, outer);
}

#[gpui_kit::test]
fn a_move_to_the_centre_exchanges_two_cards_and_answers_the_card(app: &mut TestAppContext) {
    let (shell, cx) = open(app, model(two()));
    let exchanged = apply(
        &shell,
        cx,
        "core.card.move",
        json!({"card": "main", "target": "side", "side": "centre"}),
    );
    assert_eq!(exchanged, json!({"card": "main"}));
    let kids = layout(&shell, cx)["state"]["root"]["kids"].clone();
    assert_eq!(
        (
            kids[0]["node"]["card"].clone(),
            kids[1]["node"]["card"].clone()
        ),
        (json!("side"), json!("main"))
    );
    assert_eq!(layout(&shell, cx)["focusedId"], "main");
}

#[gpui_kit::test]
fn a_strip_join_moves_every_tab_into_the_target_and_closes_the_card(app: &mut TestAppContext) {
    let (shell, cx) = open(app, model(two()));
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.move",
            json!({"card": "side", "target": "main", "side": "strip"})
        ),
        Err("index is required with side strip".to_string())
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.move",
            json!({"card": "side", "target": "main", "side": "strip", "index": 2})
        ),
        Err("index 2 is outside the tabs of card main, 0 to 1".to_string())
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.move",
            json!({"card": "side", "target": "main", "side": "left", "index": 0})
        ),
        Err("index is given with side strip only".to_string())
    );
    let joined = apply(
        &shell,
        cx,
        "core.card.move",
        json!({"card": "side", "target": "main", "side": "strip", "index": 0}),
    );
    assert_eq!(joined, json!({"card": "main"}));
    let stored = layout(&shell, cx);
    let root = &stored["state"]["root"];
    assert_eq!(root["card"], "main", "the joined card is closed");
    let tabs: Vec<Value> = root["data"]["tabs"]
        .as_array()
        .expect("the tabs")
        .iter()
        .map(|tab| tab["id"].clone())
        .collect();
    assert_eq!(
        tabs,
        [
            json!("tab-bbbbbb"),
            json!("tab-cccccc"),
            json!("tab-aaaaaa")
        ]
    );
    assert_eq!(root["data"]["activeId"], "tab-bbbbbb");
    assert_eq!(stored["focusedId"], "main");
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.move",
            json!({"card": "side", "target": "main", "side": "strip", "index": 0})
        ),
        Err("card side is not in the layout of window main".to_string()),
        "a repeat fails with the missing card"
    );
}

#[gpui_kit::test]
fn a_boundary_moves_and_centres_and_answers_where_it_stands(app: &mut TestAppContext) {
    let (shell, cx) = open(app, model(two()));
    let start = apply(
        &shell,
        cx,
        "core.boundary.center",
        json!({"axis": "x", "line": 1}),
    )["position"]
        .as_f64()
        .expect("the position");
    let moved = apply(
        &shell,
        cx,
        "core.boundary.move",
        json!({"axis": "x", "line": 1, "position": start - 100.}),
    );
    let at = moved["position"].as_f64().expect("the moved position");
    assert!(
        (at - (start - 100.)).abs() < 1e-9,
        "the line stands at {at}"
    );
    let first = layout(&shell, cx)["state"]["root"]["kids"][0]["share"]
        .as_f64()
        .expect("the share");
    assert!(first < 0.5, "the line moved left: {first}");
    let centred = apply(
        &shell,
        cx,
        "core.boundary.center",
        json!({"axis": "x", "line": 1}),
    )["position"]
        .as_f64()
        .expect("the centred position");
    assert!(
        (centred - start).abs() < 1e-9,
        "the centred line stands at {centred}"
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.boundary.move",
            json!({"axis": "y", "line": 1, "position": 10})
        ),
        Err("no y boundary at line 1".to_string())
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.boundary.center",
            json!({"axis": "x", "line": 0})
        ),
        Err("no x boundary at line 0".to_string())
    );
}

/// `core.grid.size` gives a content card its size in points on an axis, which the stored layout keeps, and fails with `cannot size
/// <card> on <axis>` for a card that the grid does not hold, an axis other than x or y and a size below zero, as the page sets the size
/// on its grid.
#[gpui_kit::test]
fn core_grid_size_sets_the_size_of_a_card(app: &mut TestAppContext) {
    let (shell, cx) = open(app, model(two()));
    assert_eq!(
        apply(
            &shell,
            cx,
            "core.grid.size",
            json!({"card": "side", "axis": "x", "size": 300})
        ),
        Value::Null
    );
    assert_eq!(
        layout(&shell, cx)["state"]["root"]["kids"][1]["node"]["width"],
        json!(300.0)
    );
    for (params, error) in [
        (
            json!({"card": "nope", "axis": "x", "size": 300}),
            "cannot size nope on x",
        ),
        // The schema of the command names the axes x and y, so the registry refuses another axis before the command runs
        // (docs/spec/exposure.md#command-parameters).
        (
            json!({"card": "side", "axis": "z", "size": 300}),
            "invalid params for core.grid.size",
        ),
        (
            json!({"card": "side", "axis": "y", "size": -1}),
            "cannot size side on y",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.grid.size", params.clone()),
            Err(error.to_string()),
            "{params}"
        );
    }
}
