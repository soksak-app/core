//! The endpoint client and the platform fixtures of the integration tests: the implementation of the operating system.

#[cfg(target_os = "macos")]
#[path = "darwin/endpoint_client.rs"]
mod implementation;

#[cfg(target_os = "linux")]
#[path = "linux/endpoint_client.rs"]
mod implementation;

#[cfg(windows)]
#[path = "windows/endpoint_client.rs"]
mod implementation;

pub use implementation::*;

/// The windows of the surface tests (tests/surface_fixture_test.rs, tests/surfaces_sync_close_test.rs): a real window with its main
/// web view from the host test library of the system, or on Windows from the test windows of the support, the turns of its main loop and the end of its data stores. The test files
/// name the module here, so the operating system condition stays in the platform directory.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "darwin/surface_drawing.rs"]
pub mod surface_drawing;

#[cfg(target_os = "linux")]
#[path = "linux/surface_drawing.rs"]
pub mod surface_drawing;

#[cfg(windows)]
#[path = "windows/surface_drawing.rs"]
pub mod surface_drawing;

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

/// The user variables and the unwritable folder of the setup tests (tests/setup_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/system.rs"]
pub mod system;
#[cfg(target_os = "linux")]
#[path = "linux/system.rs"]
pub mod system;
#[cfg(windows)]
#[path = "windows/system.rs"]
pub mod system;

/// The wait for the exit of a process that is not a child of the test.
#[cfg(target_os = "macos")]
#[path = "darwin/process_exit.rs"]
pub mod process_exit;

#[cfg(target_os = "linux")]
#[path = "linux/process_exit.rs"]
pub mod process_exit;

#[cfg(windows)]
#[path = "windows/process_exit.rs"]
pub mod process_exit;

/// The start of a host while the main thread runs the main loop of the system, and the activity sources that it registers
/// (tests/event_native_activity_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/host_start.rs"]
pub mod host_start;

#[cfg(target_os = "linux")]
#[path = "linux/host_start.rs"]
pub mod host_start;

#[cfg(windows)]
#[path = "windows/host_start.rs"]
pub mod host_start;

/// The scenarios of the stall watch test (tests/stall_watch_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/stall_watch.rs"]
pub mod stall_watch;

#[cfg(target_os = "linux")]
#[path = "linux/stall_watch.rs"]
pub mod stall_watch;

#[cfg(windows)]
#[path = "windows/stall_watch.rs"]
pub mod stall_watch;

/// The tests of the binary store of a view (tests/view_binary_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/view_binary.rs"]
pub mod view_binary;

#[cfg(target_os = "linux")]
#[path = "linux/view_binary.rs"]
pub mod view_binary;

/// The tests of the close of a window (tests/window_close_layout_test.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/window_close_layout.rs"]
pub mod window_close_layout;

#[cfg(target_os = "linux")]
#[path = "linux/window_close_layout.rs"]
pub mod window_close_layout;

#[cfg(windows)]
#[path = "windows/window_close_layout.rs"]
pub mod window_close_layout;

/// The child whose crash the test handles, so the system records no crash of it (tests/fatal_exception_test.rs,
/// tests/platform/unix/fatal_signal_test.rs, tests/platform/windows/abort_test.rs): on macOS the host test library services its crash
/// exception port, on Linux it starts with no core dump, and on Windows the test is its debugger.
#[cfg(target_os = "macos")]
#[path = "darwin/crash_child.rs"]
pub mod crash_child;

#[cfg(target_os = "linux")]
#[path = "linux/crash_child.rs"]
pub mod crash_child;

#[cfg(windows)]
#[path = "windows/crash_child.rs"]
pub mod crash_child;

/// The desktop lock, the input desktop and the input of a person of the Windows tests, which the host tests of src and the
/// framework tests share.
#[cfg(windows)]
#[path = "windows/desktop.rs"]
pub mod desktop;

/// The message wait of the Windows tests, which the host tests of src and the framework tests share.
#[cfg(windows)]
#[path = "windows/messages.rs"]
pub mod messages;

/// The main-thread target of the binary store of a view on Windows, which holds no test.
#[cfg(windows)]
#[path = "windows/main_thread_targets.rs"]
pub mod main_thread_targets;

#[cfg(windows)]
pub use main_thread_targets as view_binary;
