//! The application form of the operating system that the application update tests build
//! (docs/spec/installation.md#application-forms).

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
