//! The action of a person is implemented by sp_input_person in packages/native and called through host_api_input_person.h.

use std::ffi::{CStr, CString, c_char, c_void};

use super::super::Handle;

unsafe extern "C" {
    fn main_sp_input_person(
        window: usize,
        action: *const c_char,
        x: f64,
        y: f64,
        error: *mut *mut c_char,
    ) -> bool;
}

/// Reads the answer of main_sp_input_person: the refusal that the library stored in error, which this frees, or a failure
/// without a reason.
pub fn answer(done: bool, error: *mut c_char) -> Result<(), String> {
    if !error.is_null() {
        // SAFETY: the library stores a NUL-terminated text that the caller frees with free().
        let message = unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: as above.
        unsafe { libc::free(error as *mut c_void) };
        return Err(message);
    }
    if !done {
        return Err("the action of a person failed without a native reason".into());
    }
    Ok(())
}

/// Dispatches in window the event that GDK gives the application for a press, a move or a scroll of a person at x, y in the
/// content (docs/spec/endpoint.md). Call it on the main thread.
pub fn dispatch(window: Handle, action: &str, x: f64, y: f64) -> Result<(), String> {
    let action =
        CString::new(action).map_err(|_| "action must be press, move or scroll".to_string())?;
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the library reads the action during the call and stores a text that answer frees.
    let done = unsafe { main_sp_input_person(window, action.as_ptr(), x, y, &mut error) };
    answer(done, error)
}
