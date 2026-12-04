//! The named pipe of the local endpoint and the process entries of the process table of Windows
//! (docs/spec/endpoint.md#transport).
//!
//! No maintained crate gives a named pipe server with both the process of the client and a security descriptor of the
//! caller while one thread reads and another writes the same connection, so this module calls the pipe functions of the
//! `windows` crate. Every handle is opened with `FILE_FLAG_OVERLAPPED`: the system runs the operations of a synchronous
//! handle one at a time, so a read that waits for the client would hold a write of the host until the client sends.

use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_BROKEN_PIPE, ERROR_INSUFFICIENT_BUFFER,
    ERROR_INVALID_PARAMETER, ERROR_IO_PENDING, ERROR_NOT_FOUND, ERROR_OPERATION_ABORTED,
    ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, HANDLE, HLOCAL,
    INVALID_HANDLE_VALUE, LocalFree, STATUS_INFO_LENGTH_MISMATCH, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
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
    CreateEventW, GetCurrentProcess, INFINITE, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE,
    SetEvent, WaitForMultipleObjects,
};
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
use windows::core::{PCWSTR, PWSTR};

use super::super::{Connection, Listener, PersistentStream, ProcessEntry};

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

/// The user of the token of this process, in the buffer that GetTokenInformation fills: a TOKEN_USER and the SID that it points to.
struct TokenUserBuffer(Vec<u64>);

impl TokenUserBuffer {
    fn read() -> Result<Self, String> {
        let failed =
            |error: windows::core::Error| format!("cannot read the user of the process: {error}");
        let mut token = HANDLE::default();
        // SAFETY: GetCurrentProcess returns a pseudo handle; token receives a new handle that is closed below.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
            .map_err(failed)?;
        // SAFETY: token is the handle that OpenProcessToken opened, and nothing else owns it.
        let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
        let mut length = 0u32;
        // The first call answers the length of the information with ERROR_INSUFFICIENT_BUFFER.
        // SAFETY: a call without a buffer only writes length.
        match unsafe { GetTokenInformation(raw(&token), TokenUser, None, 0, &mut length) } {
            Err(error) if is(&error, ERROR_INSUFFICIENT_BUFFER) => {}
            Err(error) => return Err(failed(error)),
            Ok(()) => {
                return Err(
                    "cannot read the user of the process: the token answered no length".into(),
                );
            }
        }
        // The buffer of u64 values aligns the TOKEN_USER and the SID that follow.
        let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
        // SAFETY: buffer holds length bytes, aligned for TOKEN_USER.
        unsafe {
            GetTokenInformation(
                raw(&token),
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                length,
                &mut length,
            )
        }
        .map_err(failed)?;
        Ok(Self(buffer))
    }

