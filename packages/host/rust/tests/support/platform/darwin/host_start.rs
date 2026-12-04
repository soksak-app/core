//! The start of a host on macOS: the start runs on a thread of its own, as the framework adapter runs it while the main thread
//! runs the run loop. The native library of macOS registers the activity observers on the calling thread (activity_observers.m),
//! so the start of the tests waits for no step of the main run loop.

/// The sources of the activity observers that the native library of macOS registers at the start of a host and that a test
/// judges (packages/native/src/platform/darwin/activity_observers.m): the notifications of the windows and of their occlusion.
pub const ACTIVITY_SOURCES: &[&str] = &["activity.window", "activity.occlusion"];

/// Runs start on a thread of its own and returns its result.
pub fn run(start: fn() -> Result<(), String>) -> Result<(), String> {
    std::thread::spawn(start)
        .join()
        .map_err(|_| "the start of the host ended with a panic".to_string())?
}
