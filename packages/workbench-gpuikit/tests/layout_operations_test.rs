//! The layout operations `core.layout.select` and `core.layout.close` run on the shown space of the window, as
//! [acting on a layout](../../../docs/spec/cli.md#acting-on-a-layout) states them: `current` resolves at each application, each
//! operation applied twice answers the same and leaves the same layout, and a target outside the shown space fails with the place
//! where it is. The page and the workbench of the mygo host run the same cases
//! ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    layout::{state::read_state, tree::content_tree},
    projects::Random,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// manifests are the plugins of the window: notes takes the tab params path and line and opens the files of the extension md, and
/// plain takes no params.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "params": {"type": "object", "properties": {"path": {"type": "string"}, "line": {"type": "number"}}},
            "opens": {"extensions": ["md"]},
        }}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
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

/// kid is a kid of a cut: the node with its share.
fn kid(share: f64, node: Value) -> Value {
    json!({"share": share, "node": node})
}

/// cut is a cut node along axis with its kids.
fn cut(axis: &str, kids: Vec<Value>) -> Value {
    json!({"cut": axis, "kids": kids})
}

/// layout_of is the stored layout of the tree root, led by leader and focusing focused.
fn layout_of(root: Value, leader: &str, focused: Option<&str>) -> Value {
    json!({"state": {"root": root}, "leader": leader, "lastCard": 1, "focusedId": focused})
}

/// model returns the model of the window main that shows the project p: its active space s1 holds the layout layout and its space
/// s2 the card far with the tab tab-ffffff.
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
                {"id": "s2", "title": "space 2", "layout": layout_of(card("far", &["tab-ffffff"]), "far", None)},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model and calls a host that answers every call with null, and draws a frame.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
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

/// twice applies command with params twice, asserts that both applications answer the same and leave the same layout, and returns
/// the answer.
fn twice(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) -> Value {
    let first = answer(shell, cx, command, params.clone());
    let after = layout(shell, cx);
    let second = answer(shell, cx, command, params.clone());
    assert_eq!(first, second, "the two applications of {command} {params}");
    assert_eq!(
        after,
        layout(shell, cx),
        "the second application of {command} {params} changed the layout"
    );
    first.unwrap_or_else(|error| panic!("{command} {params}: {error}"))
}

/// layout returns the stored layout of the active space s1 of the shown project.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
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

/// shape is the tree of the content cards of the stored layout as text: a card is its id, and a split is its direction with its
/// children and their sizes.
fn shape(layout: &Value) -> String {
    fn text(node: &Value) -> String {
        let Some(children) = node["children"].as_array() else {
            return node["card"].as_str().unwrap_or_default().to_string();
        };
        let parts: Vec<String> = children
            .iter()
            .map(|child| {
                format!(
                    "{} {:.4}",
                    text(child),
                    child["size"].as_f64().unwrap_or_default()
                )
            })
            .map(|part| part.trim_end_matches('0').trim_end_matches('.').to_string())
            .collect();
        format!(
            "{}[{}]",
            node["direction"].as_str().unwrap_or_default(),
            parts.join(", ")
        )
    }
    let root = read_state(&layout["state"]).expect("the stored state");
    content_tree(&root).map_or(String::new(), |tree| text(&tree))
}

/// tabs lists the tab ids of the stored card id in tab order, with a star after the active one.
fn tabs(layout: &Value, id: &str) -> Vec<String> {
    fn find<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
        if node["card"] == id {
            return Some(node);
        }
        if let Some(inner) = node.get("inner") {
            return find(inner, id);
        }
        node["kids"]
            .as_array()?
            .iter()
            .find_map(|kid| find(&kid["node"], id))
    }
    let node = find(&layout["state"]["root"], id)
        .unwrap_or_else(|| panic!("the layout holds no card {id}: {}", shape(layout)));
    let active = &node["data"]["activeId"];
    node["data"]["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|tab| {
            let id = tab["id"].as_str().unwrap_or_default();
            match &tab["id"] == active {
                true => format!("{id}*"),
                false => id.to_string(),
            }
        })
        .collect()
}

/// frame returns the rectangle of the card id that `core.grid` reports.
fn frame(grid: &Value, id: &str) -> Value {
    let card = grid["cards"]
        .as_array()
        .and_then(|cards| cards.iter().find(|card| card["id"] == id))
        .unwrap_or_else(|| panic!("core.grid reports no card {id}"));
    json!([card["x"], card["y"], card["w"], card["h"]])
}

// contract: layout.select.twice-is-the-same
#[test]
fn a_layout_select_makes_the_tab_active_and_its_card_focused_and_a_second_select_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.5, card("main", &["tab-aaaaaa", "tab-bbbbbb"])),
                    kid(0.5, card("other", &["tab-cccccc"])),
                ],
            ),
            "main",
            Some("other"),
        )),
    );
    let selected = twice(
        &shell,
        cx,
        "core.layout.select",
        json!({"tab": "tab-bbbbbb"}),
    );
    assert_eq!(selected, json!({"card": "main", "tab": "tab-bbbbbb"}));
    let after = layout(&shell, cx);
    assert_eq!(tabs(&after, "main"), ["tab-aaaaaa", "tab-bbbbbb*"]);
    assert_eq!(after["focusedId"], "main");
    for (tab, refusal) in [
        (
            "tab-zzzzzz",
            "tab tab-zzzzzz is not in the layout of window main",
        ),
        (
            "tab-ffffff",
            "tab tab-ffffff is in space s2, which is not active",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.layout.select", json!({"tab": tab})),
            Err(refusal.to_string())
        );
        assert_eq!(
            layout(&shell, cx),
            after,
            "the refused select of {tab} changed the layout"
        );
    }
    // The current tab is the active tab of the focused card.
    assert_eq!(
        twice(&shell, cx, "core.layout.select", json!({"tab": "current"})),
        json!({"card": "main", "tab": "tab-bbbbbb"})
    );
}

