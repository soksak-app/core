//! The commands of the card head run on the shown space of the window: `core.card.menu` asks the plugin of a new tab under its tool,
//! `core.card.tools` lists the tools that the head folds into ⋯, `core.card.tab-list` lists the tabs of the card, `core.card.fullscreen`
//! presents the card across the plane, `core.space.apps` lists the tabs of the space by card while a card is fullscreen,
//! `core.card.close` closes the card and `core.group.leader` makes the card the leader of its level
//! ([card tools](../../../docs/spec/example-model.md#card-tools), [card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
//! A group card is drawn with its header and its buttons, and `core.card.fullscreen` presents it with the cards inside it
//! ([groups](../../../docs/spec/groups.md#headers)), and a drag of its header moves it
//! ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
//! The page and the workbench of the mygo host run the same cases
//! ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

#[path = "support/tooltip.rs"]
mod tooltip_place;
#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
};

use gpui_kit::{
    AssetSource, Bounds, Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    Pixels, Role, TestAppContext, VisualTestContext, base::test_support, point, px, size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    components::DeclaredIcons,
    declarations::declarations,
    host_calls::Calls,
    platform::MAC_KEYS,
    projects::Random,
    registry::Changed,
    shell::{Model, Project, Shell},
    shortcuts::keystroke,
};

/// The fullscreen refusal of a change of the layout of a card while the card a is fullscreen.
fn held(card: &str) -> String {
    format!(
        "card {card}: the layout does not change while card a is fullscreen; restore the arrangement first"
    )
}

/// The icon of the plugin notes.
const NOTES_ICON: &str = r#"<path d="M2 2h12"/>"#;

/// The icon of the plugin acme.
const ACME_ICON: &str = r#"<circle cx="8" cy="8" r="5"/>"#;

/// manifests are the plugins of the window: notes and acme with a surface, and tool without one.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": NOTES_ICON, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "acme", "name": "Acme", "mark": "A", "icon": ACME_ICON, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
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
                .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "origin": {"directory": null}}))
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
    let calls: Calls = Arc::new(|name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    });
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(width), px(800.)));
    redraw(cx);
    (binder, shell, cx)
}

/// open_sent opens the window as open does and keeps the argument of each syncSurfaces call that the shell sends to the host.
fn open_sent(
    app: &mut TestAppContext,
    model: Model,
) -> (
    Entity<Shell>,
    &mut VisualTestContext,
    Arc<Mutex<Vec<Value>>>,
) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = Arc::new({
        let sent = sent.clone();
        move |name, argument| match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => {
                sent.lock()
                    .expect("the sent requests")
                    .push(argument.clone());
                Ok(json!({"ticket": 1, "placements": []}))
            }
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(900.), px(800.)));
    redraw(cx);
    (shell, cx, sent)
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
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 2400.);
    // A head in the stage bar shows every tool and no ⋯, so it refuses the press of ⋯.
    assert_eq!(acts(&shell, cx, "a")["tools"], "bar");
    assert_eq!(
        refused(&shell, cx, "core.card.tools", json!({"card": "a"})).as_deref(),
        Some("card a has no tool menu button")
    );
    assert_eq!(status(&shell, cx, "core.picker")["open"], false);
    cx.simulate_resize(size(px(560.), px(800.)));
    redraw(cx);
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
    // The indent of a level is the step u-6 of the scale at the frame factor 1; a space step is the same at every text size.
    let indent = f64::from(declarations().scale_steps(13., 10.)["u-6"]);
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

/// answer runs command with params on the shell as a request does, draws the next frame and returns its answer or its error.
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

/// stored_card returns the stored card node id under node.
fn stored_card<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node["card"] == id {
        return Some(node);
    }
    if let Some(inner) = node.get("inner") {
        return stored_card(inner, id);
    }
    node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|kid| stored_card(&kid["node"], id))
}

/// tabs_of returns the id, the plugin and the title of each tab of the stored card id of layout, and its active tab.
fn tabs_of(layout: &Value, id: &str) -> (Vec<(String, String, String)>, Value) {
    let card = stored_card(&layout["state"]["root"], id)
        .unwrap_or_else(|| panic!("the layout {layout} holds no card {id}"));
    let tabs = card["data"]["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|tab| {
            let text = |key: &str| tab[key].as_str().unwrap_or_default().to_string();
            (text("id"), text("plugin"), text("title"))
        })
        .collect();
    (tabs, card["data"]["activeId"].clone())
}

/// kid_ids returns the id of the card or the group card of each kid of the stored cut node.
fn kid_ids(node: &Value) -> Vec<Value> {
    node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|kid| {
            kid["node"]
                .get("card")
                .unwrap_or(&kid["node"]["box"])
                .clone()
        })
        .collect()
}

/// icons returns the key of each item of the open picker with whether its icon slot draws an icon.
fn icons(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, Value)> {
    status(shell, cx, "core.picker")["items"]
        .as_array()
        .expect("the items of the picker")
        .iter()
        .map(|item| {
            (
                item["key"].as_str().unwrap_or_default().to_string(),
                item["icon"].clone(),
            )
        })
        .collect()
}

/// grouped is the layout of the group card card-3 of a over c beside the card b, a leading the group and card-3 the root level.
fn grouped() -> Value {
    json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": {"box": "card-3", "data": {"name": "그룹 1", "leader": "a"}, "inner": {"cut": "y", "kids": [
                {"share": 0.5, "node": card("a", &["a1"])},
                {"share": 0.5, "node": card("c", &["c1"])},
            ]}}},
            {"share": 0.5, "node": card("b", &["b1"])},
        ]}},
        "leader": "card-3", "lastCard": 3, "focusedId": "a",
    })
}

/// nested is the layout of the group card card-5, which holds the group card card-4 of a over c beside the card d, beside the card
/// b, with a focused.
fn nested() -> Value {
    json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.6, "node": {"box": "card-5", "data": {"name": "그룹 2", "leader": "card-4"}, "inner": {"cut": "x", "kids": [
                {"share": 0.5, "node": {"box": "card-4", "data": {"name": "그룹 1", "leader": "a"}, "inner": {"cut": "y", "kids": [
                    {"share": 0.5, "node": card("a", &["a1"])},
                    {"share": 0.5, "node": card("c", &["c1"])},
                ]}}},
                {"share": 0.5, "node": card("d", &["d1"])},
            ]}}},
            {"share": 0.4, "node": card("b", &["b1"])},
        ]}},
        "leader": "card-5", "lastCard": 5, "focusedId": "a",
    })
}

/// Each group card that holds the focused card marks its frame with the number of levels from the focused card up to it, 1 for the
/// group card that holds the card directly, and a group card that holds no focused card has no mark; the marks follow
/// `core.card.focus` ([focus](../../../docs/spec/groups.md#focus)).
#[test]
fn each_group_card_that_holds_the_focused_card_marks_its_frame() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(nested()), 1400.);
    let marks = |binder: &Binder| {
        ["card-4", "card-5"].map(|id| {
            binder
                .reported("core.group", id)
                .unwrap_or_else(|| panic!("the frame of {id} reported its mark"))["focus"]
                .clone()
        })
    };
    assert_eq!(marks(&binder), [json!(1), json!(2)], "a is focused");
    perform(&shell, cx, "core.card.focus", json!({"card": "d"}));
    assert_eq!(marks(&binder), [Value::Null, json!(1)], "d is focused");
    perform(&shell, cx, "core.card.focus", json!({"card": "b"}));
    assert_eq!(marks(&binder), [Value::Null, Value::Null], "b is focused");
    perform(&shell, cx, "core.card.focus", json!({"card": null}));
    assert_eq!(
        marks(&binder),
        [Value::Null, Value::Null],
        "no card is focused"
    );
}

/// The focused card draws the focus ring and every other card none, while `focusInd` is `border`, also at the seam; the ring follows
/// `core.card.focus`, and with `focusInd` `corner` no card draws it ([focus](../../../docs/spec/groups.md#focus)). No tab draws the
/// focus border in either mode, the active tab of the focused card included: only the card shows the focus
/// ([card tabs](../../../docs/spec/example-model.md#card-tabs), F2177-1).
#[test]
fn the_focused_card_draws_the_focus_ring() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(nested()), 1400.);
    let rings = |binder: &Binder| {
        ["a", "b", "c", "d"].map(|id| {
            binder
                .reported("core.card", id)
                .unwrap_or_else(|| panic!("the card {id} reported its ring"))["ring"]
                .clone()
        })
    };
    let tab_rings = |binder: &Binder| {
        ["a1", "b1", "c1", "d1"].map(|id| {
            binder
                .reported("core.card.tab", id)
                .and_then(|report| report.get("ring").cloned())
                .unwrap_or(json!(false))
        })
    };
    let (on, off) = (json!(true), json!(false));
    assert_eq!(
        rings(&binder),
        [on.clone(), off.clone(), off.clone(), off.clone()],
        "a is focused"
    );
    assert_eq!(
        tab_rings(&binder),
        [off.clone(), off.clone(), off.clone(), off.clone()],
        "with a focused the active tab of a draws the focus border"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": "d"}));
    assert_eq!(
        rings(&binder),
        [off.clone(), off.clone(), off.clone(), on.clone()],
        "d is focused"
    );
    assert_eq!(
        tab_rings(&binder),
        [off.clone(), off.clone(), off.clone(), off.clone()],
        "with d focused the active tab of d draws the focus border"
    );
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "gap", "value": 0, "scope": "common"}),
    );
    assert_eq!(
        rings(&binder),
        [off.clone(), off.clone(), off.clone(), on.clone()],
        "d is focused at the seam"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": null}));
    assert_eq!(
        rings(&binder),
        [off.clone(), off.clone(), off.clone(), off.clone()],
        "no card is focused"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": "b"}));
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "focusInd", "value": "corner", "scope": "common"}),
    );
    assert_eq!(
        rings(&binder),
        [off.clone(), off.clone(), off.clone(), off.clone()],
        "the focus indicator corner draws no ring"
    );
    assert_eq!(
        tab_rings(&binder),
        [off.clone(), off.clone(), off.clone(), off],
        "the active tab of b draws the focus border with the focus indicator corner"
    );
}

/// within returns the bounds of the elements of name that lie inside outer in the last frame.
fn lying_in(binder: &Binder, name: &str, outer: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    bounds_of(binder, name)
        .into_iter()
        .filter(|inner| lies_in(*inner, outer))
        .collect()
}

