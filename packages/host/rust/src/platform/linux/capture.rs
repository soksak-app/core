//! The window capture calls of packages/native (host_api_capture.h, capture.h). A still, and the open, the start and the stop of
//! a recording, wait for steps on the main thread or for the stills of the recording, so the library runs each on a thread of its
//! own and answers the context of the call with one capture_answered callback (callback_handlers.rs); the caller waits for that
//! answer on its own thread. The calls of the recording go through the functions of a `Recording` value, and `RECORDING` holds
//! the functions of the library, so the unit tests build a recording whose functions answer as the library answers. The layout
//! trace and the settle state of the layout transactions (surface_layout_linux.h) are read through their host API functions.

use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_void};
use std::sync::{Mutex, PoisonError, mpsc};

use crate::platform::LayoutRecord;

/// The answer of a capture call: 1 or 0 with the error of an open, a start or a still, or the number of written frames with the
/// error of the recording after a stop.
struct Answer {
    result: c_long,
    failure: Option<String>,
}

/// The context of a capture call: the sender of its answer.
type Answered = mpsc::SyncSender<Answer>;

unsafe extern "C" {
    fn scheduleCaptureStill(window_number: c_long, path: *const c_char, token: u64, context: usize);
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
    fn main_sp_capture_hold_new_window(error: *mut *mut c_char) -> bool;
    fn scheduleCaptureWaitNewWindow(token: u64, context: usize);
    fn releaseCaptureNewWindow();
    fn endCaptureWait(token: u64, reason: *const c_char);
    fn beginCaptureWait(token: u64);
    fn finishCaptureWait(token: u64);
    fn free(pointer: *mut c_void);
    fn sp_capture_missed() -> c_int;
    fn sp_capture_late() -> c_int;
    fn sp_capture_longest_gap() -> f64;
    fn sp_capture_clock() -> f64;
    fn listDeliveredNotifications();
    fn main_surfaceLayoutTraceStart();
    fn main_surfaceLayoutTraceStop(out: *mut f64, capacity: usize) -> usize;
    fn main_surfaceLayoutSettleState() -> *mut c_char;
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
/// waiting for itself, and a path that contains a NUL character is refused. `Recording::end_wait` of token ends its wait for the frame of a
/// window that it redirected for the first time.
pub fn still(window_number: isize, path: &str, token: u64) -> Result<(), String> {
    if super::native::is_main_thread() {
        return Err(
            "still capture failed: a still is taken off the main thread, because it waits for steps on the main thread".into(),
        );
    }
    let target = CString::new(path)
        .map_err(|_| "still capture failed: the path holds a NUL character".to_owned())?;
    let (sender, answer) = mpsc::sync_channel::<Answer>(1);
    let context = Box::into_raw(Box::new(sender)) as usize;
    // SAFETY: the library copies the path before the call returns and answers the context once through capture_answered.
    unsafe { scheduleCaptureStill(window_number as c_long, target.as_ptr(), token, context) };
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

/// The functions of the library that the recording calls (host_api_capture.h, capture.h).
pub struct Recording {
    schedule_open: unsafe extern "C" fn(c_long, bool, usize),
    schedule_start: unsafe extern "C" fn(*const c_char, f64, f64, c_int, u64, usize),
    schedule_stop: unsafe extern "C" fn(f64, u64, usize),
    hold_new_window: unsafe extern "C" fn(*mut *mut c_char) -> bool,
    schedule_wait_new_window: unsafe extern "C" fn(u64, usize),
    release_new_window: unsafe extern "C" fn(),
    end_wait: unsafe extern "C" fn(u64, *const c_char),
    begin_wait: unsafe extern "C" fn(u64),
    finish_wait: unsafe extern "C" fn(u64),
    free: unsafe extern "C" fn(*mut c_void),
    missed: unsafe extern "C" fn() -> c_int,
    late: unsafe extern "C" fn() -> c_int,
    longest_gap: unsafe extern "C" fn() -> f64,
    clock: unsafe extern "C" fn() -> f64,
}

/// The recording through the functions of the library.
pub static RECORDING: Recording = Recording {
    schedule_open: scheduleCaptureOpen,
    schedule_start: scheduleCaptureStart,
    schedule_stop: scheduleCaptureStop,
    hold_new_window: main_sp_capture_hold_new_window,
    schedule_wait_new_window: scheduleCaptureWaitNewWindow,
    release_new_window: releaseCaptureNewWindow,
    end_wait: endCaptureWait,
    begin_wait: beginCaptureWait,
    finish_wait: finishCaptureWait,
    free,
    missed: sp_capture_missed,
    late: sp_capture_late,
    longest_gap: sp_capture_longest_gap,
    clock: sp_capture_clock,
};

impl Recording {
    /// Prepares the window with the window number as a capture target. With display, it captures the windows of this application
    /// on the monitor that holds the window.
    pub fn open(&self, window_number: isize, display: bool) -> Result<(), String> {
        let operation = "capture open failed";
        // SAFETY: the library answers the context once through capture_answered.
        let answer = call(operation, |context| unsafe {
            (self.schedule_open)(window_number as c_long, display, context)
        })?;
        answer_result(operation, answer)
    }

    /// Starts the recording of the prepared window in directory and returns once still 0 is written. A directory that holds a NUL
    /// character is refused.
    pub fn start(
        &self,
        directory: &str,
        gap: f64,
        seconds: f64,
        frames: i32,
        token: u64,
    ) -> Result<(), String> {
        let operation = "capture start failed";
        let where_to = CString::new(directory)
            .map_err(|_| format!("{operation}: the directory holds a NUL character"))?;
        // SAFETY: the library copies the directory before the call returns and answers the context once through
        // capture_answered.
        let answer = call(operation, |context| unsafe {
            (self.schedule_start)(where_to.as_ptr(), gap, seconds, frames, token, context)
        })?;
        answer_result(operation, answer)
    }

    /// Stops the recording and returns the number of written frames. With after above 0 (ms), it continues until a still
    /// requested at or after after has completed; with 0 it requests no later still. The error of the recording fails the stop,
    /// which has ended the recording all the same.
    pub fn stop(&self, after: f64, token: u64) -> Result<i32, String> {
        let operation = "capture stop failed";
        // SAFETY: the library answers the context once through capture_answered.
        let answer = call(operation, |context| unsafe {
            (self.schedule_stop)(after, token, context)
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

    /// Holds the next show of a window that is not mapped, for the recording of a new window from its first still. Call it on the
    /// main thread.
    pub fn hold_new_window(&self) -> Result<(), String> {
        let operation = "capture hold of a new window failed";
        let mut error: *mut c_char = std::ptr::null_mut();
        // SAFETY: error receives a text of the library on a failure.
        let held = unsafe { (self.hold_new_window)(&mut error) };
        if error.is_null() {
            return if held {
                Ok(())
            } else {
                Err(format!("{operation}: native failure has no reason"))
            };
        }
        // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
        let reason = unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned();
        unsafe { (self.free)(error.cast()) };
        Err(format!("{operation}: {reason}"))
    }

    /// Waits until a show was held and returns the X window number of the held window. The library waits on a thread of its own,
    /// so the call runs off the main thread, which shows the window. The end of the wait of token (end_wait) ends the hold and
    /// fails the wait with `no new window was shown before <reason>`.
    pub fn wait_new_window(&self, token: u64) -> Result<isize, String> {
        let operation = "capture wait for a new window failed";
        // SAFETY: the library answers the context once through capture_answered.
        let answer = call(operation, |context| unsafe {
            (self.schedule_wait_new_window)(token, context)
        })?;
        match (answer.result, answer.failure) {
            (_, Some(failure)) => Err(failure),
            (number, None) if number > 0 => Ok(number as isize),
            (number, None) => Err(format!(
                "{operation}: native failure has no reason (result {number})"
            )),
        }
    }

    /// Ends the hold of a new window at once, from any thread: a held window goes on screen.
    pub fn release_new_window(&self) {
        // SAFETY: the library ends the hold on the main thread.
        unsafe { (self.release_new_window)() }
    }

    /// Ends the wait of the capture call of token with reason. A reason that holds a NUL character ends it without its text.
    pub fn end_wait(&self, token: u64, reason: &str) {
        // default: a reason that holds a NUL character ends the wait without its text, as the native end names "its wait ended".
        let text = CString::new(reason).ok();
        // SAFETY: the library copies the reason before the call returns.
        unsafe {
            (self.end_wait)(
                token,
                text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr()),
            )
        };
    }

    /// Makes token take an end before its capture call starts.
    pub fn begin_wait(&self, token: u64) {
        // SAFETY: the library guards its tokens with its own lock.
        unsafe { (self.begin_wait)(token) }
    }

    /// Ends token once its capture call returned, so the library keeps no token of a returned call.
    pub fn finish_wait(&self, token: u64) {
        // SAFETY: the library guards its tokens with its own lock.
        unsafe { (self.finish_wait)(token) }
    }

    /// The number of planned stills of the recording stopped last without a written frame.
    pub fn missed(&self) -> i32 {
        // SAFETY: the library reads its counts under its own lock.
        unsafe { (self.missed)() }
    }

    /// The number of stills of the recording stopped last requested more than one gap after their planned time.
    pub fn late(&self) -> i32 {
        // SAFETY: the library reads its counts under its own lock.
        unsafe { (self.late)() }
    }

    /// The longest interval (ms) between the request times of two consecutive written frames of the recording stopped last.
    pub fn longest_gap(&self) -> f64 {
        // SAFETY: the library reads its counts under its own lock.
        unsafe { (self.longest_gap)() }
    }

    /// The current time (ms) on the clock of the request and completion times of the stills, CLOCK_MONOTONIC.
    pub fn clock(&self) -> f64 {
        // SAFETY: the clock reads no state of the library.
        unsafe { (self.clock)() }
    }
}

/// The done of each list of the delivered notifications that the library has not answered, in the order of the calls: the library
/// answers the calls of listDeliveredNotifications in their order and without a context.
static DELIVERED_WAITS: Mutex<VecDeque<DeliveredWait>> = Mutex::new(VecDeque::new());

/// The done of one list of the delivered notifications, which receives the JSON list.
type DeliveredWait = Box<dyn FnOnce(String) + Send>;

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

/// The settle state of the layout transactions as JSON (main_surfaceLayoutSettleState of host_api_capture.h).
pub fn settle_state() -> String {
    // SAFETY: the library returns a NUL-terminated text that the caller frees.
    let state = unsafe { main_surfaceLayoutSettleState() };
    let text = unsafe { CStr::from_ptr(state) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the text came from malloc of the library and is freed once.
    unsafe { free(state.cast()) };
    text
}

/// Starts to record the times of the layout transactions.
pub fn layout_trace_start() {
    // SAFETY: the library starts the record on its main thread.
    unsafe { main_surfaceLayoutTraceStart() }
}

/// The number of values in the native record of one transaction (SURFACE_LAYOUT_TRACE_STAGES of native): ticket, begun,
/// presented, committed, requested, commit path code, open at commit, flushed, displayed and refreshed.
const SURFACE_LAYOUT_TRACE_STAGES: usize = 10;
/// The commit path codes of the native record (SURFACE_LAYOUT_COMMIT_* of native).
const SURFACE_LAYOUT_COMMIT_PRESENT: f64 = 1.0;
const SURFACE_LAYOUT_COMMIT_START: f64 = 2.0;
const SURFACE_LAYOUT_COMMIT_VIEW_JOIN: f64 = 3.0;
const SURFACE_LAYOUT_COMMIT_VIEW_ABANDON: f64 = 4.0;
const SURFACE_LAYOUT_COMMIT_CANCEL: f64 = 5.0;
const SURFACE_LAYOUT_COMMIT_INPUT: f64 = 6.0;

/// The name of a commit path code of the native record. None for a code that the native code does not declare.
fn commit_path_name(code: f64) -> Option<&'static str> {
    [
        (SURFACE_LAYOUT_COMMIT_PRESENT, "present"),
        (SURFACE_LAYOUT_COMMIT_START, "start"),
        (SURFACE_LAYOUT_COMMIT_VIEW_JOIN, "view-join"),
        (SURFACE_LAYOUT_COMMIT_VIEW_ABANDON, "view-abandon"),
        (SURFACE_LAYOUT_COMMIT_CANCEL, "cancel"),
        (SURFACE_LAYOUT_COMMIT_INPUT, "input"),
    ]
    .into_iter()
    .find(|(declared, _)| *declared == code)
    .map(|(_, name)| name)
}

/// Reads count native layout records. A commit path code that the native code does not declare is an error.
fn layout_records(values: &[f64], count: usize) -> Result<Vec<LayoutRecord>, String> {
    values
        .as_chunks::<SURFACE_LAYOUT_TRACE_STAGES>()
        .0
        .iter()
        .take(count)
        .map(|value| {
            let commit_path = if value[5].is_nan() {
                None
            } else {
                let name = commit_path_name(value[5]).ok_or_else(|| {
                    format!(
                        "layout transaction {} has the unknown commit path {}",
                        value[0] as u64, value[5]
                    )
                })?;
                Some(name)
            };
            Ok(LayoutRecord {
                ticket: value[0] as u64,
                begun: value[1],
                presented: value[2],
                committed: value[3],
                requested: value[4],
                commit_path,
                open_at_commit: value[6],
                flushed: value[7],
                displayed: value[8],
                refreshed: value[9],
            })
        })
        .collect()
}

/// Stops the record and returns the record of each transaction.
pub fn layout_trace_stop() -> Result<Vec<LayoutRecord>, String> {
    const CAPACITY: usize = 4096;
    let mut values = vec![0.0; CAPACITY * SURFACE_LAYOUT_TRACE_STAGES];
    // SAFETY: values holds CAPACITY records, and the library writes at most CAPACITY of them.
    let count = unsafe { main_surfaceLayoutTraceStop(values.as_mut_ptr(), CAPACITY) };
    if count > CAPACITY {
        return Err(format!(
            "layout trace capacity exceeded: {count} records, capacity {CAPACITY}"
        ));
    }
    layout_records(&values, count)
}

#[cfg(test)]
#[path = "capture_layout_test.rs"]
mod layout_test;

#[cfg(test)]
#[path = "capture_test.rs"]
mod tests;
