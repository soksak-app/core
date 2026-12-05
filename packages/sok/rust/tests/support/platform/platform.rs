//! The modules of the operating system that runs the tests: the application form that the application update tests build
//! (docs/spec/installation.md#application-forms), and the platform figures of the record of a test process that a signal ended
//! (support/signal_end.rs). Each integration test crate that includes this module uses only one of them.

#![allow(dead_code, unused_imports)]

#[cfg(target_os = "macos")]
#[path = "darwin/application.rs"]
mod application;

#[cfg(target_os = "linux")]
#[path = "linux/application.rs"]
mod application;

#[cfg(windows)]
#[path = "windows/application.rs"]
mod application;

pub use application::*;

#[cfg(target_os = "macos")]
#[path = "darwin/signal_end.rs"]
mod signal_end;

#[cfg(target_os = "linux")]
#[path = "linux/signal_end.rs"]
mod signal_end;

#[cfg(unix)]
pub use signal_end::MAX_RESIDENT_UNIT_BYTES;
