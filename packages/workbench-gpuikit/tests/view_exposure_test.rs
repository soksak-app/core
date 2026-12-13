//! The requests of the exposure for the entries that the views of a window registered: the choice of the view that answers a request
//! and the answer of a forward ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface),
//! [relay](../../../docs/spec/exposure.md#relay)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    placement::{Held, SurfaceKind},
    registry::{FAILED, Refusal, UNREGISTERED},
    requests::{change, reply},
    shell::{Model, Project},
    view_calls::{Registration, not_served},
    view_exposure::{applied_origin, forward, forwarded, in_window, kind_of, surfaces_status},
};

/// model returns a window that shows the project p, whose active space holds the card a with the tabs a1 and a2, a1 active, and
/// the card b with the tab b1, the focused card focused, and whose views registered entries; the plugin notes declares the
/// status notes.state and the element notes.editor.
fn model(focused: Option<&str>, entries: &[(&str, &str, &str)]) -> Model {
    model_of(&["a1", "a2"], focused, entries)
}

/// model_of returns the window of [model] whose card a holds the tabs a_tabs, the first active.
fn model_of(a_tabs: &[&str], focused: Option<&str>, entries: &[(&str, &str, &str)]) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"status": [{"name": "notes.state"}], "element": [{"name": "notes.editor"}]},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let card = |card: &str, tabs: &[&str]| {
        json!({"card": card, "data": {"activeId": tabs[0], "tabs": tabs.iter()
            .map(|tab| json!({"id": tab, "plugin": "notes", "title": tab, "role": null}))
            .collect::<Vec<Value>>()}})
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", a_tabs)},
        {"share": 0.5, "node": card("b", &["b1"])},
    ]}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "s1", "layout": {"state": state, "leader": "a", "lastCard": 1, "focusedId": focused}}],
        }),
    }];
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    model.registrations = entries
        .iter()
        .map(|(surface, kind, name)| Registration {
            surface: surface.to_string(),
            generation: 1,
            kind: kind.to_string(),
            name: name.to_string(),
        })
        .collect();
    model
}

fn unregistered(message: &str) -> Result<Option<String>, Refusal> {
    Err(Refusal {
        code: UNREGISTERED,
        message: message.to_string(),
    })
}

#[test]
fn a_request_names_the_kind_of_its_entry() {
    assert_eq!(kind_of("status.watch"), Some("status"));
    assert_eq!(kind_of("command.run"), Some("command"));
    assert_eq!(kind_of("element.act"), Some("element"));
    assert_eq!(kind_of("exposure.list"), None);
}

/// A request without surface goes to the active tab of the focused card, then to the first visible surface, then to the latest
/// registration of the name.
#[test]
fn a_request_without_surface_goes_to_the_focused_tab_then_a_visible_surface_then_the_latest_registration()
 {
    let entries = [
        ("b1", "status", "notes.state"),
        ("a1", "status", "notes.state"),
        ("a2", "status", "notes.state"),
    ];
    let get = json!({"name": "notes.state"});
    let visible = ["b1".to_string(), "a1".to_string()];
    assert_eq!(
        model(Some("a"), &entries).forward_target("status.get", &get, &visible),
        Ok(Some("a1".to_string()))
    );
    assert_eq!(
        model(Some("b"), &entries).forward_target("status.watch", &get, &[]),
        Ok(Some("b1".to_string()))
    );
    assert_eq!(
        model(None, &entries).forward_target("status.get", &get, &visible),
        Ok(Some("b1".to_string()))
    );
    assert_eq!(
        model(None, &entries).forward_target("status.get", &get, &[]),
        Ok(Some("a2".to_string()))
    );
    assert_eq!(
        model(Some("a"), &entries[2..]).forward_target("status.unwatch", &get, &[]),
        Ok(Some("a2".to_string())),
        "the focused tab did not register the name"
    );
}

/// service_model returns the window of model whose plugin notes also declares a service, `service/main/notes`.
fn service_model(entries: &[(&str, &str, &str)]) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "service": {"page": "service.html"},
        "exposes": {"status": [{"name": "notes.state"}], "element": [{"name": "notes.editor"}]},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut window = model(Some("a"), entries);
    window.plugins = Model::declared("main", &environment, &[notes])
        .expect("the declared model")
        .plugins;
    window
}

