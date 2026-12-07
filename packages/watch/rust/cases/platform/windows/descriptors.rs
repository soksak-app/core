//! The descriptors of a process on Windows: the handles of the process, which GetProcessHandleCount counts. Windows has no soft
//! limit of open handles that a case could lower, so a limit changes nothing there.

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn GetProcessHandleCount(process: isize, count: *mut u32) -> i32;
}

/// Windows saves no limit.
pub struct Saved;

/// Counts the open handles of the process; the count holds the handles of every kind, which the cases compare before and after a
/// watch.
pub fn descriptor_count() -> Result<usize, String> {
    let mut count = 0u32;
    // SAFETY: the pseudo handle of the current process needs no close, and count is valid for one write.
    if unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) } == 0 {
        return Err(format!(
            "GetProcessHandleCount: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(count as usize)
}

/// Windows has no soft limit of open handles, so the case runs under the bound of the handle table of the process.
pub fn limit_descriptors(_limit: u64) -> Result<Saved, String> {
    Ok(Saved)
}

pub fn restore_descriptors(_saved: Saved) -> Result<(), String> {
    Ok(())
}