/// With `focusInd` `corner` the focused card draws the focus mark around its body, outside it on every side by `focus-mark-t`, and
/// every other card none; the mark follows `core.card.focus`, and with `focusInd` `border` no card draws it. Each card reports the
/// rectangle of its mark in plane points in `mark`, and `core.rail` reports the mark of the focused card as `focusMark`, with no rail
/// path and no rail group, since no card joins a window sidebar ([focus](../../../docs/spec/groups.md#focus)).
#[test]
fn the_focused_card_draws_the_focus_mark_with_the_focus_indicator_corner() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(nested()), 1400.);
    let marks = |binder: &Binder| {
        ["a", "b", "c", "d"].map(|id| {
            binder
                .reported("core.card", id)
                .unwrap_or_else(|| panic!("the card {id} reported its mark"))["mark"]
                .clone()
        })
    };
    assert_eq!(
        marks(&binder),
        [Value::Null, Value::Null, Value::Null, Value::Null],
        "the focus indicator border draws no mark"
    );
    assert_eq!(
        status(&shell, cx, "core.rail"),
        json!({"path": "", "groups": [], "focusMark": null}),
        "core.rail reports a focus mark that no card draws"
    );
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "focusInd", "value": "corner", "scope": "common"}),
    );
    for id in ["a", "b"] {
        perform(&shell, cx, "core.card.focus", json!({"card": id}));
        let grid = status(&shell, cx, "core.grid");
        let number = |value: &Value| value.as_f64().expect("a number") as f32;
        let (left, top) = (number(&grid["plane"]["x"]), number(&grid["plane"]["y"]));
        let card = grid["cards"]
            .as_array()
            .expect("the cards of core.grid")
            .iter()
            .find(|card| card["id"] == id)
            .unwrap_or_else(|| panic!("core.grid reports no card {id}"));
        let rect = Bounds::new(
            gpui_kit::point(px(left + number(&card["x"])), px(top + number(&card["y"]))),
            size(px(number(&card["w"])), px(number(&card["h"]))),
        );
        let (header, foot) = (
            lying_in(&binder, "core.card.header", rect)[0],
            lying_in(&binder, "core.card.status", rect)[0],
        );
        let out = f32::from(declarations().length("focus-mark-t"));
        let body_top = f32::from(header.origin.y + header.size.height);
        let want = [
            ("x", f32::from(header.origin.x) - left - out),
            ("y", body_top - top - out),
            ("w", f32::from(header.size.width) + 2. * out),
            ("h", f32::from(foot.origin.y) - body_top + 2. * out),
        ];
        let got = marks(&binder);
        let focused = ["a", "b", "c", "d"]
            .iter()
            .position(|each| *each == id)
            .expect("a card of the layout");
        assert_eq!(
            status(&shell, cx, "core.rail")["focusMark"],
            got[focused],
            "core.rail reports another focus mark than the card {id} draws"
        );
        for (index, each) in ["a", "b", "c", "d"].into_iter().enumerate() {
            if each != id {
                assert_eq!(
                    got[index],
                    Value::Null,
                    "with {id} focused the card {each} draws no mark"
                );
                continue;
            }
            for (key, value) in want {
                let mark = got[index][key].as_f64().unwrap_or_else(|| {
                    panic!(
                        "with {id} focused the card {id} draws no mark: {}",
                        got[index]
                    )
                });
                assert!(
                    (mark as f32 - value).abs() < 0.01,
                    "the mark of {id} has {key} {mark}, want {value}"
                );
            }
        }
    }
    perform(&shell, cx, "core.card.focus", json!({"card": null}));
    assert_eq!(
        marks(&binder),
        [Value::Null, Value::Null, Value::Null, Value::Null],
        "no card is focused"
    );
}

/// The line of the empty state of an empty card, `empty` of `cardTools`.
const EMPTY_LINE: &str = "열린 탭이 없습니다.";

/// empty returns the stored card node id without tabs, an empty card.
fn empty(id: &str) -> Value {
    json!({"card": id, "data": {"tabs": [], "activeId": null}})
}

/// beside_empty is the layout of the empty card e beside the card b, with the tab b1, at the shares left and right, b focused.
fn beside_empty(left: f64, right: f64) -> Value {
    json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": left, "node": empty("e")},
            {"share": right, "node": card("b", &["b1"])},
        ]}},
        "leader": "e", "lastCard": 1, "focusedId": "b",
    })
}

/// bounds_of returns the bounds of the elements of name in the last frame that the frame lays out.
fn bounds_of(binder: &Binder, name: &str) -> Vec<Bounds<Pixels>> {
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == name)
        .filter_map(|element| element.bounds)
        .collect()
}

/// lies_in returns whether inner lies inside outer.
fn lies_in(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.origin.x >= outer.origin.x
        && inner.origin.y >= outer.origin.y
        && inner.origin.x + inner.size.width <= outer.origin.x + outer.size.width
        && inner.origin.y + inner.size.height <= outer.origin.y + outer.size.height
}

/// line_drawn returns whether the last frame draws a visible part of the line of the empty state inside within.
fn line_drawn(cx: &mut VisualTestContext, within: Bounds<Pixels>) -> bool {
    cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
            .into_iter()
            .filter(|text| text.visible() && !text.text().trim().is_empty())
            .filter(|text| EMPTY_LINE.contains(text.text().trim()))
            .any(|text| lies_in(text.bounds(), within))
    })
}

/// The body of an empty card shows the line and the add button, `core.card.empty-add`; the button opens the add menu of the card
/// under it, and a pick adds the tab, which takes the place of the empty state. The command refuses a card that holds a tab and a
/// group card ([empty card](../../../docs/spec/example-model.md#empty-card)).
#[test]
fn an_empty_card_shows_its_empty_state_whose_button_opens_the_add_menu() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(beside_empty(0.5, 0.5)), 1200.);
    let card = bounds_of(&binder, "core.card")[0];
    let buttons = bounds_of(&binder, "core.card.empty-add");
    assert_eq!(buttons.len(), 1, "the empty card e draws one button");
    let button = buttons[0];
    let look = cx
        .update(|_, cx| shell.read(cx).model().look())
        .expect("the look of the window")
        .expect("the applied settings")
        .content()
        .expect("the look of the content");
    let d = declarations();
    let line =
        (f32::from(look.text("text-control-at-base")) * d.number("line-height") + 1e-3).floor();
    let height = 2. * f32::from(d.length("field-pad-y") + look.palette.bw) + line;
    assert!(
        (f32::from(button.size.height) - height).abs() < 0.01,
        "the button {button:?} is the workbench button, {height} high"
    );
    assert!(
        lies_in(button, card),
        "the button {button:?} stands inside the card {card:?}"
    );
    assert!(line_drawn(cx, card), "the empty card draws its line");
    let mut before = layout(&shell, cx);
    perform(&shell, cx, "core.card.empty-add", json!({"card": "e"}));
    before["focusedId"] = json!("e");
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(picker["open"], true, "the add menu is open: {picker}");
    assert_eq!(picker["title"], "새 탭에 무엇을 띄울까");
    assert_eq!(keys(&picker), ["notes", "acme"]);
    let item = bounds_of(&binder, "core.picker.item")[0];
    assert!(
        item.origin.y >= button.origin.y + button.size.height,
        "the menu {item:?} stands under the button {button:?}"
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "the button focuses its card, and the menu changes no other layout"
    );
    perform(&shell, cx, "core.card.empty-add", json!({"card": "e"}));
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the same command closes the menu"
    );
    perform(&shell, cx, "core.card.empty-add", json!({"card": "e"}));
    pick(&shell, cx, "notes");
    let stored = layout(&shell, cx);
    let tabs =
        &stored_card(&stored["state"]["root"], "e").expect("the stored card e")["data"]["tabs"];
    assert_eq!(tabs[0]["plugin"], "notes", "the pick added the tab {tabs}");
    assert_eq!(
        bounds_of(&binder, "core.card.empty-add"),
        [],
        "the card with a tab shows no empty state"
    );
    assert!(!line_drawn(cx, card), "the card with a tab draws no line");
    assert_eq!(
        answer(&shell, cx, "core.card.empty-add", json!({"card": "e"})),
        Err("card e is not empty".to_string())
    );
    assert_eq!(
        answer(&shell, cx, "core.card.empty-add", json!({"card": "z"})),
        Err("no card z".to_string())
    );
}

/// A group card is no card for `core.card.empty-add` ([empty card](../../../docs/spec/example-model.md#empty-card)).
#[test]
fn the_button_command_refuses_a_group_card() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(nested()), 1400.);
    assert_eq!(
        answer(&shell, cx, "core.card.empty-add", json!({"card": "card-4"})),
        Err("no card card-4".to_string())
    );
}

/// The Tab key stops at the button of an empty card, and Return or Space presses it
/// ([empty card](../../../docs/spec/example-model.md#empty-card)).
#[test]
fn the_tab_key_stops_at_the_button_of_an_empty_card() {
    for key in ["enter", "space"] {
        let mut app = TestAppContext::single();
        let (binder, shell, cx) = open(&mut app, model(beside_empty(0.5, 0.5)), 1200.);
        let button = bounds_of(&binder, "core.card.empty-add")[0];
        (0..60)
            .find_map(|_| {
                cx.update(|window, cx| window.focus_next(cx));
                redraw(cx);
                focused_button(cx).filter(|(label, bounds)| label == "탭 추가" && *bounds == button)
            })
            .expect("the Tab order stops at the button of the empty card");
        // A button runs its press when the key goes up after it went down, so the key goes down and up as a person presses it.
        let keystroke = cx.update(|_, cx| {
            gpui_kit::Keystroke::parse_with_os(key, cx.platform_info().os).expect("the key")
        });
        cx.simulate_event(gpui_kit::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
        redraw(cx);
        let picker = status(&shell, cx, "core.picker");
        assert_eq!(
            (&picker["open"], &picker["title"]),
            (&json!(true), &json!("새 탭에 무엇을 띄울까")),
            "{key} on the button opens the add menu"
        );
    }
}

/// The button of an empty card takes the keyboard focus as a button of the page does: `core.focus.set` focuses it and `core.focus`
/// reports it, and the Tab key that stops at it makes `core.focus` report it too
/// ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
#[test]
fn the_focus_command_focuses_the_button_of_an_empty_card() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(beside_empty(0.5, 0.5)), 1200.);
    let reported = json!({"name": "core.card.empty-add", "index": 0, "surface": null});
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.focus.set",
            json!({"name": "core.card.empty-add"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(status(&shell, cx, "core.focus"), reported);
    assert_eq!(
        focused_button(cx).map(|(label, _)| label),
        Some("탭 추가".to_string()),
        "the focused element is the button of the empty card"
    );
    // The Tab order leaves the button and comes back to it, and core.focus reports it again.
    let button = bounds_of(&binder, "core.card.empty-add")[0];
    cx.update(|window, cx| window.focus_next(cx));
    redraw(cx);
    assert_ne!(status(&shell, cx, "core.focus"), reported);
    (0..60)
        .find_map(|_| {
            cx.update(|window, cx| window.focus_next(cx));
            redraw(cx);
            focused_button(cx).filter(|(label, bounds)| label == "탭 추가" && *bounds == button)
        })
        .expect("the Tab order stops at the button of the empty card");
    assert_eq!(status(&shell, cx, "core.focus"), reported);
}

/// The button of a fullscreen empty card is disabled and shows the reason of the layout tools as its tooltip, as the add tool of
/// its head does; the command refuses the fullscreen layout ([empty card](../../../docs/spec/example-model.md#empty-card)).
#[test]
fn the_button_of_a_fullscreen_empty_card_is_disabled_with_the_reason_of_the_layout_tools() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(beside_empty(0.5, 0.5)), 1200.);
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "e"}));
    let button = bounds_of(&binder, "core.card.empty-add")[0];
    let disabled = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .find(|snapshot| snapshot.role() == Some(Role::Button) && snapshot.bounds() == button)
            .and_then(|snapshot| snapshot.disabled())
    });
    assert_eq!(disabled, Some(true), "the button is disabled");
    let look = cx
        .update(|_, cx| shell.read(cx).model().look())
        .expect("the look of the window")
        .expect("the applied settings")
        .content()
        .expect("the look of the content");
    let at = button.center();
    cx.simulate_mouse_move(at, None, gpui_kit::Modifiers::none());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    let shown: Vec<String> = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
            .into_iter()
            .filter(|text| {
                text.visible() && text.bounds().origin == tooltip_place::text_at(at, &look)
            })
            .map(|text| text.text().to_string())
            .collect()
    });
    assert_eq!(
        shown,
        [declarations().card_tool("layout-held")],
        "the tooltip states the reason of the layout tools"
    );
    let refusal = answer(&shell, cx, "core.card.empty-add", json!({"card": "e"}));
    assert_eq!(
        refusal,
        Err("card e: the layout does not change while card e is fullscreen; restore the arrangement first".to_string())
    );
}

