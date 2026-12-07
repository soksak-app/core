//! Tests of the macOS implementation of the GPUI framework adapter (darwin.rs): the window events that it reports for a change of
//! the bounds of a GPUI window.
#![cfg(target_os = "macos")]

use gpui_kit::{Bounds, point, px, size};
use soksak_host::framework::WindowEvent;
use soksak_host_gpuikit::platform::bounds_events;

// contract: application.framework.window-events-are-port-events
#[test]
fn each_change_of_the_bounds_of_a_gpui_window_is_an_event_of_the_frontend() {
    let before = Bounds::new(point(px(10.0), px(20.0)), size(px(800.0), px(600.0)));
    let resized = Bounds::new(point(px(10.0), px(20.0)), size(px(900.0), px(600.0)));
    let moved = Bounds::new(point(px(30.0), px(20.0)), size(px(800.0), px(600.0)));
    let both = Bounds::new(point(px(30.0), px(40.0)), size(px(900.0), px(700.0)));
    // GPUI also reports bounds that did not change, as on a change of the key window; they are no event.
    assert!(bounds_events(before, before).is_empty());
    assert!(matches!(
        bounds_events(before, resized)[..],
        [WindowEvent::Resized]
    ));
    assert!(matches!(
        bounds_events(before, moved)[..],
        [WindowEvent::Moved]
    ));
    assert!(matches!(
        bounds_events(before, both)[..],
        [WindowEvent::Resized, WindowEvent::Moved]
    ));
}
