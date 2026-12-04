//! The process group and the output pipes of a child process that the host starts as a sidecar
//! (docs/spec/sidecars.md#declaration-and-startup). The process group of Windows is a job object: the system puts each process
//! that a process of the job starts into the job, and `TerminateJobObject` ends them all. The standard library cannot name a job
//! at the start of a process, so `new_process_group` starts the process suspended and `join_process_group` assigns it to a new
//! job before its first instruction runs, then resumes it. The job ends its processes when its last handle closes
//! (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), so a host that ends leaves no process of a sidecar behind. A process that leads a
//! session (`new_session`) has no job and is a group of itself.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::sync::{Arc, Mutex, PoisonError};

use ::windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_INSUFFICIENT_BUFFER,
    ERROR_INVALID_PARAMETER, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_NO_MORE_FILES,
    ERROR_OPERATION_ABORTED, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HWND, LPARAM,
    SetHandleInformation, WAIT_OBJECT_0,
};
use ::windows::Win32::Security::SECURITY_ATTRIBUTES;
use ::windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING, ReadFile,
};
use ::windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent, GetConsoleProcessList,
};
use ::windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use ::windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use ::windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use ::windows::Win32::System::Pipes::{CreatePipe, PeekNamedPipe};
use ::windows::Win32::System::Threading::{
    CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    CreateEventW, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    OpenProcess, OpenThread, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    STARTUPINFOW, SetEvent, THREAD_SUSPEND_RESUME, TerminateProcess, UpdateProcThreadAttribute,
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

/// The declared path with `.exe` appended, the name that cargo and go build give an executable for Windows. The host names the
/// file itself, because the Go host would start it through os/exec, which tries each extension of PATHEXT for a path without
/// one and so also starts a batch file of that name through cmd.exe, while the standard library of Rust tries only `.exe`; both
/// hosts start the same file (docs/spec/sidecars.md#executable-file).
pub fn program_file(declared: &std::path::Path) -> std::path::PathBuf {
    let mut file = declared.as_os_str().to_owned();
    file.push(".exe");
    file.into()
}

/// Makes command start suspended as the leader of a new console process group, without a console window of its own when the
/// host has no console, so `join_process_group` can assign it to its job before it runs.
pub fn new_process_group(command: &mut std::process::Command) {
    let mut flags = CREATE_SUSPENDED.0 | CREATE_NEW_PROCESS_GROUP.0;
    if console_processes().is_empty() {
        flags |= CREATE_NO_WINDOW.0;
    }
    command.creation_flags(flags);
}

/// Assigns the suspended process of child to a new job object that ends its processes when it closes, and resumes the process.
/// When the assignment fails, it ends the process, which ran no instruction, and returns the failure; the caller still reaps
/// the process.
pub fn join_process_group(child: &std::process::Child) -> Result<(), String> {
    let pid = child.id();
    let process = HANDLE(child.as_raw_handle());
    match new_group_job(process, pid) {
        Ok(job) => {
            jobs()
                .get_or_insert_with(HashMap::new)
                .insert(pid, job.0 as isize);
            Ok(())
        }
        Err(error) => {
            // SAFETY: the handle of the child has the rights of its creator.
            let ended = unsafe { TerminateProcess(process, 1) };
            Err(match ended {
                Ok(()) => format!("join process group {pid}: {error}"),
                Err(end) => {
                    format!("join process group {pid}: {error}; end the suspended process: {end}")
                }
            })
        }
    }
}

/// Creates the job of the suspended process pid, assigns the process to it and resumes its thread.
fn new_group_job(process: HANDLE, pid: u32) -> Result<HANDLE, String> {
    // SAFETY: a job without attributes and name.
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }
        .map_err(|error| format!("CreateJobObjectW: {error}"))?;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let placed = (|| {
        // SAFETY: the limits have the size that the call states.
        unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        }
        .map_err(|error| format!("SetInformationJobObject: {error}"))?;
        // SAFETY: the job and the process are open.
        unsafe { AssignProcessToJobObject(job, process) }
            .map_err(|error| format!("AssignProcessToJobObject: {error}"))?;
        resume_process(pid)
    })();
    match placed {
        Ok(()) => Ok(job),
        Err(error) => Err(match close(job) {
            Ok(()) => error,
            Err(closed) => format!("{error}; close the job: {closed}"),
        }),
    }
}

