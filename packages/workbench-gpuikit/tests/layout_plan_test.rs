//! `core.layout.plan` answers whether an arrangement of the active space can be built in its plane and what it would be, and
//! `core.layout.apply` builds it in one command, as [planning an arrangement](../../../docs/spec/cli.md#planning-an-arrangement)
//! states them. The page and the workbench of the mygo host run the same cases
//! ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// TERM is the plugin whose tab params are `{name}`, and PLAIN the plugin that declares no tab params.
const TERM: &str = "term";
const PLAIN: &str = "plain";

/// manifests are the plugins of the window.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": TERM, "name": "Term", "mark": "T", "icon": r#"<path d="M2 2h12"/>"#, "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "params": {"type": "object", "properties": {"name": {"type": "string"}}},
        }}),
        json!({"id": PLAIN, "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ]
}

/// tab returns a stored tab id of plugin with params, which null omits.
fn tab(id: &str, plugin: &str, params: Value) -> Value {
    let mut tab = json!({"id": id, "plugin": plugin, "title": format!("tab {id}")});
    if !params.is_null() {
        tab["params"] = params;
    }
    tab
}

/// card returns the stored card node id with tabs, the first active.
fn card(id: &str, tabs: Vec<Value>) -> Value {
    let active = tabs[0]["id"].clone();
    json!({"card": id, "data": {"activeId": active, "tabs": tabs}})
}

/// row returns a stored cut along x of the nodes with equal shares.
fn row(nodes: Vec<Value>) -> Value {
    let share = 1.0 / nodes.len() as f64;
    json!({"cut": "x", "kids": nodes.into_iter().map(|node| json!({"share": share, "node": node})).collect::<Vec<_>>()})
}

/// model returns the model of the window main that shows the project p: its active space s1 holds root, led and focused by
/// leader, and its space s2 the card far with the tab tab-ffffff.
fn model(root: Value, leader: &str) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": PLAIN, "title": "Plain"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    let far = card("far", vec![tab("tab-ffffff", PLAIN, Value::Null)]);
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": {"root": root}, "leader": leader, "lastCard": 1, "focusedId": leader}},
                {"id": "s2", "title": "space 2", "layout": {"state": {"root": far}, "leader": "far", "lastCard": 1, "focusedId": null}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// single returns the model whose space holds the one card main with the tab tab-aaaaa1 of plain.
fn single() -> Model {
    model(
        card("main", vec![tab("tab-aaaaa1", PLAIN, Value::Null)]),
        "main",
    )
}

/// pair returns the model whose space holds the card a with the tab tab-aaaaa1 beside the card b with the tab tab-aaaaa2.
fn pair() -> Model {
    model(
        row(vec![
            card("a", vec![tab("tab-aaaaa1", PLAIN, Value::Null)]),
            card("b", vec![tab("tab-aaaaa2", PLAIN, Value::Null)]),
        ]),
        "a",
    )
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
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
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

/// run runs command with params as a request of the endpoint does, draws the next frame and returns the answer.
fn run(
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

/// plan runs `core.layout.plan` with params and returns its answer.
fn plan(shell: &Entity<Shell>, cx: &mut VisualTestContext, params: Value) -> Value {
    run(shell, cx, "core.layout.plan", params.clone())
        .unwrap_or_else(|error| panic!("core.layout.plan {params}: {error}"))
}

/// twice applies `core.layout.apply` with params twice, asserts that both applications answer the same and leave the same layout,
/// and returns the answer.
fn twice(shell: &Entity<Shell>, cx: &mut VisualTestContext, params: Value) -> Value {
    let first = run(shell, cx, "core.layout.apply", params.clone());
    let after = layout(shell, cx);
    let second = run(shell, cx, "core.layout.apply", params.clone());
    assert_eq!(
        first, second,
        "the two applications of core.layout.apply {params}"
    );
    assert_eq!(
        after,
        layout(shell, cx),
        "the second application of {params} changed the layout"
    );
    first.unwrap_or_else(|error| panic!("core.layout.apply {params}: {error}"))
}

/// layout returns the stored layout of the active space s1 of the shown project.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

/// planned lists the cards of a plan as [card, tab ids] in reading order.
fn planned(cards: &Value) -> Vec<(Value, Vec<Value>)> {
    cards
        .as_array()
        .expect("the cards of a plan")
        .iter()
        .map(|card| {
            let tabs = card["tabs"].as_array().expect("the tabs of a card");
            (
                card["card"].clone(),
                tabs.iter().map(|tab| tab["tab"].clone()).collect(),
            )
        })
        .collect()
}

/// rows returns the number of the cards of each row of planned cards, by their top edge.
fn rows(cards: &Value) -> Vec<usize> {
    let mut rows: Vec<(i64, usize)> = Vec::new();
    for card in cards.as_array().expect("the cards of a plan") {
        let top = card["frame"]["y"]
            .as_f64()
            .expect("the top of a frame")
            .round() as i64;
        match rows.iter_mut().find(|(at, _)| *at == top) {
            Some((_, count)) => *count += 1,
            None => rows.push((top, 1)),
        }
    }
    rows.into_iter().map(|(_, count)| count).collect()
}

/// terminals returns count cards of the tree, each with one new tab of term.
fn terminals(count: usize) -> Vec<Value> {
    (0..count)
        .map(|_| json!({"tabs": [{"plugin": TERM}]}))
        .collect()
}

/// number returns the member key of value as a number.
fn number(value: &Value, key: &str) -> f64 {
    value[key]
        .as_f64()
        .unwrap_or_else(|| panic!("{value} has no number {key}"))
}

/// groups returns the group cards of the stored layout as [id, name, number of members] in the order of the tree.
fn groups(layout: &Value) -> Vec<(String, String, usize)> {
    fn members(node: &Value) -> usize {
        match node["kids"].as_array() {
            Some(kids) => kids.iter().map(|kid| members(&kid["node"])).sum(),
            None => 1,
        }
    }
    fn visit(node: &Value, found: &mut Vec<(String, String, usize)>) {
        if let Some(id) = node["box"].as_str() {
            let name = node["data"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            found.push((id.to_string(), name, members(&node["inner"])));
            visit(&node["inner"], found);
        }
        for kid in node["kids"].as_array().into_iter().flatten() {
            visit(&kid["node"], found);
        }
    }
    let mut found = Vec::new();
    visit(&layout["state"]["root"], &mut found);
    found
}

// contract: layout.plan.count-grid
#[test]
fn a_plan_of_a_count_answers_the_most_even_grid_of_feasible_cards_and_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, single());
    let before = layout(&shell, cx);
    let answer = plan(&shell, cx, json!({"count": 10, "plugin": TERM}));
    assert_eq!(layout(&shell, cx), before);
    assert_eq!(
        [
            &answer["feasible"],
            &answer["reason"],
            &answer["needed"],
            &answer["proposal"]
        ],
        [&json!(true), &Value::Null, &Value::Null, &Value::Null],
        "{answer}"
    );
    // The rows of the grid hold 10 cards, the larger rows first and no two rows differing by more than one card.
    let counts = rows(&answer["cards"]);
    assert_eq!(counts.iter().sum::<usize>(), 10);
    assert!(
        counts
            .windows(2)
            .all(|pair| pair[0] >= pair[1] && pair[0] - pair[1] <= 1),
        "{counts:?}"
    );
    let (minimum, frames) = (
        &answer["minimum"],
        answer["cards"].as_array().expect("the cards"),
    );
    assert!(frames.iter().all(|card| {
        number(&card["frame"], "width") >= number(minimum, "width")
            && number(&card["frame"], "height") >= number(minimum, "height")
    }));
    let mut expected = vec![(json!("main"), vec![Value::Null, json!("tab-aaaaa1")])];
    expected.extend((1..10).map(|_| (Value::Null, vec![Value::Null])));
    assert_eq!(planned(&answer["cards"]), expected);
    assert_eq!(
        [&answer["kept"], &answer["closed"]],
        [&json!(["tab-aaaaa1"]), &json!([])]
    );
    // The tree is the tree of an apply: the kept tab is an entry {tab} of the first card.
    let first = match counts.len() {
        1 => answer["tree"]["children"][0].clone(),
        _ => answer["tree"]["children"][0]["children"][0].clone(),
    };
    assert_eq!(
        first,
        json!({"tabs": [{"plugin": TERM, "params": null}, {"tab": "tab-aaaaa1"}], "active": 0})
    );
}

// contract: layout.apply.builds-once
#[test]
fn an_apply_applied_twice_builds_the_plan_once_and_keeps_the_tab_of_the_plane() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, single());
    let answer = plan(&shell, cx, json!({"count": 10, "plugin": TERM}));
    let applied = twice(&shell, cx, json!({"tree": answer["tree"]}));
    let frames = |cards: &Value| -> Vec<Value> {
        cards
            .as_array()
            .expect("the cards")
            .iter()
            .map(|card| card["frame"].clone())
            .collect()
    };
    assert_eq!(frames(&applied["cards"]), frames(&answer["cards"]));
    assert_eq!(applied["cards"][0]["card"], "main");
    assert!(
        planned(&applied["cards"])
            .iter()
            .all(|(card, tabs)| !card.is_null() && tabs.iter().all(|tab| !tab.is_null()))
    );
    assert_eq!(layout(&shell, cx)["focusedId"], "main");
    // The cards of a row are drawn at one width, and the rows at one height.
    let cards = applied["cards"].as_array().expect("the cards");
    let height = number(&cards[0]["frame"], "height");
    for card in cards {
        assert!(
            (number(&card["frame"], "height") - height).abs() < 1e-6,
            "{card}"
        );
        let peers = cards
            .iter()
            .filter(|other| other["frame"]["y"] == card["frame"]["y"]);
        assert!(peers.into_iter().all(|other| {
            (number(&other["frame"], "width") - number(&card["frame"], "width")).abs() < 1e-6
        }));
    }
    let main = &applied["cards"][0];
    assert_eq!(main["tabs"][1]["tab"], "tab-aaaaa1");
    assert_eq!(main["active"], 0);
    // A repeated plan of the count takes the tabs that the apply made and keeps every card.
    let again = plan(&shell, cx, json!({"count": 10, "plugin": TERM}));
    assert_eq!(planned(&again["cards"]), planned(&applied["cards"]));
    assert_eq!(
        [&again["kept"], &again["closed"]],
        [&json!(["tab-aaaaa1"]), &json!([])]
    );
}

// contract: layout.plan.below-the-minimum
#[test]
fn a_plan_below_the_minimum_states_the_card_the_plane_it_needs_and_the_nearest_grid() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, single());
    let before = layout(&shell, cx);
    let tree = json!({"direction": "row", "children": terminals(30)});
    let answer = plan(&shell, cx, json!({"tree": tree}));
    assert_eq!(answer["feasible"], false);
    let (frame, minimum, needed, plane) = (
        &answer["cards"][0]["frame"],
        &answer["minimum"],
        &answer["needed"],
        &answer["plane"],
    );
    let round = |value: &Value, key: &str| number(value, key).round();
    assert_eq!(
        answer["reason"],
        format!(
            "card 1 of the tree would be {} × {} points, below the minimum {} × {} points; the tree needs a plane of {} × {} points and the plane is {} × {} points",
            round(frame, "width"),
            round(frame, "height"),
            round(minimum, "width"),
            round(minimum, "height"),
            number(needed, "width"),
            number(needed, "height"),
            round(plane, "width"),
            round(plane, "height"),
        )
    );
    assert!(number(needed, "width") > number(plane, "width"));
    let proposal = &answer["proposal"];
    let counts = rows(&proposal["cards"]);
    assert_eq!(counts.iter().sum::<usize>(), 30);
    assert!(
        counts
            .windows(2)
            .all(|pair| pair[0] >= pair[1] && pair[0] - pair[1] <= 1),
        "{counts:?}"
    );
    assert_eq!(planned(&proposal["cards"]), planned(&answer["cards"]));
    assert_eq!(
        run(&shell, cx, "core.layout.apply", json!({"tree": tree})),
        Err(answer["reason"].as_str().unwrap_or_default().to_string())
    );
    assert_eq!(layout(&shell, cx), before);
    // A row of more cards than the corridors of the plane leave room for has cards without extent, and states the plane.
    let crowded = plan(
        &shell,
        cx,
        json!({"tree": {"direction": "row", "children": terminals(400)}}),
    );
    assert_eq!(
        [
            &crowded["feasible"],
            &crowded["reason"],
            &crowded["needed"],
            &crowded["cards"]
        ],
        [
            &json!(false),
            &json!(format!(
                "the cards of the tree have no extent in the plane of {} × {} points",
                round(plane, "width"),
                round(plane, "height")
            )),
            &Value::Null,
            &json!([]),
        ]
    );
    // The proposal is the most even grid of the largest count that fits, whose last card takes the entries of the rest.
    let proposed = crowded["proposal"]["cards"]
        .as_array()
        .expect("the cards of the proposal");
    let entries: usize = proposed
        .iter()
        .map(|card| card["tabs"].as_array().map_or(0, Vec::len))
        .sum();
    assert_eq!(entries, 401, "400 new tabs and the kept tab");
    assert!(proposed.iter().all(|card| {
        number(&card["frame"], "width") >= number(minimum, "width")
            && number(&card["frame"], "height") >= number(minimum, "height")
    }));
    assert_eq!(layout(&shell, cx), before);
}