/// DRAWS is the byte of the next draw of [closed_first], which fills each draw with one byte, one more than the byte of the draw
/// before.
static DRAWS: AtomicU8 = AtomicU8::new(1);

/// closed_first is a random source of new ids that gives the bytes of tab-bbbbbb first, then of tab-cccccc.
fn closed_first(bytes: &mut [u8]) -> Result<(), String> {
    bytes.fill(DRAWS.fetch_add(1, Ordering::SeqCst));
    Ok(())
}

// contract: layout.close.repeated-close-answers-closed
#[test]
fn a_repeated_layout_close_answers_closed_and_a_card_without_tabs_closes() {
    let mut app = TestAppContext::single();
    let mut model = model(layout_of(
        cut(
            "x",
            vec![
                kid(0.5, card("main", &["tab-aaaaaa", "tab-bbbbbb"])),
                kid(0.5, card("other", &["tab-dddddd"])),
            ],
        ),
        "main",
        Some("main"),
    ));
    model.random = Random(closed_first);
    let (shell, cx) = open(&mut app, model);
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.close",
            json!({"tab": "tab-bbbbbb"})
        ),
        json!({"closed": true})
    );
    assert_eq!(tabs(&layout(&shell, cx), "main"), ["tab-aaaaaa*"]);
    // A card that loses its last tab closes.
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.close",
            json!({"tab": "tab-dddddd"})
        ),
        json!({"closed": true})
    );
    assert_eq!(shape(&layout(&shell, cx)), "main");
    // The random source gives the identifier of the closed tab first, and the new tab gets another.
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.card.add-tab",
            json!({"card": "main", "plugin": "notes"})
        ),
        Ok(json!({"tab": "tab-cccccc"}))
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layout.close",
            json!({"tab": "tab-zzzzzz"})
        ),
        Err("tab tab-zzzzzz is not in the layout of window main".to_string())
    );
}

// A second core.tab.close of a tab, as a second press on the × of the tab that the first press closed, answers closed and
// changes nothing, as core.layout.close does (F2004).
// contract: tab.close.repeated-close-answers-closed
#[test]
fn a_repeated_tab_close_answers_closed() {
    let mut app = TestAppContext::single();
    let model = model(layout_of(
        cut(
            "x",
            vec![
                kid(0.5, card("main", &["tab-aaaaaa", "tab-bbbbbb"])),
                kid(0.5, card("other", &["tab-dddddd"])),
            ],
        ),
        "main",
        Some("main"),
    ));
    let (shell, cx) = open(&mut app, model);
    assert_eq!(
        twice(&shell, cx, "core.tab.close", json!({"tab": "tab-bbbbbb"})),
        json!({"closed": true})
    );
    assert_eq!(tabs(&layout(&shell, cx), "main"), ["tab-aaaaaa*"]);
    assert!(
        answer(&shell, cx, "core.tab.close", json!({"tab": "tab-zzzzzz"})).is_err(),
        "the close of a tab that was never in the window answered"
    );
}

// contract: layout.close.keeps-other-cuts
#[test]
fn a_closed_card_gives_its_share_to_its_split_and_the_other_cards_keep_their_frames() {
    let rows = || {
        layout_of(
            cut(
                "y",
                vec![
                    kid(
                        0.5,
                        cut(
                            "x",
                            vec![
                                kid(0.3, card("a", &["tab-aaaaaa"])),
                                kid(0.7, card("b", &["tab-bbbbbb"])),
                            ],
                        ),
                    ),
                    kid(
                        0.5,
                        cut(
                            "x",
                            vec![
                                kid(0.6, card("c", &["tab-cccccc"])),
                                kid(0.4, card("d", &["tab-dddddd"])),
                            ],
                        ),
                    ),
                ],
            ),
            "a",
            Some("a"),
        )
    };
    for (command, params) in [
        ("core.card.close", json!({"card": "a"})),
        ("core.layout.close", json!({"tab": "tab-aaaaaa"})),
    ] {
        let mut app = TestAppContext::single();
        let (shell, cx) = open(&mut app, model(rows()));
        let before = status(&shell, cx, "core.grid");
        let (a, b) = (frame(&before, "a"), frame(&before, "b"));
        assert_eq!(
            answer(&shell, cx, command, params),
            Ok(json!({"closed": true})),
            "{command}"
        );
        let after = status(&shell, cx, "core.grid");
        // The top row is a and b with the gap between them, which b takes whole.
        let top = json!([
            a[0],
            a[1],
            b[0].as_f64().unwrap() + b[2].as_f64().unwrap() - a[0].as_f64().unwrap(),
            a[3]
        ]);
        assert_eq!(frame(&after, "b"), top, "{command}: the frame of b");
        for id in ["c", "d"] {
            assert_eq!(
                frame(&after, id),
                frame(&before, id),
                "{command}: the frame of {id}"
            );
        }
    }
}

// contract: exposure.keyboard.closing-the-focused-card-clears-the-ring
#[test]
fn closing_the_focused_card_clears_the_ring_and_closing_another_card_or_tab_keeps_it() {
    // three is the row of the cards a, b with two tabs, and c, b focused.
    let three = || {
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.3, card("a", &["tab-aaaaaa"])),
                    kid(0.4, card("b", &["tab-bbbbbb", "tab-bbbbb2"])),
                    kid(0.3, card("c", &["tab-cccccc"])),
                ],
            ),
            "a",
            Some("b"),
        ))
    };
    let focused =
        |shell: &Entity<Shell>, cx: &mut VisualTestContext| layout(shell, cx)["focusedId"].clone();
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, three());
    for (command, params) in [
        ("core.card.close", json!({"card": "c"})),
        ("core.tab.close", json!({"tab": "tab-aaaaaa"})),
        ("core.tab.close", json!({"tab": "tab-bbbbb2"})),
    ] {
        assert_eq!(
            answer(&shell, cx, command, params.clone()),
            Ok(json!({"closed": true})),
            "{command} {params}"
        );
        assert_eq!(
            focused(&shell, cx),
            "b",
            "{command} {params} moved the ring"
        );
    }
    let refusal = Err("card current names no card: window main has no focused card".to_string());
    for steps in [
        vec![("core.card.close", json!({"card": "b"}))],
        vec![
            ("core.tab.close", json!({"tab": "tab-bbbbb2"})),
            ("core.tab.close", json!({"tab": "tab-bbbbbb"})),
        ],
    ] {
        let mut app = TestAppContext::single();
        let (shell, cx) = open(&mut app, three());
        for (command, params) in steps {
            assert_eq!(
                answer(&shell, cx, command, params),
                Ok(json!({"closed": true}))
            );
        }
        assert_eq!(
            focused(&shell, cx),
            Value::Null,
            "closing the focused card moved the ring"
        );
        assert_eq!(
            answer(&shell, cx, "core.layout.select", json!({"tab": "current"})),
            refusal
        );
    }
}

