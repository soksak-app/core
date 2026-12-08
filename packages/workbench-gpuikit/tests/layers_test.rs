//! The layers of a window run as [layers](../../../docs/spec/plugins.md#layers) states them: `core.layer.place` turns a tab of a
//! content card of the shown space into a shown layer whose home is the card it left and on a layer changes only its frame,
//! `core.layer.show|hide|off` show, hide and end a layer, `core.layers` lists the layers of the shown space, and the layout write
//! keeps the tab of a layer as the last tab of its home card.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// manifests are the plugins of the window: board declares the presentation layer, and plain declares none.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "board", "name": "Board", "mark": "B", "icon": r#"<path d="M2 2h12"/>"#, "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "presentations": ["tab", "layer"],
        }}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ]
}

/// tab returns the stored tab id of plugin with the title id and the origin `{directory: null}`.
fn tab(id: &str, plugin: &str) -> Value {
    json!({"id": id, "plugin": plugin, "title": id, "role": null, "origin": {"directory": null}})
}

/// model returns the model of the window main that shows the project p, whose active space s1 holds the card a with the tabs a1
/// of board, active, and a2 of plain, and the card b with the tab b1 of board, a focused.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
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
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"cut": "x", "kids": [
                    {"share": 0.5, "node": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1", "board"), tab("a2", "plain")]}}},
                    {"share": 0.5, "node": {"card": "b", "data": {"activeId": "b1", "tabs": [tab("b1", "board")]}}},
                ]}},
                "leader": "a", "lastCard": 2, "focusedId": "a",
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
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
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

/// layers reads the status `core.layers` of the window.
fn layers(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.layers"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.layers: {refusal:?}"))
}

/// card returns the data of the card id of the layout of the space s1 of the window and of its layout write.
fn card(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> (Value, Value) {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let find = |layout: &Value| {
            layout["state"]["root"]["kids"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|kid| &kid["node"])
                .find(|node| node["card"] == id)
                .map(|node| node["data"].clone())
                .unwrap_or_else(|| panic!("no card {id}"))
        };
        let written = model.layout_write().expect("a layout write");
        (
            find(&model.projects[0].record["spaces"][0]["layout"]),
            find(&written["patch"]["spaces"][0]["layout"]),
        )
    })
}

/// ids returns the ids of the tabs of the card data data.
fn ids(data: &Value) -> Vec<&str> {
    data["tabs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tab| tab["id"].as_str())
        .collect()
}

/// DEFAULT is the frame of a layer placed without frame.
fn default_frame() -> Value {
    json!({"x": 80., "y": 80., "width": 640., "height": 420.})
}

#[gpui_kit::test]
fn a_place_turns_a_tab_into_a_shown_layer_whose_home_is_its_card(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    assert_eq!(layers(&shell, cx), json!([]), "no layer before a place");
    let placed = answer(&shell, cx, "core.layer.place", json!({"tab": "a1"}));
    assert_eq!(
        placed,
        Ok(json!({"tab": "a1", "frame": default_frame()})),
        "a place without frame answers the default frame"
    );
    assert_eq!(
        layers(&shell, cx),
        json!([{"tab": "a1", "plugin": "board", "title": null, "frame": default_frame(),
            "shown": true, "home": "a", "activity": null, "note": null}]),
        "core.layers lists the layer with its home"
    );
    let (shown, stored) = card(&shell, cx, "a");
    assert_eq!(ids(&shown), vec!["a2"], "the tab left its card");
    assert_eq!(
        shown["activeId"], "a2",
        "the card selects the tab that a close selects"
    );
    assert_eq!(
        ids(&stored),
        vec!["a2", "a1"],
        "the layout write holds the tab of the layer as the last tab of its home card"
    );
    assert_eq!(
        stored["activeId"], "a2",
        "the stored tab of a layer is not selected while its card has another tab"
    );
}

#[gpui_kit::test]
fn the_only_tab_of_a_card_leaves_an_empty_card_and_is_stored_selected(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    let frame = json!({"x": 10., "y": 20., "width": 300., "height": 200.});
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layer.place",
            json!({"tab": "b1", "frame": frame})
        ),
        Ok(json!({"tab": "b1", "frame": frame})),
        "a place at frame answers it"
    );
    let (shown, stored) = card(&shell, cx, "b");
    assert_eq!(
        (ids(&shown), shown["activeId"].clone()),
        (vec![], Value::Null),
        "the card that its only tab left is an empty card"
    );
    assert_eq!(
        (ids(&stored), stored["activeId"].clone()),
        (vec!["b1"], json!("b1")),
        "the stored layout selects the tab of the layer in a card without another tab"
    );
}

