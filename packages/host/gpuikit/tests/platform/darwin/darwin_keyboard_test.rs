//! The target of the test of the keyboard of a GPUI window beside the views of the host on macOS (keyboard_test.rs). The test runs
//! the GPUI application of the adapter, which takes the shared application of AppKit for its own class, so it has a target of its
//! own. It runs on the main thread of its process through the runner of tests/support. The target exists on every system, because
//! Cargo declares a test target for all of them, and holds its test only on macOS.

#[cfg(target_os = "macos")]
#[path = "keyboard_test.rs"]
mod keyboard_test;
#[cfg(target_os = "macos")]
#[path = "../../support/main_thread.rs"]
mod main_thread;

fn main() {
    #[cfg(target_os = "macos")]
    main_thread::run(&[(
        "the_gpui_view_offers_an_input_context_only_while_it_holds_the_keyboard",
        keyboard_test::the_gpui_view_offers_an_input_context_only_while_it_holds_the_keyboard,
    )]);
}