/// Closes a handle.
fn close(handle: HANDLE) -> Result<(), String> {
    // SAFETY: the caller owns the handle and closes it once.
    unsafe { CloseHandle(handle) }.map_err(|error| error.to_string())
}

/// Resumes the threads of the suspended process pid: a process that starts suspended has one thread, its main thread, which
/// the standard library does not return.
fn resume_process(pid: u32) -> Result<(), String> {
    // SAFETY: a snapshot of the threads of the system.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }
        .map_err(|error| format!("thread snapshot: {error}"))?;
    let resumed = (|| {
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut resumed = 0;
        // SAFETY: the entry has the size that it states.
        let mut next = unsafe { Thread32First(snapshot, &mut entry) };
        while next.is_ok() {
            if entry.th32OwnerProcessID == pid {
                // SAFETY: the thread id comes from the snapshot.
                let thread =
                    unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID) }
                        .map_err(|error| format!("open thread {}: {error}", entry.th32ThreadID))?;
                // SAFETY: the thread is open with the right to resume it.
                let count = unsafe { ResumeThread(thread) };
                let error = ::windows::core::Error::from_thread();
                close(thread).map_err(|e| format!("close thread {}: {e}", entry.th32ThreadID))?;
                if count == u32::MAX {
                    return Err(format!("resume thread {}: {error}", entry.th32ThreadID));
                }
                resumed += 1;
            }
            // SAFETY: the entry has the size that it states.
            next = unsafe { Thread32Next(snapshot, &mut entry) };
        }
        match next {
            Err(error) if error.code() != ERROR_NO_MORE_FILES.to_hresult() => {
                Err(format!("thread list: {error}"))
            }
            _ if resumed == 0 => Err("the process has no thread to resume".to_string()),
            _ => Ok(()),
        }
    })();
    match (resumed, close(snapshot)) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(error),
        (Ok(()), Err(closed)) => Err(format!("close the thread snapshot: {closed}")),
        (Err(error), Err(closed)) => Err(format!("{error}; close the thread snapshot: {closed}")),
    }
}

/// Ends every process of the job of the group pid and closes the job, or ends the process pid when it leads no job. A process
/// that does not exist has ended.
pub fn end_process_group(pid: u32) -> Result<(), String> {
    let job = jobs().get_or_insert_with(HashMap::new).remove(&pid);
    let ended = match job {
        None => end_process(pid),
        Some(job) => {
            let job = HANDLE(job as *mut _);
            // SAFETY: the map held the open job, which this call closes.
            let terminated =
                unsafe { TerminateJobObject(job, 1) }.map_err(|error| error.to_string());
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
fn end_process(pid: u32) -> Result<(), String> {
    // SAFETY: the call opens the process by its id.
    let process = match unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) }
    {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    // SAFETY: the process is open with the right to end it.
    let ended = match unsafe { TerminateProcess(process, 1) } {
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
/// it. A group without a process has ended.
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
        end_process_group(pid)
    }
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
            crate::application_log::log_info("sidecar output", format!("output end: {error}"));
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
/// quote doubled.
fn push_argument(line: &mut String, argument: &str) {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        line.push_str(argument);
        return;
    }
    line.push('"');
    let mut backslashes = 0;
    for c in argument.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                line.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                line.push('"');
                backslashes = 0;
            }
            _ => {
                line.extend(std::iter::repeat_n('\\', backslashes));
                line.push(c);
                backslashes = 0;
            }
        }
    }
    line.extend(std::iter::repeat_n('\\', backslashes * 2));
    line.push('"');
}

