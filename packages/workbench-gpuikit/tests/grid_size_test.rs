//! `core.grid.size {card, axis, size}`, which sets the width or the height of a card in points and redraws: the stored layout keeps the
//! size of the card, and an id that the grid does not hold and a size that is no number from zero are refused with
//! `cannot size <card> on <axis>`, as page and mygo refuse them.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// card returns the stored content card id with the tab tab of notes.
fn card(id: &str, tab: &str) -> Value {
    json!({"card": id, "data": {"activeId": tab, "tabs": [
        {"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "origin": {"directory": null}},
    ]}})
}

/// model returns the window main that shows the project p, whose active space holds the cards a and b side by side.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = [json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let layout = json!({
        "state": {"root": {"cut": "x", "kids": [
            {"share": 0.5, "node": card("a", "a1")},
            {"share": 0.5, "node": card("b", "b1")},
        ]}},
        "leader": "a", "lastCard": 2, "focusedId": "a",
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
    model
}

/// open opens a window of 1200 by 800 whose shell shows model and draws its frames.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
        "projectOpen" => Ok(json!({"local": true, "staged": false})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx)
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

/// answer runs command with params from the core caller, draws the frames that follow it and returns its answer.
fn answer(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    settle(cx);
    answered
}

/// stored returns the stored node of the card id of the shown space.
fn stored(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    let root = cx.update(|_, cx| {
        shell.read(cx).model().projects[0].record["spaces"][0]["layout"]["state"]["root"].clone()
    });
    root["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|kid| kid["node"].clone())
        .find(|node| node["card"] == id)
        .unwrap_or(Value::Null)
}

/// `core.grid.size` stores the width of a card on x and its height on y, and refuses a card that the grid does not hold and a negative
/// size with `cannot size <card> on <axis>` without a change.
#[test]
fn the_size_command_stores_the_size_of_a_card_on_its_axis() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app);
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.grid.size",
            json!({"card": "a", "axis": "x", "size": 300})
        ),
        Ok(Value::Null)
    );
    assert_eq!(stored(&shell, cx, "a")["width"].as_f64(), Some(300.));
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.grid.size",
            json!({"card": "b", "axis": "y", "size": 240})
        ),
        Ok(Value::Null)
    );
    assert_eq!(stored(&shell, cx, "b")["height"].as_f64(), Some(240.));
    let before = (stored(&shell, cx, "a"), stored(&shell, cx, "b"));
    for (params, refusal) in [
        (
            json!({"card": "z", "axis": "x", "size": 100}),
            "cannot size z on x",
        ),
        (
            json!({"card": "a", "axis": "x", "size": -1}),
            "cannot size a on x",
        ),
    ] {
        assert_eq!(
            answer(&shell, cx, "core.grid.size", params.clone()),
            Err(refusal.to_string()),
            "{params}"
        );
    }
    assert_eq!(
        (stored(&shell, cx, "a"), stored(&shell, cx, "b")),
        before,
        "a refusal changes no card"
    );
}
