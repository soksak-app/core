//! The process checks of the integration tests on Windows. A process is checked through a handle that OpenProcess gives: no
//! handle for its identifier (ERROR_INVALID_PARAMETER) means that no process has it, which is the end and the reap of a Unix
//! process in one, because the system frees the identifier when the last handle of the process closes. A process is ended
//! with TerminateProcess and the exit code 1, the code with which the host ends the processes of a group
//! (src/platform/windows/child_process.rs). The session of a process is its console: a process that the host starts in a new
//! session has no console (DETACHED_PROCESS), so it is not among the processes of the console of the test.

use windows::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_HANDLE, ERROR_INVALID_PARAMETER, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Console::GetConsoleProcessList;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess, WaitForSingleObject,
};

/// The exit code with which TerminateProcess ends a process here and the host ends a process group.
const FORCED_EXIT: u32 = 1;

/// An open handle of a process, closed when the value is dropped.
struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by OpenProcess and is closed once.
        if let Err(error) = unsafe { CloseHandle(self.0) } {
            eprintln!("cannot close a process handle: {error}");
        }
    }
}

/// Opens the process pid with access; Ok(None) when no process has the identifier.
fn open(pid: i32, access: PROCESS_ACCESS_RIGHTS) -> std::io::Result<Option<Process>> {
    let pid = u32::try_from(pid).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{pid} is no process identifier"),
        )
    })?;
    // SAFETY: OpenProcess takes a process identifier by value; the handle is closed by Process.
    match unsafe { OpenProcess(access, false, pid) } {
        Ok(handle) => Ok(Some(Process(handle))),
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => Ok(None),
        Err(error) => Err(std::io::Error::other(error)),
    }
}

/// Whether the process of handle runs: its handle is not signaled.
fn runs(process: &Process) -> std::io::Result<bool> {
    // SAFETY: the handle has SYNCHRONIZE access; a wait of 0 ms only reads its state.
    let state = unsafe { WaitForSingleObject(process.0, 0) };
    if state == WAIT_TIMEOUT {
        Ok(true)
    } else if state == WAIT_OBJECT_0 {
        Ok(false)
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// The identifier of the parent process of this process, from the process table of the system.
pub fn parent_process_id() -> u32 {
    let own = std::process::id();
    // SAFETY: the snapshot is closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .unwrap_or_else(|error| panic!("cannot read the process table: {error}"));
    let snapshot = Process(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: entry has its size set, and the snapshot is open.
    let mut next = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while next.is_ok() {
        if entry.th32ProcessID == own {
            return entry.th32ParentProcessID;
        }
        // SAFETY: as above.
        next = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    panic!("the process table holds no process {own}")
}

/// Whether an ended process ended by a force end: the exit code that TerminateProcess and the end of a group give.
pub fn ended_by_kill(status: std::process::ExitStatus) -> bool {
    status.code().map(|code| code as u32) == Some(FORCED_EXIT)
}

/// Ends the process pid with TerminateProcess.
pub fn kill_process(pid: i32) -> std::io::Result<()> {
    let process = open(pid, PROCESS_TERMINATE)?.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, format!("no process {pid}"))
    })?;
    // SAFETY: the handle has PROCESS_TERMINATE access.
    unsafe { TerminateProcess(process.0, FORCED_EXIT) }.map_err(std::io::Error::other)
}

/// Ends the process pid, which the text name names, and waits for its end. A process that no longer exists has ended.
pub fn kill_and_reap(pid: i32, name: &str) -> Result<(), String> {
    let Some(process) = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)
        .map_err(|error| format!("ending {name} {pid}: {error}"))?
    else {
        return Ok(());
    };
    // SAFETY: the handle has PROCESS_TERMINATE access. A process that ended already refuses the call with access denied,
    // and the wait below judges its end.
    let ended = unsafe { TerminateProcess(process.0, FORCED_EXIT) };
    // SAFETY: the handle has SYNCHRONIZE access.
    if unsafe { WaitForSingleObject(process.0, INFINITE) } != WAIT_OBJECT_0 {
        return Err(format!(
            "waiting for {name} {pid}: {}",
            std::io::Error::last_os_error()
        ));
    }
    // The process has ended now; a refused end is the end of a process that had ended before the call.
    ended.or(Ok(()))
}

/// Whether a process of this identifier runs.
pub fn process_exists(pid: i32) -> bool {
    process_probe(pid).unwrap_or_else(|error| panic!("cannot check process {pid}: {error}"))
}

/// Whether no process has the identifier pid.
pub fn process_reaped(pid: i32) -> bool {
    open(pid, PROCESS_SYNCHRONIZE)
        .unwrap_or_else(|error| panic!("cannot check process {pid}: {error}"))
        .is_none()
}

/// Whether a process of this identifier runs: Ok(false) when no process has it or its process has ended, and the error of
/// any other failure.
pub fn process_probe(pid: i32) -> std::io::Result<bool> {
    match open(pid, PROCESS_SYNCHRONIZE)? {
        Some(process) => runs(&process),
        None => Ok(false),
    }
}

/// Whether the process pid runs in a session of its own: it is not one of the processes of the console of the test. A test
/// without a console shares it with no process: the call fails with ERROR_INVALID_HANDLE, and every process runs in a session of
/// its own, as the Go test platform judges it.
pub fn leads_own_session(pid: i32) -> std::io::Result<bool> {
    let mut processes = vec![0u32; 64];
    loop {
        // SAFETY: processes has room for its length of identifiers.
        let count = unsafe { GetConsoleProcessList(&mut processes) } as usize;
        if count == 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_INVALID_HANDLE.0 as i32) {
                return Ok(true);
            }
            return Err(error);
        }
        if count <= processes.len() {
            processes.truncate(count);
            return Ok(!processes.contains(&(pid as u32)));
        }
        processes.resize(count, 0);
    }
}

/// A process held by a handle from the read of its identifier, so that a later check sees the end of that process: the
/// system gives a freed identifier to a new process soon, and a check by the identifier alone would see that process.
pub struct HeldProcess(Process);

/// Holds the running process pid; an identifier that no process has is an error.
pub fn hold_process(pid: i32) -> std::io::Result<HeldProcess> {
    match open(pid, PROCESS_SYNCHRONIZE)? {
        Some(process) => Ok(HeldProcess(process)),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("no process has the identifier {pid}"),
        )),
    }
}

impl HeldProcess {
    /// Whether the held process has ended: its handle is signaled. The handle of the check keeps the process object, so its
    /// end stands for its reap.
    pub fn reaped(&self) -> bool {
        !runs(&self.0).unwrap_or_else(|error| panic!("cannot check a held process: {error}"))
    }
}
