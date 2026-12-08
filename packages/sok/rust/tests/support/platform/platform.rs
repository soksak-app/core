//! The modules of the operating system that runs the tests: the application form that the application update tests build
//! (docs/spec/installation.md#application-forms), and the wait for a program that a test runs, with the signal that ended it and its use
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

#[cfg(windows)]
#[path = "windows/signal_end.rs"]
mod signal_end;

pub use signal_end::{Usage, signal, wait};