/// A card at the minimum size has a body too low for the line, the gap and the button, so the button stands alone inside the body
/// and the line is not drawn in the card ([empty card](../../../docs/spec/example-model.md#empty-card)).
#[test]
fn a_small_empty_card_keeps_its_button_inside_its_body() {
    let mut app = TestAppContext::single();
    let layout = json!({
        "state": {"root": {"cut": "y", "kids": [
            {"share": 0.15, "node": empty("e")},
            {"share": 0.85, "node": card("b", &["b1"])},
        ]}},
        "leader": "e", "lastCard": 1, "focusedId": "b",
    });
    let (binder, _, cx) = open(&mut app, model(layout), 1200.);
    let card = bounds_of(&binder, "core.card")[0];
    assert!(
        card.size.height < px(110.),
        "the card e is {card:?}, not a small card"
    );
    let button = bounds_of(&binder, "core.card.empty-add")[0];
    assert!(
        button.size.width > px(0.) && lies_in(button, card),
        "the button {button:?} stands inside the card {card:?}"
    );
    assert!(
        !line_drawn(cx, card),
        "the body of the card {card:?} is too low for the line"
    );
}

// contract: card.add-tab.adds-a-tab
#[test]
fn add_tab_adds_a_named_tab_to_the_card_or_a_card_to_the_group() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped()), 1200.);
    let added = answer(
        &shell,
        cx,
        "core.card.add-tab",
        json!({"card": "b", "plugin": "acme"}),
    )
    .expect("the add of a tab to b");
    let tab = added["tab"]
        .as_str()
        .expect("the tab of the answer")
        .to_string();
    let stored = layout(&shell, cx);
    assert_eq!(
        tabs_of(&stored, "b"),
        (
            vec![
                ("b1".into(), "notes".into(), "tab b1".into()),
                (tab.clone(), "acme".into(), "탭 1".into())
            ],
            json!(tab)
        ),
        "the tab is the last and active tab of b, named with the next number: {stored}"
    );
    assert_eq!(
        stored["focusedId"], "b",
        "the card of the tab takes the focus"
    );
    let again = answer(
        &shell,
        cx,
        "core.card.add-tab",
        json!({"card": "b", "plugin": "acme"}),
    )
    .expect("the second add of a tab to b");
    let (tabs, active) = tabs_of(&layout(&shell, cx), "b");
    assert_eq!(
        (tabs.len(), tabs[2].2.as_str(), active),
        (3, "탭 2", again["tab"].clone()),
        "a second application adds another tab"
    );
    let added = answer(
        &shell,
        cx,
        "core.card.add-tab",
        json!({"card": "card-3", "plugin": "notes"}),
    )
    .expect("the add of a tab to the group card card-3");
    let stored = layout(&shell, cx);
    assert_eq!(
        tabs_of(&stored, "card-4").0,
        vec![(
            added["tab"].as_str().unwrap_or_default().to_string(),
            "notes".to_string(),
            "탭 3".to_string()
        )],
        "the group card takes a new card with the tab: {stored}"
    );
    assert!(
        stored_card(
            &stored["state"]["root"]["kids"][0]["node"]["inner"],
            "card-4"
        )
        .is_some(),
        "the new card card-4 stands inside the group card card-3: {stored}"
    );
    assert_eq!(
        (&stored["focusedId"], &stored["lastCard"]),
        (&json!("card-4"), &json!(4))
    );
    let before = layout(&shell, cx);
    for (params, refusal) in [
        (
            json!({"card": "b", "plugin": "gone"}),
            "unknown plugin gone",
        ),
        (
            json!({"card": "b", "plugin": "acme", "params": {"path": "a"}}),
            "plugin acme declares no tab params",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.card.add-tab", params),
            Err(refusal.to_string())
        );
    }
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.add-tab",
            json!({"card": "b", "plugin": "acme"})
        ),
        Err(held("b"))
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused add changes no layout"
    );
}

// contract: card.split.puts-a-new-card-beside-the-card
#[test]
fn split_puts_a_new_card_with_a_tab_beside_the_card_or_the_group() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped()), 1200.);
    let made = answer(
        &shell,
        cx,
        "core.card.split",
        json!({"card": "b", "side": "bottom", "plugin": "acme"}),
    )
    .expect("the split of b");
    assert_eq!(
        made["card"], "card-4",
        "the new card takes the next card number"
    );
    let stored = layout(&shell, cx);
    assert_eq!(
        tabs_of(&stored, "card-4"),
        (
            vec![(
                made["tab"].as_str().unwrap_or_default().to_string(),
                "acme".into(),
                "탭 1".into()
            )],
            made["tab"].clone()
        ),
        "{stored}"
    );
    assert_eq!(
        kid_ids(&stored["state"]["root"]["kids"][1]["node"]),
        [json!("b"), json!("card-4")],
        "card-4 stands below b: {stored}"
    );
    assert_eq!(
        stored["focusedId"], "card-4",
        "the new card takes the focus"
    );
    let again = answer(
        &shell,
        cx,
        "core.card.split",
        json!({"card": "b", "side": "bottom", "plugin": "acme"}),
    )
    .expect("the second split of b");
    assert_eq!(again["card"], "card-5", "a second application splits again");
    let beside = answer(
        &shell,
        cx,
        "core.card.split",
        json!({"card": "card-3", "side": "bottom", "plugin": "notes"}),
    )
    .expect("the split of the group card card-3");
    assert_eq!(beside["card"], "card-6");
    let stored = layout(&shell, cx);
    assert_eq!(
        kid_ids(&stored["state"]["root"]["kids"][0]["node"]),
        [json!("card-3"), json!("card-6")],
        "the new card stands below the group card in the level that holds it: {stored}"
    );
    let before = layout(&shell, cx);
    for (params, refusal) in [
        (
            // The declared schema of the command takes the four sides, so another side is refused before the command runs.
            json!({"card": "b", "side": "middle", "plugin": "acme"}),
            "invalid params for core.card.split",
        ),
        (
            json!({"card": "b", "side": "right", "plugin": "gone"}),
            "unknown plugin gone",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.card.split", params),
            Err(refusal.to_string())
        );
    }
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.split",
            json!({"card": "b", "side": "right", "plugin": "acme"})
        ),
        Err(held("b"))
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused split changes no layout"
    );
}

/// core.group.create checks its refusals in the order of the specification: the layout and the drawn minimum before the request and
/// the plugin, so a request that is no text of 1 to 128 characters and an unknown plugin on a card whose group the drawn minimum
/// refuses answer that refusal, and the request is refused only where the layout takes the group
/// ([commands](../../../docs/spec/groups.md#commands)).
// contract: group.create.request-after-the-layout
#[test]
fn group_create_refuses_the_drawn_minimum_before_the_request_and_the_plugin() {
    let mut app = TestAppContext::single();
    let column = json!({
        "state": {"root": {"cut": "y", "kids": [
            {"share": 0.75, "node": card("a", &["a1"])},
            {"share": 0.25, "node": card("b", &["b1"])},
        ]}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    });
    let (_, shell, cx) = open(&mut app, model(column), 1200.);
    let before = layout(&shell, cx);
    let minimum = answer(
        &shell,
        cx,
        "core.group.create",
        json!({"card": "b", "side": "bottom", "plugin": "acme"}),
    )
    .expect_err("the drawn minimum refuses the group of b toward bottom");
    assert!(
        minimum.starts_with("card b cannot hold a group toward bottom: card ")
            && minimum.ends_with(", below its minimum 126x96"),
        "the group of b is not refused by the drawn minimum: {minimum}"
    );
    for params in [
        json!({"card": "b", "side": "bottom", "plugin": "acme", "request": ""}),
        json!({"card": "b", "side": "bottom", "plugin": "nope", "request": "r-1"}),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.group.create", params),
            Err(minimum.clone())
        );
    }
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.group.create",
            json!({"card": "a", "side": "right", "plugin": "acme", "request": ""})
        ),
        Err("core.group.create: request must be a string of 1 to 128 characters".to_string())
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused group changes no layout"
    );
}

// contract: group.create.groups-the-card-with-a-new-card
#[test]
fn group_create_groups_the_card_once_and_again_for_a_new_request() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let params = json!({"card": "a", "side": "bottom", "plugin": "acme"});
    let made = answer(&shell, cx, "core.group.create", params.clone()).expect("the group of a");
    let tab = made["tab"].as_str().unwrap_or_default().to_string();
    assert_eq!(
        made,
        json!({"group": "card-2", "card": "card-3", "tab": tab}),
        "the group card takes the next card number and the new card the one after it"
    );
    let stored = layout(&shell, cx);
    let group = &stored["state"]["root"]["kids"][0]["node"];
    assert_eq!(
        (&group["box"], &group["data"]),
        (&json!("card-2"), &json!({"name": "그룹 1", "leader": "a"})),
        "the group card takes the place of a, which leads it: {stored}"
    );
    assert_eq!(
        kid_ids(&group["inner"]),
        [json!("a"), json!("card-3")],
        "the new card stands below a"
    );
    assert_eq!(
        tabs_of(&stored, "card-3").0,
        vec![(tab.clone(), "acme".to_string(), "탭 1".to_string())]
    );
    assert_eq!(
        (&stored["leader"], &stored["focusedId"]),
        (&json!("card-2"), &json!("card-3")),
        "the group card takes the leader mark of a, and the new card the focus"
    );
    assert_eq!(
        answer(&shell, cx, "core.group.create", params),
        Ok(made.clone()),
        "a second application answers the same"
    );
    assert_eq!(layout(&shell, cx), stored, "and changes nothing");
    let request = json!({"card": "a", "side": "right", "plugin": "acme", "request": "r1"});
    let first = answer(&shell, cx, "core.group.create", request.clone())
        .expect("the group of a for the request r1");
    assert_eq!(
        (&first["group"], &first["card"]),
        (&json!("card-4"), &json!("card-5")),
        "a new request groups the card again"
    );
    let regrouped = layout(&shell, cx);
    assert_eq!(
        answer(&shell, cx, "core.group.create", request),
        Ok(first),
        "a request that the space answered answers its first answer"
    );
    assert_eq!(layout(&shell, cx), regrouped, "and changes nothing");
    for (params, refusal) in [
        (
            json!({"card": "b", "side": "bottom", "plugin": "acme", "request": ""}),
            "core.group.create: request must be a string of 1 to 128 characters",
        ),
        (
            json!({"card": "b", "side": "bottom", "plugin": "gone"}),
            "unknown plugin gone",
        ),
        (
            json!({"card": "zz", "side": "bottom", "plugin": "acme"}),
            "card zz is not in the layout of window main",
        ),
        (
            json!({"card": "c2", "side": "bottom", "plugin": "acme"}),
            "card c2 is in space s2, which is not active",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.group.create", params),
            Err(refusal.to_string())
        );
    }
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "b"}));
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.group.create",
            json!({"card": "b", "side": "bottom", "plugin": "acme"})
        ),
        Err(
            "card b: the layout does not change while card b is fullscreen; restore the arrangement first"
                .to_string()
        )
    );
    assert_eq!(
        layout(&shell, cx),
        regrouped,
        "a refused group changes no layout"
    );
}

