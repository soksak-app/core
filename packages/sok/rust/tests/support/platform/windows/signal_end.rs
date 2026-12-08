//! The wait of a test for a program that it runs on Windows. Windows ends no process by a signal: every end, a termination by
//! another process included, gives an exit code, so a program never fails its test with a `SOKSAK-SIGNAL-END` line, and the wait
//! reads no use of the program for that line.

use std::process::{Child, ExitStatus};

/// The use of a program: its peak resident size in bytes and its user and system CPU time in seconds.
pub type Usage = (u64, f64, f64);

/// Waits for child and returns its exit status, without its use.
pub fn wait(child: &mut Child) -> (ExitStatus, Option<Usage>) {
    (child.wait().expect("wait for the program"), None)
}

/// No signal ends a program on Windows.
pub fn signal(_status: &ExitStatus) -> Option<i32> {
    None
}
