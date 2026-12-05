//! The commands of the card head run on the shown space of the window: `core.card.menu` asks the plugin of a new tab under its tool,
//! `core.card.tools` lists the tools that the head folds into ⋯, `core.card.tab-list` lists the tabs of the card, `core.card.fullscreen`
//! presents the card across the plane, `core.space.apps` lists the tabs of the space by card while a card is fullscreen,
//! `core.card.close` closes the card and `core.group.leader` makes the card the leader of its level
//! ([card tools](../../../docs/spec/example-model.md#card-tools), [card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
//! The page and the workbench of the mygo host run the same cases
//! ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    declarations::declarations,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// The fullscreen refusal of a change of the layout of a card while the card a is fullscreen.
fn held(card: &str) -> String {
    format!(
        "card {card}: the layout does not change while card a is fullscreen; restore the arrangement first"
    )
}

/// manifests are the plugins of the window: notes and acme with a surface, and tool without one.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "surface": {}}),
        json!({"id": "acme", "name": "Acme", "mark": "A", "surface": {}}),
        json!({"id": "tool", "name": "Tool", "sections": []}),
    ]
}

/// card returns the stored card node id with a tab of notes for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({
        "card": id,
        "data": {
            "activeId": tabs[0],
            "tabs": tabs
                .iter()
                .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}")}))
                .collect::<Vec<Value>>(),
        },
    })
}

/// model returns the model of a window that shows the project p: its active space s1 holds the layout layout and its space s2 the
/// card c2 with the tab d1.
fn model(layout: Value) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": layout},
                {"id": "s2", "title": "space 2", "layout": {
                    "state": {"root": card("c2", &["d1"])}, "leader": "c2", "lastCard": 1,
                }},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// pair is the layout of the cards a, with the tabs a1 and a2, and b, with the tab b1, side by side at the shares left and right, a
/// leading.
fn pair(left: f64, right: f64) -> Value {
    json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": left, "node": card("a", &["a1", "a2"])},
            {"share": right, "node": card("b", &["b1"])},
        ]}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    })
}

/// sliced is the layout of a column of the cards a, with the tabs a1 and a2, over c, with the tab c1, beside the card b, with the
/// tab b1: a and c stand under two cuts, b under one.
fn sliced() -> Value {
    json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": {"cut": "y", "kids": [
                {"share": 0.5, "node": card("a", &["a1", "a2"])},
                {"share": 0.5, "node": card("c", &["c1"])},
            ]}},
            {"share": 0.5, "node": card("b", &["b1"])},
        ]}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    })
}

/// open opens a window of width by 800 whose shell shows model and calls a host that answers the read of the appearance with dark
/// and every other call with null, draws a frame and returns the binder, the shell and the window.
fn open(
    app: &mut TestAppContext,
    model: Model,
    width: f32,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(width), px(800.)));
    redraw(cx);
    (binder, shell, cx)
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

/// perform runs command with params on the shell, as a press of its element does, and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(command, &params, cx);
            cx.notify();
        })
    });
    redraw(cx);
}

/// refused runs command with params and returns the text of the error that the window shows for it, or None when it shows none.
fn refused(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Option<String> {
    let before = failures(shell, cx);
    perform(shell, cx, command, params);
    let after = failures(shell, cx);
    after
        .into_iter()
        .skip(before.len())
        .find(|(place, _)| place == command)
        .map(|(_, text)| text)
}

/// failures returns the place and the text of each error that the window shows.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    })
}

/// status reads the status name of the window.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
}

/// layout returns the stored layout of the active space s1 of the shown project.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

/// keys returns the keys of the items of the status `core.picker` picker.
fn keys(picker: &Value) -> Vec<String> {
    picker["items"]
        .as_array()
        .expect("the items of the picker")
        .iter()
        .map(|item| {
            item["key"]
                .as_str()
                .expect("the key of an item")
                .to_string()
        })
        .collect()
}

/// pick picks the item key of the open picker through `core.picker.pick` with its index.
fn pick(shell: &Entity<Shell>, cx: &mut VisualTestContext, key: &str) {
    let picker = status(shell, cx, "core.picker");
    let index = keys(&picker)
        .iter()
        .position(|item| item == key)
        .unwrap_or_else(|| panic!("the picker {picker} has no item {key}"));
    perform(shell, cx, "core.picker.pick", json!({"index": index}));
}

/// drawn returns the number of the elements of name in the last frame that the frame lays out.
fn drawn(binder: &Binder, name: &str) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == name && element.bounds.is_some())
        .count()
}

