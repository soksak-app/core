//! The move of a tab on the shown space ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)):
//! `core.tab.move {tab, card, zone, index?}` moves a tab into the tab strip of a content card at an index or to the end of its tabs,
//! or into a new card beside a node, the only tab of a card moving its card, and answers its target as resolved after the move
//! ([idempotency](../../../docs/spec/groups.md#idempotency)).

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

/// model returns the model of the window main that shows the project p, whose active space s1 holds the x-cut of the cards main,
/// with the tab tab-aaaaaa, and side, with the tabs tab-bbbbbb and tab-cccccc.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = [
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let root = json!({"cut": "x", "kids": [
        {"share": 0.5, "node": card("main", &["tab-aaaaaa"])},
        {"share": 0.5, "node": card("side", &["tab-bbbbbb", "tab-cccccc"])},
    ]});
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

/// open opens a window of 1200 by 800 whose shell shows the model and calls a host that answers every call with null, and draws a
/// frame.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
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
    let model = model();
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

/// moved runs `core.tab.move` with params as a request of the endpoint does, draws the next frame and returns the answer.
fn moved(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer("core.tab.move", &params, cx)));
    redraw(cx);
    answered
}

/// layout returns the stored layout of the active space s1 of the shown project.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

/// tabs returns the ids of the tabs of the card node and its active id.
fn tabs(node: &Value) -> (Vec<String>, Value) {
    let ids = node["data"]["tabs"]
        .as_array()
        .expect("the tabs")
        .iter()
        .map(|tab| tab["id"].as_str().expect("an id").to_string())
        .collect();
    (ids, node["data"]["activeId"].clone())
}

/// A move refuses a list of cards with the zone centre or strip, the zone strip without an index, an index with another zone, an
/// index outside the tabs of the card other than the tab and, by the params schema, an unknown zone, and changes nothing.
#[gpui_kit::test]
fn a_move_refuses_a_wrong_zone_or_index(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    let before = layout(&shell, cx);
    let refusals = [
        (
            json!({"tab": "tab-aaaaaa", "card": ["main", "side"], "zone": "centre"}),
            "tab tab-aaaaaa moves to the centre of one card, not of main, side",
        ),
        (
            json!({"tab": "tab-aaaaaa", "card": "side", "zone": "strip"}),
            "index is required with zone strip",
        ),
        (
            json!({"tab": "tab-aaaaaa", "card": "side", "zone": "left", "index": 0}),
            "index is given with zone strip only",
        ),
        (
            json!({"tab": "tab-aaaaaa", "card": "side", "zone": "strip", "index": 3}),
            "index 3 is outside the tabs of card side, 0 to 2",
        ),
        (
            json!({"tab": "tab-aaaaaa", "card": "side", "zone": "middle"}),
            "invalid params for core.tab.move",
        ),
    ];
    for (params, error) in refusals {
        assert_eq!(moved(&shell, cx, params), Err(error.to_string()));
    }
    assert_eq!(layout(&shell, cx), before);
}

/// A tab that joins the tab strip of another card at an index is the selected tab there and is answered by that card with the zone
/// strip and its index, so a repeat with the answer changes nothing; a tab that joins the centre goes to the end of the tabs, and a
/// move in the strip of its own card reorders the tabs.
#[gpui_kit::test]
fn a_tab_joins_a_strip_or_the_centre_of_a_card(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    let answer = moved(
        &shell,
        cx,
        json!({"tab": "tab-cccccc", "card": "main", "zone": "strip", "index": 0}),
    )
    .expect("the join");
    assert_eq!(
        answer,
        json!({"tab": "tab-cccccc", "card": "main", "zone": "strip", "index": 0})
    );
    let stored = layout(&shell, cx);
    let kids = &stored["state"]["root"]["kids"];
    assert_eq!(
        tabs(&kids[0]["node"]),
        (
            vec!["tab-cccccc".into(), "tab-aaaaaa".into()],
            json!("tab-cccccc")
        )
    );
    assert_eq!(
        tabs(&kids[1]["node"]),
        (vec!["tab-bbbbbb".into()], json!("tab-bbbbbb"))
    );
    assert_eq!(stored["focusedId"], "main");
    assert_eq!(moved(&shell, cx, answer.clone()), Ok(answer), "a repeat");
    assert_eq!(layout(&shell, cx), stored, "a repeat changes nothing");

    let answer = moved(
        &shell,
        cx,
        json!({"tab": "tab-cccccc", "card": "main", "zone": "strip", "index": 1}),
    )
    .expect("the reorder");
    assert_eq!(
        answer,
        json!({"tab": "tab-cccccc", "card": "main", "zone": "strip", "index": 1})
    );
    assert_eq!(
        tabs(&layout(&shell, cx)["state"]["root"]["kids"][0]["node"]).0,
        ["tab-aaaaaa", "tab-cccccc"]
    );

    let answer = moved(
        &shell,
        cx,
        json!({"tab": "tab-aaaaaa", "card": "main", "zone": "centre"}),
    )
    .expect("the centre");
    assert_eq!(
        answer,
        json!({"tab": "tab-aaaaaa", "card": "main", "zone": "strip", "index": 1})
    );
}

/// A tab that shares its card moves into a new card beside the target and is answered by the vacated slot of that card; the only
/// tab of a card moves its card, which keeps its id, and the only tab that joins another card closes its card.
#[gpui_kit::test]
fn a_tab_moves_to_a_side_in_a_new_card_or_with_its_card(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    let answer = moved(
        &shell,
        cx,
        json!({"tab": "tab-cccccc", "card": "side", "zone": "right"}),
    )
    .expect("the move to a side");
    assert_eq!(
        answer,
        json!({"tab": "tab-cccccc", "card": "side", "zone": "right"})
    );
    let stored = layout(&shell, cx);
    let kids = stored["state"]["root"]["kids"]
        .as_array()
        .expect("the kids")
        .clone();
    let cards: Vec<&Value> = kids.iter().map(|kid| &kid["node"]["card"]).collect();
    assert_eq!(cards, [&json!("main"), &json!("side"), &json!("card-3")]);
    assert_eq!(
        tabs(&kids[2]["node"]),
        (vec!["tab-cccccc".into()], json!("tab-cccccc"))
    );
    assert_eq!(stored["focusedId"], "card-3");
    assert_eq!(moved(&shell, cx, answer.clone()), Ok(answer), "a repeat");
    assert_eq!(layout(&shell, cx), stored, "a repeat changes nothing");

    let answer = moved(
        &shell,
        cx,
        json!({"tab": "tab-aaaaaa", "card": "card-3", "zone": "right"}),
    )
    .expect("the move of the only tab");
    assert_eq!(
        answer,
        json!({"tab": "tab-aaaaaa", "card": "card-3", "zone": "right"})
    );
    let cards: Vec<Value> = layout(&shell, cx)["state"]["root"]["kids"]
        .as_array()
        .expect("the kids")
        .iter()
        .map(|kid| kid["node"]["card"].clone())
        .collect();
    assert_eq!(cards, [json!("side"), json!("card-3"), json!("main")]);

    moved(
        &shell,
        cx,
        json!({"tab": "tab-aaaaaa", "card": "side", "zone": "strip", "index": 0}),
    )
    .expect("the join of the only tab");
    let cards: Vec<Value> = layout(&shell, cx)["state"]["root"]["kids"]
        .as_array()
        .expect("the kids")
        .iter()
        .map(|kid| kid["node"]["card"].clone())
        .collect();
    assert_eq!(
        cards,
        [json!("side"), json!("card-3")],
        "the card that its only tab left closes"
    );
}
