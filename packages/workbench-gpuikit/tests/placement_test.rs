//! The placement of the surfaces of a window: the lines that a frame left become the preparation `syncSurfaces` with the declaration
//! of each composition that the host does not hold and the start values of each view that it does not hold
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), [native views](../../../docs/spec/hosts.md#native-views)).

use gpui_kit::{Size, point, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    declarations::declarations,
    placement::{Built, Held, build, layers_pending, services_pending},
    shell::{Model, Project},
    surfaces::{Placement, Shape, Slot, TopItem},
};

/// notes returns the manifest of the plugin notes, a view whose page declares one status and one command.
fn notes() -> Value {
    json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"status": [{"name": "notes.state"}], "commands": [{"name": "notes.save", "params": {}}]},
    })
}

/// model returns a window that shows the project p, whose space holds the card a with the tabs a1 and a2 of notes, a1 active and
/// with the origin /work, and the card b with the tab b1 without an origin.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes()]).expect("the declared model");
    let tab = |id: &str, origin: Option<Value>| {
        let mut tab = json!({"id": id, "plugin": "notes", "title": id, "role": null});
        if let Some(origin) = origin {
            tab["origin"] = origin;
        }
        tab
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": {"card": "a", "data": {"activeId": "a1", "tabs": [
            tab("a1", Some(json!({"directory": "/work"}))),
            tab("a2", Some(json!({"directory": null}))),
        ]}}},
        {"share": 0.5, "node": {"card": "b", "data": {"activeId": "b1", "tabs": [tab("b1", None)]}}},
    ]}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "s1", "layout": {"state": state, "leader": "a", "lastCard": 2, "focusedId": "a"}}],
        }),
    }];
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    model
}

/// lines returns the lines of a frame of the first row 38 in a window of 1200 by 800 that drew the slots of surfaces, each 100
/// points wide, with the ticket 3 of the transaction that the frame opened.
fn lines(surfaces: &[(&str, f32)]) -> Placement {
    Placement {
        slots: surfaces
            .iter()
            .map(|(surface, x)| Slot {
                surface: (*surface).to_string().into(),
                bounds: gpui_kit::Bounds {
                    origin: point(px(*x), px(40.25)),
                    size: size(px(100.), px(50.)),
                },
                scale: 2.,
            })
            .collect(),
        shapes: vec![],
        top_layer: vec![],
        row: px(38.),
        viewport: size(px(1200.), px(800.)),
        opened: Some(3),
    }
}

fn built(model: &Model, lines: &Placement, held: &Held) -> Built {
    build(model, lines, held, &[])
        .expect("the placement")
        .expect("a placement that sends its request")
}

#[test]
fn the_first_placement_declares_the_compositions_and_sends_the_start_values() {
    let model = model();
    let placed = built(
        &model,
        &lines(&[("a1", 0.), ("b1", 600.)]),
        &Held::default(),
    );
    let composition = json!({"kind": "view", "page": "index.html"});
    assert_eq!(
        placed.declares,
        vec![json!({"surface": "a1", "plugin": "notes", "composition": composition})],
        "the composition of each view that starts"
    );
    assert_eq!(
        placed.refusals,
        vec!["tab b1 of plugin notes: the origin null is not {directory} with an absolute path or null, so its view does not start".to_string()],
        "a view tab without an origin is refused"
    );
    let document = declarations();
    let kind = |kind: &str, own: Vec<Value>| {
        let mut entries = document.surface_document(kind).to_vec();
        entries.extend(own);
        Value::Array(entries)
    };
    assert_eq!(
        placed.request,
        json!({
            "settled": true,
            "overlays": [],
            "surfaces": [{
                "id": "a1", "layer": 10, "x": 0., "y": 40.5, "w": 100., "h": 50., "visible": true, "dim": false,
                "plugin": "notes", "composition": composition, "programs": {},
                "start": {
                    "params": null,
                    "origin": {"directory": "/work"},
                    "project": {"id": "p", "root": "/projects/p"},
                    "declarations": 0,
                    "diagnostics": null,
                    "section": null,
                    "dialog": null,
                    "icon": "<path d=\"M0 0h16v16H0z\"/>",
                    "process": "plugin",
                },
            }],
            "titlebar": 38.,
            "viewport": {"width": 1200., "height": 800.},
            "declarations": [{
                "status": kind("status", vec![json!({"name": "notes.state"})]),
                "commands": kind("commands", vec![json!({"name": "notes.save", "params": {}})]),
                "element": kind("element", vec![]),
            }],
        }),
        "the request with its declaration table"
    );
}

