//! The wait of the integration tests for the exit of a process that is not their child, on Linux, where the host has no platform
//! implementation: a wait fails its test.

/// Fails the test: the wait for the exit of a process is not implemented on Linux.
pub fn wait_exited(_pid: i32) {
    panic!("wait_exited is not implemented on linux")
}
