//! Tests of the answers of the GLib main context of the native library inside the event loop of GPUI.

use std::ffi::{CString, c_char, c_void};

use futures::channel::mpsc;

use super::{answered, ready};

unsafe extern "C" {
    fn strdup(text: *const c_char) -> *mut c_char;
}

/// An error text that the C allocator holds, as the native library gives it.
fn library_text(text: &str) -> *mut c_char {
    let text = CString::new(text).expect("the text holds no NUL");
    // SAFETY: strdup copies the NUL-terminated text into memory of malloc, which answered frees.
    unsafe { strdup(text.as_ptr()) }
}

// A call that is done without an error succeeds, a call with an error text fails with the text, and a call that failed without
// a text names the missing text.
// contract: gpuikit.linux.main-context-answers-the-library
#[test]
fn the_answer_of_a_call_of_the_library_is_its_error_text() {
    assert_eq!(answered("dispatch", true, std::ptr::null_mut()), Ok(()));
    assert_eq!(
        answered("dispatch", false, library_text("no main context")),
        Err("dispatch: no main context".to_string())
    );
    assert_eq!(
        answered("dispatch", false, std::ptr::null_mut()),
        Err("dispatch: the native library gave no error text".to_string())
    );
}

// Each ready call of the watch thread hands one event to the task of GPUI that dispatches the main context.
// contract: gpuikit.linux.main-context-answers-the-library
#[test]
fn each_ready_call_hands_one_event_to_the_dispatch_task() {
    let (sender, mut readies) = mpsc::unbounded::<()>();
    let context = std::ptr::from_ref(&sender).cast_mut().cast::<c_void>();
    ready(context);
    ready(context);
    assert_eq!(readies.try_next().ok(), Some(Some(())));
    assert_eq!(readies.try_next().ok(), Some(Some(())));
    assert!(
        readies.try_next().is_err(),
        "two calls handed more than two events"
    );
}
