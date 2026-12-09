//! Checks the route of the input of a window between the platform and the framework that draws the workbench of a window without a
//! main page (docs/spec/exposure.md#methods).

use std::cell::Cell;

use serde_json::json;

use super::*;

const MOVE: i32 = 0;
const DOWN: i32 = 1;
const DRAG: i32 = 2;
const UP: i32 = 3;
const SCROLL: i32 = 4;

/// The route of a pointer input at a point whose hit is workbench, and whether the route read the hit.
fn route(
    presses: &FrameworkPresses,
    main_page: bool,
    phase: i32,
    workbench: bool,
) -> (Route, bool) {
    let read = Cell::new(false);
    let route = presses
        .pointer_route(main_page, "main", "mouse", phase, 0, || {
            read.set(true);
            Ok::<bool, String>(workbench)
        })
        .expect("the route read no failing hit");
    (route, read.get())
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn every_input_of_a_window_with_a_main_page_goes_to_the_platform_without_a_hit() {
    let presses = FrameworkPresses::default();
    for phase in [MOVE, DOWN, DRAG, UP, SCROLL] {
        assert_eq!(
            route(&presses, true, phase, true),
            (Route::Platform, false),
            "phase {phase}"
        );
    }
    let workbench = json!({"owner": "native", "surface": null, "document": null});
    assert_eq!(key_route(true, &workbench), Route::Platform);
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn a_move_a_press_and_a_scroll_go_where_their_point_hits() {
    for phase in [MOVE, DOWN, SCROLL] {
        let presses = FrameworkPresses::default();
        assert_eq!(
            route(&presses, false, phase, true),
            (Route::Framework, true),
            "phase {phase} on the workbench"
        );
        let presses = FrameworkPresses::default();
        assert_eq!(
            route(&presses, false, phase, false),
            (Route::Platform, true),
            "phase {phase} off the workbench"
        );
    }
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn the_drag_and_the_release_of_a_framework_press_follow_it_to_the_release() {
    let presses = FrameworkPresses::default();
    assert_eq!(route(&presses, false, DOWN, true).0, Route::Framework);
    presses.delivered("main", "mouse", DOWN, 0);
    assert_eq!(
        route(&presses, false, DRAG, false),
        (Route::Framework, false),
        "a drag off the workbench follows the press"
    );
    assert_eq!(
        route(&presses, false, UP, false),
        (Route::Framework, false),
        "a release off the workbench follows the press"
    );
    presses.delivered("main", "mouse", UP, 0);
    assert_eq!(
        route(&presses, false, DRAG, true),
        (Route::Platform, false),
        "the release ended the press of the framework"
    );
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn a_drag_or_a_release_without_a_framework_press_goes_to_the_platform() {
    let presses = FrameworkPresses::default();
    for phase in [DRAG, UP] {
        assert_eq!(
            route(&presses, false, phase, true),
            (Route::Platform, false),
            "phase {phase}"
        );
    }
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn a_press_that_goes_to_the_platform_ends_the_framework_press_of_its_button() {
    let presses = FrameworkPresses::default();
    presses.delivered("main", "mouse", DOWN, 0);
    assert_eq!(route(&presses, false, DOWN, false).0, Route::Platform);
    assert_eq!(
        route(&presses, false, UP, true),
        (Route::Platform, false),
        "the release belongs to the press on the platform"
    );
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn a_framework_press_belongs_to_its_window_its_pointer_and_its_button() {
    let presses = FrameworkPresses::default();
    presses.delivered("main", "mouse", DOWN, 0);
    let other = |window: &str, pointer: &str, button: i32| {
        presses
            .pointer_route(false, window, pointer, UP, button, || {
                Ok::<bool, String>(true)
            })
            .expect("the route read no failing hit")
    };
    assert_eq!(other("other", "mouse", 0), Route::Platform);
    assert_eq!(other("main", "pen", 0), Route::Platform);
    assert_eq!(other("main", "mouse", 1), Route::Platform);
    assert_eq!(other("main", "mouse", 0), Route::Framework);
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn a_failed_hit_fails_the_route() {
    let presses = FrameworkPresses::default();
    let failed = presses.pointer_route(false, "main", "mouse", DOWN, 0, || {
        Err::<bool, String>("no hit".into())
    });
    assert_eq!(failed, Err("no hit".to_string()));
}

// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn keys_go_to_the_framework_while_the_responder_lies_outside_views_and_surfaces() {
    let responder = |owner: &str, surface: serde_json::Value| json!({"owner": owner, "surface": surface, "document": null});
    assert_eq!(
        key_route(false, &responder("native", serde_json::Value::Null)),
        Route::Framework
    );
    for held in [
        responder("native", json!("s1")),
        responder("surface", json!("s1")),
        responder("document", json!("s1")),
        responder("modal", serde_json::Value::Null),
        responder("webview", serde_json::Value::Null),
        responder("workbench", serde_json::Value::Null),
    ] {
        assert_eq!(key_route(false, &held), Route::Platform, "{held}");
    }
}

/// The route of a key reads the owner that the host kept from the change events of the first responder: the initial responder
/// of the window from its creation, the last read value after each change, and the earlier value when a read fails.
// contract: gpuikit.input.workbench-input-goes-to-the-framework
#[test]
fn a_key_reads_the_responder_owner_kept_from_its_changes() {
    let native = json!({"owner": "native", "surface": null, "document": null});
    let workbench = json!({"owner": "workbench", "surface": null, "document": null});
    assert_eq!(
        crate::responder::ResponderOwner::starting(true).current(),
        workbench
    );
    let owner = crate::responder::ResponderOwner::starting(false);
    assert_eq!(owner.current(), native);
    assert_eq!(key_route_of(false, &owner), Route::Framework);
    assert_eq!(key_route_of(true, &owner), Route::Platform);
    let surface = json!({"owner": "surface", "surface": "s1", "document": null});
    assert_eq!(owner.update(|| Ok(surface.clone())), Ok(surface.clone()));
    assert_eq!(owner.current(), surface);
    assert_eq!(key_route_of(false, &owner), Route::Platform);
    assert_eq!(owner.update(|| Ok(native.clone())), Ok(native.clone()));
    assert_eq!(key_route_of(false, &owner), Route::Framework);
    assert_eq!(
        owner.update(|| Err("project window is closed".to_string())),
        Err("project window is closed".to_string())
    );
    assert_eq!(owner.current(), native);
}
