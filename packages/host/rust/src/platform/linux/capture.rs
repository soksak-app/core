//! The window capture calls of packages/native (host_api_capture.h). A still waits for steps on the main thread, so the library
//! takes it on a thread of its own and answers the context of the call with one capture_answered callback
//! (callback_handlers.rs); the caller waits for that answer on its own thread.

use std::ffi::{CStr, CString, c_char, c_long};
use std::sync::mpsc;

/// The answer of a still: 1 when the image was written, 0 with the error of the still.
struct Answer {
    result: c_long,
    failure: Option<String>,
}

/// The context of a still: the sender of its answer.
type Answered = mpsc::SyncSender<Answer>;

unsafe extern "C" {
    fn scheduleCaptureStill(window_number: c_long, path: *const c_char, context: usize);
}

/// The callback capture_answered: sends the answer of the still to the caller that waits for it. The library frees failure after
/// the callback returns, so the text is copied.
pub extern "C" fn answered(context: usize, result: c_long, failure: *mut c_char) {
    // SAFETY: context is the sender that still passed with Box::into_raw, and the library answers each still once.
    let sender = unsafe { Box::from_raw(context as *mut Answered) };
    let failure = (!failure.is_null()).then(|| {
        // SAFETY: failure is a NUL-terminated text that the library keeps valid until the callback returns.
        unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned()
    });
    if sender.send(Answer { result, failure }).is_err() {
        eprintln!(
            "still capture: the caller stopped waiting before the answer of its still (result {result})"
        );
    }
}

/// Takes one still image of the window with the window number and its transient windows without giving it focus and writes it
/// as PNG to path. The still waits for steps on the main thread, so a call on the main thread returns an error instead of
/// waiting for itself, and a path that contains a NUL character is refused.
pub fn still(window_number: isize, path: &str) -> Result<(), String> {
    if super::native::is_main_thread() {
        return Err(
            "still capture failed: a still is taken off the main thread, because it waits for steps on the main thread".into(),
        );
    }
    let target =
        CString::new(path).map_err(|_| "still capture failed: path contains NUL".to_owned())?;
    let (sender, answer) = mpsc::sync_channel::<Answer>(1);
    let context = Box::into_raw(Box::new(sender)) as usize;
    // SAFETY: the library copies the path before the call returns and answers the context once through capture_answered.
    unsafe { scheduleCaptureStill(window_number as c_long, target.as_ptr(), context) };
    let answer = answer.recv().map_err(|_| {
        "still capture failed: the native library dropped the still without its answer".to_owned()
    })?;
    match (answer.result, answer.failure) {
        (_, Some(failure)) => Err(format!("still capture failed: {failure}")),
        (1, None) => Ok(()),
        (result, None) => Err(format!(
            "still capture failed: native failure has no reason (result {result})"
        )),
    }
}
