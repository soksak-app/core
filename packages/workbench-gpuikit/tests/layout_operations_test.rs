//! The layout operations `core.layout.select` and `core.layout.close` run on the shown space of the window, as
//! [acting on a layout](../../../docs/spec/cli.md#acting-on-a-layout) states them: `current` resolves at each application, each
//! operation applied twice answers the same and leaves the same layout, and a target outside the shown space fails with the place
//! where it is. The page and the workbench of the mygo host run the same cases
//! ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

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

/// manifests are the plugins of the window: notes takes the tab params path and line, and plain takes none.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {
            "params": {"type": "object", "properties": {"path": {"type": "string"}, "line": {"type": "number"}}},
        }}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {}}),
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
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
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