// contract: layout.apply.moves-existing-tabs
#[test]
fn an_apply_moves_each_existing_tab_into_its_card_and_closes_only_what_close_names() {
    let mut app = TestAppContext::single();
    let a = card(
        "a",
        vec![
            tab("tab-aaaaa1", PLAIN, Value::Null),
            tab("tab-aaaaa2", TERM, json!({"name": "s"})),
        ],
    );
    let mut a = a;
    // The text size of a card is part of its data, which a kept card keeps.
    a["data"]["textSize"] = json!(1.25);
    let (shell, cx) = open(
        &mut app,
        model(
            row(vec![
                a,
                card("b", vec![tab("tab-aaaaa3", PLAIN, Value::Null)]),
            ]),
            "a",
        ),
    );
    let tree = json!({"direction": "column", "children": [
        {"tabs": [{"tab": "tab-aaaaa3"}]},
        {"tabs": [{"plugin": TERM, "params": {"name": "s"}}, {"tab": "tab-aaaaa1"}], "active": 1},
    ]});
    let applied = twice(&shell, cx, json!({"tree": tree}));
    assert_eq!(
        planned(&applied["cards"]),
        [
            (json!("b"), vec![json!("tab-aaaaa3")]),
            (json!("a"), vec![json!("tab-aaaaa2"), json!("tab-aaaaa1")]),
        ]
    );
    let stored = layout(&shell, cx);
    let root = &stored["state"]["root"];
    assert_eq!(root["cut"], "y");
    assert_eq!(root["kids"][1]["node"]["card"], "a");
    assert_eq!(root["kids"][1]["node"]["data"]["textSize"], 1.25);
    assert_eq!(root["kids"][1]["node"]["data"]["activeId"], "tab-aaaaa1");
    let closed = run(
        &shell,
        cx,
        "core.layout.apply",
        json!({"tree": {"tabs": [{"tab": "tab-aaaaa2"}]}, "close": true}),
    )
    .expect("the apply that closes");
    assert_eq!(
        [
            planned(&closed["cards"]).len(),
            closed["kept"].as_array().map_or(9, Vec::len)
        ],
        [1, 0]
    );
    assert_eq!(
        planned(&closed["cards"])[0],
        (json!("a"), vec![json!("tab-aaaaa2")])
    );
    assert_eq!(closed["closed"], json!(["tab-aaaaa3", "tab-aaaaa1"]));
    assert_eq!(layout(&shell, cx)["state"]["root"]["card"], "a");
}

/// An apply with `close: true` that would close a tab with changes that are not saved fails and changes nothing; without `close` it
/// keeps that tab and applies ([acting on a layout](../../../docs/spec/cli.md#planning-an-arrangement)).
// contract: layout.apply.moves-existing-tabs
#[test]
fn an_apply_that_would_close_a_modified_tab_fails_and_changes_nothing() {
    let mut app = TestAppContext::single();
    let mut model = model(
        row(vec![
            card("a", vec![tab("tab-aaaaa1", PLAIN, Value::Null)]),
            card("b", vec![tab("tab-aaaaa3", PLAIN, Value::Null)]),
        ]),
        "a",
    );
    model.set_modified("tab-aaaaa3", true);
    let (shell, cx) = open(&mut app, model);
    let before = layout(&shell, cx);
    let tree = json!({"tabs": [{"tab": "tab-aaaaa1"}]});
    assert_eq!(
        run(
            &shell,
            cx,
            "core.layout.apply",
            json!({"tree": tree, "close": true})
        ),
        Err("tab tab-aaaaa3 has changes that are not saved".to_string())
    );
    assert_eq!(layout(&shell, cx), before);
    let kept = run(&shell, cx, "core.layout.apply", json!({"tree": tree}))
        .expect("the apply that keeps the modified tab");
    assert_eq!(kept["kept"], json!(["tab-aaaaa3"]));
}

