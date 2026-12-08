//! The system calls of the integration tests on Windows. The termination of a child is a console control event of its process group,
//! a local socket and a FIFO are named pipes (local_socket.rs), and the process of another user is the System process; each other
//! call is not implemented and names its operation (unsupported.rs).

use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{
    ERROR_INSUFFICIENT_BUFFER, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
};
use windows::Win32::Security::{
    GetTokenInformation, IsWellKnownSid, TOKEN_QUERY, TOKEN_USER, TokenUser, WinLocalSystemSid,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND};
use windows::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

#[path = "local_socket.rs"]
mod local_socket;
#[path = "processes.rs"]
mod processes;
#[path = "unsupported.rs"]
mod unsupported;

pub use local_socket::*;
pub use processes::*;
pub use unsupported::*;

/// The flag of a process that leads a process group of its own (CREATE_NEW_PROCESS_GROUP).
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// The exit code of a process that the default handler of a console control event ended (STATUS_CONTROL_C_EXIT).
const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;

/// The size in bytes of the output and the input buffer of the pipe of a FIFO.
const FIFO_BUFFER: u32 = 4096;

/// The process identifier of the System process of Windows, which the account LocalSystem runs from the start of the system.
const SYSTEM_PROCESS: u32 = 4;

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

/// Gives a live process of another user than the user of the test: the System process (pid 4), which the account LocalSystem runs
/// from the start of the system, so the test gets no child. The process is read from the process table through the platform
/// interface of the host, which lists the processes of every account, and it started before this call, so only its account tells
/// it from a publisher of an endpoint. A test that LocalSystem runs fails, as the System process is then a process of its user.
pub fn process_of_another_user() -> std::io::Result<(u32, Option<std::process::Child>)> {
    if runs_as_local_system()? {
        return Err(std::io::Error::other(
            "process of another user: the test runs as LocalSystem, the account of the System process",
        ));
    }
    let platform = crate::host_platform::current().map_err(std::io::Error::other)?;
    let Some(entry) = platform
        .process_entry(SYSTEM_PROCESS)
        .map_err(std::io::Error::other)?
    else {
        return Err(std::io::Error::other(format!(
            "process of another user: the process table lists no System process (pid {SYSTEM_PROCESS})"
        )));
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(std::io::Error::other)?
        .as_millis();
    if u128::try_from(entry.started).is_ok_and(|started| started > now) {
        return Err(std::io::Error::other(format!(
            "process of another user: the System process (pid {SYSTEM_PROCESS}) started at {} ms, after now ({now} ms)",
            entry.started
        )));
    }
    Ok((SYSTEM_PROCESS, None))
}

/// Whether the user of the token of this process is the account LocalSystem.
fn runs_as_local_system() -> std::io::Result<bool> {
    let failed = |what: &str, error: &dyn std::fmt::Display| {
        std::io::Error::other(format!(
            "the user of the token of the test: {what}: {error}"
        ))
    };
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess returns the pseudo handle of this process, and token is a valid place for the handle of the token.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|error| failed("OpenProcessToken", &error))?;
    // SAFETY: the token was just opened and nothing else owns it.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut length = 0u32;
    // SAFETY: the first call asks only for the length; it fails with ERROR_INSUFFICIENT_BUFFER, which the length answers.
    match unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            None,
            0,
            &mut length,
        )
    } {
        Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {}
        Ok(()) => return Err(failed("GetTokenInformation", &"no length was asked for")),
        Err(error) => return Err(failed("GetTokenInformation", &error)),
    }
    // The buffer of u64 values aligns the TOKEN_USER at its start.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: buffer holds length bytes and length is a valid output.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }
    .map_err(|error| failed("GetTokenInformation", &error))?;
    // SAFETY: the call wrote a TOKEN_USER at the start of the aligned buffer, and its SID lies in the same buffer.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    // SAFETY: the SID lies in the live buffer.
    Ok(unsafe { IsWellKnownSid(user.User.Sid, WinLocalSystemSid) }.as_bool())
}

/// The key of the settings of the local dumps of Windows Error Reporting.
const LOCAL_DUMPS: &str = r"HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";

/// Judges the answer of the platform for the folder of the crash reports: Windows Error Reporting writes the dumps of a crashed
/// process only when its key `LocalDumps` exists, so without the key the answer is the error that names it, and with the key it is
/// an absolute folder. The registry is read with `reg` of the system, independently of the host; the value that the key names is
/// judged by the unit test of the windows module (platform.windows.crash.folder-is-the-local-dumps-folder).
pub fn judge_crash_reports_folder(answer: Result<PathBuf, String>) {
    let query = Command::new("reg")
        .args(["query", LOCAL_DUMPS])
        .output()
        .expect("reg query of the local dumps key");
    if query.status.success() {
        let directory = answer.unwrap();
        assert!(directory.is_absolute(), "{directory:?}");
    } else {
        let error = answer.unwrap_err();
        assert!(
            error.starts_with("Windows Error Reporting writes no local dumps"),
            "{error}"
        );
    }
}

/// The reason of a failed open of a missing file, as the file errors of the host write it: the English text of
/// ERROR_FILE_NOT_FOUND with a lowercase first letter.
pub const MISSING_FILE_REASON: &str = "the system cannot find the file specified.";
