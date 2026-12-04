//! The footprint of a process and its parts: the counters of /proc/<pid> that hostProcessFootprint of packages/native reads
//! (host_api_process_footprint.h): the resident anonymous memory, the swapped memory and the resident size of the status and the
//! resident memory of the DRM clients of fdinfo. Linux keeps no purgeable, media, network or neural memory of a process.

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

/// Returns the footprint of the process pid and its parts (KB). The error names the file whose read failed and the reason of the
/// kernel, which the Go host also names.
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
        let file = if step == 2 { "fdinfo" } else { "status" };
        return Err(format!(
            "read /proc/{pid}/{file}: {}",
            std::io::Error::from_raw_os_error(code)
        ));
    }
    if count < expected {
        return Err(format!(
            "read /proc/{pid}/status: {count} of {expected} fields"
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