/// open_written opens the window of model at 1200 by 800 as open does, with a host that records the argument of each `workspace`
/// call, which it answers true, and returns the shell, the window and the record.
fn open_written(
    app: &mut TestAppContext,
    model: Model,
) -> (
    Entity<Shell>,
    &mut VisualTestContext,
    Arc<Mutex<Vec<Value>>>,
) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let written = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = Arc::new({
        let written = written.clone();
        move |name, argument| match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "workspace" => {
                written
                    .lock()
                    .map_err(|error| error.to_string())?
                    .push(argument);
                Ok(json!(true))
            }
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx, written)
}

// The picks of the tool menus run core.card.add-tab, core.card.split and core.group.create, and the window writes the layout that
// each changed through the host ([persistence](../../../docs/spec/projects.md#persistence)).
#[test]
fn the_picks_of_the_tool_menus_change_the_layout_and_write_it_through_the_host() {
    let mut app = TestAppContext::single();
    let (shell, cx, written) = open_written(&mut app, model(pair(0.5, 0.5)));
    let picks = [
        ("add", "a"),
        ("split-x", "b"),
        ("split-y", "b"),
        ("group-y", "a"),
        ("group-y", "a"),
    ];
    for (writes, (menu, card)) in picks.into_iter().enumerate() {
        perform(
            &shell,
            cx,
            "core.card.menu",
            json!({"card": card, "menu": menu}),
        );
        pick(&shell, cx, "acme");
        assert_eq!(failures(&shell, cx), [], "the pick of {menu} of {card}");
        let stored = cx.update(|_, cx| shell.read(cx).model().projects[0].record.clone());
        let calls = written.lock().expect("the written calls").clone();
        assert_eq!(calls.len(), writes + 1, "each pick writes once: {calls:?}");
        assert_eq!(
            calls[writes],
            json!({"kind": "patch", "id": "p", "patch": {
                "spaces": stored["spaces"], "activeSpaceId": stored["activeSpaceId"], "named": stored["named"],
            }}),
            "the pick of {menu} of {card} writes the changed layout"
        );
    }
    let stored = layout(&shell, cx);
    assert_eq!(
        tabs_of(&stored, "a").0.last().map(|tab| tab.2.clone()),
        Some("탭 1".to_string()),
        "the add item adds a tab to a"
    );
    assert_eq!(
        stored["lastCard"], 7,
        "the splits made card-2 and card-3, and each group item grouped a again with a new request: {stored}"
    );
}

/// drawn_icons returns the SVG document of the icon of each item of the open picker, which the asset source of the window serves for
/// the path that the item draws.
fn drawn_icons(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    let paths: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .picker
            .as_ref()
            .map_or(Vec::new(), |picker| {
                picker
                    .items
                    .iter()
                    .map(|item| item.icon.clone().expect("the item draws an icon"))
                    .collect()
            })
    });
    paths
        .iter()
        .map(|path| {
            let bytes = DeclaredIcons
                .load(path)
                .unwrap_or_else(|error| panic!("{path}: {error}"))
                .unwrap_or_else(|| panic!("{path} is no asset"));
            String::from_utf8(bytes.into_owned()).expect("an SVG document is text")
        })
        .collect()
}

// contract: card.commands.refuse-a-plugin-without-a-surface
#[test]
fn card_commands_refuse_a_loaded_plugin_without_a_surface_as_an_unknown_plugin() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped()), 1200.);
    let before = layout(&shell, cx);
    // tool declares sections and no surface, so it has no tab.
    for (command, params) in [
        ("core.card.add-tab", json!({"card": "b", "plugin": "tool"})),
        (
            "core.card.split",
            json!({"card": "b", "side": "right", "plugin": "tool"}),
        ),
        (
            "core.group.create",
            json!({"card": "b", "side": "bottom", "plugin": "tool"}),
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, command, params),
            Err("unknown plugin tool".to_string()),
            "{command}"
        );
    }
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused command changes no layout"
    );
}

/// A request and a press run a command only with params that its declared schema takes: the window refuses an unknown member, a
/// missing required member and a member of another type with the texts of the page, before the command changes anything
/// ([command parameters](../../../docs/spec/exposure.md#command-parameters)).
#[test]
fn a_command_runs_only_with_the_params_of_its_declared_schema() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let before = layout(&shell, cx);
    for (command, params, refusal) in [
        (
            "core.card.add-tab",
            json!({"card": "b", "plugin": "acme", "zone": 1}),
            "command core.card.add-tab: unknown parameter zone",
        ),
        (
            "core.card.split",
            json!({"card": "b", "plugin": "acme"}),
            "command core.card.split: parameter side is required",
        ),
        (
            "core.card.focus",
            json!({"card": 7}),
            "invalid params for core.card.focus",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, command, params),
            Err(refusal.to_string()),
            "{command}"
        );
    }
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused command changes no layout"
    );
    assert_eq!(
        refused(&shell, cx, "core.home.search", json!({"query": 7})),
        Some("invalid params for core.home.search".to_string()),
        "a press shows the refusal of its params"
    );
}

/// DRAWS is the byte of the next draw of [counted], which fills each draw with one byte, one more than the byte of the draw before.
static DRAWS: AtomicU8 = AtomicU8::new(2);

/// counted is a random source of new ids that gives the bytes of tab-cccccc, then of tab-dddddd, then of tab-eeeeee.
fn counted(bytes: &mut [u8]) -> Result<(), String> {
    bytes.fill(DRAWS.fetch_add(1, Ordering::SeqCst));
    Ok(())
}

// contract: tab.close.new-tabs-take-other-ids
#[test]
fn a_new_tab_takes_no_id_of_a_tab_that_the_window_closed() {
    let mut app = TestAppContext::single();
    let mut model = model(json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": card("a", &["tab-ffffff", "tab-cccccc"])},
            {"share": 0.5, "node": card("b", &["tab-dddddd"])},
        ]}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    }));
    model.random = Random(counted);
    let (_, shell, cx) = open(&mut app, model, 1200.);
    for (command, params) in [
        ("core.tab.close", json!({"tab": "tab-cccccc"})),
        ("core.card.close", json!({"card": "b"})),
    ] {
        assert_eq!(
            answer(&shell, cx, command, params),
            Ok(json!({"closed": true})),
            "{command}"
        );
    }
    let added = answer(
        &shell,
        cx,
        "core.card.add-tab",
        json!({"card": "a", "plugin": "notes"}),
    );
    assert_eq!(
        (added, DRAWS.load(Ordering::SeqCst)),
        (Ok(json!({"tab": "tab-eeeeee"})), 5),
        "the new tab takes the id of the third draw"
    );
    // The tab of a new space takes no closed id and no id of a tab that the window holds: the project and the space take the first
    // two draws, and the tab draws tab-cccccc, tab-dddddd, tab-eeeeee and tab-ffffff before tab-gggggg.
    DRAWS.store(0, Ordering::SeqCst);
    let new = cx
        .update(|_, cx| shell.read(cx).model().new_project())
        .expect("the new project");
    assert_eq!(
        new.layout["state"]["root"]["data"]["tabs"][0]["id"], "tab-gggggg",
        "the tab of the new space: {}",
        new.layout
    );
}

// contract: picker.items.draw-their-icons
#[test]
fn each_item_of_the_menus_of_the_card_head_draws_the_icon_of_its_plugin_its_tab_or_its_tool() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    perform(
        &shell,
        cx,
        "core.card.menu",
        json!({"card": "b", "menu": "add"}),
    );
    assert_eq!(
        icons(&shell, cx),
        [("notes".into(), json!(true)), ("acme".into(), json!(true))],
        "the add menu draws the icon of each plugin"
    );
    let plugins = drawn_icons(&shell, cx);
    assert!(
        plugins[0].contains(NOTES_ICON) && plugins[1].contains(ACME_ICON),
        "the items draw the icons of their plugins: {plugins:?}"
    );
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    assert_eq!(
        icons(&shell, cx),
        [("a1".into(), json!(true)), ("a2".into(), json!(true))],
        "the tab list draws the icon of the plugin of each tab"
    );
    assert_eq!(
        drawn_icons(&shell, cx),
        [plugins[0].clone(), plugins[0].clone()],
        "a tab of notes draws the icon of notes"
    );
    // The head of a narrow card folds its tools into ⋯.
    cx.simulate_resize(size(px(560.), px(800.)));
    redraw(cx);
    perform(&shell, cx, "core.card.tools", json!({"card": "a"}));
    let tools = icons(&shell, cx);
    assert!(
        !tools.is_empty() && tools.iter().all(|(_, icon)| *icon == json!(true)),
        "the tool menu draws the icon of each tool: {tools:?}"
    );
    let add = &drawn_icons(&shell, cx)[0];
    assert!(
        add.contains(declarations().icon("card-add")),
        "the add item draws the icon of the add tool: {add}"
    );
    perform(&shell, cx, "core.picker.close", json!({}));
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    perform(&shell, cx, "core.space.apps", json!({"card": "a"}));
    let apps = icons(&shell, cx);
    assert!(
        apps.len() == 3 && apps.iter().all(|(_, icon)| *icon == json!(true)),
        "the space apps draw the icon of the plugin of each tab: {apps:?}"
    );
}

// contract: picker.escape-closes-the-layer
#[test]
fn each_key_of_the_picker_close_closes_the_open_menu_of_the_card_head_and_changes_no_layout() {
    let keys: Vec<String> = declarations()
        .shortcuts()
        .iter()
        .filter(|row| row.owner == "workbench" && row.command == "core.picker.close")
        .map(|row| row.key.clone())
        .collect();
    assert!(
        !keys.is_empty(),
        "the shortcut table binds no key to core.picker.close"
    );
    for key in keys {
        let mut app = TestAppContext::single();
        let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
        let before = layout(&shell, cx);
        perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
        assert_eq!(status(&shell, cx, "core.picker")["open"], true);
        let stroke = keystroke("core.picker.close", &key, MAC_KEYS)
            .unwrap_or_else(|error| panic!("shortcuts.json: {error}"));
        cx.simulate_keystrokes(&stroke);
        redraw(cx);
        assert_eq!(
            status(&shell, cx, "core.picker")["open"],
            false,
            "{key} closes the menu"
        );
        assert_eq!(layout(&shell, cx), before, "{key} changes no layout");
    }
}

// contract: picker.arrows-move-between-the-items
#[test]
fn the_arrow_keys_move_the_focus_between_the_items_of_the_open_menu() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let before = layout(&shell, cx);
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    let menu = status(&shell, cx, "core.picker");
    let items = menu["items"].as_array().expect("the menu lists its items");
    let count = items.len();
    assert!(count >= 2, "the tab list holds {count} items");
    let active = items
        .iter()
        .position(|item| item["active"] == true)
        .expect("the tab list has the shown tab");
    assert_eq!(
        menu["focused"],
        json!(active),
        "the shown tab holds the focus when the menu opens"
    );
    let mut key = |key: &str| {
        cx.simulate_keystrokes(key);
        redraw(cx);
        status(&shell, cx, "core.picker")["focused"].clone()
    };
    assert_eq!(
        key("down"),
        json!((active + 1) % count),
        "ArrowDown focuses the next item"
    );
    assert_eq!(
        key("up"),
        json!(active),
        "ArrowUp focuses the previous item"
    );
    assert_eq!(
        key("up"),
        json!((active + count - 1) % count),
        "ArrowUp wraps from the first item to the last"
    );
    assert_eq!(
        key("down"),
        json!(active),
        "ArrowDown wraps from the last item to the first"
    );
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        true,
        "the menu stays open"
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "the arrow keys change no layout"
    );
}

