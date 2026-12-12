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
    program_state::page_text,
    registry::Changed,
    requests::reply,
    shell::{Model, Project, Shell},
};

/// SET is the set of the common settings that a side of a case shows.
const SET: &str = "fixture-set";
/// MARKS and NOTES are the sections of the sets `fixture-list` and `fixture-tabs`: a fill section with a caption and a section of 80
/// points without one.
const MARKS: &str = "fixture-parts.marks";
const NOTES: &str = "fixture-parts.notes";

/// model returns the model of a window that shows the project p, whose active space holds the card main with the tab tab-aaaaa1,
/// and whose common settings hold the set SET without links.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        // The plugin of the sections of the section cases, which has no surface (docs/spec/plugins.md#sections).
        json!({"id": "fixture-parts", "name": "fixture-parts", "sections": [
            {"id": MARKS, "name": "표시", "composition": {"kind": "view", "page": "ui/marks.html"}, "height": "fill", "caption": true},
            {"id": NOTES, "name": "메모", "composition": {"kind": "view", "page": "ui/notes.html"}, "height": 80},
        ]}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert(
        "sets".into(),
        json!([
            {"id": SET, "title": "Fixture", "sections": [], "layout": "list"},
            {"id": "fixture-list", "title": "Fixture list", "sections": [MARKS, NOTES], "layout": "list"},
            {"id": "fixture-tabs", "title": "Fixture tabs", "sections": [MARKS, NOTES], "layout": "tabs"},
        ]),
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

/// space_layout returns the stored layout of the space s1 as another host reads it: read back from the text that the host writes to
/// projects.json for it.
fn space_layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let layout =
        cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone());
    let text = stored_text(&layout).expect("the stored text of the space layout");
    serde_json::from_str(&text).expect("the stored text reads as JSON")
}

/// read returns the status name as a client reads it: read back from the text of the reply that the host passes on.
fn read(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    let value = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": name}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .unwrap_or_else(|error| panic!("the status {name}: {error}"));
    let text = reply(0, &Ok(value));
    let read: Value = serde_json::from_str(text.as_str().expect("the reply is a text"))
        .expect("the reply reads as JSON");
    read["result"].clone()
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

/// The sides of a card stand in the workbench order top, bottom, left and right whatever order they were shown in: their grips in
/// the element tree and their entries in core.sidebars (docs/spec/example-model.md#example-model).
// contract: layout.card-sidebar.sides-keep-their-order
#[test]
fn the_sides_of_a_card_keep_their_order_whatever_order_they_were_shown_in() {
    let mut app = TestAppContext::single();
    let (shell, cx, binder) = open_bound(&mut app);
    for side in ["left", "right", "bottom", "top"] {
        run(
            &shell,
            cx,
            "core.card.sidebar.set",
            json!({"card": "main", "side": side, "set": SET}),
        )
        .expect("the set of the side");
    }
    let order = ["top", "bottom", "left", "right"];
    let grips: Vec<Value> = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.card.sidebar.grip")
        .map(|element| element.facts.params.unwrap_or(Value::Null)["side"].clone())
        .collect();
    assert_eq!(
        grips,
        order.map(|side| json!(side)),
        "the grips in the element tree"
    );
    let reported: Vec<Value> = read(&shell, cx, "core.sidebars")
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|sidebar| sidebar["sidebar"].clone())
        .collect();
    assert_eq!(
        reported,
        order.map(|side| json!(format!("main:{side}"))),
        "core.sidebars"
    );
}

