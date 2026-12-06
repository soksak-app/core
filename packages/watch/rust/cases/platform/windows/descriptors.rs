//! The descriptors of a process on Windows, which the runner does not read.

const NOT_IMPLEMENTED: &str = "file watch cases: not implemented on windows";

/// No limit is saved on Windows.
pub struct Saved;

pub fn descriptor_count() -> Result<usize, String> {
    Err(NOT_IMPLEMENTED.into())
}

pub fn limit_descriptors(_limit: u64) -> Result<Saved, String> {
    Err(NOT_IMPLEMENTED.into())
}

pub fn restore_descriptors(_saved: Saved) -> Result<(), String> {
    Err(NOT_IMPLEMENTED.into())
}
