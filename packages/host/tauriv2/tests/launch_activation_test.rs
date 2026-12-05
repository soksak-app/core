//! Checks the launch activation of the application (docs/spec/hosts.md#launch-activation).

use soksak_host_tauriv2::launch_activates_ignoring_other_apps;

/// The body of the function that starts at the text start in source, up to the closing brace at its own indentation.
fn body<'a>(source: &'a str, start: &str) -> &'a str {
    let at = source
        .find(start)
        .unwrap_or_else(|| panic!("{start} is missing"));
    let indent = &start[..start.len() - start.trim_start().len()];
    let end = source[at..]
        .find(&format!("\n{indent}}}\n"))
        .expect("the block ends");
    &source[at..at + end]
}

// contract: application.launch.system-decides-activation
#[test]
fn the_application_leaves_the_launch_activation_to_the_system() {
    assert!(
        !launch_activates_ignoring_other_apps(),
        "the application activates itself when it finishes launching, so a launch that requested no activation takes the focus"
    );
}

// contract: application.window.opens-without-taking-the-front
#[test]
fn a_window_shows_through_the_show_of_the_host() {
    // A Tauri window needs an event loop on a display, and tao orders every window that it shows front, so the frontend
    // names the call that it makes, and the macOS platform puts the window on the screen through the show of the host
    // library. window_show_test and window_show_order_test of the native library check that call.
    let frontend = include_str!("../src/frontend.rs");
    let show = body(frontend, "    fn show(&self)");
    assert!(
        show.contains("platform::current().show_window(&self.window)"),
        "show does not call the show of the platform: {show}"
    );
    let darwin = include_str!("../src/platform/darwin/darwin.rs");
    let show = body(darwin, "    fn show_window(");
    assert!(
        show.contains("system.show_window(handle)"),
        "the macOS show does not call the show of the host: {show}"
    );
    assert!(
        !show.contains(".show()"),
        "the macOS show orders the window front: {show}"
    );
}
