//! The target of the test of the main-thread service of the GPUI application on macOS (service_test.rs). The test runs a GPUI
//! application, which takes the shared application of AppKit for its own class, so it has a target of its own, apart from the
//! window tests that create the shared application of AppKit themselves. It runs on the main thread of its process through the
//! runner of tests/support. The target exists on every system, because Cargo declares a test target for all of them, and holds
//! its test only on macOS.

#[cfg(target_os = "macos")]
#[path = "../../support/main_thread.rs"]
mod main_thread;
#[cfg(target_os = "macos")]
#[path = "service_test.rs"]
mod service_test;

fn main() {
    #[cfg(target_os = "macos")]
    main_thread::run(&[(
        "a_step_of_the_main_thread_opens_a_window_at_once",
        service_test::a_step_of_the_main_thread_opens_a_window_at_once,
    )]);
}
