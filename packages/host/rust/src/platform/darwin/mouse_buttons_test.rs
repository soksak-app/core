//! The mouse button watch outside the main thread, where the native library installs no event monitor. The start of a watch on the
//! main thread is checked by tests/platform/darwin/mouse_buttons_test.rs of the main-thread target.

use super::mouse_buttons::watch;

const REFUSED: &str = "AppKit did not install the mouse button event monitors (sp_mouse_buttons_watch must run once on the main thread)";

// A watch that the library refuses, here because it is asked outside the main thread, keeps no receiver, so a later watch is
// asked of the library again instead of being refused as a second watch.
// contract: platform.darwin.mouse-button-watch-reports-the-mask-at-its-start
#[test]
fn a_refused_watch_keeps_no_receiver() {
    let answers = std::thread::spawn(|| [watch(Box::new(|_| {})), watch(Box::new(|_| {}))])
        .join()
        .expect("the thread of the watches");
    assert_eq!(
        answers,
        [Err(REFUSED.to_string()), Err(REFUSED.to_string())],
        "the two watches outside the main thread"
    );
}
