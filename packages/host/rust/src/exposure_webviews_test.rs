use super::*;

// contract: window.facts.modal-order-is-above-every-webview
#[test]
fn modal_order_is_above_every_native_surface_and_webview() {
    // Two native surfaces have the orders 0 and 1, and five web views have the orders 0 to 4.
    assert_eq!(modal_order(2, 5), 7);
}

// contract: window.facts.modal-order-is-above-every-webview
#[test]
fn modal_order_is_above_the_first_webview_without_native_surfaces() {
    // Without native surfaces, a document region at web view index 0 has order 0, so the modal must have an order above 0.
    for webviews in 1..=5 {
        for index in 0..webviews {
            let order = modal_order(0, webviews);
            assert!(
                order > index,
                "modal order {order} with no native surface and {webviews} web views, want above the web view index {index}"
            );
        }
    }
}

// contract: window.facts.document-reports-its-blur
#[test]
fn window_document_reports_its_native_blur() {
    let view = |blurred: bool| {
        json!({"view": 7, "x": 0, "y": 0, "width": 0, "height": 0, "hidden": false,
        "focused": false, "process": 0, "blurred": blurred})
    };
    let entry = window_document("tab-a", "page", 2, &view(true)).unwrap();
    assert_eq!(
        entry["blurred"],
        json!(true),
        "document entry {entry} of a blurred web view"
    );
    let entry = window_document("tab-a", "page", 2, &view(false)).unwrap();
    assert_eq!(
        entry["blurred"],
        json!(false),
        "document entry {entry} of a web view without a filter"
    );
}

// contract: window.facts.webview-process
#[test]
fn window_document_reports_the_process_of_its_webview() {
    let mut view = json!({"view": 7, "x": 0, "y": 0, "width": 0, "height": 0, "hidden": false,
        "focused": false, "process": 902, "blurred": false});
    let entry = window_document("tab-a", "page", 2, &view).unwrap();
    assert_eq!(
        entry["process"],
        json!(902),
        "document entry {entry} of a web view of the process 902"
    );
    view.as_object_mut().unwrap().remove("process");
    let failure = window_document("tab-a", "page", 2, &view).unwrap_err();
    assert_eq!(
        failure.message, "webview facts missing process",
        "document entry of a web view without a process"
    );
}

// contract: window.facts.webview-process
#[test]
fn window_facts_without_a_page_process_are_refused() {
    assert_eq!(
        window_page_process(&json!({"pageProcess": 4321}), true),
        Ok(Some(4321))
    );
    assert_eq!(
        window_page_process(&json!({}), true),
        Err("window facts missing pageProcess".to_string())
    );
    assert_eq!(
        window_page_process(&json!({"pageProcess": null}), false),
        Err("window facts missing pageProcess".to_string())
    );
}

// contract: exposure.window.frame-counters-are-null
#[test]
fn window_frame_counters_are_null_because_webkit_draws_the_workbench() {
    let declarations = host_declarations();
    let window = declarations["status"]
        .as_array()
        .unwrap()
        .iter()
        .find(|status| status["name"] == "host.window")
        .expect("the host.window declaration");
    let properties = &window["schema"]["properties"];
    let window_of_page = crate::test_framework::application()
        .window_of(Arc::new(crate::test_framework::FixtureFrontend::with_page()));
    let counters = window_frame_counters(&window_of_page);
    for (name, schema) in [
        ("frames", json!(["integer", "null"])),
        ("commandBuffers", json!(["integer", "null"])),
        ("settled", json!(["boolean", "null"])),
    ] {
        assert_eq!(
            properties[name]["type"], schema,
            "host.window declares {name} as {}",
            properties[name]
        );
        assert_eq!(
            counters.get(name),
            Some(&Value::Null),
            "host.window {name} in {counters:?}"
        );
    }
    assert_eq!(
        properties["regions"]["items"]["properties"]["presentedFrames"]["type"],
        json!("integer"),
        "host.window declares the region member presentedFrames"
    );
}

