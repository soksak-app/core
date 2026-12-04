//! The memory pressure owner of the process (docs/spec/hosts.md#memory-pressure), the memory pressure source of the native library
//! (host_api_memory_pressure.h). Each report arrives through the host callback memory_pressure.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_ulonglong};

unsafe extern "C" {
    fn startMemoryPressure() -> bool;
    fn main_sp_memory_pressure_inject(level: *const c_char) -> bool;
}

thread_local! {
    /// The function that each report calls, held on the main thread, which starts the source and receives its reports. The
    /// library keeps one source, so only one is kept.
    static REPORT: RefCell<Option<crate::memory_pressure::Report>> = const { RefCell::new(None) };
}

/// The callback memory_pressure: gives the level and the sequence number of a report to the function of start.
pub extern "C" fn reported(level: *mut c_char, sequence: c_ulonglong) {
    // SAFETY: the library passes one of its constant level names.
    let level = unsafe { CStr::from_ptr(level) }.to_string_lossy();
    let delivered = REPORT.with(|report| match report.borrow().as_ref() {
        Some(report) => {
            report(&level, sequence);
            true
        }
        None => false,
    });
    if !delivered {
        eprintln!(
            "native callback memory_pressure {level} {sequence} arrived on a thread without the memory pressure source"
        );
        std::process::abort();
    }
}

/// Starts the memory pressure source; report runs on the main thread with each report. The function is set before the start,
/// and a refused start removes it. The library keeps one source for the process: a start while it runs is answered by the
/// refusal of the library, as on macOS, and the running source keeps its function. Call it on the main thread.
pub fn start(report: crate::memory_pressure::Report) -> Result<(), String> {
    let started = REPORT.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            return true;
        }
        *slot = Some(report);
        false
    });
    if started {
        // SAFETY: the function takes no arguments.
        if unsafe { startMemoryPressure() } {
            return Err("the memory pressure library started a second source".into());
        }
        return Err("failed to start the memory pressure source".into());
    }
    // SAFETY: the function takes no arguments.
    if unsafe { startMemoryPressure() } {
        Ok(())
    } else {
        REPORT.with(|slot| *slot.borrow_mut() = None);
        Err("failed to start the memory pressure source".into())
    }
}

/// Delivers the level as the memory pressure source delivers it.
pub fn inject(level: &str) -> Result<(), String> {
    let text = CString::new(level).map_err(|error| error.to_string())?;
    // SAFETY: the text lives during the call.
    if unsafe { main_sp_memory_pressure_inject(text.as_ptr()) } {
        Ok(())
    } else {
        Err(format!(
            "the memory pressure source did not accept the level {level}"
        ))
    }
}
