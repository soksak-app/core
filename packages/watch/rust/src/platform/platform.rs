//! The operating system specific parts of the file watch library: the system watch of a folder and the raise of the descriptor
//! limit. Each `platform/<os>/` module implements them for its operating system, and the build compiles only the module of its
//! target.
#![cfg_attr(
    target_os = "windows",
    expect(
        dead_code,
        reason = "Windows has no backend, so no event is made there"
    )
)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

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
use darwin as current;
#[cfg(target_os = "linux")]
use linux as current;
#[cfg(target_os = "windows")]
use windows as current;

/// What an event of the system says of a path: an entry was created in a watched folder, a file was written, or a path was removed
/// or renamed away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Create,
    Write,
    Remove,
    Rename,
}

/// An event of the system watch.
#[derive(Debug)]
pub(crate) enum SystemEvent {
    Change {
        path: PathBuf,
        op: Op,
    },
    /// The system dropped events, so every watch may have missed a change.
    #[cfg_attr(
        target_os = "macos",
        expect(
            dead_code,
            reason = "kqueue drops no event; the inotify queue of Linux overflows"
        )
    )]
    Overflow,
    /// An error of the system watch that no call returns.
    Failed(String),
}

/// The error of an operation of the system watch.
#[derive(Debug)]
pub(crate) enum SystemError {
    /// The path does not exist (add) or is not watched (remove).
    Absent,
    Other(String),
}

/// The system watch of folders: each held folder reports its entries and the content of the files directly in it, and its own
/// removal or rename.
pub(crate) trait System: Send {
    fn add(&mut self, path: &Path) -> Result<(), SystemError>;
    fn remove(&mut self, path: &Path) -> Result<(), SystemError>;
}

/// Starts the system watch of the platform; it sends its events to `events` until it is dropped.
pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    current::start(events)
}

/// Raises the soft limit of open descriptors of the process to its hard limit.
pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    current::raise_descriptor_limit()
}
