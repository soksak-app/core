//! The message wait of the Windows tests: a thread that waits for a change which comes as a message of the thread or as the signal
//! of a handle runs the messages of the thread meanwhile, and waits with no bound of its own, because each change that a test
//! waits for is an event; the runner of the tests ends a test that waits beyond its limit (docs/spec/logging.md#timers). The
//! host tests of src and the tests of the frameworks share this wait, which reads and changes only the state of Win32.

use windows::Win32::Foundation::{HANDLE, WAIT_EVENT, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    TranslateMessage,
};

/// Waits until one of handles is signaled or a message comes to the calling thread, and dispatches every message that the thread
/// holds. It answers the event of the wait; a failed wait fails the test with the error of the system.
pub fn wait_and_dispatch(handles: &[HANDLE]) -> WAIT_EVENT {
    let handles = (!handles.is_empty()).then_some(handles);
    // SAFETY: the handles stay open during the wait, which returns at a signaled handle or at the next message of the thread.
    let event = unsafe { MsgWaitForMultipleObjects(handles, false, INFINITE, QS_ALLINPUT) };
    assert_ne!(
        event,
        WAIT_FAILED,
        "the wait for a message of the test thread failed: {}",
        windows::core::Error::from_thread()
    );
    let mut message = MSG::default();
    // SAFETY: message receives each message of the thread, which the loop dispatches to its window.
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
        let _translated = unsafe { TranslateMessage(&message) };
        // default: the answer of DispatchMessageW is the answer of the window procedure, which the test does not read.
        // SAFETY: the message came from PeekMessageW of this thread.
        unsafe { DispatchMessageW(&message) };
    }
    event
}

/// Runs the messages of the calling thread until ended holds. ended is read before each wait, and each message of the thread ends
/// a wait, so a change that a message delivers is read at once.
pub fn run_messages_until(mut ended: impl FnMut() -> bool) {
    while !ended() {
        wait_and_dispatch(&[]);
    }
}

/// Runs the messages of the calling thread until handle is signaled, such as the handle of a process at its end.
pub fn run_messages_until_signaled(handle: HANDLE) {
    while wait_and_dispatch(&[handle]) != WAIT_OBJECT_0 {}
}
