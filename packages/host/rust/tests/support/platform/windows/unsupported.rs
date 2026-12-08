//! The platform fixtures of the integration tests on Windows that are not implemented: each call fails its test with an error
//! that names the operation.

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
