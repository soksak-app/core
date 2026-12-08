//! The start of a host on Windows: the main thread of the process is the UI thread, which runs the message loop of the system, and
//! the start runs on another thread, as the framework adapter runs them. The platform code of Windows installs the activity observers
//! by a task of the UI thread (packages/host/rust/src/platform/windows/activity_observers.rs), so a start that no message loop serves
//! waits without an end.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, TranslateMessage,
};

/// The sources of the activity observers that the platform code of Windows registers at the start of a host
/// (packages/host/rust/src/platform/windows/activity_observers.rs): the foreground window, the minimize of the windows of the
/// process, the screen and the input source.
pub const ACTIVITY_SOURCES: &[&str] = &[
    "activity.window_focus",
    "activity.window_state",
    "activity.screen",
    "activity.input_source",
];

/// Makes the calling thread, which is the main thread of the process, the UI thread by a first task, runs start on a thread of its
/// own and runs the message loop of the main thread until start returned: the start thread ends the loop with a last task.
pub fn run(start: fn() -> Result<(), String>) -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // The first task of the main thread starts the task window of the UI thread there, as the host queues tasks during its setup.
    platform.enqueue_ui(Box::new(|| {}))?;
    let ended = Arc::new(AtomicBool::new(false));
    let thread_ended = Arc::clone(&ended);
    let thread = std::thread::spawn(move || {
        // A panic of start becomes an error, so the thread ends the loop in every case.
        let result = std::panic::catch_unwind(start)
            .unwrap_or_else(|_| Err("the start of the host ended with a panic".to_string()));
        let ending = soksak_host::platform::current().and_then(|platform| {
            platform.enqueue_ui(Box::new(move || {
                thread_ended.store(true, Ordering::Release)
            }))
        });
        result.and(ending)
    });
    let mut message = MSG::default();
    while !ended.load(Ordering::Acquire) {
        // SAFETY: message is a valid MSG for the call; GetMessageW answers -1 at an error, 0 at WM_QUIT and a positive value
        // otherwise.
        let answer = unsafe { GetMessageW(&mut message, None, 0, 0) }.0;
        if answer == -1 {
            return Err(format!(
                "the message loop of the main thread: {}",
                windows::core::Error::from_thread()
            ));
        }
        if answer == 0 {
            return Err("the message loop of the main thread received WM_QUIT".to_string());
        }
        // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
        // SAFETY: message is the message that GetMessageW gave.
        let _translated = unsafe { TranslateMessage(&message) };
        // SAFETY: message is the message that GetMessageW gave.
        unsafe { DispatchMessageW(&message) };
    }
    thread
        .join()
        .map_err(|_| "the thread of the start of the host ended with a panic".to_string())?
}