/// A request without surface for a name of a plugin goes to the service of the plugin when the service registered it, also while
/// the focused tab registered it; a request that names the tab goes to the tab, and the service answers no name that its plugin
/// does not declare ([services](../../../docs/spec/plugins.md#services)).
// contract: service.answers-without-surface
#[test]
fn a_request_without_surface_goes_to_the_service_of_the_plugin_first() {
    let service = "service/main/notes";
    let get = json!({"name": "notes.state"});
    let visible = ["a1".to_string()];
    let both = [
        ("a1", "status", "notes.state"),
        (service, "status", "notes.state"),
    ];
    assert_eq!(
        service_model(&both).forward_target("status.get", &get, &visible),
        Ok(Some(service.to_string()))
    );
    assert_eq!(
        service_model(&both).forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": "a1"}),
            &visible
        ),
        Ok(Some("a1".to_string())),
        "a request that names the tab takes the tab"
    );
    assert_eq!(
        service_model(&both[..1]).forward_target("status.get", &get, &visible),
        Ok(Some("a1".to_string())),
        "a service that did not register the name leaves it to the tab"
    );
    assert_eq!(
        service_model(&[(service, "command", "core.surface.hit")]).forward_target(
            "command.run",
            &json!({"name": "core.surface.hit"}),
            &visible
        ),
        unregistered("command core.surface.hit is not registered"),
        "the service answers only the names of its plugin without surface"
    );
}

/// A request with surface goes to that surface when it registered the name, and is refused with 1002 otherwise; a name of the views
/// that no view registered is refused with 1002, and a name that no view declares is left to the window.
#[test]
fn a_request_with_surface_goes_to_that_surface_and_an_unregistered_name_is_refused() {
    let entries = [
        ("a1", "status", "notes.state"),
        ("a2", "command", "core.surface.hit"),
    ];
    let window = model(Some("a"), &entries);
    assert_eq!(
        window.forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": "a1"}),
            &[]
        ),
        Ok(Some("a1".to_string()))
    );
    assert_eq!(
        window.forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": "b1"}),
            &[]
        ),
        unregistered("surface b1 has not registered status notes.state")
    );
    assert_eq!(
        window.forward_target(
            "command.run",
            &json!({"name": "core.surface.hit", "params": {"x": 1, "y": 1}}),
            &[]
        ),
        Ok(Some("a2".to_string()))
    );
    assert_eq!(
        window.forward_target(
            "status.get",
            &json!({"name": "notes.state", "surface": 1}),
            &[]
        ),
        Ok(None),
        "the window refuses a surface of another type"
    );
    assert_eq!(
        model(Some("a"), &[]).forward_target("status.get", &json!({"name": "notes.state"}), &[]),
        unregistered("status notes.state is not registered")
    );
    assert_eq!(
        model(Some("a"), &[]).forward_target(
            "status.get",
            &json!({"name": "core.surface.document"}),
            &[]
        ),
        unregistered("status core.surface.document is not registered")
    );
    assert_eq!(
        window.forward_target("status.get", &json!({"name": "core.grid"}), &[]),
        Ok(None)
    );
    assert_eq!(
        window.forward_target("exposure.list", &json!({"name": "notes.state"}), &[]),
        Ok(None)
    );
}

/// An element request for an element of a view goes to the view, and the rectangle of its answer moves by the applied origin of
/// the view into window points, with the document origin of the window ([methods](../../../docs/spec/exposure.md#methods)).
#[test]
fn an_element_request_goes_to_its_view_and_its_rectangle_takes_the_origin_of_the_view() {
    let window = model(Some("a"), &[("a1", "element", "notes.editor")]);
    assert_eq!(
        window.forward_target("element.act", &json!({"name": "notes.editor"}), &[]),
        Ok(Some("a1".to_string()))
    );
    let held = held();
    assert_eq!(applied_origin(&held, "a1"), Ok((10., 40.)));
    assert_eq!(
        applied_origin(&held, "z9"),
        Err("surface z9 has no applied frame".to_string())
    );
    assert_eq!(
        in_window(
            json!({"x": 2.5, "y": 3, "width": 20, "height": 8, "zoom": 1, "role": "textbox", "document": {"x": 7, "y": 7}}),
            (10., 40.)
        ),
        Ok(
            json!({"x": 12.5, "y": 43.0, "width": 20, "height": 8, "zoom": 1, "role": "textbox", "document": {"x": 0, "y": 0}})
        )
    );
    assert_eq!(
        in_window(json!({"width": 1}), (10., 40.)),
        Err(
            "element.rect of a view answered {\"width\":1}, not a rectangle with x and y"
                .to_string()
        )
    );
}