/// acts returns the `acts` of the card id in `core.grid`.
fn acts(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    status(shell, cx, "core.grid")["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .find(|card| card["id"] == id)
        .unwrap_or_else(|| panic!("core.grid reports no card {id}"))["acts"]
        .clone()
}

// contract: card.menu.asks-the-plugin-of-the-new-card
#[test]
fn the_menu_of_a_tool_asks_the_plugin_of_the_new_tab_and_closes_on_the_same_command() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let before = layout(&shell, cx);
    perform(
        &shell,
        cx,
        "core.card.menu",
        json!({"card": "a", "menu": "add"}),
    );
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(picker["open"], true, "the add menu is open: {picker}");
    assert_eq!(picker["title"], "새 탭에 무엇을 띄울까");
    assert_eq!(
        keys(&picker),
        ["notes", "acme"],
        "one item for each loaded plugin with a surface"
    );
    let names: Vec<&Value> = picker["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| &item["name"])
        .collect();
    assert_eq!(names, [&json!("Notes"), &json!("Acme")]);
    assert_eq!(
        drawn(&binder, "core.picker.item"),
        2,
        "the layer draws the items"
    );
    assert_eq!(layout(&shell, cx), before, "the menu changes no layout");
    perform(
        &shell,
        cx,
        "core.card.menu",
        json!({"card": "a", "menu": "add"}),
    );
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the same command closes the menu"
    );
    assert_eq!(drawn(&binder, "core.picker.item"), 0);
    for menu in ["split-x", "split-y", "group-x", "group-y"] {
        perform(
            &shell,
            cx,
            "core.card.menu",
            json!({"card": "a", "menu": menu}),
        );
        let picker = status(&shell, cx, "core.picker");
        assert_eq!(
            picker["title"], "새 위치에 무엇을 띄울까",
            "{menu}: {picker}"
        );
        assert_eq!(keys(&picker), ["notes", "acme"], "{menu}");
    }
    perform(&shell, cx, "core.picker.close", json!({}));
    assert_eq!(status(&shell, cx, "core.picker")["open"], false);
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    assert_eq!(
        refused(
            &shell,
            cx,
            "core.card.menu",
            json!({"card": "a", "menu": "add"})
        ),
        Some(held("a"))
    );
    assert_eq!(status(&shell, cx, "core.picker")["open"], false);
}

// contract: card.menu.asks-the-plugin-of-the-new-card
#[test]
fn the_menu_of_a_disabled_tool_is_refused() {
    // The card b stands below a in a band lower than two cards of the minimum height, so it cannot split stacked, and its wide
    // head shows every tool.
    let stacked = json!({
        "state": {"root": {"cut": "y", "kids": [
            {"share": 0.85, "node": card("a", &["a1", "a2"])},
            {"share": 0.15, "node": card("b", &["b1"])},
        ]}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    });
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(stacked), 1200.);
    let head = acts(&shell, cx, "b");
    assert_eq!(
        (&head["split-y"]["enabled"], &head["split-y"]["hidden"]),
        (&json!(false), &json!(false)),
        "the low card b shows a disabled split-y: {head}"
    );
    let before = layout(&shell, cx);
    assert_eq!(
        refused(
            &shell,
            cx,
            "core.card.menu",
            json!({"card": "b", "menu": "split-y"})
        ),
        Some("card b cannot split-y".to_string())
    );
    assert_eq!(status(&shell, cx, "core.picker")["open"], false);
    assert_eq!(layout(&shell, cx), before);
}

// contract: card.tools.lists-the-folded-tools
#[test]
fn the_tool_menu_lists_the_enabled_tools_that_the_head_folds_and_runs_them() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 560.);
    let head = acts(&shell, cx, "a");
    assert_eq!(
        head["tools"], "menu",
        "the head of a folds its tools: {head}"
    );
    let folded: Vec<(&str, &str)> = [
        ("add", "add"),
        ("split-x", "x"),
        ("split-y", "y"),
        ("group-x", "gx"),
        ("group-y", "gy"),
        ("leader", "leader"),
        ("fullscreen", "fullscreen"),
        ("close", "close"),
    ]
    .into_iter()
    .filter(|(status, _)| head[status]["enabled"] == true && head[status]["hidden"] == true)
    .collect();
    assert!(
        folded.iter().any(|(_, key)| *key == "add"),
        "the head folds the add tool: {head}"
    );
    perform(&shell, cx, "core.card.tools", json!({"card": "a"}));
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(picker["title"], "카드 도구", "{picker}");
    assert_eq!(
        keys(&picker),
        folded.iter().map(|(_, key)| *key).collect::<Vec<_>>(),
        "the enabled tools that the head does not show, in its order"
    );
    for ((status, _), item) in folded
        .iter()
        .zip(picker["items"].as_array().into_iter().flatten())
    {
        assert_eq!(
            item["name"], head[status]["title"],
            "the name of the tool {status}"
        );
    }
    assert!(
        !keys(&picker)
            .iter()
            .any(|key| key == "fullscreen" || key == "leader"),
        "the head keeps the fullscreen toggle and the leader mark beside ⋯"
    );
    perform(&shell, cx, "core.card.tools", json!({"card": "a"}));
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the same command closes the menu"
    );
    perform(&shell, cx, "core.card.tools", json!({"card": "a"}));
    pick(&shell, cx, "add");
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(picker["open"], true);
    assert_eq!(
        picker["title"], "새 탭에 무엇을 띄울까",
        "the add item opens the add menu"
    );
}

