//! The operations of the fixture that need the native window or the application of one operating system. Each `<os>/` holds
//! them for its system, and the fixture calls them only through this module.

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
mod darwin;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod linux;

#[cfg(target_os = "macos")]
pub use darwin::{launch, native_window, run_in_background};

#[cfg(target_os = "linux")]
pub use linux::{launch, native_window, run_in_background};
