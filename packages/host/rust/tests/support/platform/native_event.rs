//! The record of the native ring that an integration test makes: the implementation of the operating system. Windows has none:
//! the ring of its platform is always empty, because the platform writes its observations to the event log of the host.

#[cfg(target_os = "macos")]
#[path = "darwin/native_event.rs"]
mod implementation;

#[cfg(target_os = "linux")]
#[path = "linux/native_event.rs"]
mod implementation;

#[cfg(unix)]
pub use implementation::*;