/// tab_with returns a stored tab id of plugin with params, which are absent for null.
fn tab_with(id: &str, plugin: &str, params: Value) -> Value {
    let mut tab = json!({"id": id, "plugin": plugin, "title": format!("tab {id}")});
    if !params.is_null() {
        tab["params"] = params;
    }
    tab
}

/// card_of returns the stored card node id with the stored tabs tabs, the first active.
fn card_of(id: &str, tabs: Vec<Value>) -> Value {
    json!({"card": id, "data": {"activeId": tabs[0]["id"], "tabs": tabs}})
}

/// params_of returns the params of the tab id of the stored card card.
fn params_of(layout: &Value, card: &str, id: &str) -> Value {
    fn find<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
        if node["card"] == id {
            return Some(node);
        }
        node["kids"]
            .as_array()?
            .iter()
            .find_map(|kid| find(&kid["node"], id))
    }
    find(&layout["state"]["root"], card)
        .and_then(|node| node["data"]["tabs"].as_array())
        .and_then(|tabs| tabs.iter().find(|tab| tab["id"] == id))
        .map(|tab| tab.get("params").cloned().unwrap_or(Value::Null))
        .unwrap_or_else(|| panic!("card {card} holds no tab {id}"))
}

/// text returns the text member key of value.
fn text(value: &Value, key: &str) -> String {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("{value} has no text {key}"))
        .to_string()
}

// contract: layout.open.adds-a-tab-once
#[test]
fn a_layout_open_adds_a_tab_once() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.5, card("main", &["tab-aaaaaa"])),
                    kid(0.5, card("other", &["tab-bbbbbb"])),
                ],
            ),
            "main",
            Some("other"),
        )),
    );
    let opened = twice(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "main", "plugin": "notes", "params": {"path": "a.md"}}),
    );
    let added = text(&opened, "tab");
    assert_eq!(opened["card"], "main");
    let after = layout(&shell, cx);
    assert_eq!(
        tabs(&after, "main"),
        ["tab-aaaaaa".to_string(), format!("{added}*")]
    );
    assert_eq!(params_of(&after, "main", &added), json!({"path": "a.md"}));
    assert_eq!(after["focusedId"], "main");
    assert_eq!(shape(&after), "row[main 0.5, other 0.5]");
}

// contract: layout.open.selects-the-first-equal-tab
#[test]
fn a_layout_open_selects_the_first_equal_tab() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            card_of(
                "main",
                vec![
                    tab_with("tab-dddddd", "plain", Value::Null),
                    tab_with("tab-aaaaaa", "notes", Value::Null),
                    tab_with("tab-bbbbbb", "notes", json!({"line": 1, "path": "a.md"})),
                    tab_with("tab-cccccc", "notes", json!({"path": "a.md", "line": 1})),
                ],
            ),
            "main",
            Some("main"),
        )),
    );
    // Another order of the members and another form of the number name the same params.
    let params: Value = serde_json::from_str(
        r#"{"card":"main","plugin":"notes","params":{"path":"a.md","line":1.0e0}}"#,
    )
    .unwrap();
    assert_eq!(
        twice(&shell, cx, "core.layout.open", params),
        json!({"card": "main", "tab": "tab-bbbbbb"})
    );
    assert_eq!(
        tabs(&layout(&shell, cx), "main"),
        ["tab-dddddd", "tab-aaaaaa", "tab-bbbbbb*", "tab-cccccc"]
    );
    // An omitted params equals null.
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.open",
            json!({"card": "main", "plugin": "notes"})
        ),
        json!({"card": "main", "tab": "tab-aaaaaa"})
    );
    // Params that differ in a value add a tab.
    let opened = twice(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "main", "plugin": "notes", "params": {"path": "a.md", "line": 2}}),
    );
    assert_eq!(
        tabs(&layout(&shell, cx), "main"),
        [
            "tab-dddddd".to_string(),
            "tab-aaaaaa".into(),
            "tab-bbbbbb".into(),
            "tab-cccccc".into(),
            format!("{}*", text(&opened, "tab"))
        ]
    );
}