#[gpui_kit::test]
fn a_place_on_a_layer_changes_only_its_frame(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    answer(&shell, cx, "core.layer.hide", json!({"tab": "a1"})).expect("the hide");
    let frame = json!({"x": 300., "y": 150., "width": 500., "height": 400.});
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layer.place",
            json!({"tab": "a1", "frame": frame})
        ),
        Ok(json!({"tab": "a1", "frame": frame}))
    );
    assert_eq!(
        layers(&shell, cx),
        json!([{"tab": "a1", "plugin": "board", "title": null, "frame": frame,
            "shown": false, "home": "a", "activity": null, "note": null}]),
        "the place kept the home and the hidden layer"
    );
    assert_eq!(
        answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})),
        Ok(json!({"tab": "a1", "frame": frame})),
        "a place without frame on a layer changes nothing"
    );
}

#[gpui_kit::test]
fn show_and_hide_flip_the_shown_layer(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    assert_eq!(
        answer(&shell, cx, "core.layer.hide", json!({"tab": "a1"})),
        Ok(json!({"tab": "a1", "shown": false}))
    );
    assert_eq!(layers(&shell, cx)[0]["shown"], false, "the layer is hidden");
    assert_eq!(
        answer(&shell, cx, "core.layer.show", json!({"tab": "a1"})),
        Ok(json!({"tab": "a1", "shown": true}))
    );
    assert_eq!(layers(&shell, cx)[0]["shown"], true, "the layer is shown");
}

#[gpui_kit::test]
fn off_ends_the_layer_and_its_tab(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    assert_eq!(
        answer(&shell, cx, "core.layer.off", json!({"tab": "a1"})),
        Ok(json!({"closed": true}))
    );
    assert_eq!(layers(&shell, cx), json!([]), "the layer ended");
    let (shown, stored) = card(&shell, cx, "a");
    assert_eq!(ids(&shown), vec!["a2"]);
    assert_eq!(ids(&stored), vec!["a2"], "the tab of the layer ended");
}

#[gpui_kit::test]
fn a_place_refuses_a_plugin_without_layer_and_a_small_frame(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    assert_eq!(
        answer(&shell, cx, "core.layer.place", json!({"tab": "a2"})),
        Err("plugin plain does not declare the presentation layer".to_string())
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layer.place",
            json!({"tab": "a1", "frame": {"x": 0., "y": 0., "width": 199., "height": 300.}})
        ),
        Err("frame needs finite x and y and a size of at least 200 by 120".to_string())
    );
    assert_eq!(
        layers(&shell, cx),
        json!([]),
        "a refused place makes no layer"
    );
    let (shown, _) = card(&shell, cx, "a");
    assert_eq!(
        ids(&shown),
        vec!["a1", "a2"],
        "a refused place moves no tab"
    );
}

#[gpui_kit::test]
fn show_hide_and_off_refuse_a_tab_that_is_no_layer(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    for command in ["core.layer.show", "core.layer.hide", "core.layer.off"] {
        assert_eq!(
            answer(&shell, cx, command, json!({"tab": "a2"})),
            Err("tab a2 is no layer of window main".to_string()),
            "{command} refuses a tab of a card"
        );
    }
}

#[gpui_kit::test]
fn a_place_with_shown_false_makes_a_closed_layer(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layer.place",
            json!({"tab": "a1", "shown": false})
        ),
        Ok(json!({"tab": "a1", "frame": default_frame()}))
    );
    assert_eq!(
        layers(&shell, cx)[0]["shown"],
        false,
        "the layer is made closed"
    );
    answer(
        &shell,
        cx,
        "core.layer.place",
        json!({"tab": "a1", "shown": true}),
    )
    .expect("the place");
    assert_eq!(
        layers(&shell, cx)[0]["shown"],
        true,
        "on a layer, shown changes with the frame"
    );
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layer.place",
            json!({"tab": "a1", "shown": "yes"})
        ),
        Err("invalid params for core.layer.place".to_string()),
        "the declared params refuse a shown that is no boolean, as in every workbench"
    );
}

