//! The tab overlays of the tab of a layer ([tab overlays](../../../docs/spec/plugins.md#tab-overlays),
//! [layers](../../../docs/spec/plugins.md#layers)): `core.tab.overlay` takes the tab of a layer with a home or without one, and a
//! shown overlay takes the seat of a shown layer at its frame while the tab keeps its surface out of sight. The page and the mygo
//! workbenches run the same checks (test/layer-overlays.test.mjs, tests/layer_overlays_test.go).

use gpui_kit::{point, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    cards,
    commands::ModelCommand,
    placement::{Built, Held, build},
    program_state::{ProgramState, State},
    shell::{Model, Project},
    surfaces::{Placement, Slot},
};

/// manifests returns the plugin notes, a terminal whose tabs may be layers, and the plugin lens, which declares the tab overlay
/// lens.gui over the tabs of the category terminal.
fn manifests() -> Vec<Value> {
    vec![
        json!({
            "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>", "categories": ["terminal"],
            "surface": {"presentations": ["tab", "layer"], "composition": {"kind": "view", "page": "index.html"}},
        }),
        json!({
            "id": "lens", "name": "Lens",
            "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "gui.html"}}],
        }),
    ]
}

/// frame returns the frame of the layer of the checks.
fn frame() -> Value {
    json!({"x": 40., "y": 50., "width": 360., "height": 240.})
}

/// model returns a window that shows the project p, whose space s1 holds the card a, which selects a2, with the tab l1 of notes, the
/// tab of a shown layer at frame with the home a, and a2: with home false, l1 is the tab of a layer without a home in the member layers
/// of the layout of s1 instead.
fn model(home: bool) -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    let tab = |id: &str| json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": "/work"}});
    let mut layer = tab("l1");
    layer["layer"] = json!({"frame": frame(), "shown": true});
    let mut tabs = vec![tab("a2")];
    if home {
        tabs.insert(0, layer.clone());
    }
    let mut layout = json!({
        "state": {"root": {"card": "a", "data": {"activeId": "a2", "tabs": tabs}}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    });
    if !home {
        layout["layers"] = json!([layer]);
    }
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": "s1", "spaces": [{"id": "s1", "title": "s1", "layout": layout}]}),
    }];
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    model
}

/// lines returns the lines of a frame in a window of 1200 by 800 that drew the slot of the surface a2 of the card a.
fn lines() -> Placement {
    Placement {
        slots: vec![Slot {
            surface: "a2".to_string().into(),
            bounds: gpui_kit::Bounds {
                origin: point(px(0.), px(40.25)),
                size: size(px(600.), px(500.)),
            },
            scale: 2.,
        }],
        shapes: vec![],
        top_layer: vec![],
        row: px(38.),
        viewport: size(px(1200.), px(800.)),
        opened: Some(3),
    }
}

fn built(model: &Model, held: &Held) -> Built {
    build(model, &lines(), held, &[])
        .expect("the placement")
        .expect("a placement that sends its request")
}

/// Seat is `(x, y, w, h, visible)` of the entry of a surface in a request.
type Seat = (Value, Value, Value, Value, Value);

/// seat returns the seat of the entry of the surface id in the request of placed, or None when the request holds no such surface.
fn seat(placed: &Built, id: &str) -> Option<Seat> {
    let entry = placed.request["surfaces"]
        .as_array()
        .expect("the surfaces of the request")
        .iter()
        .find(|surface| surface["id"] == id)?;
    Some((
        entry["x"].clone(),
        entry["y"].clone(),
        entry["w"].clone(),
        entry["h"].clone(),
        entry["visible"].clone(),
    ))
}

/// at returns the seat at the frame of the layer, visible as visible.
fn at(visible: bool) -> Option<Seat> {
    Some((
        json!(40.),
        json!(50.),
        json!(360.),
        json!(240.),
        json!(visible),
    ))
}

/// visible returns whether the request of placed seats the surface id visibly, or None when it holds no such surface.
fn visible(placed: &Built, id: &str) -> Option<Value> {
    seat(placed, id).map(|seat| seat.4)
}

/// overlay runs core.tab.overlay with the tab l1, the overlay lens.gui and shown on model.
fn overlay(model: &mut Model, shown: bool) -> Result<Value, String> {
    model.run(
        ModelCommand::TabOverlay,
        &json!({"tab": "l1", "overlay": "lens.gui", "shown": shown}),
    )
}

/// answer is the answer of core.tab.overlay on l1 with lens.gui and shown.
fn answer(shown: bool) -> Result<Value, String> {
    Ok(
        json!({"tab": "l1", "overlay": "lens.gui", "shown": shown, "surface": "overlay/l1/lens.gui"}),
    )
}