// contract: layout.plan.refusals
#[test]
fn a_plan_that_cannot_resolve_its_tree_states_the_reason_and_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, pair());
    let before = layout(&shell, cx);
    for (tree, reason) in [
        (
            json!({"tabs": [{"tab": "tab-zzzzzz"}]}),
            "tab tab-zzzzzz is not a tab of the active space",
        ),
        (
            json!({"tabs": [{"tab": "tab-ffffff"}]}),
            "tab tab-ffffff is not a tab of the active space",
        ),
        (
            json!({"direction": "row", "children": [{"tabs": [{"tab": "tab-aaaaa1"}]}, {"tabs": [{"tab": "tab-aaaaa1"}]}]}),
            "tab tab-aaaaa1 stands twice in the tree",
        ),
        (
            json!({"tabs": [{"plugin": "nothing"}]}),
            "unknown plugin nothing",
        ),
        (
            json!({"tabs": [{"plugin": PLAIN, "params": {"name": "x"}}]}),
            "plugin plain declares no tab params",
        ),
        (
            json!({"direction": "row", "children": [{"tabs": [{"tab": "tab-aaaaa1"}]}]}),
            "tree.children must hold at least two nodes",
        ),
    ] {
        let answer = plan(&shell, cx, json!({"tree": tree}));
        assert_eq!(
            [&answer["feasible"], &answer["reason"]],
            [&json!(false), &json!(reason)]
        );
        assert_eq!(
            run(&shell, cx, "core.layout.apply", json!({"tree": tree})),
            Err(reason.to_string())
        );
        assert_eq!(layout(&shell, cx), before, "{reason}");
    }
    for (params, error) in [
        (
            json!({"tree": {"tabs": [{"tab": "tab-aaaaa1"}]}, "count": 2}),
            "core.layout.plan takes tree or count with plugin, not both",
        ),
        (
            json!({"count": 2}),
            "core.layout.plan needs tree, or count with plugin",
        ),
        (
            json!({"count": 0, "plugin": TERM}),
            "count must be a whole number of at least 1",
        ),
    ] {
        assert_eq!(
            run(&shell, cx, "core.layout.plan", params),
            Err(error.to_string())
        );
    }
    assert_eq!(
        run(&shell, cx, "core.card.fullscreen", json!({"card": "a"})),
        Ok(Value::Null)
    );
    let shown = plan(&shell, cx, json!({"count": 2, "plugin": TERM}));
    assert_eq!(
        [&shown["feasible"], &shown["reason"]],
        [
            &json!(false),
            &json!(
                "the layout does not change while card a is fullscreen; restore the arrangement first"
            )
        ]
    );
    assert_eq!(
        run(&shell, cx, "core.card.fullscreen", json!({"card": "a"})),
        Ok(Value::Null)
    );
    assert_eq!(layout(&shell, cx), before);
    run(
        &shell,
        cx,
        "core.group.create",
        json!({"card": "b", "side": "right", "plugin": TERM}),
    )
    .expect("the group of b");
    let grouped = plan(&shell, cx, json!({"count": 2, "plugin": TERM}));
    assert_eq!(grouped["feasible"], true, "{}", grouped["reason"]);
    // A flat plan keeps no group card of the space, so its apply ends the group card.
    twice(&shell, cx, json!({"tree": grouped["tree"]}));
    assert_eq!(groups(&layout(&shell, cx)), []);
}

// contract: layout.apply.groups
#[test]
fn a_group_of_five_cards_plans_and_applies_one_group_card_and_a_repeated_apply_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, single());
    let tree =
        json!({"group": {"name": "Row"}, "tree": {"direction": "row", "children": terminals(5)}});
    let answer = plan(&shell, cx, json!({"tree": tree}));
    assert_eq!(
        [&answer["feasible"], &answer["reason"]],
        [&json!(true), &Value::Null]
    );
    assert_eq!(answer["tree"]["group"]["name"], "Row");
    // A new group card has no identifier in the plan.
    assert!(
        answer["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .all(|card| card["group"].is_null())
    );
    let applied = twice(&shell, cx, json!({"tree": answer["tree"]}));
    let found = groups(&layout(&shell, cx));
    assert_eq!(
        found
            .iter()
            .map(|(_, name, members)| (name.as_str(), *members))
            .collect::<Vec<_>>(),
        [("Row", 5)]
    );
    let id = found[0].0.clone();
    assert!(
        applied["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .all(|card| card["group"] == id.as_str())
    );
    // The focus goes to the first content card in workbench order.
    assert_eq!(layout(&shell, cx)["focusedId"], applied["cards"][0]["card"]);
    // A plan of the applied tree keeps the group card and its name, and a request name is not applied to a kept group card.
    let renamed = json!({"group": {"name": "Other"}, "tree": applied["tree"]["tree"]});
    let again = plan(&shell, cx, json!({"tree": renamed}));
    assert_eq!(again["tree"]["group"]["name"], "Row");
    assert!(
        again["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .all(|card| card["group"] == id.as_str())
    );
    twice(&shell, cx, json!({"tree": renamed}));
    assert_eq!(groups(&layout(&shell, cx)), [(id, "Row".to_string(), 5)]);
}

// contract: layout.apply.groups
#[test]
fn two_group_cards_built_by_one_apply_keep_their_identifiers_and_names_when_a_card_moves() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, single());
    let group = |name: &str| json!({"group": {"name": name}, "tree": {"direction": "row", "children": terminals(2)}});
    let answer = plan(
        &shell,
        cx,
        json!({"tree": {"direction": "row", "children": [group("G1"), group("G2")]}}),
    );
    assert_eq!(
        [&answer["feasible"], &answer["reason"]],
        [&json!(true), &Value::Null]
    );
    let first = twice(&shell, cx, json!({"tree": answer["tree"]}));
    let ids: Vec<(String, String)> = groups(&layout(&shell, cx))
        .into_iter()
        .map(|(id, name, _)| (name, id))
        .collect();
    let id = |name: &str| {
        ids.iter()
            .find(|(own, _)| own == name)
            .map(|(_, id)| id.clone())
            .expect("the group card")
    };
    let cards: Vec<&Value> = first["cards"]
        .as_array()
        .expect("the cards")
        .iter()
        .collect();
    assert_eq!(
        cards
            .iter()
            .map(|card| card["group"].clone())
            .collect::<Vec<_>>(),
        [
            json!(id("G1")),
            json!(id("G1")),
            json!(id("G2")),
            json!(id("G2"))
        ]
    );
    let tab_of = |card: &Value| card["tabs"][0]["tab"].clone();
    let moved = json!({"direction": "row", "children": [
        {"group": {"name": "other"}, "tree": {"direction": "row", "children": [
            {"tabs": [{"tab": tab_of(cards[0])}]}, {"tabs": [{"plugin": TERM, "params": {"name": "new"}}]},
        ]}},
        {"group": {"name": "other2"}, "tree": {"direction": "row", "children": [
            {"tabs": [{"tab": tab_of(cards[2])}]}, {"tabs": [{"tab": tab_of(cards[3])}]}, {"tabs": [{"tab": tab_of(cards[1])}]},
        ]}},
    ]});
    let moved_plan = plan(&shell, cx, json!({"tree": moved}));
    assert_eq!(
        [&moved_plan["feasible"], &moved_plan["reason"]],
        [&json!(true), &Value::Null]
    );
    let second = twice(&shell, cx, json!({"tree": moved_plan["tree"]}));
    let after: Vec<&Value> = second["cards"]
        .as_array()
        .expect("the cards")
        .iter()
        .collect();
    assert_eq!(
        after
            .iter()
            .map(|card| card["group"].clone())
            .collect::<Vec<_>>(),
        [
            json!(id("G1")),
            json!(id("G1")),
            json!(id("G2")),
            json!(id("G2")),
            json!(id("G2"))
        ]
    );
    for (at, before) in [(0, 0), (2, 2), (3, 3), (4, 1)] {
        assert_eq!(
            after[at]["card"], cards[before]["card"],
            "card {before} is not kept"
        );
        assert_eq!(tab_of(after[at]), tab_of(cards[before]));
    }
    assert!(
        !cards.iter().any(|card| card["card"] == after[1]["card"]),
        "the new card of G1 keeps an existing card"
    );
    let mut kept: Vec<(String, String, usize)> = groups(&layout(&shell, cx));
    kept.sort_by(|left, right| left.1.cmp(&right.1));
    assert_eq!(
        kept,
        [
            (id("G1"), "G1".to_string(), 2),
            (id("G2"), "G2".to_string(), 3)
        ]
    );
}

