//! The named pipe of the local endpoint and the process entries of the process table of Windows
//! (docs/spec/endpoint.md#transport).
//!
//! The pipe listener and the pipe connection are the ones of the sok (`soksak_sok::platform::pipe`), which the sok opens as a
//! client of the same endpoint; this module gives them the connection traits of the host.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use soksak_sok::platform::pipe::{PipeConnection, PipeListener};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{
    ERROR_INVALID_PARAMETER, HANDLE, STATUS_INFO_LENGTH_MISMATCH, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForMultipleObjects,
};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
use windows::core::PCWSTR;

use super::super::{Connection, Listener, PersistentStream, ProcessEntry};
use super::Checked;

/// The windows value of a handle of the standard library.
fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Whether error is the system error code.
fn is(error: &windows::core::Error, code: WIN32_ERROR) -> bool {
    error.code() == code.to_hresult()
}

/// A manual-reset event that is not signaled.
fn event() -> Result<OwnedHandle, String> {
    // SAFETY: CreateEventW takes no pointer argument here; the returned handle is owned by the result.
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map_err(|error| error.to_string())?;
    // SAFETY: event is a new handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(event.0) })
}

/// The name of the pipe of the endpoint of `name` in this process, `\\.\pipe\soksak-<name>-<pid>`.
fn pipe_name(name: &str) -> String {
    format!(r"\\.\pipe\soksak-{name}-{}", std::process::id())
}

/// The listener of the endpoint pipe.
struct Pipe(PipeListener);

impl Listener for Pipe {
    /// Waits for the next client on the waiting instance, then creates the instance for the client after it.
    fn accept(&self) -> Result<Box<dyn Connection>, String> {
        Ok(Box::new(self.0.accept()?))
    }

    fn transport(&self) -> &'static str {
        "pipe"
    }

    fn address(&self) -> String {
        self.0.name().to_string()
    }

    /// Stops the accept: a pipe name is no file, and the system removes the pipe when its last handle closes, so the stop ends
    /// the wait for a client and no later client connects.
    fn remove(&self) {
        if let Err(error) = self.0.stop() {
            super::application_log::log_error(self.0.name(), error);
        }
    }
}

/// Opens the pipe `\\.\pipe\soksak-<name>-<pid>` that only the current user can open. directory is not part of the address on
/// Windows: a pipe name is not a path of the file system, and the pipe ends with this process, so no file remains for a next
/// host to remove.
pub fn listen(_directory: &Path, name: &str) -> Result<Box<dyn Listener>, String> {
    Ok(Box::new(Pipe(PipeListener::create(&pipe_name(name))?)))
}

impl PersistentStream for PipeConnection {
    fn try_clone(&self) -> Result<Box<dyn PersistentStream>, String> {
        Ok(Box::new(self.duplicate()?))
    }

    /// Ends the reads and the writes of every clone, as `close` does; the service reads the end of the stream when the last
    /// handle of this end is dropped.
    fn shutdown(&self) -> std::io::Result<()> {
        self.end().map_err(std::io::Error::other)
    }

    /// Opens the server process of the pipe, which GetNamedPipeServerProcessId reads from the pipe, as the supplier of the
    /// transfer images of the service (docs/spec/native-surfaces.md#image-frames-on-windows).
    fn image_supplier(&self) -> Result<Option<super::ImageSupplier>, String> {
        let mut pid = 0u32;
        // SAFETY: the pipe is open, and the call writes the process id.
        unsafe { GetNamedPipeServerProcessId(HANDLE(self.as_raw_handle()), &mut pid) }.map_err(
            |error| format!("cannot read the server process of the service connection: {error}"),
        )?;
        super::image::image_supplier(pid).map(Some)
    }
}

/// Opens the named pipe of a persistent service at `address`. The open waits while every instance of the pipe serves another
/// client and fails at once when the pipe does not exist.
pub fn connect_service(address: &str) -> Result<Box<dyn PersistentStream>, String> {
    Ok(Box::new(PipeConnection::open(address)?))
}

impl Connection for PipeConnection {
    /// Another handle of the same pipe end with its own events, which shares the close of this value.
    fn try_clone(&self) -> Result<Box<dyn Connection>, String> {
        Ok(Box::new(self.duplicate()?))
    }

    /// Ends the reads and the writes of every clone; the client reads the bytes that the pipe still holds and then the end of the
    /// stream (`PipeConnection::end`).
    fn close(&self) -> Result<(), String> {
        self.end()
    }

    /// The process of the client, which the pipe file system records when the client opens the pipe.
    fn peer_process(&self) -> Result<u32, String> {
        PipeConnection::peer_process(self)
    }
}

/// The time of the Unix epoch as a FILETIME, in units of 100 ns since 1601-01-01.
const UNIX_EPOCH: i64 = 116_444_736_000_000_000;

/// The offset of `CreateTime` in `Reserved1` of SYSTEM_PROCESS_INFORMATION. winternl.h names the fields before `ImageName`
/// `Reserved1`; in the layout of the kernel, which `golang.org/x/sys/windows` declares with their names, they are
/// `WorkingSetPrivateSize` (8 bytes), `HardFaultCount` (4), `NumberOfThreadsHighWatermark` (4), `CycleTime` (8), then
/// `CreateTime`. `Reserved2` is `InheritedFromUniqueProcessId`, the parent (docs/operations/private-native-apis.md).
const CREATE_TIME: usize = 24;