/// layer_of returns the mark of the layer of l1, its frame and whether it is shown, from the stored layout of s1.
fn layer_of(model: &Model, home: bool) -> Value {
    let layout = &model.projects[0].record["spaces"][0]["layout"];
    if home {
        layout["state"]["root"]["data"]["tabs"][0]["layer"].clone()
    } else {
        layout["layers"][0]["layer"].clone()
    }
}

#[test]
fn a_shown_overlay_of_the_tab_of_a_layer_with_a_home_takes_the_seat_of_the_layer() {
    let mut model = model(true);
    let first = built(&model, &Held::default());
    assert_eq!(overlay(&mut model, true), answer(true));
    let shown = built(&model, &first.held);
    assert_eq!(
        seat(&shown, "overlay/l1/lens.gui"),
        at(true),
        "the overlay holds the seat of the layer"
    );
    assert_eq!(
        visible(&shown, "l1"),
        Some(json!(false)),
        "the tab keeps its surface out of sight"
    );
    assert_eq!(
        layer_of(&model, true),
        json!({"frame": frame(), "shown": true}),
        "the show of the overlay keeps the layer"
    );
    // A hidden layer seats its overlay invisibly.
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["data"]["tabs"][0]["layer"]
        ["shown"] = json!(false);
    let hidden = built(&model, &shown.held);
    assert_eq!(seat(&hidden, "overlay/l1/lens.gui"), at(false));
}

#[test]
fn the_overlay_of_the_tab_of_a_layer_without_a_home_takes_the_seat_of_the_layer() {
    let mut model = model(false);
    let first = built(&model, &Held::default());
    assert_eq!(
        overlay(&mut model, true),
        answer(true),
        "core.tab.overlay takes the tab of a layer without a home"
    );
    assert_eq!(
        model.projects[0].record["spaces"][0]["layout"]["layers"][0]["overlay"],
        json!("lens.gui"),
        "the stored tab keeps its shown overlay"
    );
    let shown = built(&model, &first.held);
    assert_eq!(
        seat(&shown, "overlay/l1/lens.gui"),
        at(true),
        "the overlay holds the seat of the layer"
    );
    assert_eq!(visible(&shown, "l1"), Some(json!(false)));
    assert_eq!(
        layer_of(&model, false),
        json!({"frame": frame(), "shown": true}),
        "the show of the overlay keeps the layer"
    );
    // An overlay that is not an overlay of the tab is refused as on the tab of a card.
    assert_eq!(
        model.run(
            ModelCommand::TabOverlay,
            &json!({"tab": "l1", "overlay": "lens.none", "shown": true}),
        ),
        Err("tab overlay lens.none does not match tab l1".to_string())
    );
    assert_eq!(overlay(&mut model, false), answer(false));
    let back = built(&model, &shown.held);
    assert_eq!(
        seat(&back, "l1"),
        at(true),
        "a hide of the overlay gives the seat back to the tab"
    );
}

/// The offer stores `overlays` on the tab of a layer without a home as on the tab of a card, and `core.grid` reports `overlays` for
/// each entry of its member `layers`, whose show the entry reports ([tab overlays](../../../docs/spec/plugins.md#tab-overlays),
/// [layers](../../../docs/spec/plugins.md#layers)). The page and mygo run the same check.
#[test]
fn the_offer_stores_the_overlays_of_a_layer_without_a_home_and_the_grid_reports_them() {
    let mut model = model(false);
    model.appearance = Some("dark".into());
    model.take_program(
        "l1",
        Some(ProgramState {
            state: State::Working,
            pid: Some(7),
            app: None,
        }),
    );
    assert_eq!(
        model.projects[0].record["spaces"][0]["layout"]["layers"][0]["overlays"],
        json!(["lens.gui"]),
        "the offer stores the overlays on the tab of a layer without a home"
    );
    let grid = |model: &Model| {
        cards::grid(model, &Binder::default(), Some(size(px(1200.), px(760.))))
            .expect("the grid")
    };
    let overlays = |model: &Model| grid(model)["layers"][0]["overlays"].clone();
    assert_eq!(grid(&model)["layers"][0]["tab"], json!("l1"));
    assert_eq!(
        overlays(&model),
        json!([{"overlay": "lens.gui", "label": "GUI", "shown": false}]),
        "core.grid reports the overlays of the entry of layers"
    );
    overlay_of(&mut model, true);
    assert_eq!(
        overlays(&model),
        json!([{"overlay": "lens.gui", "label": "GUI", "shown": true}]),
        "core.grid reports the shown overlay of the entry of layers"
    );
}

/// overlay_of shows or hides lens.gui on l1 and checks the answer.
fn overlay_of(model: &mut Model, shown: bool) {
    assert_eq!(overlay(model, shown), answer(shown));
}