/// held returns the placement of the visible surface a1 at (10, 40) and of the surface c1 of another space, which stays in the
/// placement as invisible with the frames of its last slot.
fn held() -> Held {
    let placed = |id: &str, x: f64, visible: bool| {
        json!({"id": id, "x": x, "y": 40., "w": 300., "h": 200., "visible": visible, "dim": false, "plugin": "notes",
            "composition": {"kind": "view", "page": "index.html"}, "programs": []})
    };
    Held {
        surfaces: vec![placed("a1", 10., true), placed("c1", 400., false)],
        frames: [
            (
                "a1".to_string(),
                json!({"x": 10.25, "y": 40., "w": 299.5, "h": 200.}),
            ),
            (
                "c1".to_string(),
                json!({"x": 400., "y": 40., "w": 300., "h": 200.}),
            ),
        ]
        .into_iter()
        .collect(),
        ..Held::default()
    }
}

/// A tab is a tab whatever its id holds: the window tells its kind from the tabs that it holds, so a request without surface for a
/// name that its view alone registered goes to it, `core.surfaces` reports it with `kind` `tab`, and its view is served `tab.*`
/// ([surface ids](../../../docs/spec/exposure.md#surface-ids)).
// contract: exposure.surface-id-is-opaque
#[test]
fn a_tab_is_a_tab_whatever_its_id_holds() {
    for id in [
        "a/1",
        "s1/left/notes.tree",
        "service/main/notes",
        "overlay/b1/notes.lens",
        "dialog/main/notes/ask",
    ] {
        let window = model_of(&[id], None, &[(id, "status", "notes.state")]);
        assert_eq!(
            window.surface_kind(id),
            SurfaceKind::Tab,
            "the kind of {id}"
        );
        assert_eq!(
            not_served(window.surface_kind(id), "tab.title"),
            None,
            "tab.title of {id}"
        );
        assert_eq!(
            window.forward_target("status.get", &json!({"name": "notes.state"}), &[]),
            Ok(Some(id.to_string())),
            "a request without surface for the status of {id}"
        );
        let held = Held {
            surfaces: vec![
                json!({"id": id, "x": 0., "y": 40., "w": 300., "h": 200., "visible": true, "dim": false,
                "plugin": "notes", "composition": {"kind": "view", "page": "index.html"}, "programs": []}),
            ],
            ..Held::default()
        };
        assert_eq!(
            surfaces_status(&window, &held)[0]["kind"],
            "tab",
            "core.surfaces of {id}"
        );
    }
}

/// `core.surfaces` lists each surface of the placement as a tab surface of a view with its frames and its registered entries in
/// sorted order ([plugin processes](../../../docs/spec/exposure.md#plugin-processes)).
#[test]
fn the_surfaces_status_lists_the_placement_with_its_frames_and_registered_entries() {
    let window = model(
        Some("a"),
        &[
            ("a1", "status", "notes.state"),
            ("a1", "element", "notes.editor"),
            ("c1", "status", "notes.state"),
        ],
    );
    let entry = |id: &str, visible: bool, declared: Value, applied: Value, exposes: Value| {
        json!({"surface": id, "plugin": "notes", "kind": "tab", "sidebar": null, "dialog": null, "composition": "view",
            "state": "loaded", "visible": visible, "dim": false, "declared": declared, "applied": applied,
            "placeholder": null, "exposes": exposes, "status": {"phase": "ready", "error": null}})
    };
    assert_eq!(
        surfaces_status(&window, &held()),
        json!([
            entry(
                "a1",
                true,
                json!({"x": 10.25, "y": 40., "w": 299.5, "h": 200.}),
                json!({"x": 10., "y": 40., "w": 300., "h": 200.}),
                json!(["element notes.editor", "status notes.state"])
            ),
            entry(
                "c1",
                false,
                json!({"x": 400., "y": 40., "w": 300., "h": 200.}),
                json!({"x": 400., "y": 40., "w": 300., "h": 200.}),
                json!(["status notes.state"])
            ),
        ])
    );
}

