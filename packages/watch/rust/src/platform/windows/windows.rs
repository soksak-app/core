//! The file watch library on Windows: the ReadDirectoryChangesW watch of folders through notify (read_directory_changes.rs), the
//! watcher that the Rust host used on Windows before the library, and the descriptor limit, which Windows does not have
//! (limit.rs).

use std::sync::mpsc::Sender;

use super::{System, SystemEvent};

#[path = "read_directory_changes.rs"]
mod read_directory_changes;

#[path = "limit.rs"]
mod limit;

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    read_directory_changes::start(events)
}

pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    limit::raise_descriptor_limit()
}
