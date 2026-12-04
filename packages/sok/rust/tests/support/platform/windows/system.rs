//! The operations of the operating system that the sok tests use. Windows has symbolic links, the end of a process by its
//! handle and no signals; it keeps no Unix mode, names no file with bytes that are not UTF-16 text, and has no Unix socket,
//! so the tests that need one of those end with the reason.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::Shutdown;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

/// Sets the Unix mode of the file or directory at path.
pub fn set_mode(_path: &Path, _mode: u32) -> std::io::Result<()> {
    panic!("the Unix mode of a file is not implemented on windows")
}

/// The effective user id of this process, which Windows does not have.
pub fn effective_user() -> u32 {
    panic!("the effective user id is not implemented on windows")
}

/// The Unix mode of the file or directory at path, with the kind of the file.
pub fn mode(_path: &Path) -> std::io::Result<u32> {
    panic!("the Unix mode of a file is not implemented on windows")
}

/// Creates a symbolic link at link that names target, a directory link for a directory and a file link otherwise.
pub fn symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) -> std::io::Result<()> {
    let (target, link) = (target.as_ref(), link.as_ref());
    let resolved = link
        .parent()
        .map_or_else(|| target.to_path_buf(), |parent| parent.join(target));
    if resolved.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

/// An operating system text of the bytes, which need not be UTF-8.
pub fn os_text(_bytes: &[u8]) -> std::ffi::OsString {
    panic!("a file name of bytes is not implemented on windows")
}

/// The signal that ended a child: Windows ends every process with an exit code and no process by a signal.
pub fn exit_signal(_status: std::process::ExitStatus) -> Option<i32> {
    None
}

/// Ends the process pid; a process that does not exist has ended.
pub fn end_process(pid: u32) -> std::io::Result<()> {
    // SAFETY: OpenProcess takes a process id; the handle is closed below.
    let process = match unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(error) => return Err(std::io::Error::other(error)),
    };
    // SAFETY: the handle has the right to terminate the process.
    let ended = unsafe { TerminateProcess(process, 1) };
    // SAFETY: the handle was opened above and is closed once.
    let closed = unsafe { CloseHandle(process) };
    ended.map_err(std::io::Error::other)?;
    closed.map_err(std::io::Error::other)
}

/// Asks the process pid to terminate.
pub fn request_termination(_pid: u32) -> std::io::Result<()> {
    panic!("the termination signal of a process is not implemented on windows")
}

/// The listener of a local socket, which the case player binds.
pub struct LocalListener;

impl LocalListener {
    pub fn bind(_path: impl AsRef<Path>) -> std::io::Result<Self> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
    pub fn accept(&self) -> std::io::Result<(LocalStream, ())> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
    pub fn try_clone(&self) -> std::io::Result<Self> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
}

/// The stream of a local socket.
pub struct LocalStream;

impl LocalStream {
    pub fn connect(_path: impl AsRef<Path>) -> std::io::Result<Self> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
    pub fn try_clone(&self) -> std::io::Result<Self> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
    pub fn shutdown(&self, _how: Shutdown) -> std::io::Result<()> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
}

impl Read for LocalStream {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
}

impl Write for LocalStream {
    fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
    fn flush(&mut self) -> std::io::Result<()> {
        panic!("the Unix socket of the case player is not implemented on windows")
    }
}