/// The title of a layer is the title that its view reported with the view call `tab.title`, and null before one or after
/// `tab.title(null)` ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[gpui_kit::test]
fn the_title_of_a_layer_is_the_title_that_its_view_reported(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    let report = |shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64, title: Value| {
        let call = json!({"surface": "a1", "plugin": "board", "generation": 2, "id": id, "command": "tab.title", "params": title});
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
        redraw(cx);
    };
    report(&shell, cx, 1, json!("계약 검토"));
    assert_eq!(
        layers(&shell, cx)[0]["title"],
        "계약 검토",
        "the reported title"
    );
    report(&shell, cx, 2, Value::Null);
    assert_eq!(
        layers(&shell, cx)[0]["title"],
        Value::Null,
        "a title removed by null"
    );
}

#[gpui_kit::test]
fn a_move_takes_the_tab_of_a_layer_into_a_card_and_a_repeat_changes_nothing(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    for _ in 0..2 {
        assert_eq!(
            answer(
                &shell,
                cx,
                "core.layout.move",
                json!({"tab": "a1", "card": "b"})
            ),
            Ok(json!({"card": "b", "tab": "a1"})),
            "the move answers the card that holds the tab"
        );
    }
    assert_eq!(layers(&shell, cx), json!([]), "the move ended the layer");
    let (shown, stored) = card(&shell, cx, "b");
    assert_eq!(
        ids(&shown),
        vec!["b1", "a1"],
        "the tab joined b as its last tab"
    );
    assert_eq!(shown["activeId"], "a1", "the moved tab is selected");
    assert_eq!(
        ids(&stored),
        vec!["b1", "a1"],
        "the layout write holds it once"
    );
    let (home, _) = card(&shell, cx, "a");
    assert_eq!(
        ids(&home),
        vec!["a2"],
        "the home card does not take the tab back"
    );
}

#[gpui_kit::test]
fn a_move_with_a_side_splits_the_card_for_the_tab_of_a_layer(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    let params = json!({"tab": "a1", "card": "b", "side": "bottom"});
    let moved = answer(&shell, cx, "core.layout.move", params.clone()).expect("the move");
    assert_eq!(moved["tab"], "a1");
    assert!(
        moved["card"].is_string() && moved["card"] != "b",
        "the tab is in a new card: {moved}"
    );
    assert_eq!(
        answer(&shell, cx, "core.layout.move", params),
        Ok(moved),
        "a repeat answers the same card"
    );
    assert_eq!(layers(&shell, cx), json!([]), "the move ended the layer");
}

#[gpui_kit::test]
fn a_refused_move_keeps_the_layer(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.layout.move",
            json!({"tab": "a1", "card": "c9"})
        ),
        Err("card c9 is not in the layout of window main".to_string())
    );
    assert_eq!(layers(&shell, cx).as_array().map(Vec::len), Some(1));
}

#[gpui_kit::test]
fn a_move_with_a_side_splits_the_empty_home_of_a_layer(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layout.close", json!({"tab": "a2"})).expect("the close");
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    let params = json!({"tab": "a1", "card": "a", "side": "bottom"});
    let moved = answer(&shell, cx, "core.layout.move", params.clone()).expect("the move");
    assert_eq!(moved["tab"], "a1");
    assert!(
        moved["card"].is_string() && moved["card"] != "a",
        "the tab is in a new card beside the empty home: {moved}"
    );
    assert_eq!(
        answer(&shell, cx, "core.layout.move", params),
        Ok(moved),
        "a repeat answers the same card"
    );
    assert_eq!(layers(&shell, cx), json!([]), "the move ended the layer");
}

/// drag_status reads the status `core.drag` of the window.
fn drag_status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.drag"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.drag: {refusal:?}"))
}

/// drag runs `core.layer.drag` of the tab a1 at the window point x, y with phase.
fn drag(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    x: f64,
    y: f64,
    phase: &str,
) -> Result<Value, String> {
    answer(
        shell,
        cx,
        "core.layer.drag",
        json!({"tab": "a1", "x": x, "y": y, "phase": phase}),
    )
}

#[gpui_kit::test]
fn a_drag_of_the_chip_of_a_layer_drops_the_tab_into_the_card_under_the_point(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    assert_eq!(
        drag(&shell, cx, 1000., 600., "start"),
        Ok(json!({"tab": "a1", "card": "b"}))
    );
    let started = drag_status(&shell, cx);
    assert_eq!(
        (
            &started["tab"],
            &started["card"],
            &started["moved"],
            &started["target"],
            &started["layer"]
        ),
        (
            &json!("a1"),
            &json!(""),
            &json!(false),
            &json!({"card": "b", "zone": "centre"}),
            &json!(true)
        ),
        "core.drag reports the drag of the layer: {started}"
    );
    assert!(started["preview"].is_object(), "the target has a preview");
    assert_eq!(
        drag(&shell, cx, 300., 300., "move"),
        Ok(json!({"tab": "a1", "card": null})),
        "a point over the shown layer names no card"
    );
    assert_eq!(drag_status(&shell, cx)["target"], Value::Null);
    assert_eq!(
        drag(&shell, cx, 1000., 600., "drop"),
        Ok(json!({"tab": "a1", "card": "b"}))
    );
    assert_eq!(
        drag_status(&shell, cx),
        Value::Null,
        "the drop ends the drag"
    );
    assert_eq!(layers(&shell, cx), json!([]), "the drop ended the layer");
    let (shown, _) = card(&shell, cx, "b");
    assert_eq!(ids(&shown), vec!["b1", "a1"]);
}