#[test]
fn a_placement_carries_the_shapes_of_its_frame_and_leaves_the_member_out_without_one() {
    let model = model();
    let mut drawn = lines(&[("a1", 0.)]);
    drawn.shapes = vec![Shape {
        id: "drop".into(),
        bounds: gpui_kit::Bounds {
            origin: point(px(10.2), px(20.3)),
            size: size(px(300.), px(200.)),
        },
        scale: 2.,
        radius: px(6.),
        line_width: px(2.),
        fill: [51., 102., 204., 0.25],
        line: [51., 102., 204., 1.],
    }];
    let placed = built(&model, &drawn, &Held::default());
    assert_eq!(
        placed.request["shapes"],
        json!([{
            "id": "drop",
            "rect": {"x": 10., "y": 20.5, "w": 300., "h": 200.},
            "radius": 6.,
            "lineWidth": 2.,
            "fill": [51., 102., 204., 0.25],
            "line": [51., 102., 204., 1.],
        }]),
        "the request carries each shape in the coordinates of the surface rectangles, snapped to device pixels"
    );
    drawn.shapes.clear();
    let cleared = built(&model, &drawn, &placed.held);
    assert_eq!(
        cleared.request.get("shapes"),
        None,
        "a request of a frame without a shape has no member shapes"
    );
}

#[test]
fn the_surface_document_entries_are_the_core_entries_of_a_view_in_declared_order() {
    let names = |kind: &str| -> Vec<String> {
        declarations()
            .surface_document(kind)
            .iter()
            .map(|entry| entry["name"].as_str().expect("a name").to_string())
            .collect()
    };
    assert_eq!(
        names("status"),
        ["core.surface.document", "core.surface.input"]
    );
    assert_eq!(
        names("commands"),
        ["core.surface.hit", "core.surface.clock"]
    );
    assert_eq!(
        names("element"),
        [
            "core.modal.place", "core.modal.places", "core.modal.close",
            "core.layer.chip", "core.layer.move", "core.layer.resize", "core.layer.home", "core.layer.hide", "core.layer.off",
            "core.tab.overlay",
        ]
    );
}

#[test]
fn a_later_placement_sends_no_start_values_and_no_declaration_that_the_host_holds() {
    let model = model();
    let first = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    let moved = built(&model, &lines(&[("a1", 10.)]), &first.held);
    assert!(moved.declares.is_empty(), "{:?}", moved.declares);
    assert_eq!(moved.request["declarations"], json!([]));
    assert_eq!(moved.request["surfaces"][0].get("start"), None);
    assert_eq!(moved.request["surfaces"][0]["x"], json!(10.));
    assert_eq!(
        build(&model, &lines(&[("a1", 10.)]), &moved.held, &[]),
        Ok(None),
        "a request with the same layout and the same start values is not sent"
    );
}

#[test]
fn a_view_that_leaves_the_lines_stays_invisible_while_a_space_holds_its_tab() {
    let mut model = model();
    let first = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    let home = built(&model, &lines(&[]), &first.held);
    assert_eq!(home.request["surfaces"][0]["id"], json!("a1"));
    assert_eq!(home.request["surfaces"][0]["visible"], json!(false));
    model.open.clear();
    let closed = built(&model, &lines(&[]), &home.held);
    assert_eq!(
        closed.request["surfaces"],
        json!([]),
        "a view whose tab no space holds leaves the window"
    );
}

#[test]
fn a_view_of_another_card_than_the_focused_card_dims_with_the_setting() {
    let mut model = model();
    model.common.insert("dim".to_string(), json!(true));
    let state = &mut model.projects[0].record["spaces"][0]["layout"];
    state["focusedId"] = json!("b");
    let placed = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    assert_eq!(placed.request["surfaces"][0]["dim"], json!(true));
}

