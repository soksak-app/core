//! The footprint of a process on Windows: the private commit that GetProcessMemoryInfo reads with its working set
//! (docs/spec/performance-trace.md).

use crate::platform::ProcessFootprint;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// The footprint of the process pid (KB, rounded down): the total and its internal part are the private commit, the memory
/// that only the process holds, resident or in the page file, and the resident size is the working set of the same reading.
/// Windows reports no compressed, purgeable or tagged memory of a process, so those parts are 0. The error names the call
/// that failed and the pid.
pub fn process_footprint(pid: u32) -> Result<ProcessFootprint, String> {
    // SAFETY: OpenProcess takes a process identifier by value; the handle is closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map_err(|error| format!("OpenProcess {pid}: {error}"))?;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: counters is a PROCESS_MEMORY_COUNTERS_EX of the size that cb states, which the call fills.
    let read = unsafe {
        GetProcessMemoryInfo(
            process,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    }
    .map_err(|error| format!("GetProcessMemoryInfo {pid}: {error}"));
    // SAFETY: the handle was opened above and is closed once.
    let closed =
        unsafe { CloseHandle(process) }.map_err(|error| format!("CloseHandle {pid}: {error}"));
    read?;
    closed?;
    let private = counters.PrivateUsage as u64 / 1024;
    Ok(ProcessFootprint {
        total: private,
        internal: private,
        resident: counters.WorkingSetSize as u64 / 1024,
        ..Default::default()
    })
}
