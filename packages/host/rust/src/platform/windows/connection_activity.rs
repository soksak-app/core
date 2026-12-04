//! The activity that the host holds while a connection of its endpoint is open (docs/spec/endpoint.md#transport). On Windows it
//! is the power throttling of the process: the system runs a process that it judges to be in the background in the efficiency
//! mode (EcoQoS), on efficient processors and at lower clock speeds. While held, the process controls the execution speed and
//! turns the throttling off; the release returns the decision to the system.

use windows::Win32::System::Threading::{
    GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetProcessInformation,
};

/// Turns the power throttling of the process off while held, and returns its decision to the system when released; a call
/// that requests the current state changes nothing.
pub fn hold_connection_activity(held: bool) -> Result<(), String> {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if held {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: 0,
    };
    // SAFETY: the pseudo handle of the process and a state of the size that the call states.
    unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .map_err(|error| format!("cannot set the power throttling of the process: {error}"))
}

#[cfg(test)]
#[path = "connection_activity_test.rs"]
mod connection_activity_test;
