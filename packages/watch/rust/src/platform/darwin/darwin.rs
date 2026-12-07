//! The file watch library on macOS: the kqueue watch of folders and the raise of the descriptor limit.

use std::sync::mpsc::Sender;

use super::{System, SystemEvent};

#[path = "kqueue.rs"]
mod kqueue;

#[path = "limit.rs"]
mod limit;

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    kqueue::start(events)
}

pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    limit::raise_descriptor_limit()
}