/// Reads the parent and the start time of `pid` from the process table of the kernel, the list that NtQuerySystemInformation
/// answers for SystemProcessInformation. The list describes the process of every user without opening it, while OpenProcess
/// refuses a process of another account to a process that is not elevated (docs/spec/sidecars.md#process-identity). A pid that
/// the list does not have answers None.
pub fn process_entry(pid: u32) -> Result<Option<ProcessEntry>, String> {
    if pid == 0 {
        return Ok(None);
    }
    let table = process_table()?;
    let mut offset = 0usize;
    loop {
        // SAFETY: the kernel wrote an entry at each offset of the list, aligned by the u64 buffer and the 8-byte alignment of
        // each NextEntryOffset.
        let entry = unsafe {
            &*table
                .as_ptr()
                .cast::<u8>()
                .add(offset)
                .cast::<SYSTEM_PROCESS_INFORMATION>()
        };
        if entry.UniqueProcessId.0 as usize == pid as usize {
            let created = i64::from_ne_bytes(
                entry.Reserved1[CREATE_TIME..CREATE_TIME + 8]
                    .try_into()
                    .map_err(|error| {
                        format!("cannot read process {pid}: the creation time: {error}")
                    })?,
            );
            return Ok(Some(ProcessEntry {
                parent: entry.Reserved2 as usize as u32,
                started: (created - UNIX_EPOCH) / 10_000,
            }));
        }
        if entry.NextEntryOffset == 0 {
            return Ok(None);
        }
        offset += entry.NextEntryOffset as usize;
    }
}

/// Reads the list of SystemProcessInformation. The list grows between two calls when processes start, so a buffer that the
/// call answers as too small is made as large as the answered length and a quarter more, and the call is made again.
fn process_table() -> Result<Vec<u64>, String> {
    let mut length = 256u32 << 10;
    loop {
        // The buffer of u64 values aligns each entry of the list.
        let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
        // SAFETY: buffer holds length bytes and length is a valid output.
        let status = unsafe {
            NtQuerySystemInformation(
                SystemProcessInformation,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut length,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            length += length / 4;
            continue;
        }
        status
            .checked()
            .map_err(|error| format!("cannot read the process table: {error}"))?;
        return Ok(buffer);
    }
}

/// Waits for the handle of the service process `pid`, which the system signals when the process ends, or for `stop`, which
/// sets an event of the same wait. A process that does not exist has ended; OpenProcess answers ERROR_INVALID_PARAMETER for it.
pub fn wait_service_process_end(pid: u32, stop: &super::super::StopSignal) -> Result<bool, String> {
    if pid == 0 {
        return Ok(true);
    }
    let failed =
        |error: windows::core::Error| format!("cannot wait for service process {pid}: {error}");
    // SAFETY: OpenProcess returns a new handle that is owned below.
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(process) => process,
        Err(error) if is(&error, ERROR_INVALID_PARAMETER) => return Ok(true),
        Err(error) => return Err(failed(error)),
    };
    // SAFETY: process is the handle that OpenProcess opened, and nothing else owns it.
    let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
    // The event closes when the function returns, after the watch below is dropped, so no wake sets a closed or reused handle.
    let wake = event()
        .map_err(|error| format!("cannot wait for service process {pid}: stop event: {error}"))?;
    // A set that fails leaves the wait to the end of the process, and the wait returns that failure with its answer.
    let trigger_failure = Arc::new(Mutex::new(None::<String>));
    let failure = Arc::clone(&trigger_failure);
    let raw_wake = wake.as_raw_handle() as usize;
    let Some(watch) = stop.watch(move || {
        // SAFETY: the event stays open while the watch lives.
        if let Err(error) = unsafe { SetEvent(HANDLE(raw_wake as *mut _)) } {
            // default: the slot holds only the text of the failure, which a panic does not tear.
            *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error.to_string());
        }
    }) else {
        return Ok(false);
    };
    // SAFETY: both handles are open.
    let waited = unsafe { WaitForMultipleObjects(&[raw(&process), raw(&wake)], false, INFINITE) };
    let ended = if waited == WAIT_OBJECT_0 {
        Ok(true)
    } else if waited.0 == WAIT_OBJECT_0.0 + 1 {
        Ok(false)
    } else {
        Err(format!(
            "cannot wait for service process {pid}: {}",
            std::io::Error::last_os_error()
        ))
    };
    drop(watch);
    let trigger_failure = trigger_failure
        .lock()
        // default: the slot holds only the text of the failure, which a panic does not tear.
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    match (ended, trigger_failure) {
        (Ok(_), Some(error)) => Err(format!(
            "cannot wake the wait for service process {pid}: {error}"
        )),
        (ended, _) => ended,
    }
}

/// Makes command start without the console of the host and as the leader of a console process group of its own, so no console
/// control event of the host or of its console is delivered to it.
pub fn new_session(command: &mut std::process::Command) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
    command.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0);
    Ok(())
}

/// Writes the exit code of an ended process as `exit status <code>`: every process of Windows ends with an exit code, also one
/// that TerminateProcess or TerminateJobObject ended, which sets the code that it names. The code is the unsigned value of the
/// system, which the standard library returns as a signed number, as the Go host writes it.
pub fn exit_status(status: std::process::ExitStatus) -> Result<String, String> {
    status
        .code()
        .map(|code| format!("exit status {}", code as u32))
        .ok_or_else(|| format!("the exit {status} has no exit code"))
}

#[cfg(test)]
#[path = "endpoint_test.rs"]
mod endpoint_test;

#[cfg(test)]
#[path = "peer_process_test.rs"]
mod peer_process_test;