// contract: layout.open.splits-once
#[test]
fn a_layout_open_with_a_side_splits_the_card_once() {
    for (side, want) in [
        ("right", "row[main 0.5, {} 0.5]"),
        ("left", "row[{} 0.5, main 0.5]"),
        ("bottom", "column[main 0.5, {} 0.5]"),
        ("top", "column[{} 0.5, main 0.5]"),
    ] {
        let mut app = TestAppContext::single();
        let (shell, cx) = open(
            &mut app,
            model(layout_of(
                card("main", &["tab-aaaaaa"]),
                "main",
                Some("main"),
            )),
        );
        let opened = twice(
            &shell,
            cx,
            "core.layout.open",
            json!({"card": "main", "side": side, "plugin": "notes", "params": {"path": "s.md"}}),
        );
        let born = text(&opened, "card");
        let after = layout(&shell, cx);
        assert_eq!(shape(&after), want.replace("{}", &born), "{side}");
        assert_eq!(
            tabs(&after, &born),
            [format!("{}*", text(&opened, "tab"))],
            "{side}"
        );
        assert_eq!(after["focusedId"], born.as_str(), "{side}");
    }
    // A card whose parent split has the other direction is wrapped with the new card.
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "y",
                vec![
                    kid(0.5, card("a", &["tab-aaaaaa"])),
                    kid(0.5, card("b", &["tab-bbbbbb"])),
                ],
            ),
            "a",
            Some("a"),
        )),
    );
    let opened = twice(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "a", "side": "right", "plugin": "notes"}),
    );
    assert_eq!(
        shape(&layout(&shell, cx)),
        format!(
            "column[row[a 0.5, {} 0.5] 0.5, b 0.5]",
            text(&opened, "card")
        )
    );
    // A split onto the line of another row keeps the rows of the tree.
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "y",
                vec![
                    kid(
                        0.5,
                        cut(
                            "x",
                            vec![
                                kid(0.5, card("a", &["tab-aaaaaa"])),
                                kid(0.5, card("b", &["tab-bbbbbb"])),
                            ],
                        ),
                    ),
                    kid(0.5, card("c", &["tab-cccccc"])),
                ],
            ),
            "a",
            Some("a"),
        )),
    );
    let opened = twice(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "c", "side": "right", "plugin": "notes"}),
    );
    assert_eq!(
        shape(&layout(&shell, cx)),
        format!(
            "column[row[a 0.5, b 0.5] 0.5, row[c 0.5, {} 0.5] 0.5]",
            text(&opened, "card")
        )
    );
}

// contract: layout.open.rule-of-sizes
#[test]
fn a_layout_open_adds_the_card_by_the_rule_of_sizes() {
    for (left, right, want) in [
        (0.5, 0.5, "row[a 0.3333, {} 0.3333, b 0.3333]"),
        (0.7, 0.3, "row[a 0.35, {} 0.35, b 0.3]"),
    ] {
        let mut app = TestAppContext::single();
        let (shell, cx) = open(
            &mut app,
            model(layout_of(
                cut(
                    "x",
                    vec![
                        kid(left, card("a", &["tab-aaaaaa"])),
                        kid(right, card("b", &["tab-bbbbbb"])),
                    ],
                ),
                "a",
                Some("a"),
            )),
        );
        let opened = twice(
            &shell,
            cx,
            "core.layout.open",
            json!({"card": "a", "side": "right", "plugin": "notes", "params": {"path": "x.md"}}),
        );
        assert_eq!(
            shape(&layout(&shell, cx)),
            want.replace("{}", &text(&opened, "card")),
            "{left} {right}"
        );
    }
}

// contract: layout.open.split-beside-another-neighbour
#[test]
fn a_layout_open_splits_beside_a_neighbour_without_the_tab() {
    let pair = || {
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.5, card("a", &["tab-aaaaaa"])),
                    kid(
                        0.5,
                        card_of(
                            "b",
                            vec![tab_with("tab-bbbbbb", "notes", json!({"path": "b.md"}))],
                        ),
                    ),
                ],
            ),
            "a",
            Some("a"),
        ))
    };
    let params = |path: &str| json!({"card": "a", "side": "right", "plugin": "notes", "params": {"path": path}});
    // The neighbour that holds the tab answers it.
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, pair());
    assert_eq!(
        twice(&shell, cx, "core.layout.open", params("b.md")),
        json!({"card": "b", "tab": "tab-bbbbbb"})
    );
    assert_eq!(shape(&layout(&shell, cx)), "row[a 0.5, b 0.5]");
    // A neighbour without the tab gets a new card between it and the card.
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, pair());
    let opened = twice(&shell, cx, "core.layout.open", params("x.md"));
    let after = layout(&shell, cx);
    assert_eq!(
        shape(&after),
        format!("row[a 0.3333, {} 0.3333, b 0.3333]", text(&opened, "card"))
    );
    assert_eq!(tabs(&after, "b"), ["tab-bbbbbb*"]);
    // A card on the side that does not span the two lines of the card is no neighbour.
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.5, card("a", &["tab-aaaaaa"])),
                    kid(
                        0.5,
                        cut(
                            "y",
                            vec![
                                kid(
                                    0.5,
                                    card_of(
                                        "b",
                                        vec![tab_with(
                                            "tab-bbbbbb",
                                            "notes",
                                            json!({"path": "b.md"}),
                                        )],
                                    ),
                                ),
                                kid(0.5, card("c", &["tab-cccccc"])),
                            ],
                        ),
                    ),
                ],
            ),
            "a",
            Some("a"),
        )),
    );
    let opened = twice(&shell, cx, "core.layout.open", params("b.md"));
    assert_ne!(opened["tab"], "tab-bbbbbb");
    assert_eq!(
        shape(&layout(&shell, cx)),
        format!(
            "row[a 0.3333, {} 0.3333, column[b 0.5, c 0.5] 0.3333]",
            text(&opened, "card")
        )
    );
}

// contract: layout.open.concurrent-applications-add-one-tab
#[test]
fn two_layout_opens_sent_before_either_answers_add_one_tab() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            card("main", &["tab-aaaaaa"]),
            "main",
            Some("main"),
        )),
    );
    let params = json!({"card": "main", "plugin": "notes", "params": {"path": "c.md"}});
    // Both requests arrive in one update of the window, before either answer is sent.
    let (first, second) = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            (
                shell.answer("core.layout.open", &params, cx),
                shell.answer("core.layout.open", &params, cx),
            )
        })
    });
    redraw(cx);
    assert_eq!(first, second);
    let added = text(&first.expect("the first open"), "tab");
    assert_eq!(
        tabs(&layout(&shell, cx), "main"),
        ["tab-aaaaaa".to_string(), format!("{added}*")]
    );
}

