//! The system calls of the tests that the host library does not offer: directories with a Unix mode, links, FIFOs, the local
//! socket listener, the signals and sessions of processes, inherited descriptors and the local time. The test support crate and
//! the unit tests of the host library both include this module as `test_system`, so a fixture that both compile (folder.rs)
//! names one path.

#[cfg(target_os = "macos")]
#[path = "darwin/system.rs"]
mod implementation;

#[cfg(target_os = "linux")]
#[path = "linux/system.rs"]
mod implementation;

#[cfg(windows)]
#[path = "windows/unsupported.rs"]
mod implementation;

pub use implementation::*;
