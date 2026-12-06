//! The candidates of the Rust file watch on the current operating system. Each `platform/<os>/` module names them.

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
mod darwin;
#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod linux;
#[cfg(target_os = "windows")]
#[path = "windows/windows.rs"]
mod windows;

#[cfg(target_os = "macos")]
pub use darwin::candidates;
#[cfg(target_os = "linux")]
pub use linux::candidates;
#[cfg(target_os = "windows")]
pub use windows::candidates;
