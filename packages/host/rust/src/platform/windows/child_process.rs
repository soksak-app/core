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
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_INVALID_PARAMETER, ERROR_IO_PENDING,
    ERROR_MORE_DATA, ERROR_NO_MORE_FILES, ERROR_OPERATION_ABORTED, HANDLE, HWND, LPARAM,
    WAIT_OBJECT_0,
};
use ::windows::Win32::Storage::FileSystem::ReadFile;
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
use ::windows::Win32::System::Pipes::PeekNamedPipe;
use ::windows::Win32::System::Threading::{
    CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateEventW, INFINITE,
    OpenProcess, OpenThread, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, ResumeThread, SetEvent,
    THREAD_SUSPEND_RESUME, TerminateProcess, WaitForMultipleObjects, WaitForSingleObject,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
};
use ::windows::core::{BOOL, PCWSTR};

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

#[cfg(test)]
#[path = "child_process_test.rs"]
mod tests;
