// The recording of the Linux module calls the functions of host_api_capture.h and answers through the diagnostic callbacks of the
// library; the tests build a recording whose functions answer as the library answers, so they check the refusals, the error texts
// and the freed errors that a real window does not produce. The tests of tests/platform/linux/capture_test.rs record a real GTK
// window, list the delivered notifications and hold a new window through the library. The copy of a directory belongs to the
// CString of the call, so no copy goes through the free function of the library.

use super::*;

use std::cell::{Cell, RefCell};

thread_local! {
    // The calls that the library received on the thread of the test.
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    // The number of texts of the library that the module freed on the thread of the test.
    static FREED: Cell<usize> = const { Cell::new(0) };
    // The number of holds of a new window on the thread of the test.
    static HOLDS: Cell<usize> = const { Cell::new(0) };
}

fn record(call: String) {
    CALLS.with(|calls| calls.borrow_mut().push(call));
}

fn calls() -> Vec<String> {
    CALLS.with(|calls| calls.take())
}

/// Answers context through capture_answered on another thread, as the library answers from the thread of the call.
fn answer_later(context: usize, result: c_long, failure: Option<&str>) {
    let failure = failure.map(|text| CString::new(text).unwrap());
    std::thread::spawn(move || {
        let reason = failure
            .as_ref()
            .map_or(std::ptr::null_mut(), |text| text.as_ptr().cast_mut());
        answered(context, result, reason);
    });
}

/// The text of a pointer that the module passed to the library.
fn text_of(text: *const c_char) -> String {
    // SAFETY: the module passes a NUL-terminated text that it keeps valid during the call.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

extern "C" fn schedule_open(window_number: c_long, display: bool, context: usize) {
    record(format!("open {window_number} {display}"));
    if display {
        answer_later(
            context,
            0,
            Some("the window 41 is not a window of this application"),
        );
    } else {
        answer_later(context, 1, None);
    }
}

extern "C" fn schedule_start(
    directory: *const c_char,
    gap: f64,
    seconds: f64,
    frames: c_int,
    token: u64,
    context: usize,
) {
    record(format!(
        "start {} {gap} {seconds} {frames} {token}",
        text_of(directory)
    ));
    answer_later(context, 1, None);
}

extern "C" fn schedule_stop(after: f64, token: u64, context: usize) {
    record(format!("stop {after} {token}"));
    if after == 0.0 {
        answer_later(context, 9, None);
    } else {
        answer_later(
            context,
            3,
            Some("still 4 failed: the X server gave no image"),
        );
    }
}

/// Holds the first new window and refuses the second with an error that the module frees through free.
extern "C" fn hold_new_window(error: *mut *mut c_char) -> bool {
    let holds = HOLDS.with(|holds| {
        holds.set(holds.get() + 1);
        holds.get()
    });
    if holds == 2 {
        let text = CString::new("a new window is already held for a recording").unwrap();
        // SAFETY: the module passes the address of its error pointer.
        unsafe { *error = text.into_raw() };
        return false;
    }
    true
}

extern "C" fn schedule_wait_new_window(token: u64, context: usize) {
    record(format!("wait {token}"));
    if token == 1 {
        answer_later(context, 4194311, None);
    } else {
        answer_later(
            context,
            -1,
            Some("no new window was shown before the window closed"),
        );
    }
}

extern "C" fn release_new_window() {
    record("release".to_owned());
}

extern "C" fn end_wait(token: u64, reason: *const c_char) {
    if reason.is_null() {
        record(format!("end {token} without a reason"));
    } else {
        record(format!("end {token} {}", text_of(reason)));
    }
}

extern "C" fn begin_wait(token: u64) {
    record(format!("begin {token}"));
}

extern "C" fn finish_wait(token: u64) {
    record(format!("finish {token}"));
}

/// Counts the freed texts and releases them as the CString that hold_new_window made.
extern "C" fn free_text(text: *mut c_void) {
    FREED.with(|freed| freed.set(freed.get() + 1));
    // SAFETY: the only text that the module frees in these tests is the error of hold_new_window, made with CString::into_raw.
    drop(unsafe { CString::from_raw(text.cast()) });
}

extern "C" fn missed() -> c_int {
    2
}

extern "C" fn late() -> c_int {
    5
}

extern "C" fn longest_gap() -> f64 {
    41.5
}

extern "C" fn clock() -> f64 {
    1234.25
}

/// A recording whose functions answer as the library answers.
const LIBRARY: Recording = Recording {
    schedule_open,
    schedule_start,
    schedule_stop,
    hold_new_window,
    schedule_wait_new_window,
    release_new_window,
    end_wait,
    begin_wait,
    finish_wait,
    free: free_text,
    missed,
    late,
    longest_gap,
    clock,
};

// contract: recording.linux.library-answers-the-recording, recording.capture.refuses-a-nul-before-the-library
#[test]
fn a_recording_is_opened_started_and_stopped_through_the_answers_of_the_library() {
    let recording = LIBRARY;
    assert_eq!(recording.open(41, false), Ok(()));
    assert_eq!(
        recording.open(41, true),
        Err("capture open failed: the window 41 is not a window of this application".to_owned())
    );
    assert_eq!(recording.start("/recording", 20.0, 0.0, 10, 7), Ok(()));
    assert_eq!(
        recording.start("/rec\0ording", 20.0, 0.0, 10, 8),
        Err("capture start failed: the directory holds a NUL character".to_owned())
    );
    assert_eq!(recording.stop(0.0, 9), Ok(9));
    assert_eq!(
        recording.stop(120.0, 10),
        Err("capture stop failed: still 4 failed: the X server gave no image".to_owned())
    );
    assert_eq!(
        calls(),
        [
            "open 41 false",
            "open 41 true",
            "start /recording 20 0 10 7",
            "stop 0 9",
            "stop 120 10"
        ]
    );
    assert_eq!(
        FREED.with(Cell::get),
        0,
        "the recording freed a text that the library did not allocate"
    );
}

// contract: recording.linux.library-holds-and-releases-a-new-window
#[test]
fn a_new_window_is_held_reported_and_released_through_the_library() {
    let recording = LIBRARY;
    assert_eq!(recording.hold_new_window(), Ok(()));
    assert_eq!(
        recording.hold_new_window(),
        Err(
            "capture hold of a new window failed: a new window is already held for a recording"
                .to_owned()
        )
    );
    assert_eq!(
        FREED.with(Cell::get),
        1,
        "the refused hold freed the error of the library a wrong number of times"
    );
    assert_eq!(recording.wait_new_window(1), Ok(4194311));
    assert_eq!(
        recording.wait_new_window(2),
        Err("no new window was shown before the window closed".to_owned())
    );
    recording.release_new_window();
    recording.begin_wait(3);
    recording.end_wait(3, "the window closed");
    recording.end_wait(4, "the page\0ended");
    recording.finish_wait(3);
    assert_eq!(
        calls(),
        [
            "wait 1",
            "wait 2",
            "release",
            "begin 3",
            "end 3 the window closed",
            "end 4 without a reason",
            "finish 3"
        ]
    );
}

// contract: recording.linux.counts-and-clock-are-the-values-of-the-library
#[test]
fn the_counts_and_the_clock_of_the_recording_are_the_values_of_the_library() {
    let recording = LIBRARY;
    assert_eq!(
        (
            recording.missed(),
            recording.late(),
            recording.longest_gap(),
            recording.clock()
        ),
        (2, 5, 41.5, 1234.25)
    );
}