#[test]
fn a_refusal_shows_once_while_its_tab_stays_refused() {
    let model = model();
    let first = built(
        &model,
        &lines(&[("a1", 0.), ("b1", 600.)]),
        &Held::default(),
    );
    assert_eq!(first.refusals.len(), 1);
    let moved = built(&model, &lines(&[("a1", 10.), ("b1", 600.)]), &first.held);
    assert!(
        moved.refusals.is_empty(),
        "the refusal of b1 shows again: {:?}",
        moved.refusals
    );
}

/// relay returns the manifest of the plugin relay, which declares a service and no surface, with one status and one command.
fn relay() -> Value {
    json!({
        "id": "relay", "name": "Relay", "service": {"page": "service.html"},
        "exposes": {"status": [{"name": "relay.state"}], "commands": [{"name": "relay.send", "params": {}}]},
    })
}

/// service_model returns the window of model, main, whose plugins are notes and relay.
fn service_model() -> Model {
    let mut model = model();
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    model.plugins = Model::declared("main", &environment, &[notes(), relay()])
        .expect("the declared model")
        .plugins;
    model
}

/// service_entries returns the entries of the requests of the placement of the service of relay.
fn service_entries(placed: &Built) -> Vec<Value> {
    placed.request["surfaces"]
        .as_array()
        .expect("the surfaces of the request")
        .iter()
        .filter(|surface| surface["id"] == "service/main/relay")
        .cloned()
        .collect()
}

/// relay_declare returns the declaration of the composition of the service of relay.
fn relay_declare() -> Value {
    json!({"surface": "service/main/relay", "plugin": "relay", "composition": {"kind": "view", "page": "service.html"}})
}

// contract: service.one-per-window
#[test]
fn a_window_places_one_service_of_each_plugin_with_service_in_a_seat_that_is_never_visible() {
    let model = service_model();
    let placed = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    assert_eq!(
        placed.declares[1],
        relay_declare(),
        "the composition of the service follows the compositions of the tabs"
    );
    let ids: Vec<Value> = placed.request["surfaces"]
        .as_array()
        .expect("the surfaces of the request")
        .iter()
        .map(|surface| surface["id"].clone())
        .collect();
    assert_eq!(ids, [json!("a1"), json!("service/main/relay")]);
    assert_eq!(
        service_entries(&placed),
        [json!({
            "id": "service/main/relay", "layer": 10, "x": 0., "y": 0., "w": 0., "h": 0., "visible": false, "dim": false,
            "plugin": "relay", "composition": {"kind": "view", "page": "service.html"}, "programs": {},
            "start": {
                "params": null, "origin": {"directory": null}, "project": {"id": "p", "root": "/projects/p"},
                "declarations": 1, "diagnostics": null, "section": null, "dialog": null, "icon": null,
                "process": "plugin",
            },
        })]
    );
    let document = declarations();
    let kind = |kind: &str, own: Vec<Value>| {
        let mut entries = document.surface_document(kind).to_vec();
        entries.extend(own);
        Value::Array(entries)
    };
    assert_eq!(
        placed.request["declarations"][1],
        json!({
            "status": kind("status", vec![json!({"name": "relay.state"})]),
            "commands": kind("commands", vec![json!({"name": "relay.send", "params": {}})]),
            "element": kind("element", vec![]),
        }),
        "the service declares the entries of its plugin"
    );
    let mut home = service_model();
    home.shown = None;
    home.open.clear();
    let unshown = built(&home, &lines(&[]), &Held::default());
    assert_eq!(
        unshown.request["surfaces"][0]["start"]["project"],
        Value::Null,
        "a window without a project gives its service the project null"
    );
    assert_eq!(
        services_pending(&model, &Held::default()),
        Ok(true),
        "a service that the host does not hold needs a placement without other lines"
    );
    assert_eq!(
        services_pending(&model, &placed.held),
        Ok(false),
        "the placed service needs no other placement"
    );
}

