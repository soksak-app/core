//! The wait of the integration tests for the exit of a process that is not their child, on Windows: the handle of the process,
//! which the system signals when the process exits.

use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};

/// Waits for the exit of the process pid, which need not be a child of the test; a process that is gone already has exited too,
/// and OpenProcess refuses it with ERROR_INVALID_PARAMETER. It panics on any other error of the wait.
pub fn wait_exited(pid: i32) {
    let id = u32::try_from(pid).unwrap_or_else(|_| panic!("process id {pid} is negative"));
    // SAFETY: the call opens the process by its id.
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) } {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return,
        Err(error) => panic!("watch the exit of process {pid}: {error}"),
    };
    // SAFETY: the process is open with the right to wait for it.
    let event = unsafe { WaitForSingleObject(process, INFINITE) };
    let waited = if event == WAIT_OBJECT_0 {
        Ok(())
    } else {
        Err(windows::core::Error::from_thread())
    };
    // SAFETY: the handle is open and nothing else closes it.
    let closed = unsafe { CloseHandle(process) };
    if let Err(error) = waited {
        panic!("watch the exit of process {pid}: {error}");
    }
    if let Err(error) = closed {
        panic!("close the process {pid}: {error}");
    }
}