/// A window whose workbench the host draws reports the counters of its frames in host.window.
// contract: window.frames.counts-frames-and-reports-settled
#[test]
fn window_frame_counters_are_the_counts_of_a_window_whose_workbench_the_host_draws() {
    let frames = Arc::new(crate::window_frames::WindowFrames::new("counted-probe"));
    frames.frame(&crate::window_frames::FrameRecord {
        outcome: "immediate",
        command_buffer: true,
        ..Default::default()
    });
    let window = crate::test_framework::application().window_of(Arc::new(
        crate::test_framework::FixtureFrontend::with_frames(Arc::clone(&frames)),
    ));
    assert_eq!(
        Value::Object(window_frame_counters(&window)),
        json!({"frames": 1, "commandBuffers": 1, "settled": true})
    );
}

// The main web view of a Linux window lies below the menu bar of the window, so the host adds its place in the window facts to
// the document origin that the main page answers, and a press at the rectangle in window coordinates hits the element.
// contract: exposure.element-rect.main-web-view-origin
#[test]
fn element_rect_adds_the_origin_of_the_main_webview() {
    let facts = json!({"webviews": [
        {"view": 3, "x": 40, "y": 60, "width": 200, "height": 100, "main": false},
        {"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true},
    ]});
    for (name, reply, want) in [
        (
            "the main document",
            json!({"x": 10, "y": 20, "width": 30, "height": 40, "zoom": 1, "role": "button", "document": {"x": 0, "y": 0}}),
            json!({"x": 10, "y": 20, "width": 30, "height": 40, "zoom": 1, "role": "button", "document": {"x": 0.0, "y": 24.0}}),
        ),
        (
            "a native modal",
            json!({"x": 4, "y": 8, "width": 30, "height": 40, "zoom": 1, "role": null, "document": {"x": 100, "y": 50}}),
            json!({"x": 4, "y": 8, "width": 30, "height": 40, "zoom": 1, "role": null, "document": {"x": 100.0, "y": 74.0}}),
        ),
    ] {
        assert_eq!(
            element_rect_in_window(reply, &facts),
            Ok(want),
            "element.rect of {name} in the window"
        );
    }
}

// contract: exposure.element-rect.main-web-view-origin
#[test]
fn element_rect_without_a_document_origin_or_a_main_webview_is_refused() {
    let facts = json!({"webviews": [{"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true}]});
    for reply in [
        json!({"x": 10, "y": 20, "width": 30, "height": 40, "zoom": 1, "role": "button"}),
        json!({"x": 10, "y": 20, "width": 30, "height": 40, "zoom": 1, "role": "button", "document": null}),
        json!({"x": 10, "y": 20, "width": 30, "height": 40, "zoom": 1, "role": "button", "document": {"x": 0}}),
    ] {
        assert_eq!(
            element_rect_in_window(reply.clone(), &facts),
            Err("page element.rect has no document origin".to_string()),
            "element.rect {reply}"
        );
    }
    let reply = json!({"x": 10, "y": 20, "width": 30, "height": 40, "zoom": 1, "role": "button", "document": {"x": 0, "y": 0}});
    for facts in [
        json!({"webviews": []}),
        json!({"webviews": [{"view": 3, "x": 0, "y": 24, "width": 800, "height": 576, "main": false}]}),
    ] {
        assert_eq!(
            element_rect_in_window(reply.clone(), &facts),
            Err("window facts list no main web view".to_string()),
            "element.rect with the facts {facts}"
        );
    }
}

// The main page answers the rect of each item of a window snapshot in the coordinates of its own page, so the host adds the place
// of the main web view in the window facts to each item rect, and a press at an item rect in window coordinates hits the element.
// contract: exposure.snapshot.main-web-view-origin
#[test]
fn snapshot_items_add_the_origin_of_the_main_webview() {
    let facts = json!({"webviews": [
        {"view": 3, "x": 40, "y": 60, "width": 200, "height": 100, "main": false},
        {"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true},
    ]});
    let reply = json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
        {"owner": "core", "status": [{"name": "core.a", "value": 1}], "commands": [], "element": [
            {"name": "core.button", "items": [{"index": 0, "role": "button", "rect": {"x": 10, "y": 20, "width": 30, "height": 40}, "inert": false}]},
            {"name": "core.none", "items": []},
        ]},
        {"owner": "surface", "surface": "tab-aaaaaa", "error": 1003, "status": [], "commands": [], "element": []},
        {"owner": "surface", "surface": "tab-bbbbbb", "status": [], "commands": [], "element": [
            {"name": "probe.row", "items": [
                {"index": 0, "rect": {"x": 300, "y": 100, "width": 50, "height": 10}},
                {"index": 2, "rect": {"x": 300, "y": 110.5, "width": 50, "height": 10}},
            ]},
        ]},
    ]});
    let want = json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
        {"owner": "core", "status": [{"name": "core.a", "value": 1}], "commands": [], "element": [
            {"name": "core.button", "items": [{"index": 0, "role": "button", "rect": {"x": 10.0, "y": 44.0, "width": 30, "height": 40}, "inert": false}]},
            {"name": "core.none", "items": []},
        ]},
        {"owner": "surface", "surface": "tab-aaaaaa", "error": 1003, "status": [], "commands": [], "element": []},
        {"owner": "surface", "surface": "tab-bbbbbb", "status": [], "commands": [], "element": [
            {"name": "probe.row", "items": [
                {"index": 0, "rect": {"x": 300.0, "y": 124.0, "width": 50, "height": 10}},
                {"index": 2, "rect": {"x": 300.0, "y": 134.5, "width": 50, "height": 10}},
            ]},
        ]},
    ]});
    assert_eq!(
        snapshot_in_window(reply, &facts),
        Ok(want),
        "exposure.snapshot in the window"
    );
}

