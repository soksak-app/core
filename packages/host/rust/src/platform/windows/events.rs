//! The monotonic clock of the records (`mono_ns` of docs/spec/logging.md#event) and the native ring on Windows.

use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTimePrecise;

/// The interrupt time of the system without the time that the machine slept, in nanoseconds: `QueryUnbiasedInterruptTimePrecise`,
/// whose unit is 100 ns. It is the same clock for every process of one boot, and it does not step.
pub fn monotonic_ns() -> Result<u64, String> {
    // SAFETY: the function takes no argument of the caller and returns the time.
    let units = unsafe { QueryUnbiasedInterruptTimePrecise() };
    if units == 0 {
        return Err("monotonic clock returned zero".to_string());
    }
    units.checked_mul(100).ok_or_else(|| {
        format!("monotonic clock: {units} units of 100 ns exceed the nanoseconds of u64")
    })
}

// Windows has no native library: the platform code of the host records its observations in the host event log, so the native ring
// holds nothing yet and refuses nothing, and its wake is an event that the layer sets when its ring holds something
// (docs/spec/logging.md#writers). The boot identifier and the policy are checked as the native layer of macOS and Linux checks them.

/// The pull of the native ring, which holds nothing on Windows.
pub fn pull(buffer: &mut [u8]) -> Result<usize, String> {
    if buffer.is_empty() {
        return Err("pull native events: the buffer is empty".into());
    }
    Ok(0)
}

/// The wake of the native ring of Windows: an auto-reset event object that the platform creates at the first call and keeps for the
/// life of the process, and that the native layer of the platform sets when its ring holds a record or a loss
/// (docs/spec/logging.md#writers). Every writer of the process shares it, as the writers of macOS and Linux share the pipe of the
/// native library. The value is the handle as a number, 0 before the first call.
fn wake_event() -> Result<HANDLE, String> {
    static EVENT: Mutex<usize> = Mutex::new(0);
    // default: a lock that a panicking thread poisoned still holds the handle; the panic hook records the panic.
    let mut event = EVENT.lock().unwrap_or_else(PoisonError::into_inner);
    if *event == 0 {
        // SAFETY: the arguments ask for an unnamed event with the default security, auto reset and not set.
        let created = unsafe { CreateEventW(None, false, false, None) }
            .map_err(|error| format!("native event wake: CreateEventW: {error}"))?;
        *event = created.0 as usize;
    }
    Ok(HANDLE(*event as *mut _))
}

/// What waits until the native ring holds something: the wait of the event of the wake without a timer, whose return takes the set
/// of the auto-reset event, so each set wakes the writer once. The thread that waits is detached and ends with the process, as on
/// Linux the thread that reads the pipe.
pub fn wake() -> Result<crate::platform::NativeEventWait, String> {
    let event = wake_event()?.0 as usize;
    Ok(Box::new(move || {
        // SAFETY: the process holds the event for its whole life, so the handle stays valid.
        let waited = unsafe { WaitForSingleObject(HANDLE(event as *mut _), INFINITE) };
        if waited == WAIT_FAILED {
            return Err(format!(
                "native event wake: {}",
                std::io::Error::last_os_error()
            ));
        }
        if waited != WAIT_OBJECT_0 {
            return Err(format!(
                "native event wake: the wait answered {:#x}",
                waited.0
            ));
        }
        Ok(())
    }))
}

/// The events and bytes that the native ring refused, which are none on Windows.
pub fn take_loss(_channel: u8) -> Result<(u64, u64), String> {
    Ok((0, 0))
}

/// Checks the boot identifier as the native layer checks it: 1 to 64 letters, digits, '-' and '_'.
pub fn set_boot(boot: &str) -> Result<(), String> {
    let valid = (1..=64).contains(&boot.len())
        && boot
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "set event boot: the Windows platform refused {boot:?}; a boot identifier is 1 to 64 letters, digits, '-' and '_'"
        ))
    }
}

/// Checks the policy of the native layer as the native layer checks it: each level is -1 to 4.
pub fn set_policy(levels: [i8; 5]) -> Result<(), String> {
    if levels.iter().all(|level| (-1..=4).contains(level)) {
        Ok(())
    } else {
        Err(format!(
            "set native event policy: the Windows platform refused {levels:?} (a level is -1 to 4)"
        ))
    }
}

/// Stores the summaries of the counted sources of the native observers, of which Windows has none.
pub fn flush_observers() -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
#[path = "events_test.rs"]
mod tests;
