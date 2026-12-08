//! The named pipe of the local endpoint (docs/spec/endpoint.md#transport): the listener that a host creates and the connection of
//! either end, which the sok opens as a client.
//!
//! No maintained crate gives a named pipe server with both the process of the client and a security descriptor of the caller
//! while one thread reads and another writes the same connection, so this module calls the pipe functions of the `windows` crate.
//! Every handle is opened with `FILE_FLAG_OVERLAPPED`: the system runs the operations of a synchronous handle one at a time, so a
//! read that waits for the peer would hold a write until the peer sends.

use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use windows::Win32::Foundation::{
    CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_BROKEN_PIPE, ERROR_IO_PENDING,
    ERROR_NO_DATA, ERROR_NOT_FOUND, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
    ERROR_PIPE_NOT_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0,
    WIN32_ERROR,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, NMPWAIT_WAIT_FOREVER,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT, WaitNamedPipeW,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, INFINITE, SetEvent, WaitForMultipleObjects,
};
use windows::core::PCWSTR;

use super::super::Connection;

/// The size in bytes of the input and the output buffer of each pipe instance.
const PIPE_BUFFER: u32 = 64 * 1024;

/// The windows value of a handle of the standard library.
fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Whether error is the system error code.
fn is(error: &windows::core::Error, code: WIN32_ERROR) -> bool {
    error.code() == code.to_hresult()
}

/// The io error of error with its system error code. The conversion of the `windows` crate keeps the HRESULT as the code of
/// the io error (`0x8007006D` for ERROR_BROKEN_PIPE), so the kind and the code of a system error would be lost.
fn io_error(error: windows::core::Error) -> std::io::Error {
    let code = error.code().0 as u32;
    // An HRESULT of the facility FACILITY_WIN32 (7) with the severity bit holds the system error code in its low 16 bits.
    if code & 0xFFFF_0000 == 0x8007_0000 {
        std::io::Error::from_raw_os_error((code & 0xFFFF) as i32)
    } else {
        std::io::Error::other(error)
    }
}

/// Whether error is the system error code.
fn is_io(error: &std::io::Error, code: WIN32_ERROR) -> bool {
    error.raw_os_error() == Some(code.0 as i32)
}

/// A manual-reset event that is not signaled, the event of one overlapped operation.
fn event() -> std::io::Result<OwnedHandle> {
    // SAFETY: CreateEventW takes no pointer argument here; the returned handle is owned by the result.
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(io_error)?;
    // SAFETY: event is a new handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(event.0) })
}

/// A security descriptor that ConvertStringSecurityDescriptorToSecurityDescriptorW allocated; dropping it frees it.
struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

// SAFETY: the descriptor is memory that only CreateNamedPipeW reads, and nothing writes it after its creation.
unsafe impl Send for SecurityDescriptor {}
// SAFETY: as above, the descriptor is read only.
unsafe impl Sync for SecurityDescriptor {}

