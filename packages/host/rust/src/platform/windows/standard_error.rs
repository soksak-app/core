//! Replaces the standard error of the process with an open file and writes the record of a fatal exception to it
//! (docs/spec/hosts.md#application-log, docs/spec/logging.md#writers).
//!
//! The standard error of a Windows process is held in three places: the standard handle of the process, which the Rust standard
//! library reads at each write and a child that inherits the standard error receives, and descriptor 2 of the C runtime, which the
//! C code of the process writes. The replacement sets both, as dup2 onto descriptor 2 does on the other systems.
//!
//! The fatal record is written by the filter of the unhandled exceptions: it builds `<time> error native fatal: <exception name>` in a
//! buffer of the stack from the system time with integer arithmetic only, as the signal handlers of the other systems do, writes it to
//! the standard handle, or to the debug output of the system when the standard handle refuses it, and passes the exception on to the filter that it replaced or to Windows Error Reporting, which ends the
//! process. An exception that the process raises through `__fastfail`, which `std::process::abort` uses, passes no filter.

use std::os::windows::io::AsRawHandle;
use std::sync::OnceLock;

use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, SetStdHandle};
use windows::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, LPTOP_LEVEL_EXCEPTION_FILTER, OutputDebugStringA,
    SetUnhandledExceptionFilter,
};
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::System::Threading::GetCurrentProcess;

unsafe extern "C" {
    /// The C runtime: a descriptor that owns the handle, a copy of one descriptor onto another, and the close of a descriptor.
    fn _open_osfhandle(handle: isize, flags: i32) -> i32;
    fn _dup2(from: i32, to: i32) -> i32;
    fn _close(descriptor: i32) -> i32;
}

/// The flags of `_open_osfhandle`: every write appends, and the bytes are written as they are given.
const CRT_APPEND: i32 = 0x0008;
const CRT_BINARY: i32 = 0x8000;

/// A new handle of the file for this process.
fn duplicate(file: &std::fs::File) -> Result<HANDLE, String> {
    let mut handle = HANDLE::default();
    // SAFETY: the file is open, and handle receives the duplicate.
    unsafe {
        let process = GetCurrentProcess();
        DuplicateHandle(
            process,
            HANDLE(file.as_raw_handle()),
            process,
            &mut handle,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        )
    }
    .map_err(|error| format!("DuplicateHandle: {error}"))?;
    Ok(handle)
}

pub fn replace(file: &std::fs::File) -> Result<(), String> {
    let standard = duplicate(file).map_err(|error| format!("replace standard error: {error}"))?;
    // SAFETY: the duplicate is a handle of this process that the standard handle keeps from now on.
    unsafe { SetStdHandle(STD_ERROR_HANDLE, standard) }
        .map_err(|error| format!("replace standard error: SetStdHandle: {error}"))?;
    let runtime = duplicate(file)
        .map_err(|error| format!("replace standard error of the C runtime: {error}"))?;
    // SAFETY: _open_osfhandle takes the duplicate into the descriptor that it returns.
    let descriptor = unsafe { _open_osfhandle(runtime.0 as isize, CRT_APPEND | CRT_BINARY) };
    if descriptor == -1 {
        return Err(format!(
            "replace standard error of the C runtime: _open_osfhandle: {}",
            std::io::Error::last_os_error()
        ));
    }
    if descriptor == 2 {
        // The C runtime had no descriptor 2, so the handle is descriptor 2 itself.
        return Ok(());
    }
    // SAFETY: both descriptors are open descriptors of the C runtime.
    let copied = unsafe { _dup2(descriptor, 2) };
    let copy_error = std::io::Error::last_os_error();
    // SAFETY: the descriptor whose copy is descriptor 2 is closed once, also after a failed _dup2; its close releases only its own
    // handle, and descriptor 2 keeps the copy.
    let closed = unsafe { _close(descriptor) };
    let close_error = std::io::Error::last_os_error();
    if copied != 0 {
        return Err(format!(
            "replace standard error of the C runtime: _dup2: {copy_error}"
        ));
    }
    if closed != 0 {
        return Err(format!(
            "replace standard error of the C runtime: _close: {close_error}"
        ));
    }
    Ok(())
}

/// The filter that the installation replaced, which the filter calls after it wrote the record.
static PREVIOUS: OnceLock<LPTOP_LEVEL_EXCEPTION_FILTER> = OnceLock::new();

/// Installs the filter of the unhandled exceptions once; a second call changes nothing.
pub fn install_fatal_handlers() -> Result<(), String> {
    PREVIOUS.get_or_init(|| {
        // SAFETY: fatal_exception is a function of the process for its whole life.
        unsafe { SetUnhandledExceptionFilter(Some(fatal_exception)) }
    });
    Ok(())
}

