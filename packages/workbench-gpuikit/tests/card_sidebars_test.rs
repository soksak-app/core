//! The sidebars of a card ([example model](../../../docs/spec/example-model.md)): `core.card.sidebar.set`, `toggle`, `size` and
//! `show` store the choice of a side in the card data, and `core.grid` reports the sides that a card shows. The page and mygo run
//! the same contract cases.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_host::workspace::stored_text;
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    requests::reply,
    shell::{Model, Project, Shell},
};

/// SET is the set of the common settings that a side of a case shows.
const SET: &str = "fixture-set";

/// model returns the model of a window that shows the project p, whose active space holds the card main with the tab tab-aaaaa1,
/// and whose common settings hold the set SET without links.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert(
        "sets".into(),
        json!([{"id": SET, "title": "Fixture", "sections": [], "layout": "list"}]),
    );
    model.common.insert("links".into(), json!([]));
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "main", "data": {"activeId": "tab-aaaaa1", "tabs": [
                    {"id": "tab-aaaaa1", "plugin": "plain", "title": "Plain"},
                ]}}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 that shows model and draws its frames.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx, _) = open_bound(app);
    (shell, cx)
}

/// open_bound opens the window of [open] and returns the binder of its elements as well.
fn open_bound(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Binder>) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let kept = binder.clone();
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        _ => Ok(Value::Null),
    });
    let model = model();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx, kept)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// run runs command with params from the core caller and draws the next frame.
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

/// stored returns the stored card main as another host reads it: the root of the layout read back from the text that the host
/// writes to projects.json for it.
fn stored(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let root = cx.update(|_, cx| {
        shell.read(cx).model().projects[0].record["spaces"][0]["layout"]["state"]["root"].clone()
    });
    let text = stored_text(&root).expect("the stored text of the card main");
    serde_json::from_str(&text).expect("the stored text reads as JSON")
}

/// side returns the side of the card main as `core.grid` reports it, or null.
fn side(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    let grid = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.grid"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.grid");
    // The value is read back from the text of the reply that the host passes on to a client.
    let text = reply(0, &Ok(grid));
    let read: Value = serde_json::from_str(text.as_str().expect("the reply is a text"))
        .expect("the reply reads as JSON");
    let grid = &read["result"];
    let main = grid["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|card| card["id"] == "main")
        .expect("core.grid reports the card main");
    main["sidebars"][name].clone()
}

/// refused runs command with params, which must fail with want and leave the stored card as it was.
fn refused(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
    want: &str,
) {
    let before = stored(shell, cx);
    assert_eq!(
        run(shell, cx, command, params.clone()),
        Err(want.to_string()),
        "{command} {params}"
    );
    assert_eq!(stored(shell, cx), before, "the refused {command} {params}");
}

/// with_left opens the window and sets the left side of the card main to SET.
fn with_left(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = open(app);
    run(
        &shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": SET}),
    )
    .expect("the set of the left side");
    (shell, cx)
}

// contract: layout.card-sidebar.set
#[test]
fn set_shows_a_side_and_off_and_inherit_take_it_away() {
    let mut app = TestAppContext::single();
    let (shell, cx) = with_left(&mut app);
    let left = side(&shell, cx, "left");
    assert_eq!(
        [
            &left["set"],
            &left["size"],
            &left["collapsed"],
            &left["requestedCollapsed"]
        ],
        [&json!(SET), &json!(190), &json!(false), &json!(false)],
        "{left}"
    );
    assert_eq!(stored(&shell, cx)["data"]["sidebars"]["left"]["set"], SET);
    let set = |value: &str| json!({"card": "main", "side": "left", "set": value});
    run(&shell, cx, "core.card.sidebar.set", set("off")).expect("off");
    assert_eq!(side(&shell, cx, "left"), Value::Null);
    assert_eq!(stored(&shell, cx)["data"]["sidebars"]["left"]["set"], "off");
    run(&shell, cx, "core.card.sidebar.set", set("inherit")).expect("inherit");
    assert_eq!(side(&shell, cx, "left"), Value::Null);
    assert_eq!(
        stored(&shell, cx)["data"]["sidebars"]["left"]["set"],
        Value::Null
    );
    refused(
        &shell,
        cx,
        "core.card.sidebar.set",
        set("gone"),
        "unknown sidebar set gone",
    );
}

// contract: layout.card-sidebar.toggle
#[test]
fn toggle_folds_an_open_side_and_opens_a_folded_one_and_keeps_its_size() {
    let mut app = TestAppContext::single();
    let (shell, cx) = with_left(&mut app);
    for folded in [true, false] {
        run(
            &shell,
            cx,
            "core.card.sidebar.toggle",
            json!({"card": "main", "side": "left"}),
        )
        .expect("the toggle");
        let left = side(&shell, cx, "left");
        assert_eq!(
            [
                &left["collapsed"],
                &left["requestedCollapsed"],
                &left["size"]
            ],
            [&json!(folded), &json!(folded), &json!(190)],
            "{left}"
        );
        assert_eq!(
            stored(&shell, cx)["data"]["sidebars"]["left"]["collapsed"],
            folded
        );
    }
    refused(
        &shell,
        cx,
        "core.card.sidebar.toggle",
        json!({"card": "main", "side": "right"}),
        "card main has no right sidebar",
    );
}