// contract: layout.plan.group-refusals
#[test]
fn a_group_of_one_card_or_a_name_outside_1_to_40_characters_is_refused_and_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, pair());
    let before = layout(&shell, cx);
    let two = json!({"direction": "row", "children": terminals(2)});
    let long = "x".repeat(41);
    for (tree, reason) in [
        (
            json!({"group": {}, "tree": {"tabs": [{"plugin": TERM}]}}),
            "a group of the tree holds at least two cards".to_string(),
        ),
        (
            json!({"group": {"name": "   "}, "tree": two}),
            "group name must be 1 to 40 characters: ".to_string(),
        ),
        (
            json!({"group": {"name": long}, "tree": two}),
            format!("group name must be 1 to 40 characters: {long}"),
        ),
    ] {
        let answer = plan(&shell, cx, json!({"tree": tree}));
        assert_eq!(
            [&answer["feasible"], &answer["reason"]],
            [&json!(false), &json!(reason)]
        );
        assert_eq!(
            run(&shell, cx, "core.layout.apply", json!({"tree": tree})),
            Err(reason.clone())
        );
        assert_eq!(layout(&shell, cx), before, "{reason}");
    }
}

/// uneven returns the model whose space holds the card a, of 0.3 of the plane, beside the card b, of 0.7, which holds two tabs.
fn uneven() -> Model {
    model(
        json!({"cut": "x", "kids": [
            {"share": 0.3, "node": card("a", vec![tab("tab-aaaaa1", PLAIN, Value::Null)])},
            {"share": 0.7, "node": card("b", vec![tab("tab-aaaaa2", PLAIN, Value::Null), tab("tab-aaaaa3", PLAIN, Value::Null)])},
        ]}),
        "a",
    )
}

/// shares returns the shares of the kids of the stored root cut.
fn shares(layout: &Value) -> Vec<f64> {
    layout["state"]["root"]["kids"]
        .as_array()
        .expect("the root is a cut")
        .iter()
        .map(|kid| number(kid, "share"))
        .collect()
}

// contract: layout.apply.group-scope
#[test]
fn an_apply_with_a_group_replaces_only_the_members_of_that_group_card_and_keeps_the_rest_of_the_plane()
 {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, uneven());
    run(
        &shell,
        cx,
        "core.group.create",
        json!({"card": "b", "side": "right", "plugin": TERM}),
    )
    .expect("the group of b");
    let (group, name, _) = groups(&layout(&shell, cx))[0].clone();
    let outside = shares(&layout(&shell, cx));
    let tree = json!({"direction": "row", "children": [{"tabs": [{"tab": "tab-aaaaa2"}]}, {"tabs": [{"plugin": TERM}]}, {"tabs": [{"plugin": TERM}]}]});
    let request = json!({"group": group, "tree": tree});
    let before = layout(&shell, cx);
    let answer = plan(&shell, cx, request.clone());
    assert_eq!(layout(&shell, cx), before, "the plan changed the layout");
    assert_eq!(
        [&answer["feasible"], &answer["reason"], &answer["group"]],
        [&json!(true), &Value::Null, &json!(group)]
    );
    // The plane of a group is its group card, narrower than the plane of the space.
    assert!(
        number(&answer["plane"], "width") < 1000.,
        "{}",
        answer["plane"]
    );
    let cards = answer["cards"].as_array().expect("the cards");
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0]["card"], "b");
    assert!(
        cards.iter().all(|card| card["group"] == group.as_str()),
        "{answer}"
    );
    // The tab of b that the tree does not name stays at the end of the first card.
    assert_eq!(
        [&answer["kept"], &answer["closed"]],
        [&json!(["tab-aaaaa3"]), &json!([])]
    );
    let applied = twice(&shell, cx, request.clone());
    assert_eq!(applied["group"], group.as_str());
    // The root cut keeps its shares, and the group card keeps its identifier and name and holds the three cards in one row.
    let after = layout(&shell, cx);
    assert_eq!(shares(&after), outside);
    assert_eq!(groups(&after), [(group.clone(), name, 3)]);
    let widths: Vec<f64> = applied["cards"]
        .as_array()
        .expect("the cards")
        .iter()
        .map(|card| number(&card["frame"], "width"))
        .collect();
    assert!(
        widths.iter().all(|width| (width - widths[0]).abs() < 1e-6),
        "{widths:?}"
    );
    assert_eq!(after["focusedId"], "b");
    // A tab outside the group card and a tree of one card are reasons of the plan, and the apply changes nothing.
    for (tree, reason) in [
        (
            json!({"direction": "row", "children": [{"tabs": [{"tab": "tab-aaaaa1"}]}, {"tabs": [{"plugin": TERM}]}]}),
            format!("tab tab-aaaaa1 is not a tab of the group {group}"),
        ),
        (
            json!({"tabs": [{"tab": "tab-aaaaa2"}]}),
            "a group of the tree holds at least two cards".to_string(),
        ),
    ] {
        let refused = plan(&shell, cx, json!({"group": group, "tree": tree}));
        assert_eq!(
            [&refused["feasible"], &refused["reason"]],
            [&json!(false), &json!(reason)]
        );
        assert_eq!(
            run(
                &shell,
                cx,
                "core.layout.apply",
                json!({"group": group, "tree": tree})
            ),
            Err(reason.clone())
        );
        assert_eq!(layout(&shell, cx), after, "{reason}");
    }
    // A group that names no group card of the active space, and a group of another form, fail the request.
    let placed =
        format!("card {group} is a group card; a new group card takes the place of a content card");
    for (asked, error) in [
        (
            json!("card-zzz"),
            "group card-zzz is not a group card of the active space",
        ),
        (
            json!("a"),
            "group a is not a group card of the active space",
        ),
        (
            json!({"card": "a"}),
            "group must be a group card identifier or {name, card}",
        ),
        (
            json!({"name": "Room", "card": "a", "owner": true}),
            "group has the unknown member owner",
        ),
        (json!({"name": "Room", "card": group}), placed.as_str()),
    ] {
        for command in ["core.layout.plan", "core.layout.apply"] {
            assert_eq!(
                run(&shell, cx, command, json!({"group": asked, "tree": tree})),
                Err(error.to_string()),
                "{command} {asked}"
            );
        }
    }
    assert_eq!(
        run(
            &shell,
            cx,
            "core.layout.plan",
            json!({"group": group, "count": 2, "plugin": TERM})
        ),
        Err("core.layout.plan takes group with tree, not count".to_string())
    );
    assert_eq!(layout(&shell, cx), after);
}

