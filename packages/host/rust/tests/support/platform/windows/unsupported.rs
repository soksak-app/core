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

/// The start of a host while the main thread runs the main loop of the system.
pub mod host_start {
    /// The sources of the activity observers that the platform code of Windows registers at the start of a host
    /// (packages/host/rust/src/platform/windows/activity_observers.rs): the foreground window, the minimize of the windows of the
    /// process, the screen and the input source.
    pub const ACTIVITY_SOURCES: &[&str] = &[
        "activity.window_focus",
        "activity.window_state",
        "activity.screen",
        "activity.input_source",
    ];

    /// Fails the test: the start of a host is not implemented on Windows.
    pub fn run(_start: fn() -> Result<(), String>) -> Result<(), String> {
        Err("the start of a host is not implemented on windows".into())
    }
}
