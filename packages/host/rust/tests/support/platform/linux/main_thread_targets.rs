//! The main-thread test targets whose tests hold only on macOS on Linux: the stall watch (tests/stall_watch_test.rs), the binary
//! store of a view (tests/view_binary_test.rs) and the close of a window (tests/window_close_layout_test.rs). Their scenarios run
//! the main run loop and the native layer of macOS (platform/darwin/), so on Linux such a target lists no test, as a test file
//! under tests/platform/darwin/ compiles to a target without tests. A `harness = false` target needs its main on every operating
//! system, so this module gives it one.

use crate::main_thread;

/// Runs the tests of the target, of which Linux has none.
pub fn main() {
    main_thread::run(&[]);
}