/// The command line of a program: its name as the first argument, then its arguments.
pub(super) fn command_line(name: &str, args: &[String]) -> String {
    let mut line = String::new();
    push_argument(&mut line, name);
    for argument in args {
        line.push(' ');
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

/// An inheritable pipe: the end that the parent keeps, which the child does not inherit, and the end that the child takes.
fn pipe_to_parent() -> Result<(OwnedHandle, OwnedHandle), String> {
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
    // SAFETY: the read end is open; the child must not inherit it, or the pipe would not end with the child.
    unsafe {
        SetHandleInformation(
            HANDLE(read.as_raw_handle()),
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

/// Starts a declared program with CreateProcessW, because the standard library writes the program path as the first argument
/// of the command line and has no other: the command line begins with the declared name, which the program reads as its first
/// argument, and the path of the file is the application name. The process starts suspended with its standard input on the
/// null device and its output in two pipes, joins a new job, the process group of a program run, and then resumes. Only its
/// three standard handles are inherited, so no pipe of another start stays open in it.
pub fn spawn_program(
    program: super::super::ProgramStart<'_>,
) -> Result<super::super::StartedProgram, String> {
    use std::os::windows::io::{FromRawHandle, IntoRawHandle};
    let (stdout_read, stdout_write) = pipe_to_parent()?;
    let (stderr_read, stderr_write) = pipe_to_parent()?;
    let stdin = null_input()?;
    let inherited = [
        HANDLE(stdin.as_raw_handle()),
        HANDLE(stdout_write.as_raw_handle()),
        HANDLE(stderr_write.as_raw_handle()),
    ];
    let mut size = 0usize;
    // The first call fails with ERROR_INSUFFICIENT_BUFFER and writes the size that a list of one attribute needs, which is all
    // that it is for; any other failure is reported.
    // SAFETY: the call writes only the size.
    if let Err(error) = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) }
        && error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
    {
        return Err(format!("InitializeProcThreadAttributeList size: {error}"));
    }
    let mut list_memory = vec![0u64; size.div_ceil(8)];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(list_memory.as_mut_ptr().cast());
    // SAFETY: the memory holds size bytes, aligned for the list.
    unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size) }
        .map_err(|error| format!("InitializeProcThreadAttributeList: {error}"))?;
    let started: Result<PROCESS_INFORMATION, String> = (|| {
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
        .map_err(|error| format!("UpdateProcThreadAttribute: {error}"))?;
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
        let mut flags = CREATE_SUSPENDED
            | CREATE_NEW_PROCESS_GROUP
            | CREATE_UNICODE_ENVIRONMENT
            | EXTENDED_STARTUPINFO_PRESENT;
        if console_processes().is_empty() {
            flags |= CREATE_NO_WINDOW;
        }
        let application = wide(program.path.as_os_str());
        let mut line: Vec<u16> = command_line(program.name, program.args)
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let environment = environment_block(program.environment);
        let directory = wide(program.directory.as_os_str());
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
                PCWSTR(directory.as_ptr()),
                &startup.StartupInfo,
                &mut process,
            )
        }
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF).to_string())?;
        Ok(process)
    })();
    // SAFETY: the list was initialized above and is deleted once.
    unsafe { DeleteProcThreadAttributeList(list) };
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
    match new_group_job(HANDLE(handle.as_raw_handle()), pid) {
        Ok(job) => {
            jobs()
                .get_or_insert_with(HashMap::new)
                .insert(pid, job.0 as isize);
        }
        Err(error) => {
            // SAFETY: the handle of the process has the rights of its creator; the process ran no instruction.
            let ended = unsafe { TerminateProcess(HANDLE(handle.as_raw_handle()), 1) };
            return Err(match ended {
                Ok(()) => format!("join process group {pid}: {error}"),
                Err(end) => {
                    format!("join process group {pid}: {error}; end the suspended process: {end}")
                }
            });
        }
    }
    // SAFETY: the read ends are open pipes, which the files own and close once.
    let (stdout, stderr) = unsafe {
        (
            std::fs::File::from_raw_handle(stdout_read.into_raw_handle()),
            std::fs::File::from_raw_handle(stderr_read.into_raw_handle()),
        )
    };
    Ok(super::super::StartedProgram {
        id: pid,
        stdout: Box::new(stdout),
        stderr: Box::new(stderr),
        wait: Box::new(move || {
            use std::os::windows::process::ExitStatusExt;
            // SAFETY: the process handle is open and has the right to wait.
            if unsafe { WaitForSingleObject(HANDLE(handle.as_raw_handle()), INFINITE) }
                != WAIT_OBJECT_0
            {
                return Err(std::io::Error::last_os_error());
            }
            let mut code = 0u32;
            // SAFETY: the process ended, so its exit code is final.
            unsafe { GetExitCodeProcess(HANDLE(handle.as_raw_handle()), &mut code) }
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            Ok(std::process::ExitStatus::from_raw(code))
        }),
    })
}

#[cfg(test)]
#[path = "child_process_test.rs"]
mod tests;