/// A card draws each side that it shows: a sidebar control in its head for each side, in the order top, bottom, left, right,
/// pressed while the side is open; a grip on the inner edge of each side; no status line, as the members column of the room board
/// (Main.dc.html `.members`) ends in its list, so the set of an open left side runs to the bottom edge of the card; and a folded side
/// keeps only the divider width (docs/spec/example-model.md#example-model).
#[test]
fn a_card_draws_the_controls_and_grips_of_its_sides_and_no_status_line() {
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
    assert!(
        drawn(&binder, "core.card.sidebar.status").is_empty(),
        "a side ends in a status line"
    );
    let bottom = |name: &str, key: Option<&str>| {
        binder
            .tree()
            .into_iter()
            .find(|element| element.name == name && key.is_none_or(|key| element.item.as_ref() == key))
            .and_then(|element| element.bounds)
            .map(|bounds| bounds.origin.y + bounds.size.height)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let p = soksak_workbench_gpuikit::declarations::declarations();
    assert_eq!(
        bottom("core.sidebar", Some("main:left")),
        bottom("core.card", None) - p.length("bw"),
        "the set of the left side does not reach the bottom edge of the card"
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

/// The set of each side keeps the divider free on the inner edge of its side, the holder margin of sidebarSet in sidebarCard
/// (docs/spec/components/sidebar.json, F1987-54.01), as the page writes `.card-sidebar[data-side=…] > .set`: the set of a left or right
/// side ends at the band of its grip, the set of a bottom side starts below it, and the set of a top side ends the divider above its
/// status line, which stands between the set and the grip in the column of the side.
#[test]
fn the_set_of_each_side_stops_before_the_band_of_its_grip() {
    let mut app = TestAppContext::single();
    let (shell, cx, binder) = open_bound(&mut app);
    for side in ["left", "right", "top", "bottom"] {
        run(
            &shell,
            cx,
            "core.card.sidebar.set",
            json!({"card": "main", "side": side, "set": SET}),
        )
        .expect("the set of the side");
    }
    let bounds = |name: &str, key: &str| {
        drawn(&binder, name)
            .into_iter()
            .find(|element| element.item.as_ref() == key)
            .and_then(|element| element.bounds)
            .unwrap_or_else(|| panic!("no {name} of {key}"))
    };
    for side in ["left", "right", "top", "bottom"] {
        let key = format!("main:{side}");
        let set = bounds("core.sidebar", &key);
        let grip = bounds("core.card.sidebar.grip", &key);
        let status = bounds("core.card.sidebar.status", &key);
        // The inner edge of the set and the edge of what follows it on that side: the band of the grip, which is the divider wide and
        // takes the margin of the set, or, on a top side, the status line, which the margin of the set keeps the divider below the set.
        let (set_edge, next_edge) = match side {
            "left" => (set.origin.x + set.size.width, grip.origin.x),
            "right" => (set.origin.x, grip.origin.x + grip.size.width),
            "top" => (set.origin.y + set.size.height + px(6.), status.origin.y),
            _ => (set.origin.y, grip.origin.y + grip.size.height),
        };
        assert_eq!(set_edge, next_edge, "the set of the {side} side keeps the divider on its inner edge");
    }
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

/// reported returns core.sidebars with the members of each sidebar that every host reports alike: no rectangle and no mount progress
/// of a section view.
fn reported(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Value> {
    read(shell, cx, "core.sidebars")
        .as_array()
        .expect("core.sidebars is a list")
        .iter()
        .map(|sidebar| {
            let mut kept = sidebar.clone();
            let members = kept.as_object_mut().expect("a sidebar is an object");
            members.remove("rect");
            let sections: Vec<Value> = sidebar["sections"]
                .as_array()
                .expect("the sections of a sidebar are a list")
                .iter()
                .map(|section| {
                    json!({"id": section["id"], "name": section["name"], "surfaceId": section["surfaceId"],
                        "surface": section["surface"], "height": section["height"]})
                })
                .collect();
            members.insert("sections".into(), Value::Array(sections));
            kept
        })
        .collect()
}

/// set_left sets the left side of the card main to set.
fn set_left(shell: &Entity<Shell>, cx: &mut VisualTestContext, set: &str) {
    run(
        shell,
        cx,
        "core.card.sidebar.set",
        json!({"card": "main", "side": "left", "set": set}),
    )
    .unwrap_or_else(|error| panic!("the set {set} of the left side: {error}"));
}

// contract: sidebars.card-sidebar.reports-its-sections
#[test]
fn core_sidebars_reports_the_side_of_a_card_with_its_set_and_its_sections() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app);
    set_left(&shell, cx, "fixture-list");
    let section = |id: &str, name: &str, height: Value| {
        let surface = format!("s1/main:left/{id}");
        json!({"id": id, "name": name, "surfaceId": surface, "surface": "tab-aaaaa1", "height": height})
    };
    let left = json!({
        "sidebar": "main:left", "set": "fixture-list", "layout": "list", "orientation": "vertical",
        "status": "왼쪽 사이드바 · Fixture list", "notice": null, "tab": null, "card": "main", "surface": "tab-aaaaa1",
        "placement": "card", "plugin": null, "side": null,
        "sections": [section(MARKS, "표시", json!("fill")), section(NOTES, "메모", json!(80))],
    });
    assert_eq!(reported(&shell, cx), vec![left.clone()]);
    run(
        &shell,
        cx,
        "core.card.sidebar.toggle",
        json!({"card": "main", "side": "left"}),
    )
    .expect("the fold of the left side");
    assert_eq!(
        reported(&shell, cx),
        vec![left],
        "a folded side is reported"
    );
    set_left(&shell, cx, "off");
    assert_eq!(read(&shell, cx, "core.sidebars"), json!([]));
}

// contract: sidebars.section-select.keeps-the-tab-of-the-sidebar
#[test]
fn section_select_shows_one_section_of_a_tabs_set_and_the_space_keeps_it() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app);
    set_left(&shell, cx, "fixture-tabs");
    let tab = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        read(shell, cx, "core.sidebars")[0]["tab"].clone()
    };
    assert_eq!(tab(&shell, cx), json!(MARKS));
    run(
        &shell,
        cx,
        "core.sidebar.section.select",
        json!({"sidebar": "main:left", "section": NOTES}),
    )
    .expect("the select");
    assert_eq!(tab(&shell, cx), json!(NOTES));
    assert_eq!(
        space_layout(&shell, cx)["sidebars"]["main:left"],
        json!({"tab": NOTES})
    );
    let refused = |shell: &Entity<Shell>, cx: &mut VisualTestContext, params: Value, want: &str| {
        let before = space_layout(shell, cx);
        assert_eq!(
            run(shell, cx, "core.sidebar.section.select", params.clone()),
            Err(want.to_string()),
            "{params}"
        );
        assert_eq!(
            space_layout(shell, cx),
            before,
            "the refused select {params}"
        );
    };
    refused(
        &shell,
        cx,
        json!({"sidebar": "main:right", "section": MARKS}),
        "no sidebar main:right is drawn",
    );
    refused(
        &shell,
        cx,
        json!({"sidebar": "main:left", "section": "fixture-parts.gone"}),
        "sidebar main:left has no section fixture-parts.gone",
    );
    set_left(&shell, cx, "fixture-list");
    refused(
        &shell,
        cx,
        json!({"sidebar": "main:left", "section": NOTES}),
        "sidebar main:left does not use the tabs layout",
    );
}

