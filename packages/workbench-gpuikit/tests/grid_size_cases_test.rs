//! The shared cases of `core.grid.size` (`docs/spec/cases/grid-size.json`, [card tools](../../../docs/spec/example-model.md#card-tools)):
//! the named card takes its size on the axis, the other cards of its row or column keep theirs, a card below two cards side by side
//! takes it as any card, and an unknown card and a size below zero fail and change nothing. The page and the workbenches of the mygo
//! and gpuikit hosts run the same cases.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// cases returns the shared cases of `core.grid.size`.
fn cases() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/grid-size.json"
    ))
    .expect("the shared cases of core.grid.size");
    serde_json::from_str(&text).expect("the cases are JSON")
}

/// stored returns the node of the case tree as the stored tree of the fixture: each card holds one tab of the plugin plain, whose id
/// repeats the card id, and each cut holds its kids.
fn stored(node: &Value) -> Value {
    if let Some(kids) = node["kids"].as_array() {
        let kids: Vec<Value> = kids
            .iter()
            .map(|kid| json!({"share": kid["share"], "node": stored(&kid["node"])}))
            .collect();
        return json!({"cut": node["cut"], "kids": kids});
    }
    let id = node["card"].as_str().expect("a card of the case tree");
    let tab = format!("tab-{}", id.repeat(6));
    json!({"card": id, "data": {"activeId": tab, "tabs": [{"id": tab, "plugin": "plain", "title": tab}]}})
}

/// model returns the model of the window main that shows the project p, whose active space s1 holds root.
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
                "state": {"root": root}, "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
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

/// sizes returns the width and the height of each card of the stored layout of the space s1, null for a size that the card does not
/// store, as numbers of the JSON of the case.
fn sizes(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let root = cx.update(|_, cx| {
        shell.read(cx).model().projects[0].record["spaces"][0]["layout"]["state"]["root"].clone()
    });
    let number = |value: &Value| value.as_f64().map_or(Value::Null, |size| json!(size));
    let mut sizes = Map::new();
    let mut nodes = vec![root];
    while let Some(node) = nodes.pop() {
        match node["kids"].as_array() {
            Some(kids) => nodes.extend(kids.iter().map(|kid| kid["node"].clone())),
            None => {
                let card = node["card"].as_str().expect("a stored card").to_string();
                sizes.insert(
                    card,
                    json!({"width": number(&node["width"]), "height": number(&node["height"])}),
                );
            }
        }
    }
    Value::Object(sizes)
}

/// want returns the sizes of a step of the case with each size as a number of the JSON of the window.
fn want(sizes: &Value) -> Value {
    let number = |value: &Value| value.as_f64().map_or(Value::Null, |size| json!(size));
    let cards = sizes.as_object().expect("the sizes of a step");
    Value::Object(
        cards
            .iter()
            .map(|(card, size)| {
                (
                    card.clone(),
                    json!({"width": number(&size["width"]), "height": number(&size["height"])}),
                )
            })
            .collect(),
    )
}

// contract: grid.size.sizes-the-card-itself
#[test]
fn each_shared_grid_size_step_sizes_the_card_itself() {
    let cases = cases();
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(stored(&cases["root"])));
    for step in cases["steps"].as_array().expect("the steps") {
        let params = step["params"].clone();
        let answered = cx.update(|_, cx| {
            shell.update(cx, |shell, cx| shell.answer("core.grid.size", &params, cx))
        });
        redraw(cx);
        match step["error"].as_str() {
            None => assert_eq!(answered, Ok(Value::Null), "{}", step["name"]),
            Some(error) => assert_eq!(answered, Err(error.to_string()), "{}", step["name"]),
        }
        assert_eq!(sizes(&shell, cx), want(&step["sizes"]), "{}", step["name"]);
    }
}