impl SecurityDescriptor {
    /// The descriptor whose protected DACL grants GENERIC_ALL to the user of this process alone, so no inherited or default
    /// entry grants another user.
    fn current_user_only() -> Result<Self, String> {
        let sddl = format!("D:P(A;;GA;;;{})", super::process::user_sid()?);
        let wide: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: wide is a NUL-terminated string; descriptor receives memory that Drop frees.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(wide.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }
        .map_err(|error| format!("cannot make the security descriptor {sddl}: {error}"))?;
        Ok(Self(descriptor))
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated with LocalAlloc and is freed once.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// The listener of a named pipe: the instance that the next client opens, the event of its connection and the stop event that
/// `stop` signals. Only the user of this process can open the pipe.
pub struct PipeListener {
    name: String,
    wide: Vec<u16>,
    security: SecurityDescriptor,
    instance: Mutex<Option<OwnedHandle>>,
    connected: OwnedHandle,
    stop: OwnedHandle,
}

impl PipeListener {
    /// Creates the pipe of the name `\\.\pipe\...` with its first instance. The first instance has FILE_FLAG_FIRST_PIPE_INSTANCE,
    /// so the creation fails when another process already holds the name.
    pub fn create(name: &str) -> Result<Self, String> {
        let failed = |error: std::io::Error| format!("{name}: {error}");
        let mut listener = Self {
            name: name.to_string(),
            wide: name.encode_utf16().chain(Some(0)).collect(),
            security: SecurityDescriptor::current_user_only()?,
            instance: Mutex::new(None),
            connected: event().map_err(failed)?,
            stop: event().map_err(failed)?,
        };
        let first = listener.instance(true)?;
        listener.instance = Mutex::new(Some(first));
        Ok(listener)
    }

    /// The name of the pipe, the address of the endpoint.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Creates an instance of the pipe. Every instance refuses clients of other computers.
    fn instance(&self, first: bool) -> Result<OwnedHandle, String> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.security.0.0,
            bInheritHandle: false.into(),
        };
        let mut mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
        if first {
            mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        // SAFETY: wide is a NUL-terminated name and attributes points to a live descriptor.
        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR(self.wide.as_ptr()),
                mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                Some(&attributes),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(format!(
                "{}: {}",
                self.name,
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: handle is a new pipe instance that nothing else owns.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
    }

    /// Waits until a client opens instance or `stop` signals the stop. A client that opened the instance before the wait started
    /// is connected at once (ERROR_PIPE_CONNECTED), also when it already closed its end (ERROR_NO_DATA): the reads of the
    /// connection return what it wrote and then the end of the stream.
    fn connect(&self, instance: &OwnedHandle) -> Result<(), String> {
        let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", self.name);
        let mut overlapped = OVERLAPPED {
            hEvent: raw(&self.connected),
            ..Default::default()
        };
        // SAFETY: overlapped and its event live until the operation completes below.
        match unsafe { ConnectNamedPipe(raw(instance), Some(&mut overlapped)) } {
            Ok(()) => return Ok(()),
            Err(error) if is(&error, ERROR_PIPE_CONNECTED) || is(&error, ERROR_NO_DATA) => {
                return Ok(());
            }
            Err(error) if is(&error, ERROR_IO_PENDING) => {}
            Err(error) => return Err(failed(&error)),
        }
        // SAFETY: both handles are open events.
        let waited = unsafe {
            WaitForMultipleObjects(&[raw(&self.connected), raw(&self.stop)], false, INFINITE)
        };
        if waited == WAIT_OBJECT_0 {
            let mut transferred = 0u32;
            // SAFETY: the operation completed, so the call only reads its result.
            return unsafe {
                GetOverlappedResult(raw(instance), &overlapped, &mut transferred, false)
            }
            .map_err(|error| failed(&error));
        }
        // The stop or a failed wait ends the connect: its operation is cancelled and waited for, so overlapped is not used after
        // the return. A client that connected before the cancel is dropped with the instance.
        let reason = if waited.0 == WAIT_OBJECT_0.0 + 1 {
            "the endpoint is closed".to_string()
        } else {
            format!(
                "the wait for a client failed: {}",
                std::io::Error::last_os_error()
            )
        };
        // SAFETY: overlapped belongs to the pending operation of instance.
        let cancel = unsafe { CancelIoEx(raw(instance), Some(&overlapped)) };
        let mut transferred = 0u32;
        // SAFETY: the wait returns when the operation completes.
        let result =
            unsafe { GetOverlappedResult(raw(instance), &overlapped, &mut transferred, true) };
        let mut failures = vec![reason];
        if let Err(error) = cancel
            && !is(&error, ERROR_NOT_FOUND)
        {
            failures.push(format!("cannot cancel the wait for a client: {error}"));
        }
        if let Err(error) = result
            && !is(&error, ERROR_OPERATION_ABORTED)
        {
            failures.push(error.to_string());
        }
        Err(failed(&failures.join("; ")))
    }

    /// Waits for the next client on the waiting instance, then creates the instance for the client after it.
    pub fn accept(&self) -> Result<PipeConnection, String> {
        // default: a lock that a panicking thread poisoned still holds the instance; the panic hook records the panic.
        let mut waiting = self.instance.lock().unwrap_or_else(PoisonError::into_inner);
        let instance = match waiting.take() {
            Some(instance) => instance,
            None => self.instance(false)?,
        };
        self.connect(&instance)?;
        *waiting = Some(self.instance(false)?);
        PipeConnection::new(instance).map_err(|error| format!("{}: {error}", self.name))
    }

    /// Ends the wait of `accept` and every later accept: a pipe name is no file, and the system removes the pipe when its last
    /// handle closes.
    pub fn stop(&self) -> Result<(), String> {
        // SAFETY: stop is an open event.
        unsafe { SetEvent(raw(&self.stop)) }.map_err(|error| format!("{}: {error}", self.name))
    }
}

/// One end of a pipe connection. Reads and writes are overlapped operations, each with the event of this value, so one value
/// reads on one thread while its clone writes on another. The clones share `closed`.
pub struct PipeConnection {
    pipe: OwnedHandle,
    read: OwnedHandle,
    write: OwnedHandle,
    closed: Arc<AtomicBool>,
}

impl PipeConnection {
    /// The connection of an overlapped pipe handle.
    pub fn new(pipe: OwnedHandle) -> std::io::Result<Self> {
        Ok(Self {
            pipe,
            read: event()?,
            write: event()?,
            closed: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Opens the named pipe at `address` as a client with an overlapped handle. The open waits while every instance of the pipe
    /// serves another client (ERROR_PIPE_BUSY) and fails at once when the pipe does not exist.
    pub fn open(address: &str) -> Result<Self, String> {
        let wide: Vec<u16> = address.encode_utf16().chain(Some(0)).collect();
        loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(FILE_FLAG_OVERLAPPED.0)
                .open(address)
            {
                Ok(file) => {
                    return Self::new(OwnedHandle::from(file))
                        .map_err(|error| format!("{address}: {error}"));
                }
                Err(error) if is_io(&error, ERROR_PIPE_BUSY) => {
                    // SAFETY: wide is a NUL-terminated name.
                    if !unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), NMPWAIT_WAIT_FOREVER) }
                        .as_bool()
                    {
                        let error = std::io::Error::last_os_error();
                        // The instance that freed can be taken by another client before this open; the next open waits again.
                        if !is_io(&error, ERROR_PIPE_BUSY) {
                            return Err(format!("{address}: {error}"));
                        }
                    }
                }
                Err(error) => return Err(format!("{address}: {error}")),
            }
        }
    }

    /// Another handle of the same pipe end (DuplicateHandle) with its own events, which shares the close of this value.
    pub fn duplicate(&self) -> Result<Self, String> {
        let mut duplicate = HANDLE::default();
        // SAFETY: the pseudo handles of the process and the open pipe handle; duplicate receives a new handle.
        unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                raw(&self.pipe),
                GetCurrentProcess(),
                &mut duplicate,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            )
        }
        .map_err(|error| format!("cannot duplicate the pipe handle: {error}"))?;
        // SAFETY: duplicate is a new handle that nothing else owns.
        let pipe = unsafe { OwnedHandle::from_raw_handle(duplicate.0) };
        Ok(Self {
            pipe,
            read: event().map_err(|error| error.to_string())?,
            write: event().map_err(|error| error.to_string())?,
            closed: Arc::clone(&self.closed),
        })
    }

