//! Tests of the macOS module of the host library (src/platform/darwin/) against the native library on real windows. AppKit and the
//! library run on the main thread of the process, so this target runs its tests there through the runner of tests/support, one test
//! per process. The target exists on every system, because Cargo declares a test target for all of them, and holds its tests only on
//! macOS.

use soksak_host_test_support::main_thread::{self, MainTest};

#[cfg(target_os = "macos")]
#[path = "system_test.rs"]
mod system_test;
#[cfg(target_os = "macos")]
#[path = "titled_window.rs"]
mod titled_window;
#[cfg(target_os = "macos")]
#[path = "webview_test.rs"]
mod webview_test;

/// The tests of the target on macOS.
#[cfg(target_os = "macos")]
fn tests() -> Vec<MainTest> {
    vec![
        (
            "the_host_places_shapes_on_the_pixels_of_the_window",
            webview_test::the_host_places_shapes_on_the_pixels_of_the_window,
        ),
        (
            "the_virtual_key_window_leaves_the_application_inactive",
            system_test::the_virtual_key_window_leaves_the_application_inactive,
        ),
    ]
}

/// Another system has no tests in this target.
#[cfg(not(target_os = "macos"))]
fn tests() -> Vec<MainTest> {
    Vec::new()
}

fn main() {
    main_thread::run(&tests());
}
