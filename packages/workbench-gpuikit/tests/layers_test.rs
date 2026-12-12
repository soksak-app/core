//! The layers of a window run as [layers](../../../docs/spec/plugins.md#layers) states them: `core.layer.place` turns a tab of a
//! content card of the shown space into a shown layer whose home is the card it left and on a layer changes only its frame,
//! `core.layer.show|hide|off` show, hide and end a layer, `core.layers` lists the layers of the shown space, and the layout write
//! keeps the tab of a layer as the last tab of its home card.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, point, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    placement::{build, Held},
    registry::Changed,
    surfaces::Placement,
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
    let (_, shell, cx) = open_drawn(app);
    (shell, cx)
}

/// open_drawn opens the window of open and also returns its binder, which holds the element tree of the last frame.
fn open_drawn(app: &mut TestAppContext) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let drawn = binder.clone();
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (drawn, shell, cx)
}

/// drawn_drops returns the number of the drop previews core.drop that the last frame laid out.
fn drawn_drops(binder: &Binder) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == "core.drop" && element.bounds.is_some())
        .count()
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
fn a_shown_layer_uses_layer_20_and_has_no_dialog_start(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the layer place");
    let mut model = cx.update(|_, cx| shell.read(cx).model().clone());
    let placement = Placement {
        slots: Vec::new(),
        shapes: Vec::new(),
        top_layer: Vec::new(),
        row: px(38.),
        viewport: size(px(1200.), px(800.)),
        opened: Some(1),
    };
    let placed = build(&model, &placement, &Held::default(), &[])
        .expect("the placement")
        .expect("the shown layer placement");
    let surface = placed.request["surfaces"]
        .as_array()
        .expect("surface requests")
        .iter()
        .find(|surface| surface["id"] == "a1")
        .expect("the layer surface");
    assert_eq!(surface["layer"], json!(20), "the layer is not hosted at layer 20");
    assert_eq!(surface["visible"], json!(true), "the shown layer is not visible");
    assert_eq!(surface["start"]["dialog"], Value::Null, "the layer uses a dialog host");
    assert_eq!(surface["x"], json!(80.));
    assert_eq!(surface["y"], json!(80.));
    assert_eq!(surface["w"], json!(640.));
    assert_eq!(surface["h"], json!(420.));

    model
        .layer_command("core.layer.hide", &json!({"tab": "a1"}), None, None)
        .expect("the layer hide");
    let placed = build(&model, &placement, &Held::default(), &[])
        .expect("the placement")
        .expect("the hidden layer placement");
    let surface = placed.request["surfaces"]
        .as_array()
        .expect("surface requests")
        .iter()
        .find(|surface| surface["id"] == "a1")
        .expect("the hidden layer seat");
    assert_eq!(surface["layer"], json!(20));
    assert_eq!(surface["visible"], json!(false));
    assert_eq!((surface["x"].as_f64(), surface["y"].as_f64(), surface["w"].as_f64(), surface["h"].as_f64()),
        (Some(80.), Some(80.), Some(640.), Some(420.)), "the hidden layer lost its frame");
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
    assert_eq!(
        ids(&shown),
        vec!["a1", "a2"],
        "the tab stays at its place in its card"
    );
    assert_eq!(
        shown["activeId"], "a2",
        "the card selects the tab that a close selects"
    );
    assert_eq!(
        shown["tabs"][0]["layer"],
        json!({"frame": default_frame(), "shown": true}),
        "the tab carries the mark of the layer"
    );
    assert_eq!(stored, shown, "the layout write holds the card as it is");
}

