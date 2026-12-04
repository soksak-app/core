//! The operations of the operating system that the sok tests use (`<os>/system.rs`).

#[cfg(target_os = "macos")]
#[path = "darwin/system.rs"]
mod implementation;

#[cfg(target_os = "linux")]
#[path = "linux/system.rs"]
mod implementation;

#[cfg(windows)]
#[path = "windows/system.rs"]
mod implementation;

pub use implementation::*;