// contract: service.follows-the-project
#[test]
fn a_service_takes_the_start_values_of_the_shown_project_and_reloads_with_the_same_surface() {
    let mut model = service_model();
    let first = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    assert!(first.reloads.is_empty(), "{:?}", first.reloads);
    model.browsing = true;
    assert_eq!(
        services_pending(&model, &first.held),
        Ok(false),
        "browsing the project home keeps the project of the window"
    );
    let mut other = model.projects[0].clone();
    other.id = "q".to_string();
    other.root = "/projects/q".to_string();
    model.projects.push(other);
    model.open.push("q".to_string());
    model.shown = Some("q".to_string());
    model.browsing = false;
    assert_eq!(services_pending(&model, &first.held), Ok(true));
    let moved = built(&model, &lines(&[("a1", 0.)]), &first.held);
    assert_eq!(moved.reloads, ["service/main/relay"]);
    let service = service_entries(&moved);
    assert_eq!(
        service[0]["start"]["project"],
        json!({"id": "q", "root": "/projects/q"}),
        "the service keeps its surface id and takes the start values of q"
    );
    assert!(
        moved.declares.is_empty(),
        "the host holds the composition of the service: {:?}",
        moved.declares
    );
}

// contract: service.ends-with-the-plugin
#[test]
fn a_plugin_that_leaves_the_window_takes_its_service_out_of_the_placement_and_back_with_it() {
    let mut model = service_model();
    let first = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    let relay = model.plugins.pop().expect("the plugin relay");
    assert_eq!(services_pending(&model, &first.held), Ok(true));
    let ended = built(&model, &lines(&[("a1", 0.)]), &first.held);
    assert!(
        service_entries(&ended).is_empty(),
        "the service left the placement: {}",
        ended.request
    );
    assert_eq!(services_pending(&model, &ended.held), Ok(false));
    model.plugins.push(relay);
    let again = built(&model, &lines(&[("a1", 0.)]), &ended.held);
    assert_eq!(
        again.declares,
        [relay_declare()],
        "enabling the plugin places its service again"
    );
    assert!(again.reloads.is_empty(), "{:?}", again.reloads);
}

/// lens returns the manifest of the plugin lens, which declares the tab overlay lens.gui over the tabs of the category terminal and
/// registers the status lens.state.
fn lens() -> Value {
    json!({
        "id": "lens", "name": "Lens",
        "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "gui.html"}}],
        "exposes": {"status": [{"name": "lens.state"}]},
    })
}

/// overlay_model returns the window of model whose plugins are notes and lens, with the tab a1 storing the overlay lens.gui.
fn overlay_model() -> Model {
    let mut model = model();
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    model.plugins = Model::declared("main", &environment, &[notes(), lens()])
        .expect("the declared model")
        .plugins;
    first_tab(&mut model)["overlay"] = json!("lens.gui");
    model
}

/// first_tab returns the stored tab a1 of model.
fn first_tab(model: &mut Model) -> &mut Value {
    &mut model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]
        ["tabs"][0]
}

/// entry returns the entry of the surface id in the request of placed.
fn entry(placed: &Built, id: &str) -> Value {
    placed.request["surfaces"]
        .as_array()
        .expect("the surfaces of the request")
        .iter()
        .find(|surface| surface["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no surface {id} in {}", placed.request))
}

