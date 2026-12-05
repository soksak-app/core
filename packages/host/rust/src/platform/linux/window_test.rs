//! The window facts of Linux: a read that fails returns the reason of the native library as its error.

use super::super::WindowFactsRead;
use super::window::facts_finish;

// contract: platform.linux.failed-window-facts-read-gives-the-reason
#[test]
fn a_failed_read_of_the_window_facts_returns_the_reason_of_the_library() {
    // The end of a read that has no facts fails in the library, which answers its reason without the main thread.
    let read = WindowFactsRead { read: 0, order: 0 };
    assert_eq!(
        facts_finish(read).err(),
        Some("window state: there is no read of the window facts to finish".to_string())
    );
}
