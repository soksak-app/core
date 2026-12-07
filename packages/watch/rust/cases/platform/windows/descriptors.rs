//! The descriptors of a process on Windows: the file handles of the process, read from its handle table. Windows has no soft limit
//! of open handles that a case could lower, so a limit changes nothing there.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(
        process: isize,
        class: u32,
        information: *mut c_void,
        length: u32,
        returned: *mut u32,
    ) -> i32;
}

/// The PROCESSINFOCLASS that answers the handle table of a process, Windows 8 and later.
const PROCESS_HANDLE_INFORMATION: u32 = 51;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;

/// PROCESS_HANDLE_TABLE_ENTRY_INFO.
#[repr(C)]
#[derive(Clone, Copy)]
#[expect(
    dead_code,
    reason = "the fields give the layout of an entry, and the count reads only the handle and its object type"
)]
struct HandleEntry {
    handle_value: usize,
    handle_count: usize,
    pointer_count: usize,
    granted_access: u32,
    object_type_index: u32,
    handle_attributes: u32,
    reserved: u32,
}

/// Windows saves no limit.
pub struct Saved;

/// Counts the open file handles of the process, which the cases compare before and after a watch: a handle of a watched folder
/// and a handle of an open file are file objects. A count of every kind of handle (GetProcessHandleCount) also counts the threads
/// and events that the runtime opens and keeps whether or not a watch exists. The object type of a file is read from a handle of the
/// null device that the count opens and does not count.
pub fn descriptor_count() -> Result<usize, String> {
    let marker = std::fs::File::open("NUL").map_err(|error| format!("open NUL: {error}"))?;
    let value = marker.as_raw_handle() as usize;
    let entries = handles()?;
    let file_type = entries
        .iter()
        .find(|entry| entry.handle_value == value)
        .map(|entry| entry.object_type_index)
        .ok_or_else(|| {
            format!("the handle table of the process holds no handle {value:#x} of NUL")
        })?;
    let count = entries
        .iter()
        .filter(|entry| entry.object_type_index == file_type)
        .count();
    Ok(count - 1)
}

/// Reads the handle table of the process: PROCESS_HANDLE_SNAPSHOT_INFORMATION, a count and a reserved word before the entries.
fn handles() -> Result<Vec<HandleEntry>, String> {
    let word = size_of::<usize>();
    let mut words = 1024;
    loop {
        let mut buffer = vec![0usize; words];
        let mut needed = 0u32;
        // SAFETY: the pseudo handle of the current process needs no close, buffer is valid for its length in bytes, and needed is
        // valid for one write.
        let status = unsafe {
            NtQueryInformationProcess(
                GetCurrentProcess(),
                PROCESS_HANDLE_INFORMATION,
                buffer.as_mut_ptr().cast(),
                (words * word) as u32,
                &mut needed,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            // The table can grow between the two calls, so the next buffer is at least twice the answer and the buffer before.
            words = (2 * words).max(2 * needed as usize / word + 1);
            continue;
        }
        if status != 0 {
            return Err(format!(
                "NtQueryInformationProcess ProcessHandleInformation: NTSTATUS {:#x}",
                status as u32
            ));
        }
        let count = buffer[0];
        // SAFETY: the answer holds count entries after the count and the reserved word, within the buffer, aligned as usize.
        let entries = unsafe {
            std::slice::from_raw_parts(buffer.as_ptr().add(2).cast::<HandleEntry>(), count)
        };
        return Ok(entries.to_vec());
    }
}

/// Windows has no soft limit of open handles, so the case runs under the bound of the handle table of the process.
pub fn limit_descriptors(_limit: u64) -> Result<Saved, String> {
    Ok(Saved)
}

pub fn restore_descriptors(_saved: Saved) -> Result<(), String> {
    Ok(())
}
