//! The main-thread test targets whose tests hold only on macOS or only on Linux, on Windows: the stall watch
//! (tests/stall_watch_test.rs), the binary store of a view (tests/view_binary_test.rs) and the close of a window
//! (tests/window_close_layout_test.rs), whose scenarios run the main run loop and the native layer of macOS (platform/darwin/), and
//! the close of a surface that a sync removes (tests/surfaces_sync_close_test.rs), whose scenario runs the native test interface of
//! Linux (platform/linux/). On Windows such a target lists no test, as a test file under tests/platform/darwin/ compiles to a target
//! without tests. A `harness = false` target needs its main on every operating
//! system, so this module gives it one.

use crate::main_thread;

/// Runs the tests of the target, of which Windows has none.
pub fn main() {
    main_thread::run(&[]);
}
