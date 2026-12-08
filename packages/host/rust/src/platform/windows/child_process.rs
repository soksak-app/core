//! The process group and the output pipes of a child process that the host starts as a sidecar, as the setup or as a program run
//! (docs/spec/sidecars.md#declaration-and-startup). The process group of Windows is a job object: the system puts each process
//! that a process of the job starts into the job, and `TerminateJobObject` ends them all. `start_process_group` creates the job
//! and then the process in it (`PROC_THREAD_ATTRIBUTE_JOB_LIST`), and the job ends its processes when its last handle closes
//! (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), so a host that ends at any moment leaves no process of a group behind. A process
//! that leads a session (`new_session`) has no job and is a group of itself.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::sync::{Arc, Mutex, PoisonError};

use ::windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_INSUFFICIENT_BUFFER,
    ERROR_INVALID_PARAMETER, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_OPERATION_ABORTED, HANDLE,
    HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HWND, LPARAM, SetHandleInformation, WAIT_OBJECT_0,
};
use ::windows::Win32::Security::SECURITY_ATTRIBUTES;
use ::windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile,
};
use ::windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent, GetConsoleProcessList,
};
use ::windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use ::windows::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use ::windows::Win32::System::Pipes::{
    CreateNamedPipeW, CreatePipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_WAIT, PeekNamedPipe,
};
use ::windows::Win32::System::Threading::{
    CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateEventW,
    CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    OpenProcess, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_JOB_LIST,
    PROCESS_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, STARTUPINFOW, SetEvent, TerminateProcess, UpdateProcThreadAttribute,
    WaitForMultipleObjects, WaitForSingleObject,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
};
use ::windows::core::{BOOL, PCWSTR, PWSTR};

/// The job of each group by the process id of its leader, as the address of its handle.
static JOBS: Mutex<Option<HashMap<u32, isize>>> = Mutex::new(None);

/// The jobs of the groups. A holder that a panic ended left each job whole, because each change is one insert or remove.
fn jobs() -> std::sync::MutexGuard<'static, Option<HashMap<u32, isize>>> {
    JOBS.lock()
        // default: each change of the map is one insert or remove, so a panic leaves it whole.
        .unwrap_or_else(PoisonError::into_inner)
}

/// The processes that share the console of the host, or none for a host without a console.
fn console_processes() -> Vec<u32> {
    let mut list = vec![0u32; 64];
    loop {
        // SAFETY: the list has the length that the slice states.
        let count = unsafe { GetConsoleProcessList(&mut list) } as usize;
        // A host without a console has no process list, and the call answers 0 for it.
        if count <= list.len() {
            list.truncate(count);
            return list;
        }
        list = vec![0u32; count];
    }
}

/// Creates the job of a new group, which ends its processes when its last handle closes.
fn new_group_job() -> Result<OwnedHandle, String> {
    use std::os::windows::io::FromRawHandle;
    // SAFETY: a job without attributes and name.
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }
        .map_err(|error| format!("CreateJobObjectW: {error}"))?;
    // SAFETY: the call created the handle, which this owner closes once.
    let job = unsafe { OwnedHandle::from_raw_handle(job.0) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the limits have the size that the call states.
    unsafe {
        SetInformationJobObject(
            HANDLE(job.as_raw_handle()),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    }
    .map_err(|error| format!("SetInformationJobObject: {error}"))?;
    Ok(job)
}

/// Closes a handle.
fn close(handle: HANDLE) -> Result<(), String> {
    // SAFETY: the caller owns the handle and closes it once.
    unsafe { CloseHandle(handle) }.map_err(|error| error.to_string())
}

/// Ends every process of the job of the group pid with the exit code 1 and closes the job, or ends the process pid when it leads
/// no job. A process that does not exist has ended.
pub fn end_process_group(pid: u32) -> Result<(), String> {
    end_group_with(pid, 1)
}

/// Ends every process of the job of the group pid with code and closes the job, or ends the process pid with code when it leads
/// no job.
fn end_group_with(pid: u32, code: u32) -> Result<(), String> {
    let job = jobs().get_or_insert_with(HashMap::new).remove(&pid);
    let ended = match job {
        None => end_process(pid, code),
        Some(job) => {
            let job = HANDLE(job as *mut _);
            // SAFETY: the map held the open job, which this call closes.
            let terminated =
                unsafe { TerminateJobObject(job, code) }.map_err(|error| error.to_string());
            match (terminated, close(job)) {
                (Ok(()), Ok(())) => Ok(()),
                (Err(error), Ok(())) => Err(error),
                (Ok(()), Err(closed)) => Err(format!("close the job: {closed}")),
                (Err(error), Err(closed)) => Err(format!("{error}; close the job: {closed}")),
            }
        }
    };
    ended.map_err(|error| format!("end process group {pid}: {error}"))
}

/// Ends the process pid; `OpenProcess` answers `ERROR_INVALID_PARAMETER` for a process that does not exist, which has ended.
fn end_process(pid: u32, code: u32) -> Result<(), String> {
    // SAFETY: the call opens the process by its id.
    let process = match unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) }
    {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    // SAFETY: the process is open with the right to end it.
    let ended = match unsafe { TerminateProcess(process, code) } {
        // An ended process answers ERROR_ACCESS_DENIED to TerminateProcess; its handle still waits for its object.
        Err(error)
            if error.code() == ERROR_ACCESS_DENIED.to_hresult()
                // SAFETY: the process is open with the right to wait for it.
                && unsafe { WaitForSingleObject(process, 0) } == WAIT_OBJECT_0 =>
        {
            Ok(())
        }
        other => other.map_err(|error| error.to_string()),
    };
    match (ended, close(process)) {
        (Ok(()), closed) => closed,
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(closed)) => Err(format!("{error}; {closed}")),
    }
}

