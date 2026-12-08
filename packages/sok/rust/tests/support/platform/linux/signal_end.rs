//! The wait of a test for a program that it runs: wait4 of the parent, which gives the exit status or the signal that ended the
//! program, and its peak resident size and CPU time.

use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ExitStatus};

/// The bytes of one unit of `ru_maxrss` of wait4: Linux counts KiB.
pub const MAX_RESIDENT_UNIT_BYTES: u64 = 1024;

/// The use of a program: its peak resident size in bytes and its user and system CPU time in seconds.
pub type Usage = (u64, f64, f64);

fn seconds(time: libc::timeval) -> f64 {
    time.tv_sec as f64 + time.tv_usec as f64 / 1e6
}

/// Waits for child with wait4, which reaps it, and returns its exit status and its use.
pub fn wait(child: &mut Child) -> (ExitStatus, Option<Usage>) {
    let pid = child.id();
    let mut status: libc::c_int = 0;
    // SAFETY: rusage is a plain C structure that wait4 fills.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: wait4 reaps the child of this process with the given pid and writes the two structures it is given.
        let reaped = unsafe { libc::wait4(pid as libc::pid_t, &mut status, 0, &mut usage) };
        if reaped == pid as libc::pid_t {
            break;
        }
        let error = std::io::Error::last_os_error();
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::Interrupted,
            "wait4 of {pid}: {error}"
        );
    }
    (
        ExitStatus::from_raw(status),
        Some((
            usage.ru_maxrss as u64 * MAX_RESIDENT_UNIT_BYTES,
            seconds(usage.ru_utime),
            seconds(usage.ru_stime),
        )),
    )
}

/// The signal that ended a program whose status has no exit code.
pub fn signal(status: &ExitStatus) -> Option<i32> {
    status.signal()
}
