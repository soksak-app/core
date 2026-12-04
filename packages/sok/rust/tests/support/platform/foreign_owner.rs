//! The directory of another user of the operating system that the user PATH tests give as a home
//! (docs/spec/cli.md#user-path-registration).

#[cfg(target_os = "macos")]
#[path = "darwin/foreign_owner.rs"]
mod system;

#[cfg(target_os = "linux")]
#[path = "linux/foreign_owner.rs"]
mod system;

#[cfg(windows)]
#[path = "windows/foreign_owner.rs"]
mod system;

pub use system::*;