// contract: layout.apply.group-create
#[test]
fn an_apply_with_a_new_group_makes_a_group_card_in_the_place_of_the_card_and_keeps_the_rest() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, uneven());
    let outside = shares(&layout(&shell, cx));
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": "tab-aaaaa2"}]}, {"tabs": [{"plugin": TERM}]}]});
    let request = json!({"group": {"name": "Room", "card": "b"}, "tree": tree});
    let answer = plan(&shell, cx, request.clone());
    assert_eq!(
        [&answer["feasible"], &answer["reason"], &answer["group"]],
        [&json!(true), &Value::Null, &Value::Null]
    );
    // The tab of card b that the tree does not name stays at the end of the first card; a new group card has no identifier in the plan.
    assert_eq!(
        planned(&answer["cards"]),
        [
            (json!("b"), vec![json!("tab-aaaaa2"), json!("tab-aaaaa3")]),
            (Value::Null, vec![Value::Null]),
        ]
    );
    assert_eq!(answer["kept"], json!(["tab-aaaaa3"]));
    assert!(
        answer["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .all(|card| card["group"].is_null())
    );
    let applied = twice(&shell, cx, request);
    let after = layout(&shell, cx);
    let found = groups(&after);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].1.as_str(), found[0].2), ("Room", 2));
    assert_eq!(applied["group"], found[0].0.as_str());
    assert!(
        applied["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .all(|card| card["group"] == found[0].0.as_str())
    );
    // The group card takes the place and the share of card b, and card a keeps its share.
    assert_eq!(shares(&after), outside);
    assert_eq!(
        after["state"]["root"]["kids"][1]["node"]["box"],
        found[0].0.as_str()
    );
    // A tab outside the card is a reason of the plan.
    let refused = plan(
        &shell,
        cx,
        json!({"group": {"name": "Other", "card": "a"}, "tree": {"direction": "column", "children": [{"tabs": [{"tab": "tab-aaaaa2"}]}, {"tabs": [{"plugin": TERM}]}]}}),
    );
    assert_eq!(refused["reason"], "tab tab-aaaaa2 is not a tab of card a");
    // A new group card in the place of the leader of the root level leads that level.
    let foreign = json!({"direction": "column", "children": [{"tabs": [{"tab": "tab-aaaaa1"}]}, {"tabs": [{"plugin": TERM}]}]});
    let leading = run(
        &shell,
        cx,
        "core.layout.apply",
        json!({"group": {"name": "Left", "card": "a"}, "tree": foreign}),
    )
    .expect("the group in the place of a");
    let after = layout(&shell, cx);
    assert_eq!(after["leader"], leading["group"]);
    assert_eq!(
        after["state"]["root"]["kids"][0]["node"]["box"],
        leading["group"]
    );
    assert_eq!(shares(&after), outside);
}

/// widths returns the width of the frame of each card of an answer.
fn widths(answer: &Value) -> Vec<f64> {
    answer["cards"]
        .as_array()
        .expect("the cards")
        .iter()
        .map(|card| number(&card["frame"], "width"))
        .collect()
}

/// near asserts that actual is expected within a millionth of a point.
fn near(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: {actual}, not {expected}"
    );
}

// contract: layout.apply.weights
#[test]
fn a_weight_of_a_child_of_a_split_gives_it_that_share_and_a_balance_makes_the_split_even_again() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, single());
    cx.simulate_resize(size(px(1800.), px(1000.)));
    redraw(cx);
    let room = |weights: [Value; 2]| {
        let mut children = vec![
            json!({"tabs": [{"tab": "tab-aaaaa1"}]}),
            json!({"tabs": [{"plugin": TERM}]}),
        ];
        for (child, weight) in children.iter_mut().zip(weights) {
            if !weight.is_null() {
                child["weight"] = weight;
            }
        }
        json!({"group": {"name": "Room", "card": "main"}, "tree": {"direction": "row", "children": children}})
    };
    let even = plan(&shell, cx, room([Value::Null, Value::Null]));
    let even = widths(&even);
    near(even[0], even[1], "the even row");
    // The room card of the clubhouse is 660 points wide in its group card: the weights 660 and the rest of the row give it 660
    // points.
    let shared = even[0] + even[1];
    let request = room([json!(660.), json!(shared - 660.)]);
    let planned = plan(&shell, cx, request.clone());
    assert_eq!(
        [&planned["feasible"], &planned["reason"]],
        [&json!(true), &Value::Null]
    );
    near(widths(&planned)[0], 660., "the planned room card");
    near(widths(&planned)[1], shared - 660., "the planned work card");
    // The tree of the plan keeps the weights, so the apply of that tree builds the same row.
    assert_eq!(
        planned["tree"]["children"][0]["weight"].as_f64(),
        Some(660.)
    );
    assert_eq!(
        planned["tree"]["children"][1]["weight"].as_f64(),
        Some(shared - 660.)
    );
    let applied = twice(&shell, cx, request);
    assert_eq!(widths(&applied), widths(&planned));
    let shares = |layout: &Value| -> Vec<f64> {
        layout["state"]["root"]["inner"]["kids"]
            .as_array()
            .expect("the members of the group card")
            .iter()
            .map(|kid| number(kid, "share"))
            .collect()
    };
    let weighed = shares(&layout(&shell, cx));
    near(
        weighed[0] / weighed[1],
        660. / (shared - 660.),
        "the stored shares",
    );
    // core.layout.balance gives every child of every cut an equal share, so it resets the weights.
    run(&shell, cx, "core.layout.balance", json!({})).expect("the balance");
    let balanced = shares(&layout(&shell, cx));
    near(balanced[0], balanced[1], "the balanced shares");
    // Without group, the weights divide a split of the plane in the same way.
    let row = twice(
        &shell,
        cx,
        json!({"tree": {"direction": "row", "children": [
            {"tabs": [{"tab": "tab-aaaaa1"}], "weight": 2},
            {"tabs": [{"plugin": TERM}], "weight": 1},
        ]}}),
    );
    let row = widths(&row);
    near(row[0], 2. * row[1], "a row of the weights 2 and 1");
    // A card below the minimum states the plane that its weights need: a card of the weight w of the weights W is drawn at w / W
    // of what the row shares, so the plane at which it meets the minimum is the plane less W / w times what it lacks.
    let narrow_shell = shell;
    let narrow = plan(&narrow_shell, cx, room([json!(1), json!(1000)]));
    assert_eq!(narrow["feasible"], false);
    assert!(
        narrow["reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("card 1 of the tree would be ")),
        "{narrow}"
    );
    let lacking = widths(&narrow)[0] - number(&narrow["minimum"], "width");
    let want = ((number(&narrow["plane"], "width") - 1001. * lacking) * 1e6).round() / 1e6;
    assert_eq!(number(&narrow["needed"], "width"), want.ceil());
    // A weight that is no number above 0 is a reason of the plan, and the apply fails with it and changes nothing.
    let before = layout(&narrow_shell, cx);
    let reason = "tree.children[0].weight must be a finite number above 0";
    for weight in [json!(0), json!(-1), json!("2"), Value::Null] {
        let mut asked = room([json!(1), json!(1)]);
        asked["tree"]["children"][0]["weight"] = weight;
        let refused = plan(&narrow_shell, cx, asked.clone());
        assert_eq!(
            [&refused["feasible"], &refused["reason"]],
            [&json!(false), &json!(reason)]
        );
        assert_eq!(
            run(&narrow_shell, cx, "core.layout.apply", asked),
            Err(reason.to_string())
        );
    }
    assert_eq!(layout(&narrow_shell, cx), before);
}

/// run_as runs command with params as a view call of the tab surface, whose caller is that surface
/// ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)), draws the next frame and returns the answer.
fn run_as(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    surface: &str,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer_as(surface, command, &params, cx)
        })
    });
    redraw(cx);
    answered
}

/// box_data returns the data of the box id in the stored tree node, or null when the tree holds no such box.
fn box_data(node: &Value, id: &str) -> Value {
    if node["box"] == id {
        return node["data"].clone();
    }
    if !node["inner"].is_null() {
        return box_data(&node["inner"], id);
    }
    node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|kid| box_data(&kid["node"], id))
        .find(|data| !data.is_null())
        .unwrap_or(Value::Null)
}

/// owned_room opens the model of uneven, in which the tab tab-aaaaa1 of card a arranges card b and a new card as the group Room with
/// owner true, and returns the shell, the window and the answer of the apply.
fn owned_room(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Value) {
    let (shell, cx) = open(app, uneven());
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": "tab-aaaaa2"}, {"tab": "tab-aaaaa3"}]}, {"tabs": [{"plugin": TERM}]}]});
    let applied = run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.layout.apply",
        json!({"group": {"name": "Room", "card": "b"}, "tree": tree, "owner": true}),
    )
    .expect("the apply of the owner");
    (shell, cx, applied)
}