/// `core.surfaces` lists a section surface with the kind `section` and the sidebar of the section that the window seats it for, which
/// its start values name, and not from the form of its id ([sections](../../../docs/spec/plugins.md#sections)).
#[test]
fn the_surfaces_status_lists_a_section_with_its_sidebar() {
    let window = model(Some("a"), &[]);
    let section = "section/window-left/notes.files";
    let mut held = Held {
        surfaces: vec![
            json!({"id": section, "x": 0., "y": 40., "w": 200., "h": 300., "visible": true, "dim": false,
                "plugin": "notes", "composition": {"kind": "view", "page": "files.html"}, "programs": {}}),
        ],
        ..Held::default()
    };
    held.starts.insert(
        section.to_string(),
        json!({"params": null, "origin": {"directory": null}, "project": null, "dialog": null,
            "section": {"id": "notes.files", "sidebar": "window-left", "card": null}}),
    );
    let listed = surfaces_status(&window, &held);
    assert_eq!(
        (&listed[0]["kind"], &listed[0]["sidebar"]),
        (&json!("section"), &json!("window-left")),
        "core.surfaces lists {listed}"
    );
}

/// `core.surfaces` lists a mounted spec surface with the composition `spec` and no applied frame, because the workbench draws it
/// ([plugin processes](../../../docs/spec/exposure.md#plugin-processes)).
// contract: surfaces.spec-row
#[test]
fn the_surfaces_status_lists_a_mounted_spec_surface() {
    let mut window = model(Some("a"), &[]);
    window
        .spec_surfaces
        .insert("tab-room".into(), ("notes".into(), None));
    let listed = surfaces_status(&window, &Held::default());
    let row = &listed[0];
    assert_eq!(
        (
            &row["surface"],
            &row["plugin"],
            &row["kind"],
            &row["composition"],
            &row["applied"],
            &row["status"]
        ),
        (
            &json!("tab-room"),
            &json!("notes"),
            &json!("tab"),
            &json!("spec"),
            &json!(null),
            &json!({"phase": "ready", "error": null})
        ),
        "core.surfaces lists {listed}"
    );
}

/// `core.surfaces` lists the service of a plugin with the kind `service`, `visible` false, no sidebar, no dialog and no declared
/// frame, because no slot holds it ([services](../../../docs/spec/plugins.md#services)).
// contract: service.one-per-window
#[test]
fn the_surfaces_status_lists_a_service_as_a_surface_that_is_not_visible() {
    let service = "service/main/notes";
    let window = service_model(&[(service, "status", "notes.state")]);
    let held = Held {
        surfaces: vec![
            json!({"id": service, "x": 0., "y": 0., "w": 0., "h": 0., "visible": false, "dim": false, "plugin": "notes",
                "composition": {"kind": "view", "page": "service.html"}, "programs": {}}),
        ],
        ..Held::default()
    };
    assert_eq!(
        surfaces_status(&window, &held),
        json!([{"surface": service, "plugin": "notes", "kind": "service", "sidebar": null, "dialog": null,
            "composition": "view", "state": "loaded", "visible": false, "dim": false, "declared": null,
            "applied": {"x": 0., "y": 0., "w": 0., "h": 0.}, "placeholder": null, "exposes": ["status notes.state"],
            "status": {"phase": "ready", "error": null}}])
    );
}

