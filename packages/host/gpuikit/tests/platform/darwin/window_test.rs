//! Tests of the native window of a view of the GPUI platform, which the target tests/platform/darwin/darwin_window_test.rs
//! runs on the main thread of its process.

use objc2::{ClassType, MainThreadMarker, msg_send, rc::Retained};
use objc2_app_kit::NSView;
use soksak_host_gpuikit::platform::darwin::window_pointer_for_test;

// contract: gpuikit.platform.view-outside-a-window-has-no-window
pub fn a_view_outside_a_window_has_no_native_window() -> Result<(), String> {
    if MainThreadMarker::new().is_none() {
        return Err("the test runs off the main thread".to_string());
    }
    // A view that no window holds: its native window is an error, which the callers propagate.
    let view: Retained<NSView> = unsafe { msg_send![NSView::class(), new] };
    match window_pointer_for_test(&view) {
        Err(_) => Ok(()),
        Ok(pointer) => Err(format!(
            "a view outside a window has the window pointer {pointer:?}"
        )),
    }
}

/// Each operation of the host on a web view reads its platform web view (the WKWebView, its content controller and its window).
/// A read that kept a reference of the WKWebView kept every closed modal web view and its web process, one more at each open of a
/// modal. Reads of the platform web view leave the retain counts of the three objects as they were.
// contract: gpuikit.platform.platform-web-view-read-keeps-no-reference
pub fn a_closed_web_view_ends_after_reads_of_its_platform_web_view() -> Result<(), String> {
    let (before, after) =
        soksak_host_gpuikit::platform::darwin::retains_around_platform_reads_for_test(3)?;
    if before != after {
        return Err(format!(
            "three reads of the platform web view changed the retain counts of the web view, its controller and its window from {before:?} to {after:?}"
        ));
    }
    Ok(())
}