/// The processes of the job of the group pid, or the process pid alone when it leads no job.
fn group_processes(pid: u32) -> Result<Vec<u32>, String> {
    let Some(job) = jobs().get_or_insert_with(HashMap::new).get(&pid).copied() else {
        return Ok(vec![pid]);
    };
    // JOBOBJECT_BASIC_PROCESS_ID_LIST: two numbers of 32 bits, the assigned processes and those in the list, then the list.
    let mut size = 64;
    loop {
        let mut buffer = vec![0usize; 1 + size];
        // SAFETY: the buffer has the length that the call states.
        let queried = unsafe {
            QueryInformationJobObject(
                Some(HANDLE(job as *mut _)),
                JobObjectBasicProcessIdList,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * size_of::<usize>()) as u32,
                None,
            )
        };
        match queried {
            Err(error) if error.code() == ERROR_MORE_DATA.to_hresult() => size *= 2,
            Err(error) => return Err(format!("QueryInformationJobObject: {error}")),
            Ok(()) => {
                let listed = (buffer[0] >> 32) as usize;
                return Ok(buffer[1..1 + listed].iter().map(|id| *id as u32).collect());
            }
        }
    }
}

/// The state of one enumeration of `close_windows_of`.
struct WindowClose {
    members: HashSet<u32>,
    posted: bool,
    failures: Vec<String>,
}

/// Posts WM_CLOSE to a top-level window of a process of the enumeration that `state` names.
unsafe extern "system" fn close_window(window: HWND, state: LPARAM) -> BOOL {
    // SAFETY: close_windows_of passes its state, which lives during the enumeration.
    let state = unsafe { &mut *(state.0 as *mut WindowClose) };
    let mut owner = 0u32;
    // SAFETY: owner lives during the call.
    if unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) } == 0
        || !state.members.contains(&owner)
    {
        // A window that ended during the enumeration has no owner and is not a window of the group.
        return BOOL(1);
    }
    // SAFETY: the message carries no pointer.
    match unsafe {
        PostMessageW(
            Some(window),
            WM_CLOSE,
            Default::default(),
            Default::default(),
        )
    } {
        Ok(()) => state.posted = true,
        Err(error) => state
            .failures
            .push(format!("post WM_CLOSE to window {:?}: {error}", window.0)),
    }
    BOOL(1)
}

/// Posts WM_CLOSE to each top-level window of the processes members and tells whether it posted one.
fn close_windows_of(members: &[u32]) -> Result<bool, String> {
    if members.is_empty() {
        return Ok(false);
    }
    let mut state = WindowClose {
        members: members.iter().copied().collect(),
        posted: false,
        failures: Vec::new(),
    };
    // SAFETY: the state lives during the enumeration, which calls close_window on this thread.
    unsafe { EnumWindows(Some(close_window), LPARAM(&raw mut state as isize)) }
        .map_err(|error| format!("EnumWindows: {error}"))?;
    if state.failures.is_empty() {
        Ok(state.posted)
    } else {
        Err(state.failures.join("; "))
    }
}