// contract: tab-overlay.shows-over-tab
#[test]
fn a_tab_overlay_takes_the_seat_of_its_tab_which_stays_invisible_and_keeps_its_view_when_hidden() {
    let mut model = overlay_model();
    let tab = first_tab(&mut model).clone();
    assert_eq!(model.seat_of(&tab), "overlay/a1/lens.gui", "the seat of a1");
    let first = built(&model, &lines(&[("a1", 0.)]), &Held::default());
    let shown = built(&model, &lines(&[("overlay/a1/lens.gui", 0.)]), &first.held);
    let composition = json!({"kind": "view", "page": "gui.html"});
    assert_eq!(
        shown.declares,
        vec![
            json!({"surface": "overlay/a1/lens.gui", "plugin": "lens", "composition": composition})
        ],
        "the overlay is a surface of the plugin that declares it"
    );
    let overlay = entry(&shown, "overlay/a1/lens.gui");
    assert_eq!(
        (
            overlay["visible"].clone(),
            overlay["x"].clone(),
            overlay["plugin"].clone()
        ),
        (json!(true), json!(0.), json!("lens")),
        "the overlay takes the seat: {overlay}"
    );
    assert_eq!(
        overlay["start"]["params"],
        json!({"tab": "a1"}),
        "the params of an overlay name its tab"
    );
    assert_eq!(overlay["start"]["origin"], json!({"directory": "/work"}));
    assert_eq!(
        (
            overlay["start"]["section"].clone(),
            overlay["start"]["dialog"].clone()
        ),
        (Value::Null, Value::Null)
    );
    assert_eq!(
        shown.request["declarations"][0]["status"]
            .as_array()
            .expect("the statuses")
            .last(),
        Some(&json!({"name": "lens.state"})),
        "the overlay carries the declarations of its plugin"
    );
    let tab = entry(&shown, "a1");
    assert_eq!(tab["visible"], json!(false), "the tab stays invisible");
    assert_eq!(
        tab["x"],
        json!(0.),
        "the tab keeps the frame of its last placement"
    );
    let hidden = built(&model, &lines(&[("a1", 0.)]), &shown.held);
    assert!(hidden.declares.is_empty(), "{:?}", hidden.declares);
    assert_eq!(
        entry(&hidden, "overlay/a1/lens.gui")["visible"],
        json!(false),
        "a hidden overlay keeps its view"
    );
    let lens = model.plugins.pop().expect("the plugin lens");
    let left = built(&model, &lines(&[("a1", 0.)]), &hidden.held);
    assert!(
        !left.request["surfaces"]
            .as_array()
            .expect("the surfaces")
            .iter()
            .any(|surface| surface["id"] == "overlay/a1/lens.gui"),
        "the overlay leaves with its plugin: {}",
        left.request
    );
    let tab = first_tab(&mut model).clone();
    assert_eq!(
        model.seat_of(&tab),
        "a1",
        "a stored overlay that no loaded plugin declares shows the tab"
    );
    model.plugins.push(lens);
    model.open.clear();
    let closed = built(&model, &lines(&[]), &shown.held);
    assert_eq!(
        closed.request["surfaces"],
        json!([]),
        "an overlay whose tab no space holds leaves the window"
    );
}

/// The overlay of a tab whose origin is refused does not start, and the refusal of the tab, which the tab already showed, does not
/// show again for its overlay.
#[test]
fn the_overlay_of_a_refused_tab_stays_out_of_the_placement_without_a_second_refusal() {
    let model = overlay_model();
    let first = built(&model, &lines(&[("b1", 600.)]), &Held::default());
    assert_eq!(first.refusals.len(), 1, "{:?}", first.refusals);
    assert_eq!(
        build(
            &model,
            &lines(&[("overlay/b1/lens.gui", 600.)]),
            &first.held,
            &[]
        ),
        Ok(None),
        "the overlay adds no surface and no refusal"
    );
}

/// layer_model returns the window of model whose tab a1 of the card a, which selects a2, is the tab of a shown layer of the space s1
/// at the default frame, with the mark of the layer on the tab at its place.
fn layer_model() -> Model {
    let mut model = model();
    let card = &mut model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]
        ["data"];
    card["tabs"][0]["layer"] =
        json!({"frame": {"x": 80., "y": 80., "width": 640., "height": 420.}, "shown": true});
    card["activeId"] = json!("a2");
    model
}

/// layer_mark returns the mark of the layer of the tab a1 of layer_model.
fn layer_mark(model: &mut Model) -> &mut Value {
    &mut model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]
        ["tabs"][0]["layer"]
}

#[test]
fn a_shown_layer_stands_at_its_frame_and_a_hidden_one_keeps_its_view_invisibly() {
    let mut model = layer_model();
    let first = built(&model, &lines(&[("a2", 0.)]), &Held::default());
    let seat = |placed: &Built| {
        let entry = entry(placed, "a1");
        (
            entry["x"].clone(),
            entry["y"].clone(),
            entry["w"].clone(),
            entry["h"].clone(),
            entry["visible"].clone(),
        )
    };
    assert_eq!(
        seat(&first),
        (
            json!(80.),
            json!(80.),
            json!(640.),
            json!(420.),
            json!(true)
        ),
        "a shown layer stands at its frame"
    );
    // The host orders the surface hosts by the layer of their seats
    // (docs/spec/native-surfaces.md#surface-host-container).
    assert_eq!(
        (
            entry(&first, "a1")["layer"].clone(),
            entry(&first, "a2")["layer"].clone()
        ),
        (json!(20), json!(10)),
        "the surface of a layer has the layer 20 and the surface of a card 10"
    );
    assert_eq!(
        entry(&first, "a1")["raise"],
        json!(0),
        "the surface of a layer that was never raised carries the raise 0"
    );
    assert_eq!(
        entry(&first, "a1")["start"]["origin"],
        json!({"directory": "/work"}),
        "the view of a layer starts with the origin of its tab"
    );
    assert!(
        first
            .declares
            .iter()
            .any(|declare| declare["surface"] == "a1"),
        "the view of the layer is declared"
    );
    assert!(
        !layers_pending(&model, &first.held),
        "the host holds the seat of the layer"
    );
    layer_mark(&mut model)["shown"] = json!(false);
    assert!(
        layers_pending(&model, &first.held),
        "a hide changes the seat of the layer"
    );
    let hidden = built(&model, &lines(&[("a2", 0.)]), &first.held);
    assert_eq!(
        seat(&hidden),
        (
            json!(80.),
            json!(80.),
            json!(640.),
            json!(420.),
            json!(false)
        ),
        "a hidden layer keeps its view with a seat that is not visible"
    );
    layer_mark(&mut model)["frame"]["x"] = json!(300.);
    assert!(
        layers_pending(&model, &hidden.held),
        "a place changes the seat of the layer"
    );
}

