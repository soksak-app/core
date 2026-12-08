//! The main-thread test targets whose tests hold only on macOS and Linux, on Windows: the stall watch (tests/stall_watch_test.rs)
//! and the binary store of a view (tests/view_binary_test.rs), whose scenarios run the main run loop and the native layer of those
//! systems. On Windows such a target lists no test, as a test file under
//! tests/platform/darwin/ compiles to a target without tests. A `harness = false` target needs its main on every operating system, so
//! this module gives it one.

use crate::main_thread;

/// Runs the tests of the target, of which Windows has none.
pub fn main() {
    main_thread::run(&[]);
}