/// Asks the processes of the group pid to end: it posts WM_CLOSE to each of their top-level windows, and sends
/// CTRL_BREAK_EVENT to the console process group pid when the group shares the console of the host. A group to which neither
/// is delivered cannot be asked, as a process without a handler of SIGTERM ends at it on Linux, so the termination ends
/// it with STATUS_CONTROL_C_EXIT, the exit of a console process at CTRL_BREAK_EVENT without a handler. A group without a
/// process has ended.
pub fn terminate_process_group(pid: u32) -> Result<(), String> {
    let asked = (|| {
        let members = group_processes(pid)?;
        let mut asked = close_windows_of(&members)?;
        if console_processes().contains(&pid) {
            // SAFETY: the group id is the leader of a console process group of the console of the host.
            unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid) }
                .map_err(|error| format!("GenerateConsoleCtrlEvent: {error}"))?;
            asked = true;
        }
        Ok::<_, String>(asked)
    })()
    .map_err(|error| format!("terminate process group {pid}: {error}"))?;
    if asked {
        Ok(())
    } else {
        end_group_with(pid, STATUS_CONTROL_C_EXIT)
    }
}

/// STATUS_CONTROL_C_EXIT, the exit code of a console process that ends at CTRL_BREAK_EVENT without a handler, which is the exit
/// by the termination (docs/spec/sidecars.md#declaration-and-startup).
pub const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;

/// Whether status is the exit by the termination: Windows has no terminate signal, so the exit with STATUS_CONTROL_C_EXIT, which
/// a process without a handler of CTRL_BREAK_EVENT and a group that the termination ends take, is that exit, and a process that
/// the termination asked by WM_CLOSE exits with the code that it chooses.
pub fn exited_by_termination(status: std::process::ExitStatus) -> bool {
    status.code().map(|code| code as u32) == Some(STATUS_CONTROL_C_EXIT)
}

/// Waits for the handle of the child process pid, which the system signals when the process ends, without closing the handle
/// of its owner, so its owner still reads its exit. A process that does not exist has exited; `OpenProcess` answers
/// `ERROR_INVALID_PARAMETER` for it.
pub fn wait_process_exit(pid: u32) -> Result<(), String> {
    // SAFETY: the call opens the process by its id.
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(error) => return Err(format!("wait for the exit of process {pid}: {error}")),
    };
    // SAFETY: the process is open with the right to wait for it.
    let event = unsafe { WaitForSingleObject(process, INFINITE) };
    let waited = if event == WAIT_OBJECT_0 {
        Ok(())
    } else {
        Err(format!(
            "wait for the exit of process {pid}: the wait answered {:#x}: {}",
            event.0,
            ::windows::core::Error::from_thread()
        ))
    };
    match (waited, close(process)) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), _) => Err(error),
        (Ok(()), Err(closed)) => Err(format!(
            "wait for the exit of process {pid}: close: {closed}"
        )),
    }
}

/// An output pipe of a child process whose reads end when its end is called: a read then takes what the pipe holds at that
/// moment and returns the end of the output, although another process keeps the write end open. The standard library opens its
/// end of a child pipe for overlapped reads, so a read waits for its own event and for the end event together.
pub struct ExitOutput {
    output: OwnedHandle,
    end: Arc<OwnedHandle>,
    read: OwnedHandle,
    ended: bool,
}

/// Ends the reads of an `ExitOutput`.
pub struct ExitEnd {
    end: Arc<OwnedHandle>,
}

/// Creates a manual-reset event that is not set.
fn new_event() -> Result<OwnedHandle, String> {
    // SAFETY: an event without attributes and name.
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map_err(|error| format!("output end event: {error}"))?;
    // SAFETY: the event is a new handle that nothing else owns.
    Ok(unsafe { std::os::windows::io::FromRawHandle::from_raw_handle(event.0) })
}

/// Makes the reads of output end with the end that it returns.
pub fn exit_output(output: OwnedHandle) -> Result<(ExitOutput, ExitEnd), String> {
    let end = Arc::new(new_event()?);
    Ok((
        ExitOutput {
            output,
            end: Arc::clone(&end),
            read: new_event()?,
            ended: false,
        },
        ExitEnd { end },
    ))
}