/// slots returns the bounds of each surface slot that the last frame that drew other lines recorded, by surface id.
fn slots(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> Vec<(String, gpui_kit::Bounds<gpui_kit::Pixels>)> {
    cx.update(|_, cx| shell.read(cx).surfaces().lines())
        .into_iter()
        .map(|slot| (slot.surface.to_string(), slot.bounds))
        .collect()
}

/// The body of each shown section is the slot of its section surface, keyed by the section surface id, beside the slot of the tab
/// ([section seats](../../../docs/spec/native-surfaces.md#section-seats)): in a list set the caption of a section that declares one
/// stands above its body, a section of 80 points has 80 points and the fill section takes the rest of the set; in a tabs set only
/// the selected section has a slot, and a folded side has none, so the placement holds their seats hidden.
#[test]
fn the_body_of_each_shown_section_records_the_slot_of_its_section_surface() {
    let mut app = TestAppContext::single();
    let (shell, cx, binder) = open_bound(&mut app);
    set_left(&shell, cx, "fixture-list");
    let marks = "s1/main:left/fixture-parts.marks";
    let notes = "s1/main:left/fixture-parts.notes";
    let held = slots(&shell, cx);
    let at = |id: &str| {
        held.iter()
            .find(|(held, _)| held == id)
            .map(|(_, bounds)| *bounds)
            .unwrap_or_else(|| panic!("no slot of {id} in {held:?}"))
    };
    assert_eq!(held.len(), 3, "the tab and the two sections: {held:?}");
    let set = drawn(&binder, "core.sidebar")
        .first()
        .and_then(|element| element.bounds)
        .expect("the set of the left side");
    let caption = drawn(&binder, "core.sidebar.section.header");
    assert_eq!(
        caption.len(),
        1,
        "only the section that declares caption has one"
    );
    let caption = caption[0].bounds.expect("the caption of marks");
    let (marks_slot, notes_slot) = (at(marks), at(notes));
    assert_eq!(
        caption.origin.y, set.origin.y,
        "the set starts with the caption"
    );
    assert_eq!(marks_slot.origin.y, caption.origin.y + caption.size.height);
    assert_eq!(notes_slot.size.height, px(80.));
    assert_eq!(
        marks_slot.size.height,
        set.size.height - caption.size.height - px(80.),
        "the fill section takes the rest of the set"
    );
    assert_eq!(
        notes_slot.origin.y,
        marks_slot.origin.y + marks_slot.size.height
    );
    assert_eq!(
        [marks_slot.size.width, notes_slot.size.width],
        [set.size.width, set.size.width]
    );
    let rect = &read(&shell, cx, "core.sidebars")[0]["rect"];
    // The reply writes each number as JSON.stringify writes it, so the expected rectangle is read from the same text.
    let expected: Value = serde_json::from_str(&page_text(&json!([
        f32::from(set.origin.x),
        f32::from(set.origin.y),
        f32::from(set.size.width),
        f32::from(set.size.height)
    ])))
    .expect("the page text reads as JSON");
    assert_eq!(
        json!([&rect["x"], &rect["y"], &rect["w"], &rect["h"]]),
        expected,
        "core.sidebars reports the rectangle of the set"
    );
    set_left(&shell, cx, "fixture-tabs");
    let mut ids: Vec<String> = slots(&shell, cx).into_iter().map(|(id, _)| id).collect();
    ids.sort();
    assert_eq!(
        ids,
        [marks, "tab-aaaaa1"],
        "a tabs set seats its selected section"
    );
    let tabs: Vec<Option<String>> = drawn(&binder, "core.sidebar.section.tab")
        .into_iter()
        .map(|element| element.facts.text)
        .collect();
    assert_eq!(tabs, [Some("표시".to_string()), Some("메모".to_string())]);
    run(
        &shell,
        cx,
        "core.card.sidebar.toggle",
        json!({"card": "main", "side": "left"}),
    )
    .expect("the fold of the left side");
    let ids: Vec<String> = slots(&shell, cx).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, ["tab-aaaaa1"], "a folded side seats no section");
}

