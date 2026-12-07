//! The operations of the file watch library that are not implemented on Windows.

use std::sync::mpsc::Sender;

use super::super::{System, SystemEvent};

pub(crate) fn start(_events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    Err("file watch is not implemented on windows".into())
}

pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    Err("file watch is not implemented on windows".into())
}
