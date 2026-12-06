//! Tests of the Linux implementation of the GPUI framework adapter that need no X server.

use std::ffi::{CString, c_char};

use super::native_error;

unsafe extern "C" {
    fn strdup(text: *const c_char) -> *mut c_char;
}

// The error of a function of the native library is its text after the prefix, and a call that wrote none names that.
// contract: gpuikit.linux.native-error-names-the-text
#[test]
fn the_error_of_the_native_library_is_its_text_after_the_prefix() {
    let text = CString::new("the X window is gone").expect("the text holds no NUL");
    // SAFETY: strdup copies the NUL-terminated text into memory of malloc, which native_error frees.
    let error = unsafe { strdup(text.as_ptr()) };
    assert_eq!(
        native_error("composition window", error),
        "composition window: the X window is gone"
    );
    assert_eq!(
        native_error("composition window", std::ptr::null_mut()),
        "composition window: the native library gave no error text"
    );
}

