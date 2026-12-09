//! The target of the tests of the native window of a view of the GPUI platform (window_test.rs). The native layer runs only on
//! the main thread, so this target runs its tests on the main thread of its process through the runner of tests/support. The
//! target exists on every system, because Cargo declares a test target for all of them, and holds its tests only on macOS.

#[cfg(target_os = "macos")]
#[path = "../../support/main_thread.rs"]
mod main_thread;
#[cfg(target_os = "macos")]
#[path = "window_test.rs"]
mod window_test;

fn main() {
    #[cfg(target_os = "macos")]
    main_thread::run(&[
        (
            "a_view_outside_a_window_has_no_native_window",
            window_test::a_view_outside_a_window_has_no_native_window,
        ),
        (
            "the_composition_lies_above_the_view_of_gpui",
            window_test::the_composition_lies_above_the_view_of_gpui,
        ),
        (
            "a_closed_web_view_ends_after_reads_of_its_platform_web_view",
            window_test::a_closed_web_view_ends_after_reads_of_its_platform_web_view,
        ),
        (
            "a_closed_window_ends_after_reads_of_its_window_and_main_web_view",
            window_test::a_closed_window_ends_after_reads_of_its_window_and_main_web_view,
        ),
    ]);
}
