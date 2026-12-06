//! Tests of the native window of a view of the GPUI platform, which the target tests/platform/darwin/darwin_window_test.rs
//! runs on the main thread of its process.

use std::ffi::{CStr, c_char, c_void};

use soksak_host_gpuikit::platform::darwin::window_pointer_for_test;

// The views of the native host test library (packages/native/tests/platform/darwin/support/host_test_api.h): each returns NULL,
// or the reason of its refusal as a constant text.
unsafe extern "C" {
    fn sp_host_test_view_create(view: *mut *mut c_void) -> *const c_char;
    fn sp_host_test_view_release(view: *mut c_void) -> *const c_char;
}

/// The answer of a call of the host test library.
fn answered(what: &str, reason: *const c_char) -> Result<(), String> {
    if reason.is_null() {
        return Ok(());
    }
    // SAFETY: the library gives a constant NUL-terminated text.
    let reason = unsafe { CStr::from_ptr(reason) }.to_string_lossy();
    Err(format!("{what}: {reason}"))
}

// contract: gpuikit.platform.view-outside-a-window-has-no-window
pub fn a_view_outside_a_window_has_no_native_window() -> Result<(), String> {
    // A view that no window holds: its native window is an error, which the callers propagate.
    let mut view = std::ptr::null_mut();
    answered("view", unsafe { sp_host_test_view_create(&mut view) })?;
    let pointer = window_pointer_for_test(view);
    answered("view release", unsafe { sp_host_test_view_release(view) })?;
    match pointer {
        Err(_) => Ok(()),
        Ok(pointer) => Err(format!(
            "a view outside a window has the window pointer {pointer:?}"
        )),
    }
}
