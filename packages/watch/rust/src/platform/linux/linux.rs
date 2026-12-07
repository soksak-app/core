//! The file watch library on Linux: the inotify watch of folders through notify, which the cases chose
//! (docs/spec/file-watch.md#backends), and the raise of the descriptor limit.

use std::sync::mpsc::Sender;

use super::{System, SystemEvent};

#[path = "inotify.rs"]
mod inotify;

#[path = "limit.rs"]
mod limit;

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    inotify::start(events)
}

pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    limit::raise_descriptor_limit()
}
