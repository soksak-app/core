//! The footprint of a process of the Linux module (src/platform/linux/process_footprint.rs) against the library, which reads the
//! counters of /proc/<pid>.

use std::process::Command;

// The footprint of the test process holds its resident anonymous memory, and the footprint of a process that no longer exists
// fails with the read of its status.
// contract: platform.linux.process-footprint-goes-through-the-library
pub fn the_footprint_of_a_process_is_read_from_its_counters() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let footprint = platform.process_footprint(std::process::id())?;
    if footprint.internal == 0
        || footprint.total != footprint.internal + footprint.compressed + footprint.graphics
        || footprint.resident < footprint.internal
        || footprint.purgeable + footprint.media + footprint.network + footprint.neural != 0
    {
        return Err(format!(
            "the footprint of the test process is {footprint:?}"
        ));
    }
    let mut child = Command::new("/bin/true")
        .spawn()
        .map_err(|error| format!("start /bin/true: {error}"))?;
    let pid = child.id();
    child
        .wait()
        .map_err(|error| format!("reap /bin/true: {error}"))?;
    match platform.process_footprint(pid) {
        Err(error) if error.contains(&format!("/proc/{pid}/status")) => Ok(()),
        other => Err(format!(
            "the footprint of a process that no longer exists answered {other:?}"
        )),
    }
}