// contract: layout.open.refusal-changes-nothing
#[test]
fn a_refused_layout_open_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.44, card("main", &["tab-bbbbbb"])),
                    kid(0.12, card("thin", &["tab-aaaaaa"])),
                    kid(0.44, card("rest", &["tab-cccccc"])),
                ],
            ),
            "main",
            Some("main"),
        )),
    );
    let before = layout(&shell, cx);
    let refused = |shell: &Entity<Shell>, cx: &mut VisualTestContext, params: Value| {
        let refusal = answer(shell, cx, "core.layout.open", params.clone())
            .expect_err(&format!("the open {params} is refused"));
        assert_eq!(
            layout(shell, cx),
            before,
            "the refused open {params} changed the layout"
        );
        refusal
    };
    for (params, want) in [
        (
            json!({"card": "nowhere", "plugin": "notes"}),
            "card nowhere is not in the layout of window main",
        ),
        (
            json!({"card": "far", "plugin": "notes"}),
            "card far is in space s2, which is not active",
        ),
        (
            json!({"card": "main", "plugin": "missing"}),
            "unknown plugin missing",
        ),
        (
            json!({"card": "main", "plugin": "notes", "params": {"path": 7}}),
            "params do not match notes surface.params",
        ),
        (
            json!({"card": "main", "plugin": "plain", "params": {"path": "a"}}),
            "plugin plain declares no tab params",
        ),
        (
            json!({"card": "main", "plugin": "notes", "path": "a.md"}),
            "core.layout.open takes plugin or path, not both",
        ),
        (
            json!({"card": "main"}),
            "core.layout.open needs plugin or path",
        ),
        (
            json!({"card": "main", "path": "a.md", "params": {"path": "a.md"}}),
            "core.layout.open takes params only with plugin",
        ),
        (
            json!({"card": "main", "side": "middle", "plugin": "notes"}),
            "invalid params for core.layout.open",
        ),
        (
            json!({"card": "main", "neighbour": true, "plugin": "notes"}),
            "neighbour needs a side",
        ),
    ] {
        assert_eq!(refused(&shell, cx, params), want);
    }
    // The neighbour rest holds no tab with these params, so the open splits thin, whose half is below the minimum.
    let refusal = refused(
        &shell,
        cx,
        json!({"card": "thin", "side": "right", "plugin": "notes", "params": {"path": "x.md"}}),
    );
    assert!(
        refusal.starts_with("card thin cannot split toward right: ")
            && refusal.contains("below its minimum"),
        "the split of thin is refused with {refusal}"
    );
    // A card of a fullscreen arrangement does not change.
    answer(&shell, cx, "core.card.fullscreen", json!({"card": "main"}))
        .expect("the fullscreen of main");
    assert_eq!(
        refused(
            &shell,
            cx,
            json!({"card": "main", "plugin": "notes", "params": {"path": "f.md"}})
        ),
        "card main: the layout does not change while card main is fullscreen; restore the arrangement first"
    );
}

// contract: layout.current.resolves-at-each-application
#[test]
fn current_resolves_at_each_application() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            card("main", &["tab-aaaaaa"]),
            "main",
            Some("main"),
        )),
    );
    let params = json!({"card": "current", "side": "right", "plugin": "notes"});
    let first = answer(&shell, cx, "core.layout.open", params.clone()).expect("the first open");
    let second = answer(&shell, cx, "core.layout.open", params).expect("the second open");
    assert_ne!(first["card"], second["card"]);
    assert_eq!(
        shape(&layout(&shell, cx)),
        format!(
            "row[main 0.3333, {} 0.3333, {} 0.3333]",
            text(&first, "card"),
            text(&second, "card")
        )
    );
    assert_eq!(
        twice(&shell, cx, "core.layout.select", json!({"tab": "current"})),
        second
    );
}

// contract: layout.open.path-chooses-the-plugin
#[test]
fn a_layout_open_of_a_path_chooses_the_plugin_that_opens_its_extension() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            card_of("main", vec![tab_with("tab-aaaaaa", "plain", Value::Null)]),
            "main",
            Some("main"),
        )),
    );
    let first = twice(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "main", "path": "docs/caf\u{e9}.md"}),
    );
    let added = text(&first, "tab");
    let after = layout(&shell, cx);
    assert_eq!(first["card"], "main");
    assert_eq!(
        params_of(&after, "main", &added),
        json!({"path": "docs/caf\u{e9}.md"})
    );
    // A path in another form names the same file: a ./ before it, a . segment, an empty segment, and the decomposed letter.
    for path in [
        "./docs/caf\u{e9}.md",
        "docs/./caf\u{e9}.md",
        "docs//caf\u{e9}.md",
        "docs/cafe\u{301}.md",
    ] {
        assert_eq!(
            twice(
                &shell,
                cx,
                "core.layout.open",
                json!({"card": "main", "path": path})
            ),
            first,
            "{path}"
        );
        assert_eq!(layout(&shell, cx), after, "{path}");
    }
    for (path, refusal) in [
        ("x.zzz", "no plugin opens x.zzz"),
        (
            "../x.md",
            "path must be relative to the project root: ../x.md",
        ),
        ("/x.md", "path must be relative to the project root: /x.md"),
    ] {
        assert_eq!(
            answer(
                &shell,
                cx,
                "core.layout.open",
                json!({"card": "main", "path": path})
            ),
            Err(refusal.to_string())
        );
        assert_eq!(
            layout(&shell, cx),
            after,
            "the refused open of {path} changed the layout"
        );
    }
}

