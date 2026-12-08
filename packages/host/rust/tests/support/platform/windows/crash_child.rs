//! Runs a child whose crash leaves no report of Windows Error Reporting: the test starts the child as its debugger, so the fail-fast
//! exception by which a crash of the child ends it reaches the test instead of Windows Error Reporting, and the test answers it by
//! ending the child with the code of the exception, so the system keeps no report of the crash. The debug API binds the debugger to
//! the thread that started the child, so one thread starts the child and runs its debug loop.

use std::ffi::c_int;
use std::fs::File;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{
    CloseHandle, DBG_CONTINUE, DBG_EXCEPTION_NOT_HANDLED, EXCEPTION_BREAKPOINT, HANDLE, NTSTATUS,
};
use windows::Win32::System::Diagnostics::Debug::{
    CREATE_PROCESS_DEBUG_EVENT, ContinueDebugEvent, DEBUG_EVENT, EXCEPTION_DEBUG_EVENT,
    EXIT_PROCESS_DEBUG_EVENT, LOAD_DLL_DEBUG_EVENT, WaitForDebugEvent,
};
use windows::Win32::System::Threading::{DEBUG_ONLY_THIS_PROCESS, INFINITE, TerminateProcess};

/// A started child; `wait` consumes it.
pub struct Child {
    process: std::process::Child,
    debugger: JoinHandle<Result<c_int, String>>,
}

/// The exit code of the child and the number of crashes that the test answered.
pub struct Outcome {
    pub status: c_int,
    pub handled: c_int,
}

/// Starts `path` with `arguments` and the `NAME=VALUE` entry `environment` added to the environment; its standard output and
/// standard error go to `output`. The thread of the debugger starts the child and answers its debug events until it ends. It panics
/// when the entry has no `=` or the start fails.
pub fn spawn(path: &Path, arguments: &[&str], environment: &str, output: &File) -> Child {
    let (name, value) = environment
        .split_once('=')
        .unwrap_or_else(|| panic!("the environment entry {environment:?} has no '='"));
    let mut command = Command::new(path);
    command
        .args(arguments)
        .env(name, value)
        .stdout(output.try_clone().expect("duplicate the output file"))
        .stderr(output.try_clone().expect("duplicate the output file"))
        .creation_flags(DEBUG_ONLY_THIS_PROCESS.0);
    let shown = path.display().to_string();
    let (started, start) = mpsc::channel();
    let debugger = std::thread::spawn(move || {
        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let reason = format!("start the crash child {shown}: {error}");
                // default: the receiver waits for this answer in spawn, which panics with the reason below.
                started.send(Err(reason.clone())).ok();
                return Err(reason);
            }
        };
        if started.send(Ok(child)).is_err() {
            return Err("the start of the crash child has no receiver".to_string());
        }
        debug_loop()
    });
    let process = start
        .recv()
        .expect("the thread of the debugger answers the start")
        .unwrap_or_else(|reason| panic!("{reason}"));
    Child { process, debugger }
}

/// Answers the debug events of the child until it ends and returns the number of crashes that it answered. The first chance of an
/// exception other than a fail-fast exception passes to the handlers of the child, and the breakpoint of the loader continues. An exception that no handler of the
/// child takes, its last chance, or a fail-fast exception, which bypasses every handler, is a crash: the loop ends the child with
/// the code of the exception.
fn debug_loop() -> Result<c_int, String> {
    let mut handled = 0;
    let mut process = HANDLE::default();
    loop {
        let mut event = DEBUG_EVENT::default();
        // SAFETY: the event is a DEBUG_EVENT that the call fills.
        unsafe { WaitForDebugEvent(&mut event, INFINITE) }
            .map_err(|error| format!("wait for a debug event of the crash child: {error}"))?;
        let mut status = DBG_CONTINUE;
        match event.dwDebugEventCode {
            CREATE_PROCESS_DEBUG_EVENT => {
                // SAFETY: the event is CREATE_PROCESS_DEBUG_EVENT, whose information is CreateProcessInfo.
                let info = unsafe { event.u.CreateProcessInfo };
                // The debugger closes the file of the image; the process handle stays with the system.
                close(info.hFile)?;
                process = info.hProcess;
            }
            LOAD_DLL_DEBUG_EVENT => {
                // SAFETY: the event is LOAD_DLL_DEBUG_EVENT, whose information is LoadDll.
                close(unsafe { event.u.LoadDll }.hFile)?;
            }
            EXCEPTION_DEBUG_EVENT => {
                // SAFETY: the event is EXCEPTION_DEBUG_EVENT, whose information is Exception.
                let info = unsafe { event.u.Exception };
                let code = info.ExceptionRecord.ExceptionCode;
                let first_chance = info.dwFirstChance != 0;
                let breakpoint = first_chance && code == EXCEPTION_BREAKPOINT;
                if first_chance
                    && !breakpoint
                    && !fail_fast(code, info.ExceptionRecord.ExceptionFlags)
                {
                    status = DBG_EXCEPTION_NOT_HANDLED;
                } else if !breakpoint {
                    handled += 1;
                    // SAFETY: the process handle came with the creation of the child, which has not ended.
                    unsafe { TerminateProcess(process, code.0 as u32) }
                        .map_err(|error| format!("end the crash child: {error}"))?;
                }
            }
            _ => {}
        }
        // SAFETY: the process and the thread are those of the event.
        unsafe { ContinueDebugEvent(event.dwProcessId, event.dwThreadId, status) }
            .map_err(|error| format!("continue the crash child: {error}"))?;
        if event.dwDebugEventCode == EXIT_PROCESS_DEBUG_EVENT {
            return Ok(handled);
        }
    }
}

/// The code of the exception that the C++ runtime of MSVC throws (0xE06D7363), through which the Rust standard library unwinds a
/// panic on Windows. The runtime raises it as not continuable, and a handler of the child catches it, so it is no crash.
const THROWN: NTSTATUS = NTSTATUS(0xE06D_7363_u32 as i32);

/// Whether an exception record is a fail-fast exception, the exception of RaiseFailFastException or of `__fastfail`, which the
/// system raises as not continuable and no handler of the child receives. A thrown exception of the C++ runtime is also not
/// continuable, but its handlers receive it.
fn fail_fast(code: NTSTATUS, flags: u32) -> bool {
    const EXCEPTION_NONCONTINUABLE: u32 = 0x1;
    flags & EXCEPTION_NONCONTINUABLE != 0 && code != THROWN
}

/// Closes the handle of a debug event, when there is one.
fn close(handle: HANDLE) -> Result<(), String> {
    if handle.is_invalid() || handle.0.is_null() {
        return Ok(());
    }
    // SAFETY: the debug event gave the handle to the debugger, which closes it once.
    unsafe { CloseHandle(handle) }
        .map_err(|error| format!("close a handle of the crash child: {error}"))
}

/// Waits for the child to end and returns its exit code and the number of crashes that the test answered.
pub fn wait(mut child: Child) -> Outcome {
    let handled = child
        .debugger
        .join()
        .expect("the debugger of the crash child ends without a panic")
        .unwrap_or_else(|reason| panic!("{reason}"));
    let status = child
        .process
        .wait()
        .unwrap_or_else(|error| panic!("wait for the crash child: {error}"));
    Outcome {
        status: status
            .code()
            .expect("a process of Windows ends with an exit code"),
        handled,
    }
}

/// The code of the fail-fast exception by which the Rust standard library aborts a process on Windows, STATUS_STACK_BUFFER_OVERRUN,
/// which is also the exit code of the process.
pub const ABORT_CODE: NTSTATUS = NTSTATUS(0xC000_0409_u32 as i32);