// contract: layout.apply.group-owner
#[test]
fn an_apply_with_owner_records_the_calling_tab_as_the_owner_and_only_that_caller_may() {
    let mut app = TestAppContext::single();
    let (shell, cx, applied) = owned_room(&mut app);
    let room = applied["group"].as_str().expect("the group").to_string();
    let data = box_data(&layout(&shell, cx)["state"]["root"], &room);
    assert_eq!(
        data,
        json!({"name": "Room", "leader": data["leader"], "owner": "tab-aaaaa1"})
    );
    let request = json!({"group": room, "tree": applied["tree"]});
    let with = |owner: Value| {
        let mut asked = request.clone();
        asked["owner"] = owner;
        asked
    };
    // The owner applies again, with or without owner, and keeps its record; the plan takes the member and changes nothing.
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.layout.apply",
        with(json!(true)),
    )
    .expect("again");
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.layout.apply",
        request.clone(),
    )
    .expect("without owner");
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], &room)["owner"],
        "tab-aaaaa1"
    );
    let before = layout(&shell, cx);
    let planned = run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.layout.plan",
        with(json!(true)),
    )
    .expect("the plan of the owner");
    assert_eq!(planned["feasible"], true);
    assert_eq!(layout(&shell, cx), before);
    // The refusals of owned groups, the same for the plan and the apply.
    let owned = format!("group {room} is owned by tab-aaaaa1");
    let mut tree_only = json!({"tree": applied["tree"], "owner": true});
    for (command, params, caller, want) in [
        (
            "core.layout.plan",
            with(json!("yes")),
            "tab-aaaaa1",
            "owner yes is not a tab",
        ),
        (
            "core.layout.apply",
            with(json!(false)),
            "tab-aaaaa1",
            "owner must be true or a tab identifier",
        ),
        (
            "core.layout.apply",
            with(json!("")),
            "tab-aaaaa1",
            "owner must be true or a tab identifier",
        ),
        (
            "core.layout.apply",
            tree_only.clone(),
            "tab-aaaaa1",
            "owner needs group",
        ),
        (
            "core.layout.plan",
            tree_only.take(),
            "tab-aaaaa1",
            "owner needs group",
        ),
        (
            "core.layout.apply",
            with(json!(true)),
            "tab-zzzzz9",
            "owner needs a caller tab; tab-zzzzz9 is not a tab",
        ),
        (
            "core.layout.apply",
            with(json!(true)),
            "tab-aaaaa2",
            owned.as_str(),
        ),
        (
            "core.layout.plan",
            with(json!(true)),
            "tab-aaaaa2",
            owned.as_str(),
        ),
    ] {
        assert_eq!(
            run_as(&shell, cx, caller, command, params),
            Err(want.to_string())
        );
        assert_eq!(layout(&shell, cx), before, "{want}");
    }
    // A caller that is no surface names its kind.
    assert_eq!(
        run(&shell, cx, "core.layout.apply", with(json!(true))),
        Err("owner needs a caller tab; core is not a tab".to_string())
    );
}

/// PLAIN_SERVICE is the service surface of the plugin plain in the window main, which [served] gives a service.
const PLAIN_SERVICE: &str = "service/main/plain";

/// served returns the model of the cards a and b with tabs of plain beside the card c with a tab of term, in which plain runs a service
/// ([services](../../../docs/spec/plugins.md#services)).
fn served() -> Model {
    let mut model = model(
        json!({"cut": "x", "kids": [
            {"share": 0.3, "node": card("a", vec![tab("tab-aaaaa1", PLAIN, Value::Null)])},
            {"share": 0.4, "node": card("b", vec![tab("tab-aaaaa2", PLAIN, Value::Null)])},
            {"share": 0.3, "node": card("c", vec![tab("tab-ccccc1", TERM, Value::Null)])},
        ]}),
        "a",
    );
    model
        .plugins
        .iter_mut()
        .find(|plugin| plugin.id == PLAIN)
        .expect("the plugin plain")
        .service = Some("service.html".to_string());
    model
}

// contract: layout.apply.group-owner-for-tab
#[test]
fn an_apply_with_owner_naming_a_tab_records_that_tab_for_a_caller_of_its_plugin() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, served());
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": "tab-aaaaa2"}]}, {"tabs": [{"plugin": TERM}]}]});
    let request = |owner: Value| json!({"group": {"name": "Room", "card": "b"}, "tree": tree, "owner": owner});
    let before = layout(&shell, cx);
    // The refusals of a named owner, the same for the plan and the apply; none changes the layout.
    let not_a_tab = format!("owner needs a caller tab; {PLAIN_SERVICE} is not a tab");
    for (command, owner, caller, want) in [
        (
            "core.layout.apply",
            json!("tab-zzzzz9"),
            PLAIN_SERVICE,
            "owner tab-zzzzz9 is not a tab",
        ),
        (
            "core.layout.plan",
            json!("tab-zzzzz9"),
            PLAIN_SERVICE,
            "owner tab-zzzzz9 is not a tab",
        ),
        (
            "core.layout.apply",
            json!("tab-ccccc1"),
            PLAIN_SERVICE,
            "owner tab-ccccc1 is a tab of plugin term, not of the caller plugin plain",
        ),
        (
            "core.layout.plan",
            json!("tab-aaaaa1"),
            "tab-ccccc1",
            "owner tab-aaaaa1 is a tab of plugin plain, not of the caller plugin term",
        ),
        (
            "core.layout.apply",
            json!(true),
            PLAIN_SERVICE,
            not_a_tab.as_str(),
        ),
    ] {
        assert_eq!(
            run_as(&shell, cx, caller, command, request(owner)),
            Err(want.to_string())
        );
        assert_eq!(layout(&shell, cx), before, "{want}");
    }
    // A caller that is no surface of a plugin cannot ask for a tab.
    assert_eq!(
        run(
            &shell,
            cx,
            "core.layout.apply",
            request(json!("tab-aaaaa1"))
        ),
        Err("owner tab-aaaaa1 needs a caller surface of its plugin".to_string())
    );
    assert_eq!(layout(&shell, cx), before);
    // The plan of the service takes the named owner and changes nothing; the apply records the named tab.
    let planned = run_as(
        &shell,
        cx,
        PLAIN_SERVICE,
        "core.layout.plan",
        request(json!("tab-aaaaa1")),
    )
    .expect("the plan of the service");
    assert_eq!(planned["feasible"], true);
    assert_eq!(layout(&shell, cx), before);
    let applied = run_as(
        &shell,
        cx,
        PLAIN_SERVICE,
        "core.layout.apply",
        request(json!("tab-aaaaa1")),
    )
    .expect("the apply of the service");
    let room = applied["group"].as_str().expect("the group").to_string();
    let data = box_data(&layout(&shell, cx)["state"]["root"], &room);
    assert_eq!(
        data,
        json!({"name": "Room", "leader": data["leader"], "owner": "tab-aaaaa1"})
    );
    // The service applies again for its owner tab, and a tab may name itself; another tab of the plugin is refused as another owner.
    let again = |owner: &str| json!({"group": room, "tree": applied["tree"], "owner": owner});
    for caller in [PLAIN_SERVICE, "tab-aaaaa1"] {
        run_as(&shell, cx, caller, "core.layout.apply", again("tab-aaaaa1"))
            .expect("the apply for the owner tab");
    }
    let owned = layout(&shell, cx);
    assert_eq!(
        run_as(
            &shell,
            cx,
            PLAIN_SERVICE,
            "core.layout.apply",
            again("tab-aaaaa2")
        ),
        Err(format!("group {room} is owned by tab-aaaaa1"))
    );
    assert_eq!(layout(&shell, cx), owned);
    // The named owner ends with its tab as any owner does.
    run(&shell, cx, "core.tab.close", json!({"tab": "tab-aaaaa1"})).expect("the close");
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().group_owner(&room)),
        None
    );
}

// contract: layout.group-owner.release
#[test]
fn a_group_is_released_when_its_owner_tab_closes_and_keeps_its_name_and_leader() {
    let mut app = TestAppContext::single();
    let (shell, cx, applied) = owned_room(&mut app);
    let room = applied["group"].as_str().expect("the group").to_string();
    let leader = box_data(&layout(&shell, cx)["state"]["root"], &room)["leader"].clone();
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().group_owner(&room)),
        Some("tab-aaaaa1".to_string())
    );
    run(&shell, cx, "core.tab.close", json!({"tab": "tab-aaaaa1"})).expect("the close");
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], &room),
        json!({"name": "Room", "leader": leader})
    );
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().group_owner(&room)),
        None
    );
}

