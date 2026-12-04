//! The system calls of the integration tests on Windows. The termination of a child is a console control event of its process group,
//! and a FIFO is a named pipe; each other call is not implemented and names its operation (unsupported.rs).

use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND};
use windows::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::core::PCWSTR;

#[path = "unsupported.rs"]
mod unsupported;

pub use unsupported::*;

/// The flag of a process that leads a process group of its own (CREATE_NEW_PROCESS_GROUP).
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// The exit code of a process that the default handler of a console control event ended (STATUS_CONTROL_C_EXIT).
const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;

/// The size in bytes of the output and the input buffer of the pipe of a FIFO.
const FIFO_BUFFER: u32 = 4096;

/// The number of the next FIFO of this process, which makes the name of its pipe unique.
static NEXT_FIFO: AtomicU64 = AtomicU64::new(0);

/// Makes command start as the leader of a process group of its own, so the termination that it raises reaches only its group.
pub fn own_termination_group(command: &mut Command) {
    command.creation_flags(CREATE_NEW_PROCESS_GROUP);
}

/// Raises the termination of this process: the break event of the console to the process group that this process leads.
pub fn raise_termination() -> std::io::Result<()> {
    // SAFETY: the function takes the event and the group by value.
    unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, std::process::id()) }
        .map_err(std::io::Error::other)
}

/// Whether an ended process ended by the default handler of a console control event.
pub fn ended_by_termination(status: ExitStatus) -> bool {
    status.code().map(|code| code as u32) == Some(STATUS_CONTROL_C_EXIT)
}

/// A FIFO of the tests: a reader that opens its path is held until the writer that `open_writer` gives closes it. Windows has no
/// FIFO in a folder, so the FIFO is a named pipe whose one instance this process holds as its writer: a reader opens the path as a
/// client, and its read ends with the end of the file when the writer closes the pipe (ERROR_BROKEN_PIPE, which the standard
/// libraries of Rust and Go read as the end of the file).
pub struct Fifo {
    path: PathBuf,
    pipe: OwnedHandle,
}

impl Fifo {
    /// The path that a reader opens.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Opens the writer of the FIFO. The open returns once a reader opened the path: ConnectNamedPipe waits for the client, and
    /// a client that opened the pipe before the wait answers ERROR_PIPE_CONNECTED.
    pub fn open_writer(self) -> std::io::Result<File> {
        // SAFETY: the handle is the open pipe instance of the FIFO; the call without an OVERLAPPED waits for the client.
        match unsafe { ConnectNamedPipe(HANDLE(self.pipe.as_raw_handle()), None) } {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => {}
            Err(error) => {
                return Err(std::io::Error::other(format!(
                    "{}: {error}",
                    self.path.display()
                )));
            }
        }
        Ok(File::from(self.pipe))
    }
}

/// Makes the FIFO name: the named pipe `\.\pipe\soksak-test-<pid>-<number>-<name>` with one instance, which refuses the clients of
/// other computers. A named pipe lives in the pipe file system and not in a folder, so folder names no part of the path.
pub fn fifo(_folder: &Path, name: &str) -> std::io::Result<Fifo> {
    let path = PathBuf::from(format!(
        r"\.\pipe\soksak-test-{}-{}-{name}",
        std::process::id(),
        NEXT_FIFO.fetch_add(1, Ordering::Relaxed)
    ));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: wide is a NUL-terminated name that lives for the call.
    let pipe = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide.as_ptr()),
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            FIFO_BUFFER,
            FIFO_BUFFER,
            0,
            None,
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::other(format!(
            "{}: {}",
            path.display(),
            std::io::Error::last_os_error()
        )));
    }
    // SAFETY: pipe is a new pipe instance that nothing else owns.
    let pipe = unsafe { OwnedHandle::from_raw_handle(pipe.0) };
    Ok(Fifo { path, pipe })
}