    /// The SID of the user, which points into this buffer.
    fn sid(&self) -> PSID {
        // SAFETY: GetTokenInformation wrote a TOKEN_USER at the start of the buffer.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    /// The SID of the user in its string form, `S-1-5-...`.
    fn sid_text(&self) -> Result<String, String> {
        let mut text = PWSTR::null();
        // SAFETY: sid points to a valid SID; text receives a string that LocalFree releases below.
        unsafe { ConvertSidToStringSidW(self.sid(), &mut text) }
            .map_err(|error| format!("cannot write the user of the process: {error}"))?;
        // SAFETY: ConvertSidToStringSidW wrote a NUL-terminated string.
        let value = unsafe { text.to_string() };
        // SAFETY: text was allocated by ConvertSidToStringSidW with LocalAlloc.
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        value.map_err(|error| format!("cannot write the user of the process: {error}"))
    }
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
        let sddl = format!("D:P(A;;GA;;;{})", TokenUserBuffer::read()?.sid_text()?);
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

/// The name of the pipe of the endpoint of `name` in this process, `\\.\pipe\soksak-<name>-<pid>`.
fn pipe_name(name: &str) -> String {
    format!(r"\\.\pipe\soksak-{name}-{}", std::process::id())
}

/// The listener of the pipe: the instance that the next client opens, the event of its connection and the stop event that
/// `remove` signals.
struct Pipe {
    name: String,
    wide: Vec<u16>,
    security: SecurityDescriptor,
    instance: Mutex<Option<OwnedHandle>>,
    connected: OwnedHandle,
    stop: OwnedHandle,
}

impl Pipe {
    /// Creates an instance of the pipe. The first instance has FILE_FLAG_FIRST_PIPE_INSTANCE, so the creation fails when another
    /// process already holds the name. Every instance refuses clients of other computers.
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

    /// Waits until a client opens instance or `remove` signals the stop. A client that opened the instance before the wait
    /// started is connected at once (ERROR_PIPE_CONNECTED).
    fn connect(&self, instance: &OwnedHandle) -> Result<(), String> {
        let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", self.name);
        let mut overlapped = OVERLAPPED {
            hEvent: raw(&self.connected),
            ..Default::default()
        };
        // SAFETY: overlapped and its event live until the operation completes below.
        match unsafe { ConnectNamedPipe(raw(instance), Some(&mut overlapped)) } {
            Ok(()) => return Ok(()),
            Err(error) if is(&error, ERROR_PIPE_CONNECTED) => return Ok(()),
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
        // The stop or a failed wait ends the connect: its operation is cancelled and waited for, so overlapped is not used
        // after the return. A client that connected before the cancel is dropped with the instance.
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
}

impl Listener for Pipe {
    /// Waits for the next client on the waiting instance, then creates the instance for the client after it.
    fn accept(&self) -> Result<Box<dyn Connection>, String> {
        // default: a lock that a panicking thread poisoned still holds the instance; the panic hook records the panic.
        let mut waiting = self.instance.lock().unwrap_or_else(PoisonError::into_inner);
        let instance = match waiting.take() {
            Some(instance) => instance,
            None => self.instance(false)?,
        };
        self.connect(&instance)?;
        *waiting = Some(self.instance(false)?);
        PipeConnection::new(instance)
            .map(|connection| Box::new(connection) as Box<dyn Connection>)
            .map_err(|error| format!("{}: {error}", self.name))
    }

    fn transport(&self) -> &'static str {
        "pipe"
    }

    fn address(&self) -> String {
        self.name.clone()
    }

    /// Stops the accept: a pipe name is no file, and the system removes the pipe when its last handle closes, so the stop ends
    /// the wait for a client and no later client connects.
    fn remove(&self) {
        // SAFETY: stop is an open event.
        if let Err(error) = unsafe { SetEvent(raw(&self.stop)) } {
            crate::application_log::log_error(&self.name, error);
        }
    }
}

/// Opens the pipe `\\.\pipe\soksak-<name>-<pid>` that only the current user can open. directory is not part of the address on
/// Windows: a pipe name is not a path of the file system, and the pipe ends with this process, so no file remains for a next
/// host to remove.
pub fn listen(_directory: &Path, name: &str) -> Result<Box<dyn Listener>, String> {
    let pipe_name = pipe_name(name);
    let failed = |error: std::io::Error| format!("{pipe_name}: {error}");
    let mut pipe = Pipe {
        wide: pipe_name.encode_utf16().chain(Some(0)).collect(),
        name: pipe_name.clone(),
        security: SecurityDescriptor::current_user_only()?,
        instance: Mutex::new(None),
        connected: event().map_err(failed)?,
        stop: event().map_err(failed)?,
    };
    let first = pipe.instance(true)?;
    pipe.instance = Mutex::new(Some(first));
    Ok(Box::new(pipe))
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

    /// Another handle of the same pipe end (DuplicateHandle) with its own events, which shares the close of this value.
    fn duplicate(&self) -> Result<Self, String> {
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

    /// Runs the overlapped operation that start begins with the event event and waits for its end. An operation that begins
    /// after `close` set `closed` is cancelled here, because the cancel of `close` ran before it began.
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

impl Read for PipeConnection {
    /// Reads the next bytes. The end of the peer and the close of this connection read 0 bytes, the end of the stream.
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

impl PersistentStream for PipeConnection {
    fn try_clone(&self) -> Result<Box<dyn PersistentStream>, String> {
        Ok(Box::new(self.duplicate()?))
    }

    /// Ends the reads and the writes of every clone, as `close` does; the service reads the end of the stream when the last
    /// handle of this end is dropped.
    fn shutdown(&self) -> std::io::Result<()> {
        Connection::close(self).map_err(std::io::Error::other)
    }
}

/// Opens the named pipe of a persistent service at `address` with an overlapped handle. The open waits while every instance of
/// the pipe serves another client (ERROR_PIPE_BUSY, WaitNamedPipeW) and fails at once when the pipe does not exist.
pub fn connect_service(address: &str) -> Result<Box<dyn PersistentStream>, String> {
    let wide: Vec<u16> = address.encode_utf16().chain(Some(0)).collect();
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OVERLAPPED.0)
            .open(address)
        {
            Ok(file) => {
                return PipeConnection::new(OwnedHandle::from(file))
                    .map(|connection| Box::new(connection) as Box<dyn PersistentStream>)
                    .map_err(|error| format!("{address}: {error}"));
            }
            Err(error) if is_io(&error, ERROR_PIPE_BUSY) => {
                // SAFETY: wide is a NUL-terminated name.
                if !unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), NMPWAIT_WAIT_FOREVER) }.as_bool()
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

impl Connection for PipeConnection {
    /// Another handle of the same pipe end (DuplicateHandle) with its own events, which shares the close of this value.
    fn try_clone(&self) -> Result<Box<dyn Connection>, String> {
        Ok(Box::new(self.duplicate()?))
    }

    /// Ends the reads and the writes of every clone: it marks the connection closed and cancels the operations that wait.
    /// The pipe end closes when its last handle is dropped, after which the client reads the bytes that the pipe still holds and
    /// then the end of the stream. DisconnectNamedPipe is not called, because it discards the bytes that the client has not read
    /// yet, such as the response of a request that ends the host.
    fn close(&self) -> Result<(), String> {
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
    fn peer_process(&self) -> Result<u32, String> {
        let mut pid = 0u32;
        // SAFETY: the handle is an open pipe end and pid is a valid output.
        unsafe { GetNamedPipeClientProcessId(raw(&self.pipe), &mut pid) }
            .map_err(|error| format!("cannot read the peer process of the connection: {error}"))?;
        Ok(pid)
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
            // silent: ok turns the status of NtQuerySystemInformation into the Result reported on the next line
            .ok()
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
