//! The window capture calls of packages/native (host_api_capture.h, capture.h). A still, and the open, the start and the stop of
//! a recording, wait for steps on the main thread or for the stills of the recording, so the library runs each on a thread of its
//! own and answers the context of the call with one capture_answered callback (callback_handlers.rs); the caller waits for that
//! answer on its own thread.

use std::ffi::{CStr, CString, c_char, c_int, c_long};
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError, mpsc};

/// The answer of a capture call: 1 or 0 with the error of an open, a start or a still, or the number of written frames with the
/// error of the recording after a stop.
struct Answer {
    result: c_long,
    failure: Option<String>,
}

/// The context of a capture call: the sender of its answer.
type Answered = mpsc::SyncSender<Answer>;

unsafe extern "C" {
    fn scheduleCaptureStill(window_number: c_long, path: *const c_char, context: usize);
    fn scheduleCaptureOpen(window_number: c_long, display: bool, context: usize);
    fn scheduleCaptureStart(
        directory: *const c_char,
        gap: f64,
        seconds: f64,
        frames: c_int,
        token: u64,
        context: usize,
    );
    fn scheduleCaptureStop(after: f64, token: u64, context: usize);
    fn endCaptureWait(token: u64, reason: *const c_char);
    fn sp_capture_missed() -> c_int;
    fn sp_capture_late() -> c_int;
    fn sp_capture_longest_gap() -> f64;
    fn sp_capture_clock() -> f64;
    fn listDeliveredNotifications();
}