#[gpui_kit::test]
fn a_drag_of_the_chip_of_a_layer_keeps_the_layer_and_refuses_a_tab_that_is_not_dragged(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open(app);
    assert_eq!(
        drag(&shell, cx, 1000., 600., "start"),
        Err("tab a1 is no layer of window main".to_string())
    );
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    for phase in ["move", "drop", "cancel"] {
        assert_eq!(
            drag(&shell, cx, 1000., 600., phase),
            Err("tab a1 is not dragged".to_string()),
            "a {phase} without a start"
        );
    }
    drag(&shell, cx, 1000., 600., "start").expect("the start");
    assert_eq!(
        drag(&shell, cx, 300., 300., "drop"),
        Ok(json!({"tab": "a1", "card": null})),
        "a drop over the layer keeps it"
    );
    drag(&shell, cx, 1000., 600., "start").expect("the start");
    assert_eq!(
        drag(&shell, cx, 1000., 600., "cancel"),
        Ok(json!({"tab": "a1", "card": null}))
    );
    assert_eq!(drag_status(&shell, cx), Value::Null);
    assert_eq!(layers(&shell, cx).as_array().map(Vec::len), Some(1));
    drag(&shell, cx, 1000., 600., "start").expect("the start");
    answer(&shell, cx, "core.layer.off", json!({"tab": "a1"})).expect("the off");
    assert_eq!(
        drag_status(&shell, cx),
        Value::Null,
        "the end of the layer ends its drag"
    );
}

/// raises returns the raise of each layer of the window, in the order of the places.
fn raises(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, u64)> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .layers
            .iter()
            .map(|layer| (layer.id().to_string(), layer.raise))
            .collect()
    })
}

/// press presses the surface id as the event `surface-pressed` of the host does, and draws the next frame.
fn press(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.press_surface(id, cx)));
    redraw(cx);
}

// A press on a shown layer below another shown layer gives it the next raise of the window, a press on the top layer or with no shown
// layer above raises nothing, and core.layers keeps the order of the places (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
#[gpui_kit::test]
fn a_press_on_a_layer_below_another_gives_it_the_next_raise(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    for tab in ["a1", "b1"] {
        answer(&shell, cx, "core.layer.place", json!({"tab": tab}))
            .unwrap_or_else(|refusal| panic!("the place of {tab}: {refusal}"));
    }
    let pair = |a: u64, b: u64| vec![("a1".to_string(), a), ("b1".to_string(), b)];
    assert_eq!(
        raises(&shell, cx),
        pair(0, 0),
        "a layer that was never raised has the raise 0"
    );
    press(&shell, cx, "b1");
    assert_eq!(
        raises(&shell, cx),
        pair(0, 0),
        "a press on the top layer raises nothing"
    );
    press(&shell, cx, "a1");
    let first = raises(&shell, cx)[0].1;
    assert!(
        first > 0,
        "a press on the layer below the other gave it no raise"
    );
    press(&shell, cx, "a1");
    assert_eq!(
        raises(&shell, cx)[0].1,
        first,
        "a second press on the raised layer raises nothing"
    );
    press(&shell, cx, "b1");
    assert!(
        raises(&shell, cx)[1].1 > first,
        "the next raise is not larger than every raise before it"
    );
    answer(&shell, cx, "core.layer.hide", json!({"tab": "b1"})).expect("the hide of b1");
    press(&shell, cx, "a1");
    assert_eq!(
        raises(&shell, cx)[0].1,
        first,
        "a press with no shown layer above raised the layer"
    );
    let order: Vec<Value> = layers(&shell, cx)
        .as_array()
        .expect("core.layers is a list")
        .iter()
        .map(|layer| layer["tab"].clone())
        .collect();
    assert_eq!(
        order,
        [json!("a1"), json!("b1")],
        "core.layers does not keep the order of the places"
    );
}