#[test]
fn the_layout_write_keeps_the_tab_of_a_layer_in_its_home_card() {
    let model = layer_model();
    let written = model.layout_write().expect("a layout write");
    let card = &written["patch"]["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"];
    let ids: Vec<&str> = card["tabs"]
        .as_array()
        .expect("the tabs of a")
        .iter()
        .filter_map(|tab| tab["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["a1", "a2"],
        "the tab of the layer stays at its place in its home card"
    );
    assert_eq!(card["activeId"], "a2", "the card keeps its selected tab");
    assert_eq!(
        card["tabs"][0]["origin"],
        json!({"directory": "/work"}),
        "the stored tab keeps its origin"
    );
}

/// parts returns the manifest of the plugin fixture-parts, which declares the sections marks, a fill section, and notes, of 80
/// points, and no surface.
fn parts() -> Value {
    json!({"id": "fixture-parts", "name": "Parts", "sections": [
        {"id": "fixture-parts.marks", "name": "표시", "composition": {"kind": "view", "page": "ui/marks.html"}, "height": "fill"},
        {"id": "fixture-parts.notes", "name": "메모", "composition": {"kind": "view", "page": "ui/notes.html"}, "height": 80},
    ]})
}

/// section_model returns the window of [model] with the plugin fixture-parts, whose card a shows the list set fixture-list of its
/// sections on its left side.
fn section_model() -> Model {
    let mut model = model();
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let declared =
        Model::declared("main", &environment, &[notes(), parts()]).expect("the declared model");
    model.plugins = declared.plugins;
    model.common.insert(
        "sets".to_string(),
        json!([{"id": "fixture-list", "title": "Fixture list", "layout": "list",
            "sections": ["fixture-parts.marks", "fixture-parts.notes"]}]),
    );
    model.common.insert("links".to_string(), json!([]));
    let root = &mut model.projects[0].record["spaces"][0]["layout"]["state"]["root"];
    root["kids"][0]["node"]["data"]["sidebars"] = json!({"left": {"set": "fixture-list"}});
    model
}

/// PLANE is the plane of the window of the section cases.
const PLANE: Size<gpui_kit::Pixels> = Size {
    width: px(1200.),
    height: px(760.),
};

/// A section surface `<space>/<sidebar>/<section>` of a drawn sidebar is a surface of the shown space beside its tabs: its slot is
/// placed with the composition of its section and the start values of a section view, and each section surface without a slot
/// follows as invisible with a seat of no area, so every section surface has a seat in each placement
/// ([section seats](../../../docs/spec/native-surfaces.md#section-seats), [sections](../../../docs/spec/plugins.md#sections)).
#[test]
fn a_section_surface_of_a_drawn_sidebar_is_placed_with_the_start_values_of_its_section() {
    let model = section_model();
    let sidebars = model
        .drawn_sidebars(Some(PLANE))
        .expect("the drawn sidebars");
    let marks = "s1/a:left/fixture-parts.marks";
    let notes = "s1/a:left/fixture-parts.notes";
    let placed = build(
        &model,
        &lines(&[("a1", 300.), (marks, 0.)]),
        &Held::default(),
        &sidebars,
    )
    .expect("the placement of a section surface")
    .expect("a placement that sends its request");
    let marks_view = json!({"kind": "view", "page": "ui/marks.html"});
    let notes_view = json!({"kind": "view", "page": "ui/notes.html"});
    assert_eq!(
        placed.declares,
        vec![
            json!({"surface": "a1", "plugin": "notes", "composition": {"kind": "view", "page": "index.html"}}),
            json!({"surface": marks, "plugin": "fixture-parts", "composition": marks_view}),
            json!({"surface": notes, "plugin": "fixture-parts", "composition": notes_view}),
        ]
    );
    let entry = |id: &str| {
        placed.request["surfaces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no entry of {id} in {}", placed.request))
    };
    let start = |section: &str| {
        json!({
            "params": null,
            "origin": {"directory": null},
            "project": {"id": "p", "root": "/projects/p"},
            "declarations": 1,
            "diagnostics": null,
            "section": {"id": section, "sidebar": "a:left", "card": "a"},
            "dialog": null,
            "process": "plugin",
        })
    };
    assert_eq!(
        entry(marks),
        json!({
            "id": marks, "layer": 10, "x": 0., "y": 40.5, "w": 100., "h": 50., "visible": true, "dim": false,
            "plugin": "fixture-parts", "composition": marks_view, "programs": {},
            "start": start("fixture-parts.marks"),
        })
    );
    assert_eq!(
        entry(notes),
        json!({
            "id": notes, "layer": 10, "x": 0., "y": 0., "w": 0., "h": 0., "visible": false, "dim": false,
            "plugin": "fixture-parts", "composition": notes_view, "programs": {},
            "start": start("fixture-parts.notes"),
        }),
        "a section surface without a slot keeps a seat of no area"
    );
    assert_eq!(
        build(
            &model,
            &lines(&[("s1/a:right/fixture-parts.marks", 0.)]),
            &Held::default(),
            &sidebars
        ),
        Err(
            "surface s1/a:right/fixture-parts.marks is no surface of the shown space of p"
                .to_string()
        ),
        "a section of no drawn sidebar is no surface of the shown space"
    );
    assert_eq!(
        build(&model, &lines(&[("zz", 0.)]), &Held::default(), &sidebars),
        Err("surface zz is no surface of the shown space of p".to_string())
    );
}