    /// Ends the reads and the writes of every clone: it marks the connection closed and cancels the operations that wait. The pipe
    /// end closes when its last handle is dropped, after which the peer reads the bytes that the pipe still holds and then the end
    /// of the stream. DisconnectNamedPipe is not called, because it discards the bytes that the peer has not read yet, such as
    /// the response of a request that ends the host.
    pub fn end(&self) -> Result<(), String> {
        self.closed.store(true, Ordering::SeqCst);
        // SAFETY: the handle is open; the cancel names no operation, so it cancels every operation of the pipe end.
        match unsafe { CancelIoEx(raw(&self.pipe), None) } {
            Ok(()) => Ok(()),
            // No operation waits.
            Err(error) if is(&error, ERROR_NOT_FOUND) => Ok(()),
            Err(error) => Err(format!("cannot cancel the operations of the pipe: {error}")),
        }
    }

    /// The process of the client, which the pipe file system records when the client opens the pipe (GetNamedPipeClientProcessId).
    pub fn peer_process(&self) -> Result<u32, String> {
        let mut pid = 0u32;
        // SAFETY: the handle is an open pipe end and pid is a valid output.
        unsafe { GetNamedPipeClientProcessId(raw(&self.pipe), &mut pid) }
            .map_err(|error| format!("cannot read the peer process of the connection: {error}"))?;
        Ok(pid)
    }

