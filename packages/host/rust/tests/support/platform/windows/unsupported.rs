//! The platform fixtures of the integration tests on Windows that are not implemented: each call fails its test with an error
//! that names the operation.

/// The child with a serviced crash exception port, which only the host test library of macOS starts.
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

    /// Fails the test: the handled crash child is not implemented on Windows.
    pub fn spawn(_path: &Path, _arguments: &[&str], _environment: &str, _output: &File) -> Child {
        panic!("handled crash child is not implemented on windows")
    }

    /// Fails the test: the handled crash child is not implemented on Windows.
    pub fn wait(_child: Child) -> Outcome {
        panic!("handled crash child is not implemented on windows")
    }
}

/// The wait for the exit of a process that is not a child of the test.
pub mod process_exit {
    /// Fails the test: the wait for the exit of a process is not implemented on Windows.
    pub fn wait_exited(_pid: i32) {
        panic!("process exit wait is not implemented on windows")
    }
}

/// The start of a host while the main thread runs the main loop of the system.
pub mod host_start {
    /// The sources of the activity observers, which Windows does not register.
    pub const ACTIVITY_SOURCES: &[&str] = &[];

    /// Fails the test: the start of a host is not implemented on Windows.
    pub fn run(_start: fn() -> Result<(), String>) -> Result<(), String> {
        Err("the start of a host is not implemented on windows".into())
    }
}
