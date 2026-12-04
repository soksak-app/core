//! The system calls of the integration tests on Windows that are not implemented: each call fails its test with an error that
//! names the operation.

use std::path::Path;

/// The local socket listener of the tests, which no call produces on Windows.
pub type Listener = std::net::TcpListener;

/// Fails: the local socket listener is not implemented on Windows.
pub fn bind_listener(_path: &Path) -> std::io::Result<Listener> {
    Err(std::io::Error::other(
        "local socket listener is not implemented on windows",
    ))
}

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

/// Fails the test: the parent process identifier is not implemented on Windows.
pub fn parent_process_id() -> u32 {
    panic!("parent process id is not implemented on windows")
}

/// Fails the test: Windows ends no process by a signal, so a kill by signal is not implemented on Windows.
pub fn ended_by_kill(_status: std::process::ExitStatus) -> bool {
    panic!("kill signal is not implemented on windows")
}

/// Fails: a kill by signal is not implemented on Windows.
pub fn kill_process(_pid: i32) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "kill signal is not implemented on windows",
    ))
}

/// Fails: a kill by signal and the reap of a child are not implemented on Windows.
pub fn kill_and_reap(_pid: i32, _name: &str) -> Result<(), String> {
    Err("kill and reap is not implemented on windows".to_string())
}

/// Fails the test: the check of a process by signal 0 is not implemented on Windows.
pub fn process_exists(_pid: i32) -> bool {
    panic!("process check is not implemented on windows")
}

/// Fails the test: the check of a process by signal 0 is not implemented on Windows.
pub fn process_reaped(_pid: i32) -> bool {
    panic!("process check is not implemented on windows")
}

/// Fails: sessions are not implemented on Windows.
pub fn session_of(_pid: i32) -> std::io::Result<i32> {
    Err(std::io::Error::other(
        "session is not implemented on windows",
    ))
}

/// Fails the test: sessions are not implemented on Windows.
pub fn own_session() -> i32 {
    panic!("session is not implemented on windows")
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

/// Fails: the check of a process by signal 0 is not implemented on Windows.
pub fn process_probe(_pid: i32) -> std::io::Result<bool> {
    Err(std::io::Error::other(
        "process check is not implemented on windows",
    ))
}

/// Fails the test: the inode of a file is not implemented on Windows.
pub fn file_inode(_metadata: &std::fs::Metadata) -> u64 {
    panic!("file inode is not implemented on windows")
}

/// Fails the test: process groups are not implemented on Windows.
pub fn join_process_group(_command: &mut std::process::Command, _group: i32) {
    panic!("process group is not implemented on windows")
}

/// Fails: process groups are not implemented on Windows.
pub fn kill_process_group(_group: i32) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "process group is not implemented on windows",
    ))
}

/// Fails the test: process groups are not implemented on Windows.
pub fn ended_group_signal_answer() -> Result<(), std::io::ErrorKind> {
    panic!("process group is not implemented on windows")
}

/// Fails: the termination signal is not implemented on Windows.
pub fn raise_termination() -> std::io::Result<()> {
    Err(std::io::Error::other(
        "termination signal is not implemented on windows",
    ))
}

/// Fails the test: the termination signal is not implemented on Windows.
pub fn ended_by_termination(_status: std::process::ExitStatus) -> bool {
    panic!("termination signal is not implemented on windows")
}

/// Fails the test: file permission bits are not implemented on Windows.
pub fn with_file_permissions<T>(_action: impl FnOnce() -> T) -> T {
    panic!("file permission bits are not implemented on windows")
}

/// The error by which Windows refuses every footprint reading: the footprint is not implemented on it.
pub fn footprint_failure_prefix(_pid: u32) -> String {
    "process footprint is not implemented on windows".to_string()
}

/// Fails the test: the folder of the crash reports is not implemented on Windows.
pub fn judge_crash_reports_folder(_answer: Result<std::path::PathBuf, String>) {
    panic!("crash reports folder is not implemented on windows")
}