impl ExitEnd {
    /// Ends the reads of the output.
    pub fn end(&self) {
        // SAFETY: the end owns a reference to the event, which stays open during the call.
        if let Err(error) = unsafe { SetEvent(HANDLE(self.end.as_raw_handle())) } {
            super::application_log::log_error("sidecar output", format!("output end: {error}"));
        }
    }
}

impl ExitOutput {
    /// Starts an overlapped read into buffer, waits for it and, while `wait_end`, for the end event, and returns the bytes
    /// that it read; a read that the end stopped is `None`.
    fn overlapped_read(
        &mut self,
        buffer: &mut [u8],
        wait_end: bool,
    ) -> std::io::Result<Option<usize>> {
        let pipe = HANDLE(self.output.as_raw_handle());
        let mut overlapped = OVERLAPPED {
            hEvent: HANDLE(self.read.as_raw_handle()),
            ..Default::default()
        };
        let length = buffer.len().min(u32::MAX as usize);
        // SAFETY: the buffer and the overlapped structure live until the read completed, which this call waits for.
        let started = unsafe {
            ReadFile(
                pipe,
                Some(&mut buffer[..length]),
                None,
                Some(&mut overlapped),
            )
        };
        if let Err(error) = started {
            if error.code() == ERROR_BROKEN_PIPE.to_hresult() {
                return Ok(Some(0));
            }
            if error.code() != ERROR_IO_PENDING.to_hresult() {
                return Err(std::io::Error::from_raw_os_error(error.code().0 & 0xffff));
            }
            if wait_end {
                let handles = [overlapped.hEvent, HANDLE(self.end.as_raw_handle())];
                // SAFETY: both handles are open.
                let event = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                if event.0 == WAIT_OBJECT_0.0 + 1 {
                    // SAFETY: the read of this overlapped structure is pending on the pipe.
                    match unsafe { CancelIoEx(pipe, Some(&overlapped)) } {
                        Ok(()) => {}
                        Err(error)
                            if error.code()
                                == ::windows::Win32::Foundation::ERROR_NOT_FOUND.to_hresult() => {}
                        Err(error) => {
                            return Err(std::io::Error::from_raw_os_error(error.code().0 & 0xffff));
                        }
                    }
                }
            }
        }
        let mut read = 0u32;
        // SAFETY: the overlapped structure belongs to the read of this call, which the wait completes.
        match unsafe { GetOverlappedResult(pipe, &overlapped, &mut read, true) } {
            Ok(()) => Ok(Some(read as usize)),
            Err(error) if error.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(Some(0)),
            Err(error) if error.code() == ERROR_OPERATION_ABORTED.to_hresult() => Ok(None),
            Err(error) => Err(std::io::Error::from_raw_os_error(error.code().0 & 0xffff)),
        }
    }

    /// Reads what the output holds now, without waiting; an output that holds nothing has ended.
    fn read_available(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let mut available = 0u32;
        // SAFETY: the count lives during the call.
        match unsafe {
            PeekNamedPipe(
                HANDLE(self.output.as_raw_handle()),
                None,
                0,
                None,
                Some(&mut available),
                None,
            )
        } {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_BROKEN_PIPE.to_hresult() => return Ok(0),
            Err(error) => return Err(std::io::Error::from_raw_os_error(error.code().0 & 0xffff)),
        }
        if available == 0 {
            return Ok(0);
        }
        let length = buffer.len().min(available as usize);
        // The pipe holds the bytes, so the read completes without waiting.
        match self.overlapped_read(&mut buffer[..length], false)? {
            Some(read) => Ok(read),
            // A read that waits for no end event is not stopped by it, so only a cancel of the system ends it this way.
            None => Err(std::io::Error::from_raw_os_error(
                ERROR_OPERATION_ABORTED.0 as i32,
            )),
        }
    }
}

impl Read for ExitOutput {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if !self.ended {
            if let Some(read) = self.overlapped_read(buffer, true)? {
                return Ok(read);
            }
            self.ended = true;
        }
        self.read_available(buffer)
    }
}