#[gpui_kit::test]
fn the_only_tab_of_a_card_stays_its_tab_and_the_card_selects_no_tab(app: &mut TestAppContext) {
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
        (vec!["b1"], Value::Null),
        "the card holds the layer tab and selects no tab"
    );
    assert_eq!(stored, shown, "the layout write holds the card as it is");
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
fn pressing_a_status_layer_button_shows_and_hides_its_layer(app: &mut TestAppContext) {
    let (binder, shell, cx) = open_drawn(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1"})).expect("the place");
    let tree = binder.tree();
    let layer_buttons: Vec<_> = tree.iter().filter(|element| element.name.starts_with("core.statusbar.layer")).collect();
    assert_eq!(layer_buttons.len(), 1, "the status bar shows the layer button: {:?}", tree.iter().map(|element| &element.name).collect::<Vec<_>>());
    for _ in 0..2 {
        let button = binder.tree().into_iter().find(|element| element.name.starts_with("core.statusbar.layer")).expect("the layer button");
        let press = button.press.expect("the layer button has a press handler");
        cx.update(|window, cx| press(window, cx));
        redraw(cx);
        assert_eq!(layers(&shell, cx)[0]["shown"], false, "pressing the shown layer hides it");
        break;
    }
    // The hidden layer is idle, so it folds into the waiting button of its room and has no button of its own
    // ([layers](../../../docs/spec/plugins.md#layers), Status bar).
    let tree = binder.tree();
    assert!(!tree.iter().any(|element| element.name == "core.statusbar.layer"), "the hidden idle layer keeps its button");
    assert!(
        tree.iter().any(|element| element.name == "core.statusbar.waiting" && element.item == "a"),
        "the hidden idle layer folds into the 대기 button of its room"
    );
}

/// A hidden layer whose activity is attention, running or failed keeps a button of its own in the status bar, and a press of that
/// button shows the layer; a press of the button of a shown layer hides it ([layers](../../../docs/spec/plugins.md#layers), Status bar).
#[gpui_kit::test]
fn pressing_the_button_of_a_hidden_busy_layer_shows_it(app: &mut TestAppContext) {
    let (binder, shell, cx) = open_drawn(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1", "shown": false})).expect("the place");
    let button = |binder: &Binder| {
        binder
            .tree()
            .into_iter()
            .find(|element| element.name == "core.statusbar.layer" && element.item == "a1")
    };
    assert!(button(&binder).is_none(), "the hidden idle layer keeps a button of its own");
    // The background session of the tab reports that it needs the person.
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.activity_event("a1", "@scope/vt", &json!("attention"), cx)));
    redraw(cx);
    assert_eq!(layers(&shell, cx)[0]["activity"], "attention", "the layer takes the activity of its tab");
    // The button draws its title, and the icon of its activity stands before it, an image named by the activity
    // ([drawing](../../../docs/spec/activity.md#drawing)).
    let tree = binder.tree();
    let drawn = button(&binder).expect("the hidden layer of attention has a button of its own");
    let mark = tree
        .iter()
        .find(|element| element.name == "core.activity.layer" && element.item == "a1")
        .expect("the activity icon of the layer");
    assert_eq!(mark.role, Some("img"), "the activity icon is an image");
    let images = cx.update(|window, cx| {
        gpui_kit::base::test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        gpui_kit::base::test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(gpui_kit::Role::Image))
            .map(|snapshot| snapshot.label().map(str::to_string))
            .collect::<Vec<_>>()
    });
    assert!(images.contains(&Some("응답 대기".to_string())), "no image named 응답 대기 in {images:?}");
    let (mark_bounds, button_bounds) = (mark.bounds.expect("drawn"), drawn.bounds.expect("drawn"));
    assert!(mark_bounds.right() <= button_bounds.origin.x, "the activity icon stands before the button");
    // The view of the layer reported no title, so the button is named by its plugin.
    assert_eq!(drawn.facts.text.as_deref(), Some("board"), "the layer button draws its plugin while it has no title");
    for shown in [true, false] {
        let press = button(&binder).expect("the hidden layer of attention has a button of its own").press.expect("a press handler");
        cx.update(|window, cx| press(window, cx));
        redraw(cx);
        assert_eq!(layers(&shell, cx)[0]["shown"], shown, "the press flips the layer to shown {shown}");
    }
    assert!(button(&binder).is_some(), "the hidden layer of attention lost its button");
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
    let (binder, shell, cx) = open_drawn(app);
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
    // The drop target of the card under the point is drawn as the drop preview core.drop (F1980-3).
    assert_eq!(drawn_drops(&binder), 1, "the drag over b draws no drop preview");
    // Canvas 9 of Main.dc.html: the dashed drop target with its label over b and the chip ghost at the point, objects of the top layer
    // of no input above the native views (docs/spec/native-surfaces.md#top-layer, F1982-3).
    let tree = binder.tree();
    let target = tree
        .iter()
        .find(|element| element.name == "core.layer.drop" && element.bounds.is_some())
        .expect("the drag over b draws no drop target core.layer.drop");
    let ghost = tree
        .iter()
        .find(|element| element.name == "core.layer.ghost" && element.bounds.is_some())
        .expect("the drag draws no chip ghost core.layer.ghost");
    let at = ghost.bounds.expect("bounds").origin;
    assert_eq!((f32::from(at.x), f32::from(at.y)), (1000., 600.), "the ghost stands at the point of the drag");
    // The frame of a window without its own layer leaves its top items to the placement, so the lines of the last placement hold them.
    let items: Vec<(String, bool)> = shell.read_with(cx, |shell, _| {
        let lines = shell.surfaces().take_lines();
        shell.surfaces().placement_ended();
        lines
            .top_layer
            .into_iter()
            .map(|item| (item.id.to_string(), item.input))
            .collect()
    });
    assert!(items.contains(&("layer drop".to_string(), false)), "the top items {items:?} hold no drop target of no input");
    assert!(items.contains(&("layer ghost".to_string(), false)), "the top items {items:?} hold no chip ghost of no input");
    assert!(
        target.bounds.expect("bounds").size.width > px(0.),
        "the drop target has no width"
    );
    assert_eq!(
        drag(&shell, cx, 300., 300., "move"),
        Ok(json!({"tab": "a1", "card": null})),
        "a point over the shown layer names no card"
    );
    assert_eq!(drag_status(&shell, cx)["target"], Value::Null);
    assert_eq!(drawn_drops(&binder), 0, "the drag over no card draws a drop preview");
    assert!(
        !binder.tree().iter().any(|element| element.name == "core.layer.drop" && element.bounds.is_some()),
        "the drag over no card draws a drop target"
    );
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

