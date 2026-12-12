//! Tests of the macOS module of the host library (src/platform/darwin/) against the native library on real windows. AppKit and the
//! library run on the main thread of the process, so this target runs its tests there through the runner of tests/support, one test
//! per process. The target exists on every system, because Cargo declares a test target for all of them, and holds its tests only on
//! macOS.

use soksak_host_test_support::main_thread::{self, MainTest};

#[cfg(target_os = "macos")]
#[path = "application_appearance_test.rs"]
mod application_appearance_test;
#[cfg(all(target_os = "macos", feature = "diagnostics"))]
#[path = "document_draw_covered_test.rs"]
mod document_draw_covered_test;
#[cfg(all(target_os = "macos", feature = "diagnostics"))]
#[path = "document_viewport_marker_test.rs"]
mod document_viewport_marker_test;
#[cfg(target_os = "macos")]
#[path = "image_test.rs"]
mod image_test;
#[cfg(target_os = "macos")]
#[path = "memory_pressure_test.rs"]
mod memory_pressure_test;
#[cfg(target_os = "macos")]
#[path = "mouse_buttons_test.rs"]
mod mouse_buttons_test;
#[cfg(all(target_os = "macos", feature = "diagnostics"))]
#[path = "page_objects_test.rs"]
mod page_objects_test;
#[cfg(all(target_os = "macos", feature = "diagnostics"))]
#[path = "process_exit_test.rs"]
mod process_exit_test;
#[cfg(target_os = "macos")]
#[path = "shapes_test.rs"]
mod shapes_test;
#[cfg(target_os = "macos")]
#[path = "system_test.rs"]
mod system_test;
#[cfg(target_os = "macos")]
#[path = "titled_window.rs"]
mod titled_window;
#[cfg(target_os = "macos")]
#[path = "top_view_test.rs"]
mod top_view_test;
#[cfg(target_os = "macos")]
#[path = "ui_queue_test.rs"]
mod ui_queue_test;
#[cfg(target_os = "macos")]
#[path = "webview_test.rs"]
mod webview_test;
#[cfg(all(target_os = "macos", feature = "diagnostics"))]
#[path = "window_objects_test.rs"]
mod window_objects_test;

/// The tests of the target on macOS.
#[cfg(target_os = "macos")]
fn tests() -> Vec<MainTest> {
    #[allow(unused_mut)]
    let mut tests: Vec<MainTest> = vec![
        (
            "the_host_places_shapes_on_the_pixels_of_the_window",
            shapes_test::the_host_places_shapes_on_the_pixels_of_the_window,
        ),
        (
            "an_image_region_is_a_view_of_the_surface_host",
            image_test::an_image_region_is_a_view_of_the_surface_host,
        ),
        (
            "surfaces_need_a_window_composition",
            webview_test::surfaces_need_a_window_composition,
        ),
        (
            "the_virtual_key_window_leaves_the_application_inactive",
            system_test::the_virtual_key_window_leaves_the_application_inactive,
        ),
        (
            "the_source_reports_an_injected_level",
            memory_pressure_test::the_source_reports_an_injected_level,
        ),
        (
            "the_button_watch_reports_the_held_buttons_at_its_start",
            mouse_buttons_test::the_button_watch_reports_the_held_buttons_at_its_start,
        ),
        (
            "the_appearance_is_the_application_appearance_and_has_one_observer",
            application_appearance_test::the_appearance_is_the_application_appearance_and_has_one_observer,
        ),
        (
            "enqueued_work_runs_on_the_main_thread_in_its_order",
            ui_queue_test::enqueued_work_runs_on_the_main_thread_in_its_order,
        ),
        (
            "an_observed_view_of_the_class_of_the_layer_keeps_its_hit_test",
            top_view_test::an_observed_view_of_the_class_of_the_layer_keeps_its_hit_test,
        ),
    ];
    #[cfg(feature = "diagnostics")]
    let diagnostic: [MainTest; 5] = [
        (
            "the_covered_drawing_answers_the_library",
            document_draw_covered_test::the_covered_drawing_answers_the_library,
        ),
        (
            "the_viewport_marker_answers_the_library",
            document_viewport_marker_test::the_viewport_marker_answers_the_library,
        ),
        (
            "the_objects_of_a_page_are_counted_through_the_library",
            page_objects_test::the_objects_of_a_page_are_counted_through_the_library,
        ),
        (
            "a_wait_answers_the_end_of_the_process_or_its_own_end",
            process_exit_test::a_wait_answers_the_end_of_the_process_or_its_own_end,
        ),
        (
            "a_count_wait_answers_the_count_or_its_own_end",
            window_objects_test::a_count_wait_answers_the_count_or_its_own_end,
        ),
    ];
    #[cfg(feature = "diagnostics")]
    tests.extend(diagnostic);
    tests
}

/// Another system has no tests in this target.
#[cfg(not(target_os = "macos"))]
fn tests() -> Vec<MainTest> {
    Vec::new()
}

fn main() {
    main_thread::run(&tests());
}
