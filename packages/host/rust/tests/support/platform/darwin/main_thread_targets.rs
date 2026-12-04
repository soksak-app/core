//! The main-thread test targets whose tests hold only on Linux, on macOS: the close of a surface that a sync removes
//! (tests/surfaces_sync_close_test.rs). Its scenario creates its window, its surface host and its regions through the native test
//! interface of Linux (platform/linux/surface_drawing.rs). The test library of macOS is linked into a test only by the feature
//! host-test (build.rs), which the target does not require, so on macOS the target lists no test. A `harness = false` target needs
//! its main on every operating system, so this module gives it one.

use crate::main_thread;

/// Runs the tests of the target, of which macOS has none.
pub fn main() {
    main_thread::run(&[]);
}