// contract: picker.enter-and-space-pick-the-focused-item
#[test]
fn enter_and_space_pick_the_focused_item_of_the_open_menu() {
    for key in ["enter", "space"] {
        let mut app = TestAppContext::single();
        let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
        perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
        cx.simulate_keystrokes("down");
        redraw(cx);
        let menu = status(&shell, cx, "core.picker");
        let focused = menu["focused"]
            .as_u64()
            .expect("an item of the menu holds the focus") as usize;
        let tab = menu["items"][focused]["key"].clone();
        // A key press of the platform is a key down and a key up, which a focused button of GPUI takes as a click.
        let keystroke = cx.update(|_, cx| {
            Keystroke::parse_with_os(key, cx.platform_info().os).expect("a keystroke of GPUI")
        });
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
        redraw(cx);
        assert_eq!(
            status(&shell, cx, "core.picker")["open"],
            false,
            "{key} closes the menu"
        );
        assert_eq!(
            layout(&shell, cx)["state"]["root"]["kids"][0]["node"]["data"]["activeId"],
            tab,
            "{key} picks the focused item"
        );
    }
}

/// focused_button returns the label and the bounds of the button that holds the keyboard focus in the last frame, or None.
fn focused_button(cx: &mut VisualTestContext) -> Option<(String, Bounds<Pixels>)> {
    cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Button))
            .find(|snapshot| snapshot.focused() == Some(true))
            .and_then(|snapshot| {
                snapshot
                    .label()
                    .map(|label| (label.to_string(), snapshot.bounds()))
            })
    })
}

/// The close of the menu layer gives the keyboard focus back to the element that held it when the layer opened, as the main document
/// of the page keeps its focused element while the layer holds the keyboard: a close by Escape and a close by `core.picker.close`.
#[test]
fn the_close_of_the_menu_gives_the_keyboard_back_to_the_element_that_held_it() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let held = (0..60)
        .find_map(|_| {
            cx.update(|window, cx| window.focus_next(cx));
            redraw(cx);
            focused_button(cx).filter(|(label, _)| label == "탭 목록")
        })
        .expect("the Tab order stops at ≡");
    for close in ["escape", "core.picker.close"] {
        perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
        assert_eq!(status(&shell, cx, "core.picker")["open"], true);
        assert_ne!(
            focused_button(cx).as_ref(),
            Some(&held),
            "the open layer holds the keyboard"
        );
        match close {
            "escape" => {
                cx.simulate_keystrokes("escape");
                redraw(cx);
            }
            command => perform(&shell, cx, command, json!({})),
        }
        assert_eq!(status(&shell, cx, "core.picker")["open"], false);
        assert_eq!(
            focused_button(cx),
            Some(held.clone()),
            "the close by {close} gives the keyboard back to ≡"
        );
    }
}

// contract: card.focus.restores-the-arrangement
#[test]
fn a_focus_of_a_card_that_the_fullscreen_card_hides_restores_the_arrangement() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let state = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        (
            status(shell, cx, "core.grid")["fullscreen"].clone(),
            layout(shell, cx)["focusedId"].clone(),
        )
    };
    perform(&shell, cx, "core.card.fullscreen", json!({"card": "a"}));
    perform(&shell, cx, "core.card.focus", json!({"card": "a"}));
    assert_eq!(
        state(&shell, cx),
        (json!("a"), json!("a")),
        "a focus of the fullscreen card keeps it"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": null}));
    assert_eq!(
        state(&shell, cx),
        (json!("a"), Value::Null),
        "a focus of no card keeps the fullscreen card"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": "b"}));
    assert_eq!(
        state(&shell, cx),
        (Value::Null, json!("b")),
        "a focus of the hidden card b restores the arrangement"
    );
    assert_eq!(failures(&shell, cx), [], "each focus ran");
    assert_eq!(
        refused(&shell, cx, "core.card.focus", json!({"card": "z"})),
        Some("no card z".to_string())
    );
}

/// rect_of returns the rectangle [x, y, w, h] of the entry id of the list key, `cards` or `groups`, of the status `core.grid` grid.
fn rect_of(grid: &Value, key: &str, id: &str) -> [f64; 4] {
    let entry = grid[key]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["id"] == id)
        .unwrap_or_else(|| panic!("core.grid reports no {key} entry {id}: {grid}"));
    ["x", "y", "w", "h"].map(|member| entry[member].as_f64().expect("a number"))
}

/// placed returns the name and the bounds of each element of the last frame that the frame lays out, the bounds as [x, y, w, h] in
/// the plane that the status `core.grid` grid reports, in the order of the frame.
fn placed(binder: &Binder, grid: &Value) -> Vec<(String, [f64; 4])> {
    let origin = ["x", "y"].map(|member| grid["plane"][member].as_f64().expect("the plane"));
    let number = |pixels: gpui_kit::Pixels| f64::from(f32::from(pixels));
    binder
        .tree()
        .iter()
        .filter_map(|element| {
            let bounds = element.bounds?;
            Some((
                element.name.to_string(),
                [
                    number(bounds.origin.x) - origin[0],
                    number(bounds.origin.y) - origin[1],
                    number(bounds.size.width),
                    number(bounds.size.height),
                ],
            ))
        })
        .collect()
}

/// placed_named returns the bounds of each element of name that placed returns.
fn placed_named(binder: &Binder, grid: &Value, name: &str) -> Vec<[f64; 4]> {
    placed(binder, grid)
        .into_iter()
        .filter(|(element, _)| element == name)
        .map(|(_, rect)| rect)
        .collect()
}

/// near asserts that the rectangles actual and expected are equal within half a point.
fn near(actual: [f64; 4], expected: [f64; 4], what: &str) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(actual, expected)| (actual - expected).abs() < 0.5),
        "{what} stands at {actual:?}, not at {expected:?}"
    );
}

/// within returns whether the centre of rect lies in outer.
fn within(rect: [f64; 4], outer: [f64; 4]) -> bool {
    let (x, y) = (rect[0] + rect[2] / 2., rect[1] + rect[3] / 2.);
    x >= outer[0] && x < outer[0] + outer[2] && y >= outer[1] && y < outer[1] + outer[3]
}

/// inside returns whether rect lies in the frame of the group card group below its header header.
fn inside(rect: [f64; 4], group: [f64; 4], header: [f64; 4]) -> bool {
    rect[0] >= group[0]
        && rect[1] >= header[1] + header[3]
        && rect[0] + rect[2] <= group[0] + group[2]
        && rect[1] + rect[3] <= group[1] + group[3]
}

/// header_buttons returns the name and the command of each button of the header of the group card that lies at header, in the order
/// of the frame.
fn header_buttons(binder: &Binder, grid: &Value, header: [f64; 4]) -> Vec<(String, String)> {
    let rects = placed(binder, grid);
    let commands = binder
        .tree()
        .into_iter()
        .filter(|element| element.bounds.is_some())
        .map(|element| (element.command, element.role));
    rects
        .into_iter()
        .zip(commands)
        .filter_map(|((name, rect), (command, role))| {
            let shown = (name.starts_with("core.group.") || name == "core.card.leader")
                && role == Some("button")
                && within(rect, header);
            match shown {
                true => Some((name, command?.to_string())),
                false => None,
            }
        })
        .collect()
}

// contract: group.cards.draw-the-header
#[test]
fn a_group_card_is_drawn_at_its_rectangle_with_its_header_its_name_and_its_buttons() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(grouped()), 1400.);
    let grid = status(&shell, cx, "core.grid");
    let frames = placed_named(&binder, &grid, "core.group");
    assert_eq!(frames.len(), 1, "the plane draws the group card card-3");
    let group = rect_of(&grid, "groups", "card-3");
    near(frames[0], group, "the group card card-3");
    let headers = placed_named(&binder, &grid, "core.group.header");
    assert_eq!(headers.len(), 1, "card-3 has its header");
    let head_h = f64::from(f32::from(declarations().length("head-h")));
    near(
        headers[0],
        [group[0], group[1], group[2], head_h],
        "the header of card-3",
    );
    let names: Vec<[f64; 4]> = placed_named(&binder, &grid, "core.group.name");
    assert!(
        names.len() == 1 && within(names[0], headers[0]),
        "the header of card-3 shows its name at {names:?}"
    );
    // The name is groupName of docs/spec/components/card.json, a button that fills the header outside its controls and whose press
    // clears the focus
    // (docs/spec/groups.md#moving-and-dropping), before the head buttons.
    let expected: Vec<(String, String)> = [
        ("core.group.name", "core.card.focus"),
        ("core.group.split-x", "core.card.menu"),
        ("core.group.split-y", "core.card.menu"),
        ("core.group.group-x", "core.card.menu"),
        ("core.group.group-y", "core.card.menu"),
        ("core.card.leader", "core.group.leader"),
        ("core.group.fullscreen", "core.card.fullscreen"),
        ("core.group.close", "core.group.menu"),
    ]
    .iter()
    .map(|(name, command)| (name.to_string(), command.to_string()))
    .collect();
    assert_eq!(
        header_buttons(&binder, &grid, headers[0]),
        expected,
        "the buttons of the header of card-3 in their order, without an add button"
    );
    let cards = placed_named(&binder, &grid, "core.card");
    assert_eq!(cards.len(), 3, "the plane draws a, c and b");
    for id in ["a", "c"] {
        let card = rect_of(&grid, "cards", id);
        assert!(
            inside(card, group, headers[0]),
            "the card {id} at {card:?} stands inside the frame of card-3 at {group:?} below its header"
        );
        assert!(
            cards.iter().any(|drawn| within(*drawn, card)),
            "the plane draws the card {id} at {card:?}"
        );
    }
    assert!(!inside(rect_of(&grid, "cards", "b"), group, headers[0]));
    assert_eq!(failures(&shell, cx), [], "the window shows no error");
    assert_eq!(
        refused(
            &shell,
            cx,
            "core.card.menu",
            json!({"card": "card-3", "menu": "add"})
        ),
        Some("card card-3 is a group; a group header has no add menu".to_string())
    );
}