/// overlay_model returns the window of model with the focused card a and the entries entries, whose plugin lens declares the tab
/// overlay lens.gui and the status lens.state, and whose tab a1 shows lens.gui.
fn overlay_model(entries: &[(&str, &str, &str)]) -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"status": [{"name": "notes.state"}]},
    });
    let lens = json!({
        "id": "lens", "name": "Lens",
        "tabOverlays": [{"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "gui.html"}}],
        "exposes": {"status": [{"name": "lens.state"}]},
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut window = model(Some("a"), entries);
    window.plugins = Model::declared("main", &environment, &[notes, lens])
        .expect("the declared model")
        .plugins;
    window.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]
        ["tabs"][0]["overlay"] = json!("lens.gui");
    window
}

/// An entry that the view of a tab overlay registers is an entry of the overlay surface of the plugin that declares the overlay:
/// `core.surfaces` lists it in the `exposes` of the overlay with the kind `overlay`, and a request without surface goes to the
/// overlay that the active tab of the focused card shows before the tab ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
// contract: tab-overlay.registers-its-entries
#[test]
fn a_tab_overlay_registers_its_entries_as_a_surface_of_its_plugin() {
    let overlay = "overlay/a1/lens.gui";
    let entries = [
        (overlay, "status", "lens.state"),
        (overlay, "status", "notes.state"),
        ("a1", "status", "notes.state"),
    ];
    let window = overlay_model(&entries);
    let held = Held {
        surfaces: vec![
            json!({"id": overlay, "x": 0., "y": 40., "w": 100., "h": 50., "visible": true, "dim": false, "plugin": "lens",
                "composition": {"kind": "view", "page": "gui.html"}, "programs": {}}),
        ],
        ..Held::default()
    };
    assert_eq!(
        surfaces_status(&window, &held),
        json!([{"surface": overlay, "plugin": "lens", "kind": "overlay", "sidebar": null, "dialog": null,
            "composition": "view", "state": "loaded", "visible": true, "dim": false, "declared": null,
            "applied": {"x": 0., "y": 40., "w": 100., "h": 50.}, "placeholder": null,
            "exposes": ["status lens.state", "status notes.state"],
            "status": {"phase": "ready", "error": null}}])
    );
    assert_eq!(
        window.forward_target("status.get", &json!({"name": "lens.state"}), &[]),
        Ok(Some(overlay.to_string())),
        "a name that only the plugin of the overlay declares"
    );
    assert_eq!(
        window.forward_target("status.get", &json!({"name": "notes.state"}), &[]),
        Ok(Some(overlay.to_string())),
        "the shown overlay comes before its tab"
    );
    assert_eq!(
        overlay_model(&entries[2..]).forward_target(
            "status.get",
            &json!({"name": "notes.state"}),
            &[]
        ),
        Ok(Some("a1".to_string())),
        "an overlay that did not register the name leaves it to the tab"
    );
}

/// The forward of a request is the origin of the forward, and its answer is the result or the refusal of the view.
#[test]
fn a_forward_answers_the_result_or_the_refusal_of_the_view() {
    assert_eq!(
        forward("a1", 7, "status.get", &json!({"name": "notes.state"})),
        json!({"surface": "a1", "method": "status.get", "params": {"name": "notes.state"}, "origin": 7})
    );
    assert_eq!(
        forwarded(Ok(json!({"result": {"a": 1}}))),
        Ok(json!({"a": 1}))
    );
    assert_eq!(
        forwarded(Ok(
            json!({"error": {"code": 1003, "message": "surface a1 closed"}})
        )),
        Err(Refusal {
            code: 1003,
            message: "surface a1 closed".to_string()
        })
    );
    assert_eq!(
        forwarded(Ok(json!({"x": 1}))),
        Err(Refusal {
            code: FAILED,
            message: "exposureForward answered {\"x\":1}, not {result} or {error}".to_string()
        })
    );
    assert_eq!(
        forwarded(Err("the window closed".to_string())),
        Err(Refusal {
            code: FAILED,
            message: "the window closed".to_string()
        })
    );
}

// contract: exposure.relay.number-text
#[test]
fn the_reply_and_the_changed_value_write_each_number_as_the_page_writes_it() {
    let value =
        json!({"size": 190.0, "share": 0.5, "zero": -0.0, "large": 1e21, "list": [240.0, 1]});
    assert_eq!(
        reply(7, &Ok(value.clone())),
        json!(
            r#"{"id":7,"result":{"size":190,"share":0.5,"zero":0,"large":1e+21,"list":[240,1]}}"#
        )
    );
    assert_eq!(
        change("core.grid", None, &value),
        json!({"name": "core.grid", "value": r#"{"size":190,"share":0.5,"zero":0,"large":1e+21,"list":[240,1]}"#})
    );
}

/// An element of a mounted spec surface is registered by core from the drawn tree of the surface, so the window answers a request for
/// it, whether the request names the spec surface or none, and forwards it to no view; a name that the spec surface does not draw is
/// still refused for that surface, and a request that names another surface for a drawn spec name goes the way of a view entry
/// ([elements of a spec surface](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
#[test]
fn the_window_answers_an_element_of_a_mounted_spec_surface() {
    let mut window = model(Some("a"), &[]);
    window
        .spec_elements
        .insert("a1".to_string(), vec!["notes.editor".to_string()]);
    let visible = ["a1".to_string()];
    for params in [
        json!({"name": "notes.editor", "surface": "a1"}),
        json!({"name": "notes.editor"}),
    ] {
        for method in ["element.rect", "element.act"] {
            assert_eq!(
                window.forward_target(method, &params, &visible),
                Ok(None),
                "{method} {params} goes to a view"
            );
        }
    }
    assert_eq!(
        window.forward_target(
            "element.rect",
            &json!({"name": "notes.editor", "surface": "b1"}),
            &visible
        ),
        unregistered("surface b1 has not registered element notes.editor"),
        "a request that names a surface that draws no spec tree is answered as a view entry"
    );
    assert_eq!(
        window.forward_target("status.get", &json!({"name": "notes.state", "surface": "a1"}), &visible),
        unregistered("surface a1 has not registered status notes.state"),
        "a status of a spec surface is no element of its tree"
    );
}