/// owned_space returns the model whose space is the group grp-aaaaaa owned by owner, with tools, choices and choice, over the cards c
/// and d, whose tab tab-ddddd1 is of plugin.
fn owned_space(owner: &str, plugin: &str) -> Model {
    model(
        json!({"box": "grp-aaaaaa", "data": {"name": "Room", "leader": "c", "owner": owner, "tools": ["fullscreen"], "choices": ["a", "b"], "choice": "a"},
        "inner": {"cut": "y", "kids": [
            {"share": 0.5, "node": card("c", vec![tab("tab-ccccc1", PLAIN, Value::Null)])},
            {"share": 0.5, "node": card("d", vec![tab("tab-ddddd1", plugin, Value::Null)])},
        ]}}),
        "grp-aaaaaa",
    )
}

// contract: layout.group-owner.release
#[test]
fn a_stored_group_whose_owner_is_absent_or_not_loaded_opens_released() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, owned_space("tab-ddddd1", PLAIN));
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], "grp-aaaaaa")["owner"],
        "tab-ddddd1"
    );
    for (owner, plugin) in [("tab-gone01", PLAIN), ("tab-ddddd1", "gone")] {
        let mut app = TestAppContext::single();
        let (shell, cx) = open(&mut app, owned_space(owner, plugin));
        assert_eq!(
            box_data(&layout(&shell, cx)["state"]["root"], "grp-aaaaaa"),
            json!({"name": "Room", "leader": "c"}),
            "{owner} of {plugin}"
        );
    }
}

/// badge_of returns the badge that `core.grid` reports on the content card id: `{text, tone}`, or null for none.
fn badge_of(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    let grid = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.grid"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.grid");
    let card = grid["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|card| card["id"] == id)
        .unwrap_or_else(|| panic!("core.grid reports no card {id}"));
    card.get("badge")
        .cloned()
        .unwrap_or_else(|| panic!("core.grid reports no member badge on card {id}"))
}

// contract: layout.card-badge.owner
#[test]
fn the_owner_puts_a_badge_on_a_member_card_and_only_the_owner_may() {
    let mut app = TestAppContext::single();
    let (shell, cx, applied) = owned_room(&mut app);
    let room = applied["group"].as_str().expect("the group").to_string();
    let member = applied["cards"][0]["card"]
        .as_str()
        .expect("a member card")
        .to_string();
    assert_eq!(badge_of(&shell, cx, &member), Value::Null);
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.card.badge",
        json!({"card": member, "text": " 2/4 "}),
    )
    .expect("the badge of the owner");
    assert_eq!(
        badge_of(&shell, cx, &member),
        json!({"text": "2/4", "tone": "acc"})
    );
    let shown = json!({"text": "확인 필요", "tone": "warn"});
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.card.badge",
        json!({"card": member, "text": "확인 필요", "tone": "warn"}),
    )
    .expect("the warn badge of the owner");
    assert_eq!(badge_of(&shell, cx, &member), shown);
    // The refusals of owned groups, in their order (docs/spec/groups.md#owned-groups); none changes the badge.
    for (caller, params, want) in [
        (
            "tab-aaaaa1",
            json!({"card": "card-zzz", "text": "x"}),
            "no card card-zzz".to_string(),
        ),
        (
            "tab-aaaaa1",
            json!({"card": "a", "text": "x"}),
            "card a is in no owned group".to_string(),
        ),
        (
            "tab-aaaaa2",
            json!({"card": member, "text": "x"}),
            format!(
                "card {member} belongs to the group {room} of tab-aaaaa1; only its owner changes it"
            ),
        ),
        (
            "tab-aaaaa1",
            json!({"card": member, "text": "   "}),
            "badge text must be 1 to 12 characters".to_string(),
        ),
        (
            "tab-aaaaa1",
            json!({"card": member, "text": "1234567890123"}),
            "badge text must be 1 to 12 characters".to_string(),
        ),
        (
            "tab-aaaaa1",
            json!({"card": member, "text": 3}),
            "badge text must be 1 to 12 characters".to_string(),
        ),
        (
            "tab-aaaaa1",
            json!({"card": member, "text": "x", "tone": "blue"}),
            "badge tone must be ok, warn, err, acc or neutral".to_string(),
        ),
    ] {
        assert_eq!(
            run_as(&shell, cx, caller, "core.card.badge", params.clone()),
            Err(want.clone()),
            "{params} from {caller}"
        );
        assert_eq!(badge_of(&shell, cx, &member), shown, "the refused {want}");
    }
    // null removes it, and the release of the group drops a badge that stands.
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.card.badge",
        json!({"card": member, "text": null}),
    )
    .expect("the removal of the badge");
    assert_eq!(badge_of(&shell, cx, &member), Value::Null);
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.card.badge",
        json!({"card": member, "text": "1/3"}),
    )
    .expect("the badge 1/3");
    run(&shell, cx, "core.tab.close", json!({"tab": "tab-aaaaa1"})).expect("the close");
    assert_eq!(badge_of(&shell, cx, &member), Value::Null);
}

/// grid returns the status `core.grid` of the window of shell.
fn grid_status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.grid"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
    .expect("the status core.grid")
}

/// parent_of_tab returns the group card that holds the content card of the tab id, as `core.grid` reports it, or null in the root
/// level.
fn parent_of_tab(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    grid_status(shell, cx)["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|card| {
            card["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|tab| tab["tab"] == id)
        })
        .unwrap_or_else(|| panic!("core.grid reports no card of the tab {id}"))["parent"]
        .clone()
}

// contract: layout.apply.owned-one-card
#[test]
fn an_owned_group_holds_one_card_and_a_group_of_the_person_keeps_two_or_more() {
    let mut app = TestAppContext::single();
    let (shell, cx, applied) = owned_room(&mut app);
    let room = applied["group"].as_str().expect("the group").to_string();
    let one =
        json!({"group": room, "tree": {"tabs": [{"tab": "tab-aaaaa2"}, {"tab": "tab-aaaaa3"}]}});
    let plan = run_as(&shell, cx, "tab-aaaaa1", "core.layout.plan", one.clone())
        .expect("the plan of one card");
    assert_eq!(plan["feasible"], true, "{plan}");
    let applied = run_as(&shell, cx, "tab-aaaaa1", "core.layout.apply", one.clone())
        .expect("the apply of one card");
    assert_eq!(
        one_card_first(&applied["tree"]),
        Some("tab-aaaaa2"),
        "{applied}"
    );
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], &room)["owner"],
        "tab-aaaaa1"
    );
    assert_eq!(parent_of_tab(&shell, cx, "tab-aaaaa2"), json!(room));
    let members = grid_status(&shell, cx)["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|card| card["parent"] == room.as_str())
        .count();
    assert_eq!(members, 1, "the group holds one card");
    let after = layout(&shell, cx);
    run_as(&shell, cx, "tab-aaaaa1", "core.layout.apply", one).expect("the repeat");
    assert_eq!(layout(&shell, cx), after, "a repeat changed the layout");
    // The release of the owner replaces the group of one member with its member.
    run(&shell, cx, "core.tab.close", json!({"tab": "tab-aaaaa1"})).expect("the close");
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], &room),
        Value::Null
    );
    assert_eq!(parent_of_tab(&shell, cx, "tab-aaaaa2"), Value::Null);
    // A group of the person refuses a tree of one card.
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, uneven());
    let before = layout(&shell, cx);
    assert_eq!(
        run_as(
            &shell,
            cx,
            "tab-aaaaa1",
            "core.layout.apply",
            json!({"group": {"name": "Room", "card": "b"}, "tree": {"tabs": [{"tab": "tab-aaaaa2"}]}}),
        ),
        Err("a group of the tree holds at least two cards".to_string())
    );
    assert_eq!(layout(&shell, cx), before);
}

/// one_card_first returns the first tab of the tree of a plan answer when that tree is one card, or None for a split or no tree.
fn one_card_first(tree: &Value) -> Option<&str> {
    if tree.get("direction").is_some() {
        return None;
    }
    tree["tabs"][0]["tab"].as_str()
}