// contract: group.fullscreen.presents-the-group-card
#[test]
fn a_fullscreen_group_card_presents_the_cards_inside_it_and_the_same_command_restores_it() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(grouped()), 1400.);
    let before = layout(&shell, cx);
    let arranged = status(&shell, cx, "core.grid");
    perform(
        &shell,
        cx,
        "core.card.fullscreen",
        json!({"card": "card-3"}),
    );
    assert_eq!(
        failures(&shell, cx),
        [],
        "the group card card-3 goes fullscreen"
    );
    let grid = status(&shell, cx, "core.grid");
    assert_eq!(grid["fullscreen"], "card-3", "{grid}");
    let plane = [
        0.,
        0.,
        grid["width"].as_f64().expect("the width"),
        grid["height"].as_f64().expect("the height"),
    ];
    let group = rect_of(&grid, "groups", "card-3");
    near(group, plane, "the fullscreen group card card-3");
    near(
        placed_named(&binder, &grid, "core.group")[0],
        plane,
        "the drawn group card card-3",
    );
    let headers = placed_named(&binder, &grid, "core.group.header");
    assert_eq!(headers.len(), 1, "the fullscreen card-3 shows its header");
    let card = |id: &str| {
        grid["cards"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|card| card["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no card {id}"))
    };
    let drawn = placed_named(&binder, &grid, "core.card");
    assert_eq!(drawn.len(), 2, "the plane draws a and c");
    for id in ["a", "c"] {
        let shown = rect_of(&grid, "cards", id);
        let earlier = rect_of(&arranged, "cards", id);
        assert!(
            inside(shown, group, headers[0]) && shown[2] > earlier[2],
            "the card {id} inside card-3 stands at {shown:?}, before at {earlier:?}"
        );
        assert!(
            drawn.iter().any(|rect| within(*rect, shown)),
            "the plane draws the card {id} at {shown:?}"
        );
        assert_eq!(card(id)["fullscreen"], false, "{id} is no fullscreen card");
    }
    assert_eq!(
        (rect_of(&grid, "cards", "b"), card("b")["pane"].clone()),
        ([0., 0., 0., 0.], Value::Null),
        "b outside card-3 is hidden"
    );
    let head = binder
        .reported("core.group.header", "card-3")
        .expect("the header of card-3 reports its tools");
    let names = declarations();
    assert_eq!(
        (&head["fullscreen"]["title"], &head["split-x"]["enabled"]),
        (&json!(names.card_tool("restore")), &json!(false)),
        "the fullscreen button of card-3 restores the arrangement and the split holds the layout"
    );
    assert_eq!(
        refused(
            &shell,
            cx,
            "core.card.split",
            json!({"card": "a", "side": "bottom", "plugin": "notes"})
        ),
        Some(
            "card a: the layout does not change while card card-3 is fullscreen; restore the arrangement first"
                .to_string()
        ),
        "the layout inside card-3 does not change"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": "c"}));
    assert_eq!(
        status(&shell, cx, "core.grid")["fullscreen"],
        "card-3",
        "a focus of a card inside card-3 keeps it fullscreen"
    );
    perform(
        &shell,
        cx,
        "core.card.fullscreen",
        json!({"card": "card-3"}),
    );
    let grid = status(&shell, cx, "core.grid");
    assert_eq!(
        grid["fullscreen"],
        Value::Null,
        "the same command restores the arrangement"
    );
    for id in ["a", "b", "c"] {
        near(
            rect_of(&grid, "cards", id),
            rect_of(&arranged, "cards", id),
            id,
        );
    }
    near(
        rect_of(&grid, "groups", "card-3"),
        rect_of(&arranged, "groups", "card-3"),
        "card-3",
    );
    assert_eq!(
        layout(&shell, cx)["state"],
        before["state"],
        "fullscreen changes no stored layout"
    );
}

// contract: card.commands.refuse-an-unknown-card
#[test]
fn each_command_of_a_card_refuses_a_card_that_is_not_in_the_plane() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    let before = layout(&shell, cx);
    for (command, params) in [
        ("core.card.focus", json!({"card": "z"})),
        ("core.card.menu", json!({"card": "z", "menu": "add"})),
        ("core.card.tools", json!({"card": "z"})),
        ("core.card.tab-list", json!({"card": "z"})),
        ("core.space.apps", json!({"card": "z"})),
        ("core.card.fullscreen", json!({"card": "z"})),
        ("core.card.close", json!({"card": "z"})),
        ("core.card.add-tab", json!({"card": "z", "plugin": "acme"})),
        (
            "core.card.split",
            json!({"card": "z", "side": "right", "plugin": "acme"}),
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, command, params),
            Err("no card z".to_string()),
            "{command}"
        );
    }
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused command changes no layout"
    );
}

/// ids returns the id of each entry of the member list of `core.grid` grid.
fn ids(grid: &Value, list: &str) -> Vec<String> {
    grid[list]
        .as_array()
        .unwrap_or_else(|| panic!("core.grid reports no {list}: {grid}"))
        .iter()
        .map(|entry| {
            entry["id"]
                .as_str()
                .expect("the id of an entry")
                .to_string()
        })
        .collect()
}

// contract: group.menu.closes-or-dissolves-the-group
#[test]
fn the_close_menu_of_a_group_closes_or_dissolves_the_group() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(grouped()), 1400.);
    let before = layout(&shell, cx);
    perform(&shell, cx, "core.group.menu", json!({"group": "card-3"}));
    assert_eq!(failures(&shell, cx), [], "the close menu of card-3 opens");
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(
        (&picker["open"], &picker["title"]),
        (&json!(true), &json!("그룹 메뉴")),
        "{picker}"
    );
    assert_eq!(keys(&picker), ["close", "dissolve"]);
    let names: Vec<&Value> = picker["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| &item["name"])
        .collect();
    assert_eq!(names, [&json!("그룹 닫기"), &json!("그룹 풀기")]);
    let icons: Vec<&Value> = picker["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| &item["icon"])
        .collect();
    assert_eq!(
        icons,
        [&json!(false), &json!(false)],
        "neither item draws an icon"
    );
    assert_eq!(
        drawn(&binder, "core.picker.item"),
        2,
        "the layer draws the items"
    );
    assert_eq!(layout(&shell, cx), before, "the menu changes no layout");
    perform(&shell, cx, "core.group.menu", json!({"group": "card-3"}));
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the same command closes the menu"
    );
    perform(&shell, cx, "core.group.menu", json!({"group": "card-3"}));
    pick(&shell, cx, "dissolve");
    assert_eq!(failures(&shell, cx), [], "the pick of 그룹 풀기 runs");
    let grid = status(&shell, cx, "core.grid");
    let mut cards = ids(&grid, "cards");
    cards.sort();
    assert_eq!(
        (ids(&grid, "groups"), cards),
        (
            Vec::<String>::new(),
            vec!["a".into(), "b".into(), "c".into()]
        ),
        "the members of card-3 take its place"
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.group.dissolve",
            json!({"group": "card-3"})
        ),
        Ok(json!({"dissolved": true})),
        "a dissolved group answers again"
    );
    assert_eq!(
        refused(&shell, cx, "core.group.menu", json!({"group": "b"})),
        Some("card b is not a group".to_string())
    );

    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped()), 1400.);
    perform(&shell, cx, "core.group.menu", json!({"group": "card-3"}));
    pick(&shell, cx, "close");
    assert_eq!(failures(&shell, cx), [], "the pick of 그룹 닫기 runs");
    let grid = status(&shell, cx, "core.grid");
    assert_eq!(
        (ids(&grid, "groups"), ids(&grid, "cards")),
        (Vec::<String>::new(), vec!["b".to_string()]),
        "card-3 closes with the cards inside it"
    );
    assert_eq!(
        layout(&shell, cx)["focusedId"],
        Value::Null,
        "the close of the focused card a leaves no card focused"
    );

    // A fullscreen card refuses the menu, whose every item changes the layout, and no menu opens.
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped()), 1400.);
    perform(
        &shell,
        cx,
        "core.card.fullscreen",
        json!({"card": "card-3"}),
    );
    assert_eq!(
        refused(&shell, cx, "core.group.menu", json!({"group": "card-3"})),
        Some(
            "card card-3: the layout does not change while card card-3 is fullscreen; restore the arrangement first"
                .to_string()
        )
    );
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "the refused command opens no menu"
    );
}

/// focused returns the id of each card that `core.grid` reports focused.
fn focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    status(shell, cx, "core.grid")["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .filter(|card| card["focused"] == true)
        .map(|card| card["id"].as_str().expect("the id of a card").to_string())
        .collect()
}

// contract: grid.focused.reports-the-focused-card
#[test]
fn core_grid_reports_the_focused_card() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(grouped()), 1400.);
    assert_eq!(focused(&shell, cx), ["a"], "the stored focus is on a");
    perform(&shell, cx, "core.card.focus", json!({"card": "b"}));
    assert_eq!(focused(&shell, cx), ["b"], "the focus moves to b");
    perform(&shell, cx, "core.card.focus", json!({"card": "card-3"}));
    assert_eq!(
        focused(&shell, cx),
        ["a"],
        "a focus of card-3 focuses its first content card"
    );
    perform(&shell, cx, "core.card.focus", json!({"card": null}));
    assert_eq!(
        focused(&shell, cx),
        Vec::<String>::new(),
        "no card is focused"
    );
    assert_eq!(failures(&shell, cx), [], "the window shows no error");
}

// contract: grid.minimum.holds-the-minimum-card-width
#[test]
fn the_grid_keeps_each_card_at_least_the_minimum_card_width() {
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    assert_eq!(
        status(&shell, cx, "core.grid")["minimum"],
        json!({"width": 126.0, "height": 96.0}),
        "the minimum card width of the declaration and the height minimum"
    );
    let split = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        answer(
            shell,
            cx,
            "core.card.split",
            json!({"card": "a", "side": "right", "plugin": "notes"}),
        )
    };
    // Each split toward right adds a card to the row of a, so the cards of the row narrow until a split is refused.
    let refusal = (0..20)
        .find_map(|_| split(&shell, cx).err())
        .expect("a split of a is refused before the row holds 20 more cards");
    assert!(
        refusal.ends_with("below its minimum 126x96"),
        "the refusal names the minimum card width: {refusal}"
    );
    let before = layout(&shell, cx);
    assert!(split(&shell, cx).is_err(), "the split is refused again");
    assert_eq!(
        layout(&shell, cx),
        before,
        "a refused split changes no layout"
    );
}

/// plane_point returns the point of the window at the point x, y of the plane that `core.grid` reports.
fn plane_point(grid: &Value, x: f64, y: f64) -> gpui_kit::Point<Pixels> {
    let origin = |key: &str| grid["plane"][key].as_f64().expect("the plane of core.grid");
    point(px((origin("x") + x) as f32), px((origin("y") + y) as f32))
}

/// rect returns the rectangle of the card or the group card id in `core.grid` as x, y, w, h.
fn rect(grid: &Value, id: &str) -> (f64, f64, f64, f64) {
    let found = grid["cards"]
        .as_array()
        .into_iter()
        .chain(grid["groups"].as_array())
        .flatten()
        .find(|card| card["id"] == id)
        .unwrap_or_else(|| panic!("core.grid reports no card {id}"));
    let number = |key: &str| found[key].as_f64().expect("a rectangle");
    (number("x"), number("y"), number("w"), number("h"))
}

