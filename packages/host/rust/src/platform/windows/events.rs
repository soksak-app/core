//! The monotonic clock of the records on Windows (`mono_ns` of docs/spec/logging.md#event).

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

#[cfg(test)]
#[path = "events_test.rs"]
mod tests;
