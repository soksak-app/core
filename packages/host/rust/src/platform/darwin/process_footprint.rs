//! The physical footprint of a process and its parts: the ledgers of task_info TASK_VM_INFO (mach/task_info.h of the macOS SDK,
//! revision 3), read through the task name port of task_name_for_pid (mach/mach_traps.h), which a process of the same user
//! grants. hostProcessFootprint of the native library reads them (host_api_process_footprint.h), as the Go host of macOS reads
//! them, and the resident size of the process is resident_size of the same reply.

use std::ffi::c_int;

use crate::platform::ProcessFootprint;

unsafe extern "C" {
    fn hostProcessFootprint(
        pid: c_int,
        values: *mut u64,
        step: *mut c_int,
        count: *mut u32,
        expected: *mut u32,
        negative_ledger: *mut c_int,
        negative_value: *mut i64,
    ) -> c_int;
}

/// The ledgers in the order in which the library checks them, so the first negative ledger names itself in both hosts.
const LEDGERS: [&str; 13] = [
    "phys_footprint",
    "internal",
    "compressed",
    "ledger_purgeable_nonvolatile",
    "ledger_purgeable_novolatile_compressed",
    "ledger_tag_graphics_footprint",
    "ledger_tag_graphics_footprint_compressed",
    "ledger_tag_media_footprint",
    "ledger_tag_media_footprint_compressed",
    "ledger_tag_network_nonvolatile",
    "ledger_tag_network_nonvolatile_compressed",
    "ledger_tag_neural_footprint",
    "ledger_tag_neural_footprint_compressed",
];

/// Returns the physical footprint of the process pid and its ledger parts (KB, each rounded down). The error names the failed
/// call and its kern_return_t, which the Go host also names.
pub fn process_footprint(pid: u32) -> Result<ProcessFootprint, String> {
    let process = c_int::try_from(pid).map_err(|_| format!("pid {pid} is not a process id"))?;
    let mut values = [0u64; 9];
    let (mut step, mut count, mut expected, mut negative_ledger, mut negative_value) =
        (0, 0u32, 0u32, 0, 0i64);
    // SAFETY: every pointer is valid for the call, and values holds the nine values that the library writes.
    let code = unsafe {
        hostProcessFootprint(
            process,
            values.as_mut_ptr(),
            &mut step,
            &mut count,
            &mut expected,
            &mut negative_ledger,
            &mut negative_value,
        )
    };
    if code != 0 {
        let call = match step {
            1 => "task_name_for_pid",
            2 => "task_info",
            3 => "mach_port_deallocate",
            other => {
                return Err(format!(
                    "hostProcessFootprint for pid {pid}: kern_return {code} at the unknown step {other}"
                ));
            }
        };
        return Err(format!("{call} for pid {pid}: kern_return {code}"));
    }
    if count < expected {
        return Err(format!(
            "task_info for pid {pid}: {count} of {expected} words"
        ));
    }
    if negative_ledger >= 0 {
        let ledger = usize::try_from(negative_ledger)
            .map_err(|error| format!("hostProcessFootprint for pid {pid}: the negative ledger {negative_ledger}: {error}"))
            .and_then(|index| {
                LEDGERS.get(index).ok_or_else(|| {
                    format!(
                        "hostProcessFootprint for pid {pid}: the unknown negative ledger {negative_ledger}"
                    )
                })
            })?;
        return Err(format!(
            "task_info for pid {pid}: {ledger} is {negative_value}"
        ));
    }
    Ok(ProcessFootprint {
        total: values[0],
        internal: values[1],
        compressed: values[2],
        purgeable: values[3],
        graphics: values[4],
        media: values[5],
        network: values[6],
        neural: values[7],
        resident: values[8],
    })
}