/// drag presses the left button at from, moves the pointer past the drag threshold and on to to, and draws the next frame.
fn drag(cx: &mut VisualTestContext, from: gpui_kit::Point<Pixels>, to: gpui_kit::Point<Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let start = point(from.x + px(8.), from.y);
    cx.simulate_mouse_move(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    redraw(cx);
}

/// A press on the header of a group card outside its head buttons and a drag to the right zone of a content card report the drag of
/// the group card with its target and its preview, which the drop preview draws, and the release moves the group card right of that
/// card, focuses the first content card inside it and ends the drag; a release on the header of the dragged group card, which is no
/// target, changes nothing ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
// contract: group.header.drag-moves-the-group
#[test]
fn a_drag_of_a_group_header_moves_the_group_card_at_the_release() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(grouped()), 1400.);
    perform(&shell, cx, "core.card.focus", json!({"card": "b"}));
    let grid = status(&shell, cx, "core.grid");
    let head = f64::from(declarations().number("head-h"));
    let (gx, gy, _, _) = rect(&grid, "card-3");
    let (bx, by, bw, bh) = rect(&grid, "b");
    let from = plane_point(&grid, gx + 40., gy + head / 2.);
    let to = plane_point(&grid, bx + bw - 4., by + bh / 2.);
    drag(cx, from, to);
    let dragged = status(&shell, cx, "core.drag");
    assert_eq!(dragged["tab"], "");
    assert_eq!(dragged["card"], "card-3");
    assert_eq!(dragged["moved"], true);
    assert_eq!(dragged["target"], json!({"card": "b", "zone": "right"}));
    assert!(
        dragged["preview"].is_object(),
        "the drag shows no preview: {dragged}"
    );
    assert_eq!(
        drawn(&binder, "core.drop"),
        1,
        "the drop preview is not drawn"
    );
    // The preview records itself as the shape drop with its rectangle in the window and the line of the drop preview, which the
    // host repeats over the surface hosts ([shapes](../../../docs/spec/hosts.md#platform-interface)).
    let shapes = shell.read_with(cx, |shell, _| shell.surfaces().shapes());
    let number = |key: &str| {
        dragged["preview"][key]
            .as_f64()
            .expect("a preview rectangle")
    };
    let corner = plane_point(&grid, number("x"), number("y"));
    assert_eq!(
        shapes
            .iter()
            .map(|shape| (shape.id.to_string(), shape.bounds, shape.line_width))
            .collect::<Vec<_>>(),
        vec![(
            "drop".to_string(),
            Bounds {
                origin: corner,
                size: size(px(number("w") as f32), px(number("h") as f32)),
            },
            declarations().length("drop-border"),
        )],
        "the frame records the drop preview as its shape"
    );
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    redraw(cx);
    assert_eq!(status(&shell, cx, "core.drag"), Value::Null);
    assert_eq!(
        drawn(&binder, "core.drop"),
        0,
        "the drop preview stays after the release"
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.surfaces().shapes()),
        vec![],
        "the shape stays after the release"
    );
    let grid = status(&shell, cx, "core.grid");
    let (moved, _, _, _) = rect(&grid, "card-3");
    let (beside, _, _, _) = rect(&grid, "b");
    assert!(
        moved > beside,
        "the group card stands at {moved}, not right of b at {beside}"
    );
    assert_eq!(layout(&shell, cx)["focusedId"], "a");
    assert_eq!(
        dragged["preview"],
        json!({"x": grid["groups"][0]["x"], "y": grid["groups"][0]["y"], "w": grid["groups"][0]["w"], "h": grid["groups"][0]["h"]}),
        "the preview is not the rectangle that the move gave the group card"
    );

    let before = layout(&shell, cx);
    let (gx, gy, _, _) = rect(&grid, "card-3");
    let from = plane_point(&grid, gx + 20., gy + head / 2.);
    let over = plane_point(&grid, gx + 60., gy + head / 2.);
    drag(cx, from, over);
    assert_eq!(status(&shell, cx, "core.drag")["target"], Value::Null);
    cx.simulate_mouse_up(over, MouseButton::Left, Modifiers::none());
    redraw(cx);
    assert_eq!(
        layout(&shell, cx),
        before,
        "a release with no target changed the layout"
    );
    assert_eq!(
        failures(&shell, cx),
        Vec::new(),
        "a release with no target showed an error"
    );
}

/// The plane draws the grab area of each drawn stretch of a boundary, `core.divider` with the role `separator`, and none crosses a
/// group header: the line between the group card card-4 and the card d starts below the header of card-5, and each line beside a
/// header stands outside it. A press of the grab area of a boundary centers it between its neighbouring lines
/// ([drawing](../../../docs/spec/groups.md#drawing)).
#[test]
fn the_plane_draws_the_dividers_of_its_boundaries_and_none_crosses_a_group_header() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(nested()), 1400.);
    let dividers: Vec<_> = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.divider" && element.bounds.is_some())
        .collect();
    assert_eq!(
        dividers.len(),
        3,
        "the lines between card-4 and d, between card-5 and b and between a and c"
    );
    assert!(
        dividers
            .iter()
            .all(|divider| divider.role == Some("separator")),
        "a grab area has the role separator"
    );
    let headers = bounds_of(&binder, "core.group.header");
    assert_eq!(headers.len(), 2, "the headers of card-4 and card-5");
    let overlap = |a: Bounds<Pixels>, b: Bounds<Pixels>| {
        let across =
            (a.origin.x + a.size.width).min(b.origin.x + b.size.width) - a.origin.x.max(b.origin.x);
        let along = (a.origin.y + a.size.height).min(b.origin.y + b.size.height)
            - a.origin.y.max(b.origin.y);
        across > px(1.) && along > px(1.)
    };
    for divider in &dividers {
        let bounds = divider.bounds.expect("a laid out divider");
        for header in &headers {
            assert!(
                !overlap(bounds, *header),
                "the divider at {bounds:?} crosses the header at {header:?}"
            );
        }
    }
    let share = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        layout(shell, cx)["state"]["root"]["kids"][0]["node"]["inner"]["kids"][0]["share"]
            .as_f64()
            .expect("the share of card-4")
    };
    perform(
        &shell,
        cx,
        "core.boundary.move",
        json!({"axis": "x", "line": 1, "position": 300}),
    );
    let moved = share(&shell, cx);
    let press = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.divider" && element.bounds.is_some())
        .and_then(|element| element.press)
        .expect("the grab area of the line between card-4 and d has a press");
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
    let centered = share(&shell, cx);
    assert!(
        (centered - 0.5).abs() < (moved - 0.5).abs(),
        "the press of the grab area left the share {centered} of card-4, moved to {moved}, uncentered"
    );
}

/// open_recorded opens a window of 1400 by 800 that shows model and records each host call of the shell with its argument in recorded,
/// in their order, the batches of the event writer included.
fn open_recorded(
    app: &mut TestAppContext,
    model: Model,
    recorded: Arc<Mutex<Vec<(String, Value)>>>,
) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| {
        recorded
            .lock()
            .expect("the recorded calls")
            .push((name.to_string(), argument.clone()));
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1400.), px(800.)));
    redraw(cx);
    (shell, cx)
}

/// A status watch of a view that has delivered a value holds the values of the status while the drag of a group header runs, records
/// each held value that a newer value replaces as `workbench.view.event.cancel`, and delivers the newest value when the placement
/// after the release has presented ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_status_watch_holds_its_values_while_a_group_header_is_dragged() {
    let mut app = TestAppContext::single();
    let recorded: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let (shell, cx) = open_recorded(&mut app, model(grouped()), recorded.clone());
    perform(&shell, cx, "core.card.focus", json!({"card": "b"}));
    for (id, name) in [(1, "core.drag"), (2, "core.grid")] {
        let call = json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": id,
            "command": "runtime.status.watch", "params": {"name": name}});
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
        redraw(cx);
    }
    let calls = || recorded.lock().expect("the recorded calls").clone();
    let events = |calls: &[(String, Value)]| -> Vec<(usize, Value)> {
        calls
            .iter()
            .enumerate()
            .filter(|(_, (name, argument))| name == "viewEvent" && argument["event"] == "status")
            .map(|(index, (_, argument))| (index, argument["data"].clone()))
            .collect()
    };
    let named = |events: &[(usize, Value)], name: &str| -> Vec<(usize, Value)> {
        events
            .iter()
            .filter(|(_, data)| data["name"] == name)
            .cloned()
            .collect()
    };
    let before = events(&calls());
    assert_eq!(
        named(&before, "core.drag")
            .into_iter()
            .map(|(_, data)| data)
            .collect::<Vec<_>>(),
        [json!({"name": "core.drag", "value": null})]
    );
    assert_eq!(named(&before, "core.grid").len(), 1, "{before:?}");

    let grid = status(&shell, cx, "core.grid");
    let head = f64::from(declarations().number("head-h"));
    let (gx, gy, _, _) = rect(&grid, "card-3");
    let (bx, by, bw, bh) = rect(&grid, "b");
    let from = plane_point(&grid, gx + 40., gy + head / 2.);
    let to = plane_point(&grid, bx + bw - 4., by + bh / 2.);
    drag(cx, from, to);
    assert_eq!(status(&shell, cx, "core.drag")["card"], "card-3");
    assert_eq!(
        events(&calls()),
        before,
        "a watch delivered a value while the drag runs"
    );
    let released = calls().len();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    redraw(cx);
    let after = calls();
    let grids = named(&events(&after), "core.grid");
    assert_eq!(grids.len(), 2, "the newest core.grid is delivered once");
    let (delivered, value) = grids[1].clone();
    let moved = rect(&value["value"], "card-3").0;
    let beside = rect(&value["value"], "b").0;
    assert!(
        moved > beside,
        "the delivered core.grid is not the grid after the move: {value}"
    );
    let presented = after[released..]
        .iter()
        .rposition(|(name, _)| name == "presentSurfaces")
        .map(|index| index + released);
    assert!(
        presented.is_none_or(|presented| delivered > presented),
        "the newest value was delivered at {delivered}, before the presentation at {presented:?}"
    );
    assert_eq!(
        named(&events(&after), "core.drag").len(),
        1,
        "the drag ended with the value that the view has"
    );
    let cancels: Vec<Value> = after
        .iter()
        .filter(|(name, _)| name == "log")
        .flat_map(|(_, argument)| {
            argument["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|event| event["event"] == "workbench.view.event.cancel")
        .map(|event| event["fields"].clone())
        .collect();
    assert!(!cancels.is_empty(), "no held value was replaced");
    for fields in cancels {
        assert_eq!(
            fields,
            json!({"plugin": "notes", "surface": "a1", "event": "status"})
        );
    }
}

// Once the host opened the top layer of the window, the selection layer lies in the window of the layer, whose input shape is the
// items of the layer: a press outside the panel reaches the base window, where the panel and its press-outside handler are not, so
// the base window closes the open selection layer itself ([top layer](../../../docs/spec/native-surfaces.md#top-layer)).
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_press_in_the_base_window_closes_the_selection_layer_of_the_top_layer() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    shell.update(cx, |shell, cx| shell.attach_layer(cx));
    perform(
        &shell,
        cx,
        "core.card.menu",
        json!({"card": "a", "menu": "add"}),
    );
    redraw(cx);
    assert_eq!(status(&shell, cx, "core.picker")["open"], true);
    assert_eq!(
        drawn(&binder, "core.picker.item"),
        0,
        "the base window leaves the layer to the window of the top layer"
    );
    let grid = status(&shell, cx, "core.grid");
    let (x, y, w, h) = rect(&grid, "b");
    cx.simulate_mouse_down(
        plane_point(&grid, x + w / 2., y + h / 2.),
        MouseButton::Left,
        Modifiers::none(),
    );
    redraw(cx);
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "a press in the base window closes the layer"
    );
}

// The window of the top layer takes no keyboard of the platform: the keys go to the base window, which holds the keyboard focus, so
// while the selection layer lies in the top layer the base window takes its keys and runs them on the layer, Escape closes it, the
// arrow keys move the focus between its items and Enter and Space pick the focused item, as the layer does in one window
// ([top layer](../../../docs/spec/native-surfaces.md#top-layer)).
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_base_window_takes_the_keys_of_the_selection_layer_of_the_top_layer() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    shell.update(cx, |shell, cx| shell.attach_layer(cx));
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    redraw(cx);
    assert_eq!(status(&shell, cx, "core.picker")["open"], true);
    assert_eq!(
        drawn(&binder, "core.picker.item"),
        0,
        "the base window leaves the layer to the window of the top layer"
    );
    cx.simulate_keystrokes("escape");
    redraw(cx);
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "Escape in the base window closes the layer"
    );

    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1200.);
    shell.update(cx, |shell, cx| shell.attach_layer(cx));
    perform(&shell, cx, "core.card.tab-list", json!({"card": "a"}));
    redraw(cx);
    assert_eq!(status(&shell, cx, "core.picker")["open"], true);
    assert_eq!(
        drawn(&binder, "core.picker.item"),
        0,
        "the base window leaves the layer to the window of the top layer"
    );
    let menu = status(&shell, cx, "core.picker");
    let count = menu["items"]
        .as_array()
        .expect("the menu lists its items")
        .len();
    let first = menu["focused"].as_u64().expect("an item holds the focus") as usize;
    cx.simulate_keystrokes("down");
    redraw(cx);
    let menu = status(&shell, cx, "core.picker");
    assert_eq!(
        menu["focused"],
        json!((first + 1) % count),
        "ArrowDown in the base window focuses the next item"
    );
    let tab = menu["items"][(first + 1) % count]["key"].clone();
    let keystroke = cx.update(|_, cx| {
        Keystroke::parse_with_os("enter", cx.platform_info().os).expect("a keystroke of GPUI")
    });
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    redraw(cx);
    assert_eq!(
        status(&shell, cx, "core.picker")["open"],
        false,
        "Enter in the base window picks"
    );
    assert_eq!(
        layout(&shell, cx)["state"]["root"]["kids"][0]["node"]["data"]["activeId"],
        tab,
        "Enter in the base window picks the focused item"
    );
}