/// The callback capture_answered: sends the answer of the still to the caller that waits for it. The library frees failure after
/// the callback returns, so the text is copied.
pub extern "C" fn answered(context: usize, result: c_long, failure: *mut c_char) {
    // SAFETY: context is the sender that a call passed with Box::into_raw, and the library answers each call once.
    let sender = unsafe { Box::from_raw(context as *mut Answered) };
    let failure = (!failure.is_null()).then(|| {
        // SAFETY: failure is a NUL-terminated text that the library keeps valid until the callback returns.
        unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned()
    });
    if sender.send(Answer { result, failure }).is_err() {
        eprintln!(
            "capture: the caller stopped waiting before the answer of its call (result {result})"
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

/// Runs one capture call of the library on its own thread through schedule, which receives the context of the call, and returns
/// its answer. The call waits for steps on the main thread, so a call on the main thread returns an error instead of waiting for
/// itself.
fn call(operation: &str, schedule: impl FnOnce(usize)) -> Result<Answer, String> {
    if super::native::is_main_thread() {
        return Err(format!(
            "{operation}: the call waits for steps on the main thread, so it runs off the main thread"
        ));
    }
    let (sender, answer) = mpsc::sync_channel::<Answer>(1);
    let context = Box::into_raw(Box::new(sender)) as usize;
    schedule(context);
    answer
        .recv()
        .map_err(|_| format!("{operation}: the native library dropped the call without its answer"))
}

/// The answer of an open or a start: Ok for 1 without an error, the error of the library otherwise.
fn answer_result(operation: &str, answer: Answer) -> Result<(), String> {
    match (answer.result, answer.failure) {
        (_, Some(failure)) => Err(format!("{operation}: {failure}")),
        (1, None) => Ok(()),
        (result, None) => Err(format!(
            "{operation}: native failure has no reason (result {result})"
        )),
    }
}

/// Prepares the window with the window number as a capture target. With display, it captures the windows of this application on
/// the monitor that holds the window.
pub fn open(window_number: isize, display: bool) -> Result<(), String> {
    let operation = "capture open failed";
    // SAFETY: the library answers the context once through capture_answered.
    let answer = call(operation, |context| unsafe {
        scheduleCaptureOpen(window_number as c_long, display, context)
    })?;
    answer_result(operation, answer)
}

/// Starts the recording of the prepared window in directory and returns once still 0 is written. A directory that contains a NUL
/// character is refused.
pub fn start(
    directory: &str,
    gap: f64,
    seconds: f64,
    frames: i32,
    token: u64,
) -> Result<(), String> {
    let operation = "capture start failed";
    let where_to =
        CString::new(directory).map_err(|_| format!("{operation}: directory contains NUL"))?;
    // SAFETY: the library copies the directory before the call returns and answers the context once through capture_answered.
    let answer = call(operation, |context| unsafe {
        scheduleCaptureStart(where_to.as_ptr(), gap, seconds, frames, token, context)
    })?;
    answer_result(operation, answer)
}

/// Stops the recording and returns the number of written frames. With after above 0 (ms), it continues until a still requested
/// at or after after has completed; with 0 it requests no later still. The error of the recording fails the stop, which has
/// ended the recording all the same.
pub fn stop(after: f64, token: u64) -> Result<i32, String> {
    let operation = "capture stop failed";
    // SAFETY: the library answers the context once through capture_answered.
    let answer = call(operation, |context| unsafe {
        scheduleCaptureStop(after, token, context)
    })?;
    match answer.failure {
        Some(failure) => Err(format!("{operation}: {failure}")),
        None => i32::try_from(answer.result).map_err(|_| {
            format!(
                "{operation}: the native library answered {} frames",
                answer.result
            )
        }),
    }
}

/// Ends the wait of the capture call of token with reason. A reason that holds a NUL character ends it without its text.
pub fn end_wait(token: u64, reason: &str) {
    // default: a reason that holds a NUL character ends the wait without its text, as the native end names "its wait ended".
    let text = CString::new(reason).ok();
    // SAFETY: the library copies the reason before the call returns.
    unsafe {
        endCaptureWait(
            token,
            text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr()),
        )
    };
}

/// The number of planned stills of the recording stopped last without a written frame.
pub fn missed() -> i32 {
    // SAFETY: the library reads its counts under its own lock.
    unsafe { sp_capture_missed() }
}

/// The number of stills of the recording stopped last requested more than one gap after their planned time.
pub fn late() -> i32 {
    // SAFETY: the library reads its counts under its own lock.
    unsafe { sp_capture_late() }
}

/// The longest interval (ms) between the request times of two consecutive written frames of the recording stopped last.
pub fn longest_gap() -> f64 {
    // SAFETY: the library reads its counts under its own lock.
    unsafe { sp_capture_longest_gap() }
}

/// The current time (ms) on the clock of the request and completion times of the stills, CLOCK_MONOTONIC.
pub fn clock() -> f64 {
    // SAFETY: the clock reads no state of the library.
    unsafe { sp_capture_clock() }
}

/// The done of each list of the delivered notifications that the library has not answered, in the order of the calls: the library
/// answers the calls of listDeliveredNotifications in their order and without a context.
static DELIVERED_WAITS: Mutex<VecDeque<Box<dyn FnOnce(String) + Send>>> =
    Mutex::new(VecDeque::new());

/// The callback delivered_notifications: gives the list to the earliest caller that waits.
pub extern "C" fn delivered(_context: usize, json: *mut c_char) {
    // SAFETY: the library passes a NUL-terminated text that it holds during the call.
    let list = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    let done = DELIVERED_WAITS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waits, which the answer takes from; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .pop_front();
    match done {
        Some(done) => done(list),
        None => {
            eprintln!(
                "native callback delivered_notifications arrived, but no list of the delivered notifications waits: {list}"
            );
            std::process::abort()
        }
    }
}

/// Gives done the notifications that the host posted and the notification server has not closed, as [{identifier, title, body}]
/// JSON. Call it on the main thread; done runs on the main thread.
pub fn delivered_notifications(done: Box<dyn FnOnce(String) + Send>) {
    DELIVERED_WAITS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waits, which the call extends; the panic hook records
        // the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .push_back(done);
    // SAFETY: the function takes no arguments and answers through the callback delivered_notifications.
    unsafe { listDeliveredNotifications() }
}
