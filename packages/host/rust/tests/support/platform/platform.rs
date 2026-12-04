//! The endpoint client and the platform fixtures of the integration tests: the implementation of the operating system.

#[cfg(target_os = "macos")]
#[path = "darwin/endpoint_client.rs"]
mod implementation;

#[cfg(target_os = "linux")]
#[path = "linux/endpoint_client.rs"]
mod implementation;

#[cfg(windows)]
#[path = "windows/unsupported.rs"]
mod implementation;

pub use implementation::*;

/// The window drawing of the surface tests on macOS; the test files that include this module name it here, so the operating
/// system condition stays in the platform directory.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "darwin/surface_drawing.rs"]
pub mod surface_drawing;

/// The window drawing of the surface tests on Linux, from the native test interface of the host tests.
#[cfg(target_os = "linux")]
#[path = "linux/surface_drawing.rs"]
pub mod surface_drawing;

/// The tests of the close of a surface that a sync removes on Linux (tests/surfaces_sync_close_test.rs).
#[cfg(target_os = "linux")]
#[path = "linux/surfaces_sync_close.rs"]
pub mod surfaces_sync_close;

/// The operating system key of the sidecar folders of the installation (docs/spec/installation.md).
#[cfg(target_os = "macos")]
#[path = "darwin/installation.rs"]
mod installation;

#[cfg(target_os = "linux")]
#[path = "linux/installation.rs"]
mod installation;

#[cfg(windows)]
#[path = "windows/installation.rs"]
mod installation;

pub use installation::SIDECAR_OS;

/// The application form of the application update tests (docs/spec/installation.md#application-forms).
#[cfg(target_os = "macos")]
#[path = "darwin/application.rs"]
pub mod application;

#[cfg(target_os = "linux")]
#[path = "linux/application.rs"]
pub mod application;

#[cfg(windows)]
#[path = "windows/application.rs"]
pub mod application;

/// The wait for the exit of a process that is not a child of the test.
#[cfg(target_os = "macos")]
#[path = "darwin/process_exit.rs"]
pub mod process_exit;

#[cfg(target_os = "linux")]
#[path = "linux/process_exit.rs"]
pub mod process_exit;

/// The start of a host while the main thread runs the main loop of the system, and the activity sources that it registers
/// (tests/event_native_activity_test.rs). Windows takes it from its unsupported module.
#[cfg(target_os = "macos")]
#[path = "darwin/host_start.rs"]
pub mod host_start;

#[cfg(target_os = "linux")]
#[path = "linux/host_start.rs"]
pub mod host_start;

/// The scenarios of the stall watch test on macOS (tests/stall_watch_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/stall_watch.rs"]
pub mod stall_watch;

/// The tests of the binary store of a view on macOS (tests/view_binary_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/view_binary.rs"]
pub mod view_binary;

/// The tests of the close of a window on macOS (tests/window_close_layout_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/window_close_layout.rs"]
pub mod window_close_layout;

/// The same main-thread targets on Linux, which hold no test.
#[cfg(target_os = "linux")]
#[path = "linux/main_thread_targets.rs"]
pub mod main_thread_targets;

#[cfg(target_os = "linux")]
pub use main_thread_targets as stall_watch;

#[cfg(target_os = "linux")]
pub use main_thread_targets as view_binary;

#[cfg(target_os = "linux")]
pub use main_thread_targets as window_close_layout;

/// The main-thread targets whose tests hold only on Linux, which hold no test on macOS.
#[cfg(target_os = "macos")]
#[path = "darwin/main_thread_targets.rs"]
pub mod main_thread_targets;

#[cfg(target_os = "macos")]
pub use main_thread_targets as surfaces_sync_close;

/// The child whose crash the test handles, so the system records no crash of it (tests/fatal_exception_test.rs,
/// tests/fatal_signal_test.rs): on macOS the host test library services its crash exception port, and on Linux it starts with no
/// core dump. Windows takes it from its unsupported module.
#[cfg(target_os = "macos")]
#[path = "darwin/crash_child.rs"]
pub mod crash_child;

#[cfg(target_os = "linux")]
#[path = "linux/crash_child.rs"]
pub mod crash_child;

/// The same main-thread targets on Windows, which hold no test.
#[cfg(windows)]
#[path = "windows/main_thread_targets.rs"]
pub mod main_thread_targets;

#[cfg(windows)]
pub use main_thread_targets as stall_watch;

#[cfg(windows)]
pub use main_thread_targets as view_binary;

#[cfg(windows)]
pub use main_thread_targets as window_close_layout;

#[cfg(windows)]
pub use main_thread_targets as surfaces_sync_close;
