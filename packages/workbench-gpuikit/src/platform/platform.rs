//! The facts of the operating system that the workbench shows: the key text of shortcuts follows the convention of the system
//! ([keyboard shortcuts](../../../../docs/spec/exposure.md#keyboard-shortcuts)), and the name of the system in `genericFonts`.

#[cfg(target_os = "macos")]
#[path = "darwin/keys.rs"]
mod keys;

#[cfg(target_os = "linux")]
#[path = "linux/keys.rs"]
mod keys;

#[cfg(target_os = "windows")]
#[path = "windows/keys.rs"]
mod keys;

pub use keys::{MAC_KEYS, PLATFORM};