/// Writes one argument into a command line by the rule that the C runtime and CommandLineToArgvW read it with: an argument
/// without a space, a tab or a quote stays as it is, and any other is quoted, its quotes escaped and the backslashes before a
/// quote doubled. The rule names only characters of ASCII, so it applies to the UTF-16 units of any text of the system.
fn push_argument(line: &mut Vec<u16>, argument: &std::ffi::OsStr) {
    use std::os::windows::ffi::OsStrExt;
    let (space, tab, quote, backslash) = (
        u16::from(b' '),
        u16::from(b'\t'),
        u16::from(b'"'),
        u16::from(b'\\'),
    );
    let units: Vec<u16> = argument.encode_wide().collect();
    if !units.is_empty() && !units.iter().any(|unit| [space, tab, quote].contains(unit)) {
        line.extend(units);
        return;
    }
    line.push(quote);
    let mut backslashes = 0;
    for unit in units {
        if unit == backslash {
            backslashes += 1;
        } else if unit == quote {
            line.extend(std::iter::repeat_n(backslash, backslashes * 2 + 1));
            line.push(quote);
            backslashes = 0;
        } else {
            line.extend(std::iter::repeat_n(backslash, backslashes));
            line.push(unit);
            backslashes = 0;
        }
    }
    line.extend(std::iter::repeat_n(backslash, backslashes * 2));
    line.push(quote);
}

/// The command line of a program, without its ending NUL: its name as the first argument, then its arguments.
pub(super) fn command_line(name: &std::ffi::OsStr, args: &[std::ffi::OsString]) -> Vec<u16> {
    let mut line = Vec::new();
    push_argument(&mut line, name);
    for argument in args {
        line.push(u16::from(b' '));
        push_argument(&mut line, argument);
    }
    line
}

