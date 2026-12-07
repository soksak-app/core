//! The file watch library on Windows. No backend is implemented on Windows, so no watch is.

use std::sync::mpsc::Sender;

use super::{System, SystemEvent};

#[path = "unsupported.rs"]
mod unsupported;

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    unsupported::start(events)
}

pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    unsupported::raise_descriptor_limit()
}
