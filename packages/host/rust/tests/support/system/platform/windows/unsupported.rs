//! The system calls of the integration tests on Windows that are not implemented: each call fails its test with an error that
//! names the operation.

use std::path::Path;

/// Fails: a FIFO is not implemented on Windows.
pub fn make_fifo(_path: &Path, _mode: u32) -> std::io::Result<()> {
    Err(std::io::Error::other("fifo is not implemented on windows"))
}

/// Fails the test: the local time of the tests is not implemented on Windows.
pub fn local_time(_format: &str) -> String {
    panic!("local time is not implemented on windows")
}

/// Fails the test: an inherited descriptor is not implemented on Windows.
///
/// # Safety
///
/// It reads no descriptor.
pub unsafe fn inherited_file(_fd: i32) -> std::fs::File {
    panic!("inherited descriptor is not implemented on windows")
}

/// The error by which Windows refuses every footprint reading: the footprint is not implemented on it.
pub fn footprint_failure_prefix(_pid: u32) -> String {
    "process footprint is not implemented on windows".to_string()
}