/// A section has no tab whose params its view could replace: the view call `tab.params` of a section surface that the window places
/// is refused, which the window knows from the surface that it holds and not from the form of its id
/// ([tab parameters](../../../docs/spec/plugins.md#pluginjson)).
// contract: tab-params.replaces-the-params-of-the-tab
#[test]
fn a_section_is_refused_the_params_of_a_tab() {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let replies: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
    let calls: Calls = Arc::new({
        let replies = replies.clone();
        move |name, argument| match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            // The host takes the placement, so the window holds the section surface that it placed.
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "viewReply" => {
                replies.lock().expect("the replies").push(argument.clone());
                Ok(Value::Null)
            }
            _ => Ok(Value::Null),
        }
    });
    let binder = Rc::new(Binder::default());
    let model = model();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    set_left(&shell, cx, "fixture-list");
    let surface = "s1/main:left/fixture-parts.marks";
    let payload = json!({"surface": surface, "plugin": "fixture-parts", "generation": 1, "id": 5, "command": "tab.params", "params": {"params": null}});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&payload, cx)));
    redraw(cx);
    let reply = replies
        .lock()
        .expect("the replies")
        .last()
        .cloned()
        .expect("the reply of tab.params");
    assert_eq!(
        reply["error"]["message"],
        json!("view call tab.params is served to a tab only"),
        "{reply}"
    );
}

/// A stored sidebars state, or a stored side, that is no object is refused by every writer and by the reader, with an error and
/// no change of the data: no writer stops on it, and none writes into it.
#[test]
fn a_stored_sidebar_state_that_is_no_object_is_refused_by_each_writer() {
    use soksak_workbench_gpuikit::layout::sidebars::{self, SidebarSizes};
    let sizes = SidebarSizes {
        size: 190.0,
        min: 120.0,
        max: 480.0,
    };
    let sets = Map::new();
    for stored in [json!({"sidebars": "left"}), json!({"sidebars": {"left": 1}})] {
        let mut data = stored.clone();
        assert!(sidebars::set_sidebar("a", &mut data, "left", "inherit", &sets).is_err());
        assert!(
            sidebars::toggle_sidebar("a", &mut data, "left", sizes, None, &sets, false).is_err()
        );
        assert!(
            sidebars::size_sidebar("a", &mut data, "left", 200.0, sizes, None, &sets).is_err()
        );
        assert!(sidebars::effective_sidebar("a", &data, "left", sizes, None, &sets).is_err());
        assert_eq!(data, stored, "the refused state stays as stored");
    }
}