// The menu of a tool is a cover that the gpuikit workbench draws itself, so the shell gives its box to the host as an item of the
// member topLayer of syncSurfaces, which the status of the window states as topLayer (surfaces.top-layer.status-states-the-layer);
// the shell states no top layer of its own as the mygo workbench does, and closing the menu sends the layer empty.
#[gpui_kit::test]
fn an_open_menu_is_an_item_of_the_top_layer_that_the_shell_sends_the_host(
    app: &mut TestAppContext,
) {
    let (shell, cx, sent) = open_sent(app, model(pair(0.5, 0.5)));
    let last = |sent: &Arc<Mutex<Vec<Value>>>| {
        sent.lock()
            .expect("the sent requests")
            .last()
            .map(|request| request["topLayer"].clone())
    };
    let before = last(&sent);
    assert!(
        before
            .as_ref()
            .is_none_or(|layer| layer.as_array().is_none_or(Vec::is_empty)),
        "no cover is open: {before:?}"
    );
    perform(
        &shell,
        cx,
        "core.card.menu",
        json!({"card": "a", "menu": "add"}),
    );
    let open = last(&sent).expect("a frame with the menu sends syncSurfaces");
    let items = open.as_array().expect("the items of the top layer");
    assert!(
        !items.is_empty(),
        "the open menu is an item of the top layer: {open}"
    );
    for item in items {
        assert!(
            item["rect"]["w"].as_f64().is_some_and(|w| w > 0.),
            "an item has a box: {item}"
        );
    }
    perform(
        &shell,
        cx,
        "core.card.menu",
        json!({"card": "a", "menu": "add"}),
    );
    // A request without an item leaves the member out, which the host reads as an empty layer that it keeps.
    let closed = last(&sent).expect("a frame without the menu sends syncSurfaces");
    assert!(
        closed.is_null() || closed == json!([]),
        "the closed menu leaves the layer empty: {closed}"
    );
}

/// The header of a group card reports the state of its tools in the frame that draws it, as the head of a content card does: a header
/// in the stage bar shows every tool and no ⋯, so it refuses the press of ⋯, and ⋯ of a narrow group header opens the tool menu with
/// the enabled tools that the header folds, in their order ([headers](../../../docs/spec/groups.md#headers)).
#[test]
fn the_tool_menu_of_a_narrow_group_header_opens_from_its_reported_tools() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(grouped()), 560.);
    let report = || {
        binder
            .reported("core.group.header", "card-3")
            .expect("the header of card-3 reports its tools")
    };
    // A wide group header shows every tool and no ⋯, so it refuses the press of ⋯.
    assert_eq!(report()["tools"], "bar");
    assert_eq!(
        refused(&shell, cx, "core.card.tools", json!({"card": "card-3"})).as_deref(),
        Some("card card-3 has no tool menu button")
    );
    assert_eq!(status(&shell, cx, "core.picker")["open"], false);
    cx.simulate_resize(size(px(320.), px(800.)));
    redraw(cx);
    let head = report();
    assert!(
        head["tools"] != "bar",
        "the header of card-3 folds its tools: {head}"
    );
    assert_eq!(drawn(&binder, "core.card.tools"), 4, "⋯ is in the layout");
    let folded: Vec<(&str, &str)> = [
        ("split-x", "x"),
        ("split-y", "y"),
        ("group-x", "gx"),
        ("group-y", "gy"),
        ("leader", "leader"),
        ("fullscreen", "fullscreen"),
        ("close", "group-menu"),
    ]
    .into_iter()
    .filter(|(status, _)| head[status]["enabled"] == true && head[status]["hidden"] == true)
    .collect();
    assert!(
        !folded.is_empty(),
        "the header folds tools into its menu: {head}"
    );
    // The failures of the refusal above stay in the window, so only the failures that this press adds count.
    let before = failures(&shell, cx).len();
    perform(&shell, cx, "core.card.tools", json!({"card": "card-3"}));
    let after = failures(&shell, cx);
    assert_eq!(
        after.len(),
        before,
        "the tool menu of card-3 opens: {:?}",
        &after[before..]
    );
    let picker = status(&shell, cx, "core.picker");
    assert_eq!(
        (&picker["open"], &picker["title"]),
        (&json!(true), &json!("카드 도구")),
        "{picker}"
    );
    assert_eq!(
        keys(&picker),
        folded.iter().map(|(_, key)| *key).collect::<Vec<_>>(),
        "the enabled tools that the header does not show, in its order"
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
}

/// tab_point returns the window point at the middle of the drawn tab `core.card.tab` whose text is title.
fn tab_point(binder: &Binder, title: &str) -> gpui_kit::Point<Pixels> {
    let bounds = binder
        .tree()
        .into_iter()
        .find(|element| {
            element.name == "core.card.tab" && element.facts.text.as_deref() == Some(title)
        })
        .and_then(|element| element.bounds)
        .unwrap_or_else(|| panic!("no drawn tab {title}"));
    point(
        bounds.origin.x + bounds.size.width / 2.,
        bounds.origin.y + bounds.size.height / 2.,
    )
}

/// A press on a tab of a card that holds two tabs and a drag to the right quarter of the body of its card report the drag of the tab
/// with the target `right` of the card and its preview, and the release splits the card: a new card right of it holds the dragged tab,
/// the card keeps its other tab, and the drag ends ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping), F2168).
#[test]
fn a_drag_of_a_tab_to_a_side_of_its_card_splits_the_card_at_the_release() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1400.);
    let grid = status(&shell, cx, "core.grid");
    let (ax, ay, aw, ah) = rect(&grid, "a");
    let from = tab_point(&binder, "tab a2");
    let to = plane_point(&grid, ax + aw - 8., ay + ah / 2.);
    drag(cx, from, to);
    let dragged = status(&shell, cx, "core.drag");
    assert_eq!(
        (&dragged["tab"], &dragged["card"], &dragged["moved"]),
        (&json!("a2"), &json!("a"), &json!(true)),
        "core.drag reports no drag of the tab a2: {dragged}"
    );
    assert_eq!(dragged["target"], json!({"card": "a", "zone": "right"}));
    assert!(
        dragged["preview"].is_object(),
        "the drag of the tab shows no preview: {dragged}"
    );
    assert_eq!(drawn(&binder, "core.drop"), 1, "the drop preview is not drawn");
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    redraw(cx);
    assert_eq!(status(&shell, cx, "core.drag"), Value::Null);
    assert_eq!(drawn(&binder, "core.drop"), 0, "the drop preview stays after the release");
    let stored = layout(&shell, cx);
    let (kept, _) = tabs_of(&stored, "a");
    assert_eq!(
        kept.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(),
        vec!["a1"],
        "the card a keeps only its other tab: {stored}"
    );
    let grid = status(&shell, cx, "core.grid");
    let new = grid["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .find(|card| card["tabs"].as_array().is_some_and(|tabs| tabs.iter().any(|tab| tab["tab"] == "a2")))
        .unwrap_or_else(|| panic!("no card holds the tab a2: {grid}"));
    assert_ne!(new["id"], "a", "the tab a2 stayed in a");
    assert_eq!(new["tabs"].as_array().map(Vec::len), Some(1));
    let (nx, _, _, _) = rect(&grid, new["id"].as_str().expect("an id"));
    let (ax, _, _, _) = rect(&grid, "a");
    let (bx, _, _, _) = rect(&grid, "b");
    assert!(
        ax < nx && nx < bx,
        "the new card stands at {nx}, not between a at {ax} and b at {bx}"
    );
    assert_eq!(failures(&shell, cx), Vec::new(), "the drop showed an error");
}

/// A press and release on a tab without a move selects the tab and starts no drag, so the layout keeps its cards
/// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping), F2168).
#[test]
fn a_press_of_a_tab_without_a_move_selects_it_and_moves_nothing() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1400.);
    let at = tab_point(&binder, "tab a2");
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    assert_eq!(status(&shell, cx, "core.drag"), Value::Null, "a press alone is a drag");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    redraw(cx);
    let stored = layout(&shell, cx);
    let (tabs, _) = tabs_of(&stored, "a");
    assert_eq!(tabs.len(), 2, "a press moved a tab: {stored}");
    assert_eq!(stored_card(&stored["state"]["root"], "a").expect("the card a")["data"]["activeId"], "a2");
    assert_eq!(status(&shell, cx, "core.drag"), Value::Null);
}

/// A drag of a tab onto the tab strip of another card reports the zone strip with the tab index of the point, and the release moves
/// the tab into that card at that index, active in its focused card. A drag that the pointer releases outside the stage is cancelled:
/// `core.drag` ends and the layout keeps its cards ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping), F2168).
#[test]
fn a_drag_of_a_tab_drops_on_a_tab_strip_at_its_index_and_a_release_outside_cancels_it() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model(pair(0.5, 0.5)), 1400.);
    let before = layout(&shell, cx);
    let from = tab_point(&binder, "tab a2");
    let over = tab_point(&binder, "tab b1");
    drag(cx, from, point(over.x - px(40.), over.y));
    let outside = point(px(2.), px(2.));
    cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
    redraw(cx);
    cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
    redraw(cx);
    assert_eq!(status(&shell, cx, "core.drag"), Value::Null, "the cancel left a drag");
    let mut kept = layout(&shell, cx);
    let mut was = before.clone();
    // The press selects the dragged tab, which is no change of the arrangement.
    for stored in [&mut kept, &mut was] {
        stored["state"]["root"]["kids"][0]["node"]["data"]["activeId"] = Value::Null;
    }
    assert_eq!(kept["state"], was["state"], "a release outside the stage changed the layout");

    let from = tab_point(&binder, "tab a2");
    let over = tab_point(&binder, "tab b1");
    let before_b1 = point(over.x - px(20.), over.y);
    drag(cx, from, before_b1);
    let dragged = status(&shell, cx, "core.drag");
    assert_eq!(
        dragged["target"],
        json!({"card": "b", "zone": "strip", "index": 0}),
        "the drag over the tab strip of b before b1: {dragged}"
    );
    cx.simulate_mouse_up(before_b1, MouseButton::Left, Modifiers::none());
    redraw(cx);
    let stored = layout(&shell, cx);
    let (tabs, active) = tabs_of(&stored, "b");
    assert_eq!(
        tabs.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(),
        vec!["a2", "b1"],
        "the drop put a2 at index 0 of b: {stored}"
    );
    assert_eq!(active, "a2");
    assert_eq!(stored["focusedId"], "b");
    assert_eq!(failures(&shell, cx), Vec::new(), "the drop showed an error");
}