// contract: card.tab-list.selects-a-tab
#[test]
fn the_tab_list_lists_the_tabs_of_the_card_and_its_pick_selects_one() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(picker["title"], "탭 2개", "{picker}");
    assert_eq!(keys(&picker), ["a1", "a2"]);
    let items = picker["items"].as_array().expect("the items");
    assert_eq!(
        (
            &items[0]["name"],
            &items[0]["active"],
            &items[1]["name"],
            &items[1]["active"]
        ),
        (
            &json!("tab a1"),
            &json!(true),
            &json!("tab a2"),
            &json!(false)
        )
    );
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the same command closes the list"
    );
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    pick(&shell, cx, "a2");
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the pick closes the list"
    );
    assert_eq!(
        layout(&shell, cx)["state"]["root"]["kids"][0]["node"]["data"]["activeId"],
        "a2",
        "the picked tab is the active tab of a"
    );
}

// contract: card.fullscreen.toggles-the-presentation
#[test]
fn fullscreen_presents_the_card_across_the_plane_and_the_same_command_restores_it() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let before = layout(&shell, cx);
    assert_eq!(status(&shell, cx, "core.grid")["fullscreen"], Value::Null);
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    let grid = status(&shell, cx, "core.grid");
    assert_eq!(grid["fullscreen"], "a", "{grid}");
    let card = |id: &str| {
        grid["cards"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|card| card["id"] == id)
            .unwrap_or_else(|| panic!("no card {id}"))
            .clone()
    };
    assert_eq!(
        (card("a")["fullscreen"].clone(), card("a")["pane"].clone()),
        (json!(true), json!(0))
    );
    assert_eq!(
        (&card("a")["w"], &card("a")["h"]),
        (&grid["width"], &grid["height"]),
        "a covers the plane"
    );
    assert_eq!(
        (
            card("b")["fullscreen"].clone(),
            card("b")["acts"].clone(),
            card("b")["pane"].clone()
        ),
        (json!(false), Value::Null, Value::Null),
        "the hidden card b reports no acts and no pane"
    );
    assert_eq!(drawn(&binder, "core.card"), 1, "the plane draws a alone");
    assert_eq!(
        drawn(&binder, "core.card.space-apps"),
        1,
        "the head of a shows the space apps button"
    );
    assert_eq!(
        drawn(&binder, "core.card.tab-list"),
        0,
        "the head of a shows no tab list button"
    );
    let head = acts(&shell, cx, "a");
    let names = declarations();
    assert_eq!(
        (
            &head["fullscreen"]["title"],
            &head["close"]["enabled"],
            &head["close"]["title"]
        ),
        (
            &json!(names.card_tool("restore")),
            &json!(false),
            &json!(names.card_tool("layout-held"))
        ),
        "the toggle restores and the close holds the layout"
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "fullscreen changes no stored layout"
    );
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    let grid = status(&shell, cx, "core.grid");
    assert_eq!(
        grid["fullscreen"],
        Value::Null,
        "the same command restores the arrangement"
    );
    assert_eq!(drawn(&binder, "core.card"), 2);
    assert_eq!(drawn(&binder, "core.card.space-apps"), 0);
    assert_eq!(layout(&shell, cx), before);
}

// contract: card.close.closes-or-refuses
#[test]
fn close_removes_the_card_and_refuses_the_last_card_and_a_fullscreen_layout() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    let before = layout(&shell, cx);
    assert_eq!(
        refused(&shell, cx, "core.card.close", json!({"card": "b"})),
        Some(held("b"))
    );
    assert_eq!(layout(&shell, cx), before);
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    assert_eq!(
        refused(&shell, cx, "core.card.close", json!({"card": "a"})),
        None
    );
    let stored = layout(&shell, cx);
    assert_eq!(
        stored["state"]["root"]["card"], "b",
        "b takes the plane: {stored}"
    );
    assert_eq!(stored["leader"], "b", "b leads the level that a left");
    assert_eq!(
        stored["focusedId"],
        Value::Null,
        "the closed card a held the focus"
    );
    let cards = status(&shell, cx, "core.grid")["cards"].clone();
    assert_eq!(cards.as_array().map(Vec::len), Some(1), "{cards}");
    assert_eq!(
        refused(&shell, cx, "core.card.close", json!({"card": "b"})),
        Some("card b cannot close".to_string())
    );
    assert_eq!(layout(&shell, cx), stored);
}