// contract: layout.apply.owned-one-card.new-owner
#[test]
fn owner_true_on_a_group_of_the_person_takes_a_tree_of_one_card_and_records_the_owner() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, uneven());
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": "tab-aaaaa2"}, {"tab": "tab-aaaaa3"}]}, {"tabs": [{"plugin": TERM}]}]});
    let made = run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.layout.apply",
        json!({"group": {"name": "Room", "card": "b"}, "tree": tree}),
    )
    .expect("the group of the person");
    let room = made["group"].as_str().expect("the group").to_string();
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], &room)["owner"],
        Value::Null
    );
    let one =
        json!({"group": room, "tree": {"tabs": [{"tab": "tab-aaaaa2"}, {"tab": "tab-aaaaa3"}]}});
    let mut owned = one.clone();
    owned["owner"] = json!(true);
    // Without owner the group stays a group of the person, which keeps two or more.
    let before = layout(&shell, cx);
    assert_eq!(
        run_as(&shell, cx, "tab-aaaaa1", "core.layout.apply", one),
        Err("a group of the tree holds at least two cards".to_string())
    );
    assert_eq!(layout(&shell, cx), before);
    // The plan with owner is feasible and records nothing.
    let plan = run_as(&shell, cx, "tab-aaaaa1", "core.layout.plan", owned.clone())
        .expect("the plan with owner");
    assert_eq!(plan["feasible"], true, "{plan}");
    assert_eq!(layout(&shell, cx), before);
    // The apply records the owner before the group of one member is judged, so the group card stays around its one card.
    let applied =
        run_as(&shell, cx, "tab-aaaaa1", "core.layout.apply", owned).expect("the apply with owner");
    assert_eq!(applied["group"], json!(room));
    assert_eq!(
        one_card_first(&applied["tree"]),
        Some("tab-aaaaa2"),
        "{applied}"
    );
    assert_eq!(applied["cards"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], &room)["owner"],
        "tab-aaaaa1"
    );
    assert_eq!(parent_of_tab(&shell, cx, "tab-aaaaa2"), json!(room));
}

// contract: layout.apply.owned-one-card.new-group
#[test]
fn owner_true_makes_a_new_group_card_of_one_card_in_the_place_of_the_card() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, uneven());
    let one = json!({"group": {"name": "Room", "card": "b"}, "tree": {"tabs": [{"tab": "tab-aaaaa2"}, {"tab": "tab-aaaaa3"}]}});
    let mut owned = one.clone();
    owned["owner"] = json!(true);
    let before = layout(&shell, cx);
    assert_eq!(
        run_as(&shell, cx, "tab-aaaaa1", "core.layout.apply", one),
        Err("a group of the tree holds at least two cards".to_string())
    );
    assert_eq!(layout(&shell, cx), before);
    let plan = run_as(&shell, cx, "tab-aaaaa1", "core.layout.plan", owned.clone())
        .expect("the plan with owner");
    assert_eq!(plan["feasible"], true, "{plan}");
    assert_eq!(layout(&shell, cx), before);
    let applied =
        run_as(&shell, cx, "tab-aaaaa1", "core.layout.apply", owned).expect("the apply with owner");
    let room = applied["group"]
        .as_str()
        .expect("the new group")
        .to_string();
    assert_eq!(
        one_card_first(&applied["tree"]),
        Some("tab-aaaaa2"),
        "{applied}"
    );
    let data = box_data(&layout(&shell, cx)["state"]["root"], &room);
    assert_eq!(data["name"], "Room");
    assert_eq!(data["owner"], "tab-aaaaa1");
    assert_eq!(parent_of_tab(&shell, cx, "tab-aaaaa2"), json!(room));
    let members = grid_status(&shell, cx)["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|card| card["parent"] == room.as_str())
        .count();
    assert_eq!(members, 1, "the group holds one card");
    // A repeat with the group card changes nothing.
    let after = layout(&shell, cx);
    run_as(
        &shell,
        cx,
        "tab-aaaaa1",
        "core.layout.apply",
        json!({"group": room, "tree": applied["tree"], "owner": true}),
    )
    .expect("the repeat");
    assert_eq!(layout(&shell, cx), after, "a repeat changed the layout");
}

/// applied_node returns the stored node as `docs/spec/cases/group-apply.json` states it: each card and box by its id, each share
/// rounded to four decimals.
fn applied_node(node: &Value) -> Value {
    if let Some(kids) = node["kids"].as_array() {
        let kids: Vec<Value> = kids
            .iter()
            .map(|kid| {
                let share = kid["share"].as_f64().expect("a kid has a share");
                json!({"share": (share * 1e4).round() / 1e4, "node": applied_node(&kid["node"])})
            })
            .collect();
        return json!({"cut": node["cut"], "kids": kids});
    }
    if node.get("box").is_some() {
        return json!({"box": node["box"], "inner": applied_node(&node["inner"])});
    }
    node["card"].clone()
}

/// applied_entry returns the tree node of a case of `docs/spec/cases/group-apply.json` with its tabs named for this fixture.
fn applied_entry(node: &Value) -> Value {
    let mut out = node.clone();
    if let Some(children) = node["children"].as_array() {
        out["children"] = children.iter().map(applied_entry).collect();
    }
    if node.get("tree").is_some() {
        out["tree"] = applied_entry(&node["tree"]);
    }
    if let Some(tabs) = node["tabs"].as_array() {
        out["tabs"] = tabs
            .iter()
            .map(|tab| match tab["tab"].as_str() {
                Some(name) => json!({"tab": format!("tab-aaaaa{}", &name[1..])}),
                None => json!({"plugin": TERM}),
            })
            .collect();
    }
    out
}

// contract: layout.apply.group-by-the-library, group-apply.every-case
#[test]
fn an_apply_with_group_stores_the_tree_of_the_shared_cases() {
    let cases: Value =
        serde_json::from_str(include_str!("../../../docs/spec/cases/group-apply.json"))
            .expect("the shared cases");
    for case in cases["cases"].as_array().expect("the cases") {
        // A case with windowSidebars shows the window sidebars of those sides with a set, as a person who turned them on.
        let mut model = uneven();
        let sides: Vec<&str> = case["windowSidebars"]
            .as_array()
            .map(|sides| sides.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        if !sides.is_empty() {
            model.common.insert(
                "sets".into(),
                json!([{"id": "s1", "title": "Files", "sections": [], "layout": "tabs"}]),
            );
            let links: Vec<Value> = sides
                .iter()
                .map(|side| json!({"place": side, "plugin": null, "set": "s1"}))
                .collect();
            model.common.insert("links".into(), Value::from(links));
            for side in ["left", "right"] {
                model
                    .common
                    .insert(side.into(), json!(sides.contains(&side)));
            }
        }
        let mut app = TestAppContext::single();
        let (shell, cx) = open(&mut app, model);
        let mut group = Value::Null;
        for (index, step) in case["steps"]
            .as_array()
            .expect("the steps")
            .iter()
            .enumerate()
        {
            let mut request = json!({"group": step["apply"]["group"], "tree": applied_entry(&step["apply"]["tree"])});
            if request["group"] == "$group" {
                request["group"] = group.clone();
            }
            let answer = run(&shell, cx, "core.layout.apply", request)
                .unwrap_or_else(|error| panic!("{}: step {}: {error}", case["name"], index + 1));
            group = answer["group"].clone();
            assert_eq!(
                applied_node(&layout(&shell, cx)["state"]["root"]),
                step["stored"],
                "{}: step {}",
                case["name"],
                index + 1
            );
        }
    }
}

/// owned_one returns the model whose space holds the card c beside the group grp-aaaaaa owned by owner around the one card d.
fn owned_one(owner: &str) -> Model {
    model(
        json!({"cut": "x", "kids": [
            {"share": 0.5, "node": card("c", vec![tab("tab-ccccc1", PLAIN, Value::Null)])},
            {"share": 0.5, "node": {"box": "grp-aaaaaa", "data": {"name": "Room", "leader": "d", "owner": owner},
                "inner": card("d", vec![tab("tab-ddddd1", PLAIN, Value::Null)])}},
        ]}),
        "c",
    )
}

// contract: layout.group-owner.release-one-card
#[test]
fn a_stored_owned_group_of_one_card_opens_as_its_member_when_its_owner_is_absent() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, owned_one("tab-ccccc1"));
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], "grp-aaaaaa"),
        json!({"name": "Room", "leader": "d", "owner": "tab-ccccc1"})
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, owned_one("tab-gone01"));
    assert_eq!(
        box_data(&layout(&shell, cx)["state"]["root"], "grp-aaaaaa"),
        Value::Null
    );
    assert_eq!(parent_of_tab(&shell, cx, "tab-ddddd1"), Value::Null);
}