/// raises returns the raise of each layer of the shown space, in the order of core.layers.
fn raises(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, u64)> {
    cx.update(|_, cx| shell.read(cx).model().layer_raises())
}

/// press presses the surface id as the event `surface-pressed` of the host does, and draws the next frame.
fn press(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.press_surface(id, cx)));
    redraw(cx);
}

// A press outside every shown layer frame reaches the card under it, which then takes the focus ring.
#[gpui_kit::test]
fn a_press_outside_the_layer_frame_focuses_the_card_under_it(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    answer(
        &shell,
        cx,
        "core.layer.place",
        json!({"tab": "a1"}),
    )
    .expect("the layer place");
    let target = point(px(900.), px(400.));
    cx.simulate_mouse_down(target, gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
    cx.simulate_mouse_up(target, gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
    redraw(cx);
    let layout = cx.update(|_, cx| {
        shell.update(cx, |shell, _| shell.model().opened().unwrap().active_space().unwrap()["layout"].clone())
    });
    assert_eq!(layout["focusedId"], json!("b"), "a press outside the layer frame did not focus card b");
}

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

/// A window that opens a project whose spaces store no layers without a home closes its layers and writes no member `layers`: a
/// read of a member that may be absent never stores it, and the stored layout stays valid (checkStoredLayers refuses a null).
#[test]
fn opening_a_project_without_loose_layers_stores_no_member_layers() {
    let mut model = model();
    model.open.clear();
    model.shown = None;
    let opened = soksak_workbench_gpuikit::projects::Opened {
        kept: None,
        local: true,
        released: None,
        at: 1.0,
        stamped: Ok(()),
    };
    model.take_opened("p", opened).expect("the project p opens");
    let layout = &model.projects[0].record["spaces"][0]["layout"];
    assert_eq!(layout.get("layers"), None, "the stored layout {layout}");
    let plugins: Vec<soksak_workbench_gpuikit::layout::stored::LoadedPlugin> = ["board", "plain"]
        .iter()
        .map(|id| soksak_workbench_gpuikit::layout::stored::LoadedPlugin { id: id.to_string(), surface: true })
        .collect();
    soksak_workbench_gpuikit::layout::stored::check_stored_layout(layout, &plugins)
        .expect("the stored layout is valid");
}

/// The shared cases of the folding of the layers of the status bar (`docs/spec/cases/layer-status.json`,
/// [layers](../../../docs/spec/plugins.md#layers)): fold_layers gives the layers that keep a button of their own and the waiting rooms
/// of the idle layers, as the page and mygo do.
// contract: layer-status.every-case
#[test]
fn every_case_of_layer_status_folds_the_layers_of_the_status_bar() {
    use soksak_workbench_gpuikit::layer_status::{FoldableLayer, fold_layers};
    let path = format!("{}/../../docs/spec/cases/layer-status.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    for case in file["cases"].as_array().expect("the cases") {
        let layers: Vec<FoldableLayer> = case["layers"]
            .as_array()
            .expect("the layers of a case")
            .iter()
            .map(|layer| FoldableLayer {
                tab: layer["tab"].as_str().expect("a tab").to_string(),
                shown: layer["shown"].as_bool().expect("shown"),
                home: layer["home"].as_str().map(str::to_string),
                activity: layer["activity"].as_str().map(str::to_string),
            })
            .collect();
        let folded = fold_layers(&layers);
        let got = json!({
            "layers": folded.layers.iter().map(|layer| layer.tab.clone()).collect::<Vec<_>>(),
            "rooms": folded.rooms.iter().map(|room| json!({
                "room": room.room,
                "tabs": room.layers.iter().map(|layer| layer.tab.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        assert_eq!(got, case["returns"], "{}", case["name"]);
    }
}

/// An idle layer folds into the waiting button of its room, whose press opens the menu of the idle layers of the room; a pick shows the
/// layer, and a room without an idle layer is refused ([layers](../../../docs/spec/plugins.md#layers), Status bar).
#[gpui_kit::test]
fn the_waiting_button_of_a_room_lists_its_idle_layers_and_a_pick_shows_one(app: &mut TestAppContext) {
    let (binder, shell, cx) = open_drawn(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1", "shown": false})).expect("the place");
    let tree = binder.tree();
    assert!(
        !tree.iter().any(|element| element.name == "core.statusbar.layer"),
        "the idle layer keeps a button of its own"
    );
    let waiting = tree
        .iter()
        .find(|element| element.name == "core.statusbar.waiting" && element.item == "a")
        .expect("the 대기 button of the room a");
    assert_eq!(waiting.facts.text.as_deref(), Some("대기 1"), "the label of the 대기 button");
    let press = waiting.press.clone().expect("the 대기 button has a press");
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
    let changed: Changed = Rc::new(|_, _| {});
    let picker = cx
        .update(|_, cx| shell.update(cx, |shell, _| shell.status("status.get", &json!({"name": "core.picker"}), &changed)))
        .expect("the status core.picker");
    assert_eq!(picker["open"], true, "the press opens the menu: {picker}");
    assert_eq!(picker["title"], "대기 1");
    assert_eq!(picker["items"].as_array().map(Vec::len), Some(1), "one item: {picker}");
    assert_eq!(picker["items"][0]["key"], "a1");
    // An item is named by the title of its layer or else its plugin, as the layer button is.
    assert_eq!(picker["items"][0]["name"], "board");
    assert!(
        binder.tree().iter().any(|element| element.name == "core.statusbar.waiting-item" && element.item == "a1"),
        "the item of the menu has the element core.statusbar.waiting-item"
    );
    answer(&shell, cx, "core.picker.pick", json!({"index": 0})).expect("the pick");
    assert_eq!(layers(&shell, cx)[0]["shown"], true, "the pick shows the layer");
    assert_eq!(
        answer(&shell, cx, "core.layers.waiting", json!({"room": "a"})),
        Err("room a holds no idle layer of window main".to_string())
    );
    assert_eq!(
        answer(&shell, cx, "core.layers.waiting", json!({"room": null})),
        Err("room null holds no idle layer of window main".to_string())
    );
}

/// A fold button runs `core.layers.folded {kind}`, which opens under it the menu of the layers that it folds; a pick shows a hidden
/// layer, a second press closes the menu, and a kind that the bar does not draw is refused
/// ([layers](../../../docs/spec/plugins.md#layers), Status bar overflow drawing).
#[gpui_kit::test]
fn the_fold_button_lists_its_layers_and_a_pick_shows_one(app: &mut TestAppContext) {
    let (binder, shell, cx) = open_drawn(app);
    answer(&shell, cx, "core.layer.place", json!({"tab": "a1", "shown": false})).expect("the place");
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.activity_event("a1", "@scope/vt", &json!("running"), cx)));
    redraw(cx);
    // A window too narrow for the icon of the layer folds it into the lump: with one layer the icon form is narrower than the running
    // fold, so the steps go from the icon to the lump. At the right of the theme item and the padding of the bar, the other items of
    // the bar leave no room, and the lump is drawn whatever its width.
    let tree = binder.tree();
    let x = |element: &soksak_workbench_gpuikit::binder::Element| element.bounds.map(|bounds| (f32::from(bounds.origin.x), f32::from(bounds.size.width)));
    let (theme, width) = tree.iter().find(|element| element.name == "core.statusbar.theme").and_then(x).expect("the theme item");
    let narrow = theme + width + f32::from(soksak_workbench_gpuikit::declarations::declarations().length("statusbar-pad"));
    cx.simulate_resize(size(px(narrow), px(800.)));
    redraw(cx);
    let lump = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.statusbar.fold" && element.item == "lump")
        .unwrap_or_else(|| {
            let names: Vec<_> = binder.tree().iter().filter(|element| element.name.starts_with("core.statusbar")).map(|element| (element.name.to_string(), x(element))).collect();
            panic!("the bar of {narrow} draws no lump: {names:?}")
        });
    assert_eq!(lump.facts.text.as_deref(), Some("확인 0 · 진행 +1"), "the label of the lump");
    let press = lump.press.clone().expect("the lump has a press");
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
    let changed: Changed = Rc::new(|_, _| {});
    let picker = cx
        .update(|_, cx| shell.update(cx, |shell, _| shell.status("status.get", &json!({"name": "core.picker"}), &changed)))
        .expect("the status core.picker");
    assert_eq!(picker["open"], true, "the press opens the menu: {picker}");
    assert_eq!(picker["title"], "확인 0 · 진행 +1");
    assert_eq!(picker["items"].as_array().map(Vec::len), Some(1), "one item: {picker}");
    assert_eq!(picker["items"][0]["key"], "a1");
    assert!(
        binder.tree().iter().any(|element| element.name == "core.statusbar.fold-item" && element.item == "a1"),
        "the item of the menu has the element core.statusbar.fold-item"
    );
    answer(&shell, cx, "core.picker.pick", json!({"index": 0})).expect("the pick");
    assert_eq!(layers(&shell, cx)[0]["shown"], true, "the pick shows the layer");
    assert_eq!(
        answer(&shell, cx, "core.layers.folded", json!({"kind": "fold"})),
        Err("the status bar draws no fold button of window main".to_string())
    );
}

/// The shared cases of the overflow of the layer buttons of the status bar (`docs/spec/cases/layer-overflow.json`,
/// [layers](../../../docs/spec/plugins.md#layers), Status bar overflow): overflow_layers gives the drawn items for the room of the bar,
/// as the page and mygo do.
// contract: layer-overflow.every-case
#[test]
fn every_case_of_layer_overflow_folds_the_layer_buttons_by_the_room_of_the_bar() {
    use soksak_workbench_gpuikit::layer_status::{Drawn, OverflowLayer, overflow_layers};
    let path = format!("{}/../../docs/spec/cases/layer-overflow.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    let number = |value: &Value| value.as_f64().expect("a number");
    for case in file["cases"].as_array().expect("the cases") {
        let layers: Vec<OverflowLayer> = case["layers"]
            .as_array()
            .expect("the layers of a case")
            .iter()
            .map(|layer| OverflowLayer {
                tab: layer["tab"].as_str().expect("a tab").to_string(),
                activity: layer["activity"].as_str().map(str::to_string),
                title: number(&layer["title"]),
                short: number(&layer["short"]),
                icon: number(&layer["icon"]),
            })
            .collect();
        let items = overflow_layers(&layers, number(&case["room"]), number(&case["gap"]), number(&case["fold"]));
        let got: Vec<Value> = items
            .iter()
            .map(|item| match item {
                Drawn::Button { tab, form } => json!({"tab": tab, "form": form}),
                Drawn::Fold(tabs) => json!({"fold": tabs}),
                Drawn::Lump { tabs, attention } => json!({"lump": tabs, "attention": attention}),
            })
            .collect();
        assert_eq!(Value::Array(got), case["returns"], "{}", case["name"]);
    }
}