// contract: layout.move.into-a-card-once
#[test]
fn a_layout_move_into_a_card_moves_the_tab_once() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(
                        0.5,
                        card_of(
                            "a",
                            vec![
                                tab_with("tab-aaaaaa", "notes", Value::Null),
                                tab_with("tab-bbbbbb", "notes", json!({"path": "s.md"})),
                            ],
                        ),
                    ),
                    kid(0.5, card("b", &["tab-cccccc"])),
                ],
            ),
            "a",
            Some("a"),
        )),
    );
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.move",
            json!({"tab": "tab-bbbbbb", "card": "b"})
        ),
        json!({"card": "b", "tab": "tab-bbbbbb"})
    );
    let after = layout(&shell, cx);
    assert_eq!(tabs(&after, "b"), ["tab-cccccc", "tab-bbbbbb*"]);
    assert_eq!(tabs(&after, "a"), ["tab-aaaaaa*"]);
    assert_eq!(after["focusedId"], "b");
    assert_eq!(
        params_of(&after, "b", "tab-bbbbbb"),
        json!({"path": "s.md"})
    );
    // A tab that its card already holds is selected and moves nowhere.
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.move",
            json!({"tab": "tab-cccccc", "card": "b"})
        ),
        json!({"card": "b", "tab": "tab-cccccc"})
    );
    assert_eq!(
        tabs(&layout(&shell, cx), "b"),
        ["tab-cccccc*", "tab-bbbbbb"]
    );
    // The only tab of a card moves into another card, and its card closes.
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.move",
            json!({"tab": "tab-aaaaaa", "card": "b"})
        ),
        json!({"card": "b", "tab": "tab-aaaaaa"})
    );
    let after = layout(&shell, cx);
    assert_eq!(shape(&after), "b");
    assert_eq!(
        tabs(&after, "b"),
        ["tab-cccccc", "tab-bbbbbb", "tab-aaaaaa*"]
    );
}

// contract: layout.move.beside-a-card-once
#[test]
fn a_layout_move_with_a_side_moves_the_tab_once() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            card_of(
                "main",
                vec![
                    tab_with("tab-aaaaaa", "notes", Value::Null),
                    tab_with("tab-bbbbbb", "plain", Value::Null),
                ],
            ),
            "main",
            Some("main"),
        )),
    );
    let moved = twice(
        &shell,
        cx,
        "core.layout.move",
        json!({"tab": "tab-bbbbbb", "card": "main", "side": "right"}),
    );
    let born = text(&moved, "card");
    assert_eq!(moved["tab"], "tab-bbbbbb");
    assert_ne!(born, "main");
    let after = layout(&shell, cx);
    assert_eq!(shape(&after), format!("row[main 0.5, {born} 0.5]"));
    assert_eq!(after["focusedId"], born.as_str());
    assert_eq!(tabs(&after, &born), ["tab-bbbbbb*"]);
    // The only tab of a card moves the card: its identifier stays, and the card stands toward the side.
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.layout.move",
            json!({"tab": "tab-aaaaaa", "card": born, "side": "bottom"}),
        ),
        json!({"card": "main", "tab": "tab-aaaaaa"})
    );
    assert_eq!(
        shape(&layout(&shell, cx)),
        format!("column[{born} 0.5, main 0.5]")
    );
}

// contract: layout.move.refusal-changes-nothing
#[test]
fn a_refused_layout_move_changes_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(0.5, card("a", &["tab-aaaaaa"])),
                    kid(0.5, card("b", &["tab-bbbbbb"])),
                ],
            ),
            "a",
            Some("a"),
        )),
    );
    let before = layout(&shell, cx);
    for (params, refusal) in [
        (
            json!({"tab": "tab-zzzzzz", "card": "b"}),
            "tab tab-zzzzzz is not in the layout of window main",
        ),
        (
            json!({"tab": "tab-ffffff", "card": "b"}),
            "tab tab-ffffff is in space s2, which is not active",
        ),
        (
            json!({"tab": "tab-aaaaaa", "card": "nothing"}),
            "card nothing is not in the layout of window main",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.layout.move", params.clone()),
            Err(refusal.to_string())
        );
        assert_eq!(
            layout(&shell, cx),
            before,
            "the refused move {params} changed the layout"
        );
    }
    // The only tab of a toward a side of a names the vacated slot of a, which changes nothing.
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layout.move",
            json!({"tab": "tab-aaaaaa", "card": "a", "side": "right"})
        ),
        Ok(json!({"card": "a", "tab": "tab-aaaaaa"}))
    );
    assert_eq!(
        layout(&shell, cx),
        before,
        "the move of the only tab of a beside a changed the layout"
    );
}

