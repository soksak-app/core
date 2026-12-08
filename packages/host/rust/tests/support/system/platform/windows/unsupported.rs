//! The system calls of the integration tests on Windows that are not implemented: each call fails its test with an error that
//! names the operation.

use std::path::Path;

/// Fails: a directory with a Unix mode is not implemented on Windows.
pub fn create_dir_with_mode(_path: &Path, _mode: u32) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "directory with a mode is not implemented on windows",
    ))
}

/// Fails: a symbolic link of the tests is not implemented on Windows.
pub fn link(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "symbolic link is not implemented on windows",
    ))
}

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

/// Fails the test: the inode of a file is not implemented on Windows.
pub fn file_inode(_metadata: &std::fs::Metadata) -> u64 {
    panic!("file inode is not implemented on windows")
}

/// Fails the test: file permission bits are not implemented on Windows.
pub fn with_file_permissions<T>(_action: impl FnOnce() -> T) -> T {
    panic!("file permission bits are not implemented on windows")
}

/// The error by which Windows refuses every footprint reading: the footprint is not implemented on it.
pub fn footprint_failure_prefix(_pid: u32) -> String {
    "process footprint is not implemented on windows".to_string()
}