// contract: group.leader.makes-the-card-lead
#[test]
fn the_leader_command_makes_the_card_lead_its_level_and_answers_the_same_again() {
    let grouped = json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": {"box": "card-3", "data": {"name": "그룹 1", "leader": "a"}, "inner": {"cut": "y", "kids": [
                {"share": 0.5, "node": card("a", &["a1"])},
                {"share": 0.5, "node": card("c", &["c1"])},
            ]}}},
            {"share": 0.5, "node": card("b", &["b1"])},
        ]}},
        "leader": "card-3", "lastCard": 3, "focusedId": "a",
    });
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped), 1200.);
    let leader = |shell: &Entity<Shell>, cx: &mut VisualTestContext, card: &str| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.answer("core.group.leader", &json!({"card": card}), cx)
            })
        })
    };
    assert_eq!(
        leader(&shell, cx, "c"),
        Ok(json!({"card": "c", "group": "card-3"}))
    );
    let stored = layout(&shell, cx);
    assert_eq!(
        stored["state"]["root"]["kids"][0]["node"]["data"]["leader"],
        "c"
    );
    assert_eq!(
        leader(&shell, cx, "c"),
        Ok(json!({"card": "c", "group": "card-3"}))
    );
    assert_eq!(
        layout(&shell, cx),
        stored,
        "a second application changes nothing"
    );
    assert_eq!(
        leader(&shell, cx, "b"),
        Ok(json!({"card": "b", "group": null}))
    );
    assert_eq!(layout(&shell, cx)["leader"], "b");
    assert_eq!(
        leader(&shell, cx, "zz"),
        Err("card zz is not in the layout of window main".to_string())
    );
    assert_eq!(
        leader(&shell, cx, "c2"),
        Err("card c2 is in space s2, which is not active".to_string())
    );
}

// contract: space.apps.lists-the-tabs-by-card
#[test]
fn the_space_apps_list_the_tabs_of_the_space_by_card_and_their_pick_moves_fullscreen() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(sliced()), 1200.);
    assert_eq!(
        refused(&shell, cx, "core.space.apps", json!({"card": "a"})),
        Some("card a is not fullscreen".to_string())
    );
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    perform(&shell, cx, "core.space.apps", json!({"card": "a"}));
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(picker["title"], "스페이스 앱 4개", "{picker}");
    assert_eq!(
        picker["groups"],
        json!([
            {"id": "a", "name": "카드 1", "depth": 1},
            {"id": "c", "name": "카드 2", "depth": 1},
            {"id": "b", "name": "카드 3", "depth": 0},
        ])
    );
    assert_eq!(keys(&picker), ["a/a1", "a/a2", "c/c1", "b/b1"]);
    let items = picker["items"].as_array().expect("the items");
    let groups: Vec<&Value> = items.iter().map(|item| &item["group"]).collect();
    assert_eq!(groups, [&json!("a"), &json!("a"), &json!("c"), &json!("b")]);
    let active: Vec<&Value> = items.iter().map(|item| &item["active"]).collect();
    assert_eq!(
        active,
        [&json!(true), &json!(false), &json!(false), &json!(false)]
    );
    assert_eq!(
        drawn(&binder, "core.picker.group-icon"),
        3,
        "a map for each card"
    );
    let indent = f64::from(f32::from(declarations().length("picker-indent")));
    let columns = &picker["columns"]["groups"];
    assert_eq!(
        columns[0]["icon"].as_f64().map(|icon| icon - indent),
        columns[2]["icon"].as_f64(),
        "a heading stands one indent in for each level: {columns}"
    );
    perform(&shell, cx, "core.space.apps", json!({"card": "a"}));
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the same command closes the list"
    );
    perform(&shell, cx, "core.space.apps", json!({"card": "a"}));
    pick(&shell, cx, "c/c1");
    assert_eq!(
        status(&shell, cx, "core.grid")["fullscreen"],
        "c",
        "the pick moves fullscreen to c"
    );
    perform(&shell, cx, "core.space.apps", json!({"card": "c"}));
    pick(&shell, cx, "a/a2");
    assert_eq!(status(&shell, cx, "core.grid")["fullscreen"], "a");
    assert_eq!(
        layout(&shell, cx)["state"]["root"]["kids"][0]["node"]["kids"][0]["node"]["data"]["activeId"],
        "a2",
        "the pick shows the picked tab"
    );
}