/// The status `core.layout` reports the stored form of the layout of the shown space, and null while the window shows no plane
/// ([status and queries](../../../docs/spec/groups.md#status-and-queries)).
#[test]
fn the_layout_status_reports_the_stored_layout_of_the_shown_space() {
    let stored = layout_of(
        cut(
            "x",
            vec![
                kid(0.5, card("a", &["tab-aaaaa1"])),
                kid(0.5, card("b", &["tab-bbbbb1"])),
            ],
        ),
        "a",
        Some("a"),
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(stored.clone()));
    assert_eq!(status(&shell, cx, "core.layout"), stored);
    assert_eq!(
        answer(&shell, cx, "core.home.show", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(status(&shell, cx, "core.layout"), Value::Null);
}

/// `core.layout.balance` gives every child of every cut an equal share and keeps the arrangement, a second balance changes nothing,
/// and a balance while a card is fullscreen is refused and changes nothing
/// ([card commands on a group card](../../../docs/spec/groups.md#card-commands-on-a-group-card)).
#[test]
fn a_layout_balance_gives_every_card_an_equal_share() {
    let stored = layout_of(
        cut(
            "x",
            vec![
                kid(0.7, card("a", &["tab-aaaaa1"])),
                kid(
                    0.3,
                    cut(
                        "y",
                        vec![
                            kid(0.8, card("b", &["tab-bbbbb1"])),
                            kid(0.2, card("c", &["tab-ccccc1"])),
                        ],
                    ),
                ),
            ],
        ),
        "a",
        Some("a"),
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(stored));
    assert_eq!(
        twice(&shell, cx, "core.layout.balance", json!({})),
        Value::Null
    );
    assert_eq!(
        shape(&layout(&shell, cx)),
        "row[a 0.5, column[b 0.5, c 0.5] 0.5]"
    );
    assert_eq!(
        answer(&shell, cx, "core.card.fullscreen", json!({"card": "a"})),
        Ok(Value::Null)
    );
    let before = layout(&shell, cx);
    assert_eq!(
        answer(&shell, cx, "core.layout.balance", json!({})),
        Err(
            "the layout does not change while card a is fullscreen; restore the arrangement first"
                .to_string()
        )
    );
    assert_eq!(layout(&shell, cx), before);
}

/// question is the open question of `core.picker`: its title and the keys and names of its items.
fn question(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let picker = status(shell, cx, "core.picker");
    json!({
        "open": picker["open"],
        "title": picker["title"],
        "items": picker["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| json!([item["key"], item["name"]]))
            .collect::<Vec<Value>>(),
    })
}

/// modified returns the `modified` that `core.grid` reports for the tab id of the card card.
fn modified(shell: &Entity<Shell>, cx: &mut VisualTestContext, card: &str, id: &str) -> Value {
    let grid = status(shell, cx, "core.grid");
    let card = grid["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["id"] == card)
        .unwrap_or_else(|| panic!("core.grid reports no card {card}"))
        .clone();
    card["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|tab| tab["tab"] == id)
        .unwrap_or_else(|| panic!("core.grid reports no tab {id}"))["modified"]
        .clone()
}

// contract: layout.close.unsaved-tab-answers-at-once
#[test]
fn a_layout_close_of_a_modified_tab_asks_and_answers_not_closed_at_once() {
    let mut app = TestAppContext::single();
    let mut model = model(layout_of(
        card("main", &["tab-aaaaaa", "tab-bbbbbb"]),
        "main",
        Some("main"),
    ));
    model.set_modified("tab-bbbbbb", true);
    let (shell, cx) = open(&mut app, model);
    assert_eq!(modified(&shell, cx, "main", "tab-bbbbbb"), json!(true));
    assert_eq!(modified(&shell, cx, "main", "tab-aaaaaa"), json!(false));
    let asked = json!({
        "open": true,
        "title": "tab tab-bbbbbb 탭에 저장하지 않은 변경이 있습니다",
        "items": [["discard", "저장하지 않고 닫기"], ["keep", "닫지 않기"]],
    });
    let close = json!({"tab": "tab-bbbbbb"});
    assert_eq!(
        answer(&shell, cx, "core.layout.close", close.clone()),
        Ok(json!({"closed": false}))
    );
    assert_eq!(question(&shell, cx), asked);
    assert_eq!(
        tabs(&layout(&shell, cx), "main"),
        ["tab-aaaaaa*", "tab-bbbbbb"]
    );
    // A second application while the question is open answers at once and shows the same one question.
    assert_eq!(
        answer(&shell, cx, "core.layout.close", close.clone()),
        Ok(json!({"closed": false}))
    );
    assert_eq!(question(&shell, cx), asked);
    // Do not close keeps the tab with its changes.
    assert_eq!(
        answer(&shell, cx, "core.picker.pick", json!({"index": 1})),
        Ok(Value::Null)
    );
    assert_eq!(question(&shell, cx)["open"], false);
    assert_eq!(
        tabs(&layout(&shell, cx), "main"),
        ["tab-aaaaaa*", "tab-bbbbbb"]
    );
    assert_eq!(modified(&shell, cx, "main", "tab-bbbbbb"), json!(true));
    // Close without saving closes the tab and discards its changes.
    assert_eq!(
        answer(&shell, cx, "core.tab.close", close.clone()),
        Ok(json!({"closed": false}))
    );
    assert_eq!(question(&shell, cx), asked);
    answer(&shell, cx, "core.picker.pick", json!({"index": 0}))
        .expect("the pick of 저장하지 않고 닫기");
    assert_eq!(question(&shell, cx)["open"], false);
    assert_eq!(tabs(&layout(&shell, cx), "main"), ["tab-aaaaaa*"]);
    assert_eq!(
        answer(&shell, cx, "core.layout.close", close),
        Ok(json!({"closed": true}))
    );
}

/// `core.file.open {path, card}` opens the file in the plugin whose `surface.opens` declares its extension: it activates the tab of
/// that plugin with the same path in any card of the space and otherwise adds a tab with `{path}` to card, or to the focused card
/// without card, and refuses a file that no plugin opens and a path outside the project root
/// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)). The view-wire cases `layout-probe-fixture-open-tab` and
/// `layout-probe-fixture-open-section` answer `{tab}` for the open and `no plugin opens notes/b.unknown` for an unknown extension.
#[test]
fn a_file_open_activates_the_tab_of_the_file_in_the_space_or_adds_one() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        model(layout_of(
            cut(
                "x",
                vec![
                    kid(
                        0.5,
                        card_of("main", vec![tab_with("tab-aaaaaa", "plain", Value::Null)]),
                    ),
                    kid(
                        0.5,
                        card_of(
                            "other",
                            vec![
                                tab_with("tab-bbbbbb", "plain", Value::Null),
                                tab_with("tab-cccccc", "notes", json!({"path": "notes/b.md"})),
                            ],
                        ),
                    ),
                ],
            ),
            "main",
            Some("main"),
        )),
    );
    // The tab of the file in another card of the space becomes active and its card focused.
    assert_eq!(
        twice(
            &shell,
            cx,
            "core.file.open",
            json!({"path": "./notes//b.md"})
        ),
        json!({"card": "other", "tab": "tab-cccccc"})
    );
    let after = layout(&shell, cx);
    assert_eq!(tabs(&after, "other"), ["tab-bbbbbb", "tab-cccccc*"]);
    assert_eq!(after["focusedId"], "other");
    // A file without a tab joins the focused card, or the card that the command names.
    let focused = twice(&shell, cx, "core.file.open", json!({"path": "a.md"}));
    assert_eq!(focused["card"], "other");
    assert_eq!(
        params_of(&layout(&shell, cx), "other", &text(&focused, "tab")),
        json!({"path": "a.md"})
    );
    let named = twice(
        &shell,
        cx,
        "core.file.open",
        json!({"path": "c.md", "card": "main"}),
    );
    assert_eq!(named["card"], "main");
    let after = layout(&shell, cx);
    assert_eq!(
        tabs(&after, "main"),
        [
            "tab-aaaaaa".to_string(),
            format!("{}*", text(&named, "tab"))
        ]
    );
    for (path, refusal) in [
        ("notes/b.unknown", "no plugin opens notes/b.unknown"),
        ("README", "no plugin opens README"),
        (
            "../x.md",
            "path must be relative to the project root: ../x.md",
        ),
        ("/x.md", "path must be relative to the project root: /x.md"),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.file.open", json!({"path": path})),
            Err(refusal.to_string())
        );
        assert_eq!(layout(&shell, cx), after, "the refused open of {path}");
    }
}

/// A window that shows no project refuses `core.file.open` with `this window shows no project`
/// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
#[test]
fn a_file_open_needs_a_shown_project() {
    let mut app = TestAppContext::single();
    let mut shown = model(layout_of(
        card("main", &["tab-aaaaaa"]),
        "main",
        Some("main"),
    ));
    shown.shown = None;
    let (shell, cx) = open(&mut app, shown);
    assert_eq!(
        answer(&shell, cx, "core.file.open", json!({"path": "a.md"})),
        Err("this window shows no project".to_string())
    );
}

/// The view call `tab.params` of the view of a tab replaces the params of its tab: core.grid and the stored layout hold them,
/// core.layout.open with them selects the tab, and null removes them; params that do not match `surface.params`, a member that it
/// does not name, a value other than `{params}` and a tab outside the layout of the window are refused with the texts of
/// [tab parameters](../../../docs/spec/plugins.md#pluginjson), and a tab whose id holds a `/` is a tab all the same; card_sidebars_test
/// refuses a section. The page and mygo run the same case.
// contract: tab-params.replaces-the-params-of-the-tab
#[test]
fn the_view_of_a_tab_replaces_the_params_of_its_tab() {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let replies: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
    let calls: Calls = Arc::new({
        let replies = replies.clone();
        move |name, argument| match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "viewReply" => {
                replies.lock().expect("the replies").push(argument.clone());
                Ok(Value::Null)
            }
            _ => Ok(Value::Null),
        }
    });
    let model = model(layout_of(
        card_of(
            "main",
            vec![
                tab_with("tab-aaaaa1", "notes", json!({"path": "a.md"})),
                tab_with("tab-aaaaa2", "plain", Value::Null),
                tab_with("tab/aaaa3", "notes", json!({"path": "c.md"})),
            ],
        ),
        "main",
        Some("main"),
    ));
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    let call = |cx: &mut VisualTestContext, surface: &str, params: Value| -> Value {
        let plugin = if surface == "tab-aaaaa2" {
            "plain"
        } else {
            "notes"
        };
        let payload = json!({"surface": surface, "plugin": plugin, "generation": 1, "id": 5, "command": "tab.params", "params": params});
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&payload, cx)));
        redraw(cx);
        replies
            .lock()
            .expect("the replies")
            .last()
            .cloned()
            .unwrap_or_else(|| panic!("tab.params {params} of {surface} has no reply"))
    };
    let refused = |cx: &mut VisualTestContext, surface: &str, params: Value, text: &str| {
        let reply = call(cx, surface, params.clone());
        assert_eq!(
            reply["error"]["message"],
            json!(text),
            "tab.params {params} of {surface} answered {reply}"
        );
    };
    let reply = call(cx, "tab-aaaaa1", json!({"params": {"path": "b.md"}}));
    assert_eq!(reply["result"], Value::Null, "{reply}");
    assert!(reply.get("error").is_none(), "{reply}");
    let grid = status(&shell, cx, "core.grid");
    let shown = grid["cards"][0]["tabs"].clone();
    assert_eq!(
        (&shown[0]["tab"], &shown[0]["params"]),
        (&json!("tab-aaaaa1"), &json!({"path": "b.md"})),
        "core.grid: {grid}"
    );
    assert_eq!(
        params_of(&layout(&shell, cx), "main", "tab-aaaaa1"),
        json!({"path": "b.md"})
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layout.open",
            json!({"card": "main", "plugin": "notes", "params": {"path": "b.md"}}),
        ),
        Ok(json!({"card": "main", "tab": "tab-aaaaa1"}))
    );
    assert_eq!(
        tabs(&layout(&shell, cx), "main").len(),
        3,
        "the open of the replaced params added a tab"
    );
    // The kind of a surface comes from what the window holds, not from the form of its id: a tab whose id holds a `/` is a tab.
    let reply = call(cx, "tab/aaaa3", json!({"params": {"path": "d.md"}}));
    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(
        params_of(&layout(&shell, cx), "main", "tab/aaaa3"),
        json!({"path": "d.md"})
    );
    refused(
        cx,
        "tab-aaaaa1",
        json!({"params": {"path": 5}}),
        "params do not match notes surface.params",
    );
    refused(
        cx,
        "tab-aaaaa1",
        json!({"params": {"other": "x"}}),
        "params do not match notes surface.params: unknown parameter other",
    );
    refused(
        cx,
        "tab-aaaaa1",
        json!({"tab": "x"}),
        "view call tab.params takes only params",
    );
    refused(
        cx,
        "tab-aaaaa2",
        json!({"params": {"path": "x"}}),
        "plugin plain declares no tab params",
    );
    refused(
        cx,
        "tab-zzzzz9",
        json!({"params": null}),
        "tab tab-zzzzz9 is not in the layout of window main",
    );
    assert_eq!(
        params_of(&layout(&shell, cx), "main", "tab-aaaaa1"),
        json!({"path": "b.md"}),
        "a refused call changed the params"
    );
    let reply = call(cx, "tab-aaaaa1", json!({"params": null}));
    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(
        params_of(&layout(&shell, cx), "main", "tab-aaaaa1"),
        Value::Null,
        "null removes the params"
    );
}
