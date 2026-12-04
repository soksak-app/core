//! The operations of the integration tests that Linux does not implement: each fails its test with an error that names the
//! operation and Linux.

/// The child whose crash the host test library answers, which exists only in the host test library of macOS: a crash exception port
/// of the Mach kernel. Linux has no such library yet, so a test that needs it fails with an error that names the operation.
pub mod crash_child {
    use std::ffi::c_int;
    use std::fs::File;
    use std::path::Path;

    /// A started child; `wait` consumes it.
    pub struct Child;

    /// The wait status of the child and the number of crash exceptions the test answered.
    pub struct Outcome {
        pub status: c_int,
        pub handled: c_int,
    }

    /// Fails the test: the handled crash child is not implemented on Linux.
    pub fn spawn(_path: &Path, _arguments: &[&str], _environment: &str, _output: &File) -> Child {
        panic!("handled crash child is not implemented on linux")
    }

    /// Fails the test: the handled crash child is not implemented on Linux.
    pub fn wait(_child: Child) -> Outcome {
        panic!("handled crash child is not implemented on linux")
    }
}