/// The environment block of CreateProcessW: each `name=value` ended by a NUL, and a NUL after the last.
fn environment_block(environment: &[(std::ffi::OsString, std::ffi::OsString)]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut block = Vec::new();
    for (name, value) in environment {
        block.extend(name.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

/// A NUL-terminated wide string of an operating system text.
fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.encode_wide().chain(Some(0)).collect()
}

/// The file of a program path: a path without an extension names the file with the extension `.exe` when that file exists,
/// as the start of the standard library takes it.
fn program_file(path: &std::path::Path) -> std::borrow::Cow<'_, std::path::Path> {
    if path.extension().is_none() {
        let mut file = path.as_os_str().to_os_string();
        file.push(".exe");
        let file = std::path::PathBuf::from(file);
        if file.is_file() {
            return std::borrow::Cow::Owned(file);
        }
    }
    std::borrow::Cow::Borrowed(path)
}

/// A pipe from a child to the host: the end that the host reads with overlapped reads (exit_output), which the child does not
/// inherit, and the end that the child writes, which it inherits. An anonymous pipe has no overlapped reads, so the pipe is a
/// named pipe of a name of its own that admits one client of this machine.
fn output_pipe() -> Result<(OwnedHandle, OwnedHandle), String> {
    use std::hash::{BuildHasher, Hasher};
    use std::os::windows::io::FromRawHandle;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut random = std::collections::hash_map::RandomState::new().build_hasher();
    random.write_u64(NEXT.fetch_add(1, Ordering::Relaxed));
    let name = wide(std::ffi::OsStr::new(&format!(
        r"\\.\pipe\soksak-output-{}-{:016x}",
        std::process::id(),
        random.finish()
    )));
    // SAFETY: the name lives during the call, which creates the first and only instance of the pipe.
    let read = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            4096,
            4096,
            0,
            None,
        )
    };
    if read.is_invalid() {
        return Err(format!(
            "CreateNamedPipeW: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: the call created the handle, which this owner closes once.
    let read = unsafe { OwnedHandle::from_raw_handle(read.0) };
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    // SAFETY: the name and the attributes live during the call, which opens the client end of the pipe.
    let write = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            FILE_GENERIC_WRITE.0,
            FILE_SHARE_MODE(0),
            Some(&raw const attributes),
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map_err(|error| format!("open the output pipe: {error}"))?;
    // SAFETY: the call opened the handle, which this owner closes once.
    Ok((read, unsafe { OwnedHandle::from_raw_handle(write.0) }))
}

/// A pipe from the host to a child: the end that the child reads, which it inherits, and the end that the host writes, which the
/// child does not inherit.
fn input_pipe() -> Result<(OwnedHandle, OwnedHandle), String> {
    use std::os::windows::io::FromRawHandle;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
    // SAFETY: both handles are valid for one write, and the attributes live during the call.
    unsafe { CreatePipe(&mut read, &mut write, Some(&raw const attributes), 0) }
        .map_err(|error| format!("CreatePipe: {error}"))?;
    // SAFETY: the call created both handles, which these owners close once.
    let (read, write) = unsafe {
        (
            OwnedHandle::from_raw_handle(read.0),
            OwnedHandle::from_raw_handle(write.0),
        )
    };
    // SAFETY: the write end is open; the child must not inherit it, or the input would not end when the host closes it.
    unsafe {
        SetHandleInformation(
            HANDLE(write.as_raw_handle()),
            HANDLE_FLAG_INHERIT.0,
            HANDLE_FLAGS(0),
        )
    }
    .map_err(|error| format!("SetHandleInformation: {error}"))?;
    Ok((read, write))
}

/// An inheritable handle of the null device for reading, the standard input of a program that reads nothing.
fn null_input() -> Result<OwnedHandle, String> {
    use std::os::windows::io::FromRawHandle;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    let name = wide(std::ffi::OsStr::new("NUL"));
    // SAFETY: the name lives during the call, which opens the null device.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            FILE_GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            Some(&raw const attributes),
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map_err(|error| format!("the null device: {error}"))?;
    // SAFETY: the call opened the handle, which the owner closes once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

/// Starts a program as the leader of a new console process group in a new job object, the process group of Windows, with
/// CreateProcessW: the standard library names no job at the start of a process, and it writes the program path as the first
/// argument of the command line, while the command line here begins with the name of the program, which the program reads as
/// its first argument, and the path of the file is the application name. The process is in its job from its creation
/// (PROC_THREAD_ATTRIBUTE_JOB_LIST), so a host that ends at any moment leaves no process of the group behind. It has no console
/// window of its own when the host has no console. Its standard input is the null device or a pipe, and its output is in two
/// pipes whose reads end at their end or at the end of the outputs (exit_output). Only its three standard handles are inherited
/// (PROC_THREAD_ATTRIBUTE_HANDLE_LIST), so no pipe of another start stays open in it.
pub fn start_process_group(
    program: super::super::ProgramStart<'_>,
) -> Result<super::super::StartedProgram, std::io::Error> {
    use std::os::windows::io::{FromRawHandle, IntoRawHandle};
    let other = std::io::Error::other;
    let (stdout_read, stdout_write) = output_pipe().map_err(other)?;
    let (stderr_read, stderr_write) = output_pipe().map_err(other)?;
    let (stdin, stdin_write) = match program.input {
        super::super::ProgramInput::Null => (null_input().map_err(other)?, None),
        super::super::ProgramInput::Pipe => {
            let (read, write) = input_pipe().map_err(other)?;
            (read, Some(write))
        }
    };
    let (stdout, end_stdout) = exit_output(stdout_read).map_err(other)?;
    let (stderr, end_stderr) = exit_output(stderr_read).map_err(other)?;
    let job = new_group_job().map_err(other)?;
    let jobs_of_process = [HANDLE(job.as_raw_handle())];
    let inherited = [
        HANDLE(stdin.as_raw_handle()),
        HANDLE(stdout_write.as_raw_handle()),
        HANDLE(stderr_write.as_raw_handle()),
    ];
    let mut size = 0usize;
    // The first call fails with ERROR_INSUFFICIENT_BUFFER and writes the size that a list of two attributes needs, which is all
    // that it is for; any other failure is reported.
    // SAFETY: the call writes only the size.
    if let Err(error) = unsafe { InitializeProcThreadAttributeList(None, 2, None, &mut size) }
        && error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
    {
        return Err(other(format!(
            "InitializeProcThreadAttributeList size: {error}"
        )));
    }
    let mut list_memory = vec![0u64; size.div_ceil(8)];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(list_memory.as_mut_ptr().cast());
    // SAFETY: the memory holds size bytes, aligned for the list.
    unsafe { InitializeProcThreadAttributeList(Some(list), 2, None, &mut size) }
        .map_err(|error| other(format!("InitializeProcThreadAttributeList: {error}")))?;
    let started: Result<PROCESS_INFORMATION, std::io::Error> = (|| {
        // SAFETY: the list is initialized, and the handles live until the process is created.
        unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(inherited.as_ptr().cast()),
                size_of_val(&inherited),
                None,
                None,
            )
        }
        .map_err(|error| other(format!("UpdateProcThreadAttribute handle list: {error}")))?;
        // SAFETY: the list is initialized, and the job lives until the process is created.
        unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
                Some(jobs_of_process.as_ptr().cast()),
                size_of_val(&jobs_of_process),
                None,
                None,
            )
        }
        .map_err(|error| other(format!("UpdateProcThreadAttribute job list: {error}")))?;
        let startup = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW {
                cb: size_of::<STARTUPINFOEXW>() as u32,
                dwFlags: STARTF_USESTDHANDLES,
                hStdInput: inherited[0],
                hStdOutput: inherited[1],
                hStdError: inherited[2],
                ..Default::default()
            },
            lpAttributeList: list,
        };
        let mut flags =
            CREATE_NEW_PROCESS_GROUP | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT;
        if console_processes().is_empty() {
            flags |= CREATE_NO_WINDOW;
        }
        let application = wide(program_file(program.path).as_os_str());
        let mut line = command_line(program.name, program.args);
        line.push(0);
        let environment = environment_block(program.environment);
        let directory = program
            .directory
            .map(|directory| wide(directory.as_os_str()));
        let mut process = PROCESS_INFORMATION::default();
        // SAFETY: every text and the block live during the call, which writes the information of the new process.
        unsafe {
            CreateProcessW(
                PCWSTR(application.as_ptr()),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                true,
                flags,
                Some(environment.as_ptr().cast()),
                directory
                    .as_ref()
                    .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr())),
                &startup.StartupInfo,
                &mut process,
            )
        }
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))?;
        Ok(process)
    })();
    // SAFETY: the list was initialized above and is deleted once.
    unsafe { DeleteProcThreadAttributeList(list) };
    // A failed creation closes the job, which holds no process.
    let process = started?;
    // The child holds its own handles of the standard streams now.
    drop((stdin, stdout_write, stderr_write));
    // SAFETY: the call created both handles, which these owners close once.
    let (handle, thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(process.hProcess.0),
            OwnedHandle::from_raw_handle(process.hThread.0),
        )
    };
    drop(thread);
    let pid = process.dwProcessId;
    jobs()
        .get_or_insert_with(HashMap::new)
        .insert(pid, job.into_raw_handle() as isize);
    // SAFETY: the write end is an open pipe, which the file owns and closes once.
    let stdin =
        stdin_write.map(|write| unsafe { std::fs::File::from_raw_handle(write.into_raw_handle()) });
    Ok(super::super::StartedProgram {
        process: super::super::GroupProcess::new(pid, {
            // The host holds the handle of the leader until the first wait that sees its end: the close of that handle is the
            // reap of Windows, which keeps the process id from naming another process until then
            // (docs/spec/sidecars.md#declaration-and-startup).
            let mut leader = Leader::Running(handle);
            Box::new(move || {
                use std::os::windows::process::ExitStatusExt;
                let process = match &leader {
                    Leader::Running(handle) => HANDLE(handle.as_raw_handle()),
                    Leader::Reaped(status) => return Ok(*status),
                };
                // SAFETY: the process handle is open and has the right to wait.
                if unsafe { WaitForSingleObject(process, INFINITE) } != WAIT_OBJECT_0 {
                    return Err(std::io::Error::last_os_error());
                }
                let mut code = 0u32;
                // SAFETY: the process ended, so its exit code is final.
                unsafe { GetExitCodeProcess(process, &mut code) }
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                let status = std::process::ExitStatus::from_raw(code);
                // The replacement closes the handle, which reaps the leader; a later wait repeats its status.
                leader = Leader::Reaped(status);
                Ok(status)
            })
        }),
        stdin,
        stdout: Box::new(stdout),
        stderr: Box::new(stderr),
        end_outputs: Box::new(move || {
            end_stdout.end();
            end_stderr.end();
        }),
    })
}

/// The leader of a group that the host started: its open handle until the first wait that sees its end, and then its status.
enum Leader {
    Running(OwnedHandle),
    Reaped(std::process::ExitStatus),
}

#[cfg(test)]
#[path = "child_process_test.rs"]
mod tests;