/// The names of the exception codes that end a process, as `winnt.h` names them.
const EXCEPTION_NAMES: [(u32, &str); 14] = [
    (0xC000_0005, "EXCEPTION_ACCESS_VIOLATION"),
    (0xC000_0006, "EXCEPTION_IN_PAGE_ERROR"),
    (0xC000_001D, "EXCEPTION_ILLEGAL_INSTRUCTION"),
    (0xC000_0025, "EXCEPTION_NONCONTINUABLE_EXCEPTION"),
    (0xC000_008C, "EXCEPTION_ARRAY_BOUNDS_EXCEEDED"),
    (0xC000_008D, "EXCEPTION_FLT_DENORMAL_OPERAND"),
    (0xC000_008E, "EXCEPTION_FLT_DIVIDE_BY_ZERO"),
    (0xC000_0094, "EXCEPTION_INT_DIVIDE_BY_ZERO"),
    (0xC000_0095, "EXCEPTION_INT_OVERFLOW"),
    (0xC000_0096, "EXCEPTION_PRIV_INSTRUCTION"),
    (0xC000_00FD, "EXCEPTION_STACK_OVERFLOW"),
    (0xC000_0026, "EXCEPTION_INVALID_DISPOSITION"),
    (0x8000_0003, "EXCEPTION_BREAKPOINT"),
    (0x8000_0002, "EXCEPTION_DATATYPE_MISALIGNMENT"),
];

/// Writes the UTC time of now as `YYYY-MM-DDTHH:MM:SS.mmmZ` (24 bytes) to out from GetSystemTime with integer arithmetic only.
fn format_time(out: &mut [u8; 24]) {
    // SAFETY: GetSystemTime takes no argument of the caller and returns the time.
    let now = unsafe { GetSystemTime() };
    let fields = [
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
        now.wMilliseconds,
    ];
    let widths = [4, 2, 2, 2, 2, 2, 3];
    let separators = *b"--T::.Z";
    let mut at = 0;
    for index in 0..fields.len() {
        let mut value = fields[index];
        for digit in (0..widths[index]).rev() {
            out[at + digit] = b'0' + (value % 10) as u8;
            value /= 10;
        }
        at += widths[index];
        out[at] = separators[index];
        at += 1;
    }
}

/// Writes the name of the exception code to out: its name in `winnt.h`, or `exception 0x<code>`, and returns its length.
fn exception_name(code: u32, out: &mut [u8; 48]) -> usize {
    if let Some((_, name)) = EXCEPTION_NAMES.iter().find(|(known, _)| *known == code) {
        out[..name.len()].copy_from_slice(name.as_bytes());
        return name.len();
    }
    let prefix = b"exception 0x";
    out[..prefix.len()].copy_from_slice(prefix);
    for digit in 0..8 {
        let nibble = ((code >> (28 - 4 * digit)) & 0xF) as u8;
        out[prefix.len() + digit] = if nibble < 10 {
            b'0' + nibble
        } else {
            b'A' + nibble - 10
        };
    }
    prefix.len() + 8
}

/// Runs for an exception that no handler took, so it allocates nothing: it writes the record to the standard handle, calls the
/// filter that it replaced, and otherwise passes the exception on to Windows Error Reporting, which ends the process.
unsafe extern "system" fn fatal_exception(pointers: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes the pointers of the exception, whose record names its code.
    let code = unsafe {
        pointers
            .as_ref()
            .and_then(|pointers| pointers.ExceptionRecord.as_ref())
            .map_or(0, |record| record.ExceptionCode.0 as u32)
    };
    let mut time = [0u8; 24];
    format_time(&mut time);
    let mut name = [0u8; 48];
    let name_length = exception_name(code, &mut name);
    let mut line = [0u8; 128];
    let mut length = 0;
    for part in [
        &time[..],
        b" error native fatal: ",
        &name[..name_length],
        b"\n",
    ] {
        line[length..length + part.len()].copy_from_slice(part);
        length += part.len();
    }
    // SAFETY: the standard handle is read and written without memory of the caller other than the line.
    let written = unsafe { GetStdHandle(STD_ERROR_HANDLE) }.and_then(|handle| unsafe {
        windows::Win32::Storage::FileSystem::WriteFile(handle, Some(&line[..length]), None, None)
    });
    if written.is_err() {
        // The standard error refused the record, so the record goes to the debug output of the system, which a debugger and the
        // event tracing of Windows read; the line keeps a terminating zero for it.
        line[length] = 0;
        // SAFETY: the line is a zero-terminated byte string of the stack that lives until the call returns.
        unsafe { OutputDebugStringA(windows::core::PCSTR(line.as_ptr())) };
    }
    match PREVIOUS.get() {
        // SAFETY: the previous filter takes the pointers of the exception as this one does.
        Some(Some(previous)) => unsafe { previous(pointers) },
        // EXCEPTION_CONTINUE_SEARCH passes the exception on to Windows Error Reporting.
        Some(None) | None => 0,
    }
}

#[cfg(test)]
#[path = "standard_error_test.rs"]
mod tests;
