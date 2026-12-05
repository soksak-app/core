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
        window_page_process(&json!({"pageProcess": 4321})),
        Ok(json!(4321))
    );
    assert_eq!(
        window_page_process(&json!({})),
        Err("window facts missing pageProcess".to_string())
    );
    assert_eq!(
        window_page_process(&json!({"pageProcess": null})),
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
    let counters = window_frame_counters();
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