/// room returns the manifest of the plugin room, whose surface composition is the spec `main`: the window draws its tree and starts
/// no view of it.
fn room() -> Value {
    json!({
        "id": "room", "name": "Room", "mark": "R", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "spec", "ui": "main"}},
        "ui": {"surfaces": {"main": {"spec": "ui/main.json"}}},
    })
}

/// A spec surface has no view, yet its tab has start values, `{params, origin, project, section, dialog}` of the project whose space
/// holds the tab, which the placement records with the start values of the views, so the calls of the service for that surface take
/// the project of the surface ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)). The placement
/// starts no view for it.
#[test]
fn the_placement_records_the_start_of_each_spec_surface_with_its_own_project() {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &[notes(), room()]).expect("the declared model");
    let project = |id: &str, tab: Value| {
        let state = json!({"root": {"card": "a", "data": {"activeId": tab["id"], "tabs": [tab]}}});
        Project {
            id: id.to_string(),
            title: id.to_string(),
            root: format!("/projects/{id}"),
            pinned: false,
            settings: Map::new(),
            record: json!({
                "activeSpaceId": "s1",
                "spaces": [{"id": "s1", "title": "s1", "layout": {"state": state, "leader": "a", "lastCard": 1, "focusedId": "a"}}],
            }),
        }
    };
    model.projects = vec![
        project(
            "p",
            json!({"id": "rp", "plugin": "room", "title": "rp", "role": null, "params": {"room": "a"}}),
        ),
        project(
            "q",
            json!({"id": "rq", "plugin": "room", "title": "rq", "role": null, "origin": {"directory": "/work"}}),
        ),
    ];
    model.open = vec!["p".to_string(), "q".to_string()];
    model.shown = Some("p".to_string());
    let placed = built(&model, &lines(&[]), &Held::default());
    assert_eq!(
        placed.held.starts.get("rp"),
        Some(&json!({
            "params": {"room": "a"}, "origin": {"directory": null},
            "project": {"id": "p", "root": "/projects/p"}, "section": null, "dialog": null,
        })),
        "the spec tab of the shown project"
    );
    assert_eq!(
        placed.held.starts.get("rq"),
        Some(&json!({
            "params": null, "origin": {"directory": "/work"},
            "project": {"id": "q", "root": "/projects/q"}, "section": null, "dialog": null,
        })),
        "the spec tab of a project that the window does not show takes its own project, not the shown one"
    );
    assert!(
        placed.declares.is_empty() && placed.request["surfaces"] == json!([]),
        "no view starts for a spec surface: {}",
        placed.request
    );
    let again = build(&model, &lines(&[]), &placed.held, &[]).expect("the placement");
    assert_eq!(again, None, "the same spec starts repeat no request");
}

