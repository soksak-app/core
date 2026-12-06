//! The placement of the surfaces of a window: the lines that a frame left become the preparation `syncSurfaces` with the declaration
//! of each composition that the host does not hold and the start values of each view that it does not hold
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), [native views](../../../docs/spec/hosts.md#native-views)).

use gpui_kit::{point, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    declarations::declarations,
    placement::{Built, Held, build},
    shell::{Model, Project},
    surfaces::{Placement, Slot},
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
        row: px(38.),
        viewport: size(px(1200.), px(800.)),
        opened: Some(3),
    }
}

fn built(model: &Model, lines: &Placement, held: &Held) -> Built {
    build(model, lines, held)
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
                "id": "a1", "x": 0., "y": 40.5, "w": 100., "h": 50., "visible": true, "dim": false,
                "plugin": "notes", "composition": composition, "programs": {},
                "start": {
                    "params": null,
                    "origin": {"directory": "/work"},
                    "project": {"id": "p", "root": "/projects/p"},
                    "declarations": 0,
                    "diagnostics": null,
                    "section": null,
                    "dialog": null,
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
        ["core.modal.place", "core.modal.places", "core.modal.close"]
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
        build(&model, &lines(&[("a1", 10.)]), &moved.held),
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