// contract: exposure.snapshot.main-web-view-origin
#[test]
fn snapshot_without_items_an_item_rect_or_a_main_webview_is_refused() {
    let facts = json!({"webviews": [{"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true}]});
    let snapshot = |entry: Value| {
        json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
            {"owner": "core", "status": [], "commands": [], "element": [entry]},
        ]})
    };
    for (entry, want) in [
        (
            json!({"name": "core.button"}),
            "page exposure.snapshot element core.button has no items",
        ),
        (
            json!({"name": "core.button", "items": null}),
            "page exposure.snapshot element core.button has no items",
        ),
        (
            json!({"name": "core.button", "items": [{"index": 0}]}),
            "page exposure.snapshot element core.button has an item without a rect origin",
        ),
        (
            json!({"name": "core.button", "items": [{"index": 0, "rect": null}]}),
            "page exposure.snapshot element core.button has an item without a rect origin",
        ),
        (
            json!({"name": "core.button", "items": [{"index": 0, "rect": {"x": 1, "width": 2, "height": 3}}]}),
            "page exposure.snapshot element core.button has an item without a rect origin",
        ),
    ] {
        assert_eq!(
            snapshot_in_window(snapshot(entry.clone()), &facts),
            Err(want.to_string()),
            "exposure.snapshot element {entry}"
        );
    }
    let reply = snapshot(
        json!({"name": "core.button", "items": [{"index": 0, "rect": {"x": 1, "y": 2, "width": 3, "height": 4}}]}),
    );
    for facts in [
        json!({"webviews": []}),
        json!({"webviews": [{"view": 3, "x": 0, "y": 24, "width": 800, "height": 576, "main": false}]}),
    ] {
        assert_eq!(
            snapshot_in_window(reply.clone(), &facts),
            Err("window facts list no main web view".to_string()),
            "exposure.snapshot with the facts {facts}"
        );
    }
}

// The main page answers the frames of the layout of a window snapshot in the coordinates of its own page, so the host adds the
// place of the main web view in the window facts to the frame of each split, card and group card of the layout, and the frames
// are in window points as the item rects are.
// contract: exposure.snapshot.layout-main-web-view-origin
#[test]
fn snapshot_layout_frames_add_the_origin_of_the_main_webview() {
    let facts = json!({"webviews": [
        {"view": 3, "x": 40, "y": 60, "width": 200, "height": 100, "main": false},
        {"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true},
    ]});
    let frame = |x: f64, y: f64, width: f64, height: f64| json!({"x": x, "y": y, "width": width, "height": height});
    // layout is a row of a content card and a group card that holds a column of two content cards, with top the top edge of the
    // row and of its cards, inner the top edge of the column and of its first card and lower the top edge of its second card.
    let layout = |top: f64, inner: f64, lower: f64| {
        json!({"space": "spc-aaaaaa", "focused": "crd-aaaaaa", "root": {
            "direction": "row", "size": 1, "frame": frame(4.0, top, 792.0, 500.0), "children": [
                {"card": "crd-aaaaaa", "size": 0.5, "frame": frame(4.0, top, 394.0, 500.0), "tabs": []},
                {"card": "crd-gggggg", "size": 0.5, "frame": frame(402.0, top, 394.0, 500.0), "leader": false,
                    "group": {"name": "G", "level": 1, "leader": true, "root": {
                        "direction": "column", "size": 1, "frame": frame(402.0, inner, 394.0, 470.0), "children": [
                            {"card": "crd-bbbbbb", "size": 0.5, "frame": frame(402.0, inner, 394.0, 233.0),
                                "parent": "crd-gggggg", "leader": true, "tabs": []},
                            {"card": "crd-cccccc", "size": 0.5, "frame": frame(402.0, lower, 394.0, 233.0),
                                "parent": "crd-gggggg", "tabs": []},
                        ]}}},
            ]},
            "groups": [{"card": "crd-gggggg", "name": "G", "level": 1, "leader": true, "leading": false,
                "frame": frame(402.0, top, 394.0, 500.0), "members": ["crd-bbbbbb", "crd-cccccc"]}]})
    };
    let snapshot =
        |layout: Value| json!({"layout": layout, "plugins": [], "unregistered": [], "groups": []});
    let empty = json!({"space": "spc-aaaaaa", "focused": null, "root": null, "groups": []});
    for (reply, want) in [
        (
            snapshot(layout(40.0, 70.0, 307.5)),
            snapshot(layout(64.0, 94.0, 331.5)),
        ),
        (snapshot(Value::Null), snapshot(Value::Null)),
        (snapshot(empty.clone()), snapshot(empty)),
    ] {
        assert_eq!(
            snapshot_in_window(reply, &facts),
            Ok(want),
            "exposure.snapshot in the window"
        );
    }
}

// contract: exposure.snapshot.layout-main-web-view-origin
#[test]
fn snapshot_layout_without_a_frame_origin_is_refused() {
    let facts = json!({"webviews": [{"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true}]});
    let snapshot =
        |layout: Value| json!({"layout": layout, "plugins": [], "unregistered": [], "groups": []});
    let frame = json!({"x": 0, "y": 0, "width": 10, "height": 10});
    let card = json!({"card": "crd-aaaaaa", "size": 1, "frame": frame, "tabs": []});
    let space = |root: Value, groups: Value| json!({"space": "spc-aaaaaa", "focused": null, "root": root, "groups": groups});
    for (layout, want) in [
        (
            json!([]),
            "page exposure.snapshot layout is [], not an object",
        ),
        (
            json!({"space": "spc-aaaaaa", "focused": null, "groups": []}),
            "page exposure.snapshot layout has no root",
        ),
        (
            json!({"space": "spc-aaaaaa", "focused": null, "root": card}),
            "page exposure.snapshot layout groups is null, not an array",
        ),
        (
            space(
                json!({"card": "crd-aaaaaa", "size": 1, "tabs": []}),
                json!([]),
            ),
            "page exposure.snapshot layout has a node without a frame origin",
        ),
        (
            space(
                json!({"card": "crd-aaaaaa", "size": 1, "frame": {"x": 0, "width": 10, "height": 10}, "tabs": []}),
                json!([]),
            ),
            "page exposure.snapshot layout has a node without a frame origin",
        ),
        (
            space(
                json!({"direction": "row", "size": 1, "frame": frame}),
                json!([]),
            ),
            "page exposure.snapshot layout has a split without children",
        ),
        (
            space(
                json!({"direction": "row", "size": 1, "frame": frame, "children": [
                    card, {"card": "crd-bbbbbb", "size": 0.5, "tabs": []},
                ]}),
                json!([]),
            ),
            "page exposure.snapshot layout has a node without a frame origin",
        ),
        (
            space(
                json!({"card": "crd-gggggg", "size": 1, "frame": frame, "leader": false,
                    "group": {"name": "G", "level": 1, "leader": true, "root": null}}),
                json!([]),
            ),
            "page exposure.snapshot layout has a group card without a root",
        ),
        (
            space(
                card.clone(),
                json!([{"card": "crd-gggggg", "name": "G", "members": []}]),
            ),
            "page exposure.snapshot layout has a group card without a frame origin",
        ),
    ] {
        assert_eq!(
            snapshot_in_window(snapshot(layout.clone()), &facts),
            Err(want.to_string()),
            "exposure.snapshot with the layout {layout}"
        );
    }
}

// The main page answers the frames of the cards of a plan of an arrangement in the coordinates of its own page, so the host adds the
// place of the main web view in the window facts to the frame of each card of the plan and of its proposal, and of each card of the
// result of an apply, as it does for the frames of the layout of a window snapshot.
// contract: exposure.layout-plan.main-web-view-origin
#[test]
fn layout_plan_frames_add_the_origin_of_the_main_webview() {
    let facts = json!({"webviews": [
        {"view": 3, "x": 40, "y": 60, "width": 200, "height": 100, "main": false},
        {"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true},
    ]});
    let card = |id: Value, x: f64, y: f64| json!({"card": id, "frame": {"x": x, "y": y, "width": 100, "height": 50}, "tabs": [], "active": 0, "group": null});
    let plan = |top: f64, proposal: Value| {
        json!({"feasible": false,
            "tree": {"direction": "row", "children": [{"tabs": [{"tab": "tab-aaaaaa"}]}, {"tabs": [{"plugin": "probe"}]}]},
            "cards": [card(json!("crd-aaaaaa"), 4.0, top), card(Value::Null, 108.0, top + 0.5)],
            "plane": {"width": 212, "height": 50}, "minimum": {"width": 200, "height": 40}, "kept": [], "closed": [],
            "reason": "small", "needed": {"width": 404, "height": 50}, "proposal": proposal})
    };
    let proposal = |top: f64| {
        json!({"tree": {"tabs": [{"tab": "tab-aaaaaa"}, {"plugin": "probe"}]},
            "cards": [card(json!("crd-aaaaaa"), 4.0, top)]})
    };
    let apply = |top: f64| {
        json!({"tree": {"tabs": [{"tab": "tab-aaaaaa"}]}, "cards": [card(json!("crd-aaaaaa"), 4.0, top)],
            "kept": [], "closed": []})
    };
    for (name, reply, want) in [
        (
            "core.layout.plan",
            plan(40.0, proposal(40.0)),
            plan(64.0, proposal(64.0)),
        ),
        (
            "core.layout.plan",
            plan(40.0, Value::Null),
            plan(64.0, Value::Null),
        ),
        ("core.layout.apply", apply(40.0), apply(64.0)),
    ] {
        assert_eq!(
            layout_plan_in_window(name, reply, &facts),
            Ok(want),
            "{name} in the window"
        );
    }
}

// contract: exposure.layout-plan.main-web-view-origin
#[test]
fn layout_plan_without_a_card_frame_origin_is_refused() {
    let facts = json!({"webviews": [{"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true}]});
    let card = json!({"card": "crd-aaaaaa", "frame": {"x": 4, "y": 40, "width": 792, "height": 500},
        "tabs": [], "active": 0, "group": null});
    for (name, reply, want) in [
        (
            "core.layout.plan",
            json!([]),
            "page core.layout.plan is [], not an object",
        ),
        (
            "core.layout.plan",
            json!({"cards": null, "proposal": null}),
            "page core.layout.plan has no cards",
        ),
        (
            "core.layout.apply",
            json!({"tree": null, "kept": [], "closed": []}),
            "page core.layout.apply has no cards",
        ),
        (
            "core.layout.plan",
            json!({"cards": [{"card": "crd-aaaaaa", "tabs": []}], "proposal": null}),
            "page core.layout.plan has a card without a frame origin",
        ),
        (
            "core.layout.apply",
            json!({"cards": [{"card": "crd-aaaaaa", "frame": {"y": 40, "width": 792, "height": 500}}]}),
            "page core.layout.apply has a card without a frame origin",
        ),
        (
            "core.layout.plan",
            json!({"cards": [card], "proposal": []}),
            "page core.layout.plan proposal is [], not an object",
        ),
        (
            "core.layout.plan",
            json!({"cards": [card], "proposal": {"tree": null}}),
            "page core.layout.plan proposal has no cards",
        ),
        (
            "core.layout.plan",
            json!({"cards": [card], "proposal": {"cards": [{"card": null, "frame": null}]}}),
            "page core.layout.plan proposal has a card without a frame origin",
        ),
    ] {
        assert_eq!(
            layout_plan_in_window(name, reply.clone(), &facts),
            Err(want.to_string()),
            "{name} {reply}"
        );
    }
    let reply = json!({"cards": [card], "proposal": null});
    for facts in [
        json!({"webviews": []}),
        json!({"webviews": [{"view": 3, "x": 0, "y": 24, "width": 800, "height": 576, "main": false}]}),
    ] {
        assert_eq!(
            layout_plan_in_window("core.layout.plan", reply.clone(), &facts),
            Err("window facts list no main web view".to_string()),
            "core.layout.plan with the facts {facts}"
        );
    }
}

// The main page states the declared and applied frames of core.surfaces in the coordinates of its own page, so the host adds the
// place of the main web view in the window facts to the x and y of each of them in a read, a change and a window snapshot of the
// status, and the frames are in window points as the rects of the elements are. A placeholder has no frames and a retained view
// has them null, so both pass unchanged.
// contract: exposure.surfaces.main-web-view-origin
#[test]
fn surfaces_frames_add_the_origin_of_the_main_webview() {
    let facts = json!({"webviews": [
        {"view": 3, "x": 40, "y": 60, "width": 200, "height": 100, "main": false},
        {"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true},
    ]});
    let surfaces = |x: Value, top: Value, lower: Value| {
        json!([
            {"surface": "tab-aaaaaa", "plugin": "probe", "visible": true, "dim": false,
                "declared": {"x": x, "y": top, "w": 394, "h": 500}, "applied": {"x": 4.5, "y": lower, "w": 394, "h": 500.5}, "kind": "tab"},
            {"surface": "tab-bbbbbb", "plugin": "gone", "visible": true, "placeholder": "missing", "kind": "tab"},
            {"surface": "tab-cccccc", "plugin": "probe", "visible": false, "dim": null, "declared": null, "applied": null, "kind": "tab"},
        ])
    };
    let page = surfaces(json!(4), json!(40), json!(40.5));
    let window = surfaces(json!(4.0), json!(64.0), json!(64.5));
    assert_eq!(
        surfaces_in_window(page.clone(), &facts),
        Ok(window.clone()),
        "core.surfaces in the window"
    );
    let snapshot = |core: Value, other: Value| {
        json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
            {"owner": "core", "status": [{"name": "core.a", "value": 1}, {"name": "core.surfaces", "value": core}], "commands": [], "element": []},
            {"owner": "surface", "surface": "tab-aaaaaa", "status": [{"name": "probe.a", "value": other}], "commands": [], "element": []},
        ]})
    };
    // Only the status core.surfaces of the main document moves; a status of a surface page is its own.
    assert_eq!(
        snapshot_in_window(snapshot(page.clone(), page.clone()), &facts),
        Ok(snapshot(window, page)),
        "exposure.snapshot in the window"
    );
    // A read of the status that failed in the snapshot carries an error and no value, and passes unchanged.
    let failed = json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
        {"owner": "core", "status": [{"name": "core.surfaces", "error": "failed"}], "commands": [], "element": []},
    ]});
    assert_eq!(
        snapshot_in_window(failed.clone(), &facts),
        Ok(failed),
        "exposure.snapshot in the window"
    );
}

// contract: exposure.surfaces.main-web-view-origin
#[test]
fn surfaces_without_a_frame_origin_is_refused() {
    let facts = json!({"webviews": [{"view": 5, "x": 0, "y": 24, "width": 800, "height": 576, "main": true}]});
    for (value, want) in [
        (json!({}), "page status core.surfaces is {}, not an array"),
        (
            json!([1]),
            "page status core.surfaces has the entry 1, not an object",
        ),
        (
            json!([{"surface": "tab-aaaaaa", "declared": {"x": 4, "w": 1, "h": 1}, "applied": null}]),
            "page status core.surfaces entry tab-aaaaaa has no declared origin",
        ),
        (
            json!([{"surface": "tab-aaaaaa", "declared": null, "applied": []}]),
            "page status core.surfaces entry tab-aaaaaa has no applied origin",
        ),
    ] {
        assert_eq!(
            surfaces_in_window(value.clone(), &facts),
            Err(want.to_string()),
            "core.surfaces {value}"
        );
        let snapshot = json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
            {"owner": "core", "status": [{"name": "core.surfaces", "value": value}], "commands": [], "element": []},
        ]});
        assert_eq!(
            snapshot_in_window(snapshot, &facts),
            Err(want.to_string()),
            "exposure.snapshot with core.surfaces {value}"
        );
    }
    for facts in [
        json!({"webviews": []}),
        json!({"webviews": [{"view": 3, "x": 0, "y": 24, "width": 800, "height": 576, "main": false}]}),
    ] {
        assert_eq!(
            surfaces_in_window(json!([]), &facts),
            Err("window facts list no main web view".to_string()),
            "core.surfaces with the facts {facts}"
        );
    }
}

/// facts_at returns window facts whose main web view lies at (x, y).
fn facts_at(x: f64, y: f64) -> Value {
    json!({"webviews": [{"view": 5, "x": x, "y": y, "width": 800, "height": 576, "main": true}]})
}

// Each sum of a page coordinate and the place of the main web view that JSON cannot carry is refused with the path of its member,
// never written as null (docs/spec/hosts.md#rules). f64::MAX + f64::MAX is Infinity.
#[test]
fn element_rect_refuses_a_document_origin_json_cannot_carry_with_its_path() {
    let reply = json!({"x": 0, "y": 0, "width": 1, "height": 1, "zoom": 1, "role": null, "document": {"x": 0, "y": f64::MAX}});
    assert_eq!(
        element_rect_in_window(reply, &facts_at(0.0, f64::MAX)),
        Err("document.y is Infinity, which JSON cannot carry".to_string())
    );
}

#[test]
fn snapshot_refuses_an_item_rect_json_cannot_carry_with_its_path() {
    let reply = json!({"layout": null, "plugins": [], "unregistered": [], "groups": [
        {"owner": "core", "status": [], "commands": [], "element": [
            {"name": "core.none", "items": []},
            {"name": "core.button", "items": [
                {"index": 0, "rect": {"x": 1, "y": 1, "width": 1, "height": 1}},
                {"index": 1, "rect": {"x": f64::MAX, "y": 1, "width": 1, "height": 1}},
            ]},
        ]},
    ]});
    assert_eq!(
        snapshot_in_window(reply, &facts_at(f64::MAX, 0.0)),
        Err(
            "groups[0].element[1].items[1].rect.x is Infinity, which JSON cannot carry".to_string()
        )
    );
}

#[test]
fn snapshot_refuses_a_layout_frame_json_cannot_carry_with_its_path() {
    let frame = |y: f64| json!({"x": 0, "y": y, "width": 10, "height": 10});
    let snapshot =
        |layout: Value| json!({"plugins": [], "unregistered": [], "groups": [], "layout": layout});
    for (layout, want) in [
        (
            json!({"root": {"direction": "row", "size": 1, "frame": frame(0.0), "children": [
                {"card": "crd-aaaaaa", "size": 0.5, "tabs": [], "frame": frame(0.0)},
                {"card": "crd-bbbbbb", "size": 0.5, "tabs": [], "frame": frame(f64::MAX)},
            ]}, "groups": []}),
            "layout.root.children[1].frame.y is Infinity, which JSON cannot carry",
        ),
        (
            json!({"root": {"card": "crd-gggggg", "size": 1, "frame": frame(0.0), "leader": false,
                "group": {"name": "G", "level": 1, "leader": true,
                    "root": {"card": "crd-aaaaaa", "size": 1, "tabs": [], "frame": frame(f64::MAX)}}}, "groups": []}),
            "layout.root.group.root.frame.y is Infinity, which JSON cannot carry",
        ),
        (
            json!({"root": null, "groups": [{"card": "crd-gggggg", "name": "G", "frame": frame(f64::MAX)}]}),
            "layout.groups[0].frame.y is Infinity, which JSON cannot carry",
        ),
    ] {
        assert_eq!(
            snapshot_in_window(snapshot(layout.clone()), &facts_at(0.0, f64::MAX)),
            Err(want.to_string()),
            "exposure.snapshot with the layout {layout}"
        );
    }
}

#[test]
fn layout_plan_refuses_a_card_frame_json_cannot_carry_with_its_path() {
    let card = |y: f64| json!({"card": "crd-aaaaaa", "frame": {"x": 0, "y": y, "width": 10, "height": 10}});
    for (plan, want) in [
        (
            json!({"feasible": true, "cards": [card(0.0), card(f64::MAX)], "proposal": null}),
            "cards[1].frame.y is Infinity, which JSON cannot carry",
        ),
        (
            json!({"feasible": false, "cards": [], "proposal": {"cards": [card(f64::MAX)]}}),
            "proposal.cards[0].frame.y is Infinity, which JSON cannot carry",
        ),
    ] {
        assert_eq!(
            layout_plan_in_window("core.layout.plan", plan.clone(), &facts_at(0.0, f64::MAX)),
            Err(want.to_string()),
            "core.layout.plan {plan}"
        );
    }
}

#[test]
fn surfaces_refuse_a_frame_json_cannot_carry_with_its_path() {
    let value = json!([
        {"surface": "tab-aaaaaa", "declared": {"x": 0, "y": 0, "w": 1, "h": 1}, "applied": {"x": f64::MAX, "y": 0, "w": 1, "h": 1}},
    ]);
    assert_eq!(
        surfaces_in_window(value, &facts_at(f64::MAX, 0.0)),
        Err("[0].applied.x is Infinity, which JSON cannot carry".to_string())
    );
}