// contract: layout.card-sidebar.size
#[test]
fn size_stores_the_size_with_an_open_choice_and_refuses_a_size_outside_the_bounds() {
    let mut app = TestAppContext::single();
    let (shell, cx) = with_left(&mut app);
    run(
        &shell,
        cx,
        "core.card.sidebar.toggle",
        json!({"card": "main", "side": "left"}),
    )
    .expect("the toggle");
    run(
        &shell,
        cx,
        "core.card.sidebar.size",
        json!({"card": "main", "side": "left", "size": 240}),
    )
    .expect("the size");
    let left = side(&shell, cx, "left");
    assert_eq!(
        [&left["size"], &left["collapsed"]],
        [&json!(240), &json!(false)],
        "{left}"
    );
    let stored_left = stored(&shell, cx)["data"]["sidebars"]["left"].clone();
    assert_eq!(
        [&stored_left["size"], &stored_left["collapsed"]],
        [&json!(240), &json!(false)]
    );
    refused(
        &shell,
        cx,
        "core.card.sidebar.size",
        json!({"card": "main", "side": "left", "size": 20}),
        "sidebar size must be 120 to 480 points",
    );
}

// contract: layout.card-sidebar.show
#[test]
fn show_sets_the_requested_fold_of_a_side_and_changes_nothing_when_it_holds() {
    let mut app = TestAppContext::single();
    let (shell, cx) = with_left(&mut app);
    assert_eq!(side(&shell, cx, "left")["requestedCollapsed"], false);
    for shown in [false, true] {
        let params = json!({"card": "main", "side": "left", "shown": shown});
        run(&shell, cx, "core.card.sidebar.show", params.clone()).expect("the show");
        assert_eq!(side(&shell, cx, "left")["requestedCollapsed"], !shown);
        // The same state again changes neither the stored layout nor the state.
        let before = stored(&shell, cx);
        run(&shell, cx, "core.card.sidebar.show", params).expect("the repeat");
        assert_eq!(stored(&shell, cx), before, "a repeated shown {shown}");
        assert_eq!(side(&shell, cx, "left")["requestedCollapsed"], !shown);
    }
    refused(
        &shell,
        cx,
        "core.card.sidebar.show",
        json!({"card": "main", "side": "right", "shown": true}),
        "card main has no right sidebar",
    );
    refused(
        &shell,
        cx,
        "core.card.sidebar.show",
        json!({"card": "main", "side": "left", "shown": "yes"}),
        "shown must be true or false",
    );
}

/// drawn returns the elements of the name name that the last frame drew, in workbench order.
fn drawn(binder: &Binder, name: &str) -> Vec<soksak_workbench_gpuikit::binder::Element> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name && element.bounds.is_some())
        .collect()
}

/// A card draws each side that it shows: a sidebar control in its head for each side, in the order top, bottom, left, right,
/// pressed while the side is open; a grip on the inner edge of each side; the status line `<side> 사이드바 · <set>` of each open
/// side; and a folded side keeps only the divider width (docs/spec/example-model.md#example-model).
#[test]
fn a_card_draws_the_controls_grips_and_status_lines_of_its_sides() {
    let mut app = TestAppContext::single();
    let (shell, cx, binder) = open_bound(&mut app);
    for side in ["left", "top"] {
        run(
            &shell,
            cx,
            "core.card.sidebar.set",
            json!({"card": "main", "side": side, "set": SET}),
        )
        .expect("the set of the side");
    }
    run(
        &shell,
        cx,
        "core.card.sidebar.toggle",
        json!({"card": "main", "side": "top"}),
    )
    .expect("the fold of the top side");
    let folds = drawn(&binder, "core.card.sidebar.fold");
    let params: Vec<Value> = folds
        .iter()
        .map(|element| element.facts.params.clone().unwrap_or(Value::Null))
        .collect();
    assert_eq!(
        params,
        [
            json!({"card": "main", "side": "top"}),
            json!({"card": "main", "side": "left"})
        ],
        "one control for each side, top before left"
    );
    assert!(
        folds
            .iter()
            .all(|element| element.command.as_deref() == Some("core.card.sidebar.toggle")),
        "each control runs core.card.sidebar.toggle"
    );
    let grips = drawn(&binder, "core.card.sidebar.grip");
    assert_eq!(grips.len(), 2, "one grip for each side");
    let statuses: Vec<Option<String>> = drawn(&binder, "core.card.sidebar.status")
        .into_iter()
        .map(|element| element.facts.text)
        .collect();
    assert_eq!(
        statuses,
        [Some("왼쪽 사이드바 · Fixture".to_string())],
        "only the open side ends in a status line"
    );
    let divider = 6.;
    let top = grips
        .iter()
        .find(|element| element.facts.params == Some(json!({"card": "main", "side": "top"})))
        .and_then(|element| element.bounds)
        .expect("the grip of the top side");
    assert_eq!(
        f32::from(top.size.height),
        divider,
        "a folded side keeps the divider width"
    );
    let left = grips
        .iter()
        .find(|element| element.facts.params == Some(json!({"card": "main", "side": "left"})))
        .and_then(|element| element.bounds)
        .expect("the grip of the left side");
    assert_eq!(
        f32::from(left.size.width),
        divider,
        "the grip of an open side is the divider wide"
    );
    assert_eq!(side(&shell, cx, "left")["shownSize"], json!(190));
}

// contract: workspace.stored.member-order
#[test]
fn the_stored_text_in_the_build_of_gpuikit_writes_the_members_in_the_order_of_their_names() {
    // The build of gpuikit keeps the order in which the members of a value arrive, so the host decides the stored order itself.
    assert_eq!(
        stored_text(&json!({"zeta": 1, "alpha": {"size": 240.0, "card": "main"}})),
        Ok(
            "{\n  \"alpha\": {\n    \"card\": \"main\",\n    \"size\": 240\n  },\n  \"zeta\": 1\n}"
                .to_string()
        )
    );
}