    /// Runs the overlapped operation that start begins with the event event and waits for its end. An operation that begins after
    /// `end` set `closed` is cancelled here, because the cancel of `end` ran before it began.
    fn transfer(
        &self,
        event: &OwnedHandle,
        start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> std::io::Result<u32> {
        let mut overlapped = OVERLAPPED {
            hEvent: raw(event),
            ..Default::default()
        };
        if let Err(error) = start(&mut overlapped)
            && !is(&error, ERROR_IO_PENDING)
        {
            return Err(io_error(error));
        }
        let cancel = if self.closed.load(Ordering::SeqCst) {
            // SAFETY: overlapped belongs to the operation that start began on this handle.
            unsafe { CancelIoEx(raw(&self.pipe), Some(&overlapped)) }
        } else {
            Ok(())
        };
        let mut transferred = 0u32;
        // SAFETY: the wait returns when the operation completes, so overlapped is not used after the return.
        let result =
            unsafe { GetOverlappedResult(raw(&self.pipe), &overlapped, &mut transferred, true) };
        if let Err(error) = cancel
            && !is(&error, ERROR_NOT_FOUND)
        {
            return Err(io_error(error));
        }
        result.map(|()| transferred).map_err(io_error)
    }
}

/// The handle of this end of the pipe, for the functions of the system that read it, such as its security descriptor.
impl AsRawHandle for PipeConnection {
    fn as_raw_handle(&self) -> RawHandle {
        self.pipe.as_raw_handle()
    }
}

impl Read for PipeConnection {
    /// Reads the next bytes. The end of the peer and the end of this connection read 0 bytes, the end of the stream.
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.closed.load(Ordering::SeqCst) {
            return Ok(0);
        }
        let length = buffer.len().min(u32::MAX as usize);
        let pipe = raw(&self.pipe);
        let result = self.transfer(&self.read, |overlapped| {
            // SAFETY: buffer and overlapped live until transfer has waited for the end of the operation.
            unsafe { ReadFile(pipe, Some(&mut buffer[..length]), None, Some(overlapped)) }
        });
        match result {
            Ok(read) => Ok(read as usize),
            Err(error)
                if is_io(&error, ERROR_BROKEN_PIPE)
                    || is_io(&error, ERROR_PIPE_NOT_CONNECTED)
                    || (is_io(&error, ERROR_OPERATION_ABORTED)
                        && self.closed.load(Ordering::SeqCst)) =>
            {
                Ok(0)
            }
            Err(error) => Err(error),
        }
    }
}

impl Write for PipeConnection {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "the connection is closed",
            ));
        }
        let length = buffer.len().min(u32::MAX as usize);
        let pipe = raw(&self.pipe);
        self.transfer(&self.write, |overlapped| {
            // SAFETY: buffer and overlapped live until transfer has waited for the end of the operation.
            unsafe { WriteFile(pipe, Some(&buffer[..length]), None, Some(overlapped)) }
        })
        .map(|written| written as usize)
    }

    /// A write ends when the system holds its bytes in the pipe, so nothing remains to flush.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The endpoint connection of the sok on Windows.
impl Connection for PipeConnection {
    fn try_clone(&self) -> Result<Box<dyn Connection>, String> {
        let clone = self
            .duplicate()
            .map_err(|error| format!("endpoint connection: {error}"))?;
        Ok(Box::new(clone))
    }

    fn closer(&self) -> Result<Box<dyn Fn() -> Result<(), String> + Send>, String> {
        let clone = self
            .duplicate()
            .map_err(|error| format!("endpoint connection: {error}"))?;
        Ok(Box::new(move || {
            clone
                .end()
                .map_err(|error| format!("endpoint connection: {error}"))
        }))
    }

    /// Closes the handle of this end and returns the result of CloseHandle, which the drop of a handle discards.
    fn close(self: Box<Self>) -> Result<(), String> {
        let PipeConnection { pipe, .. } = *self;
        let handle = pipe.into_raw_handle();
        // SAFETY: the handle was taken from the connection, which no longer closes it.
        unsafe { CloseHandle(HANDLE(handle)) }.map_err(|error| {
            format!(
                "endpoint connection: {}",
                crate::files::os_reason(&io_error(error))
            )
        })
    }
}