// A placement carries the items of the top layer of its frame as the member topLayer, back to front, in the coordinates of the
// surface rectangles, and leaves the member out while the top layer draws nothing.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_placement_carries_the_top_layer_of_its_frame_and_leaves_it_out_without_an_item() {
    let model = model();
    let mut drawn = lines(&[("a1", 0.)]);
    drawn.top_layer = vec![TopItem {
        id: "picker".into(),
        bounds: gpui_kit::Bounds {
            origin: point(px(10.5), px(20.25)),
            size: size(px(240.), px(300.)),
        },
        radius: px(8.),
        input: true,
    }];
    let placed = built(&model, &drawn, &Held::default());
    assert_eq!(
        placed.request["topLayer"],
        json!([{"id": "picker", "rect": {"x": 10.5, "y": 20.25, "w": 240., "h": 300.}, "radius": 8.}]),
        "the request carries each item of the top layer"
    );
    // An item of no input carries input false (docs/spec/native-surfaces.md#top-layer).
    drawn.top_layer[0].input = false;
    let ghost = built(&model, &drawn, &placed.held);
    assert_eq!(
        ghost.request["topLayer"],
        json!([{"id": "picker", "rect": {"x": 10.5, "y": 20.25, "w": 240., "h": 300.}, "radius": 8., "input": false}]),
        "an item of no input carries input false"
    );
    drawn.top_layer.clear();
    let cleared = built(&model, &drawn, &ghost.held);
    assert_eq!(
        cleared.request.get("topLayer"),
        None,
        "a request of a frame without an item has no member topLayer"
    );
}

/// The missing plugin of a section of a card sidebar is a warning notice of that sidebar, as page and mygo show it: the title names the
/// plugin, the text counts its sections, and a redraw keeps one notice, which a set without the section withdraws
/// ([missing plugins](../../../docs/spec/plugins.md#missing-plugins), F1987-15.14).
#[test]
fn the_missing_plugin_of_a_card_sidebar_section_is_a_warning_of_that_sidebar() {
    let mut model = section_model();
    model.common.insert(
        "sets".to_string(),
        json!([{"id": "fixture-list", "title": "Fixture list", "layout": "list",
            "sections": ["fixture-parts.marks", "ghost.files", "ghost.logs"]}]),
    );
    assert!(model.show_missing_sidebar_notices(Some(PLANE)));
    let entry = model
        .sidebar_line("a:left")
        .cloned()
        .expect("the warning of ghost");
    assert_eq!(
        (
            entry.kind.as_str(),
            entry.title.as_str(),
            entry.text.as_str()
        ),
        (
            "warning",
            "ghost",
            "플러그인이 없어 섹션 2개를 못 보여 준다."
        )
    );
    assert_eq!(
        entry.source,
        json!({"kind": "sidebar", "sidebar": "a:left", "card": "a", "plugin": "ghost"})
    );
    assert!(
        !model.show_missing_sidebar_notices(Some(PLANE)),
        "a redraw keeps its notice"
    );
    assert_eq!(
        model.sidebar_line("a:left").map(|shown| shown.count),
        Some(1)
    );
    model.common.insert(
        "sets".to_string(),
        json!([{"id": "fixture-list", "title": "Fixture list", "layout": "list",
            "sections": ["fixture-parts.marks"]}]),
    );
    assert!(model.show_missing_sidebar_notices(Some(PLANE)));
    assert_eq!(
        model.sidebar_line("a:left"),
        None,
        "the warning is withdrawn"
    );
}
