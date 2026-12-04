//! The windows of the macOS platform tests: a window of the native host test library with the title bar of a framework window. A
//! test runs on the main thread of its process, as the framework adapter runs the host.

use std::ffi::{CStr, c_char, c_void};

use soksak_host::platform::Handle;

unsafe extern "C" {
    fn sp_host_test_window_create_titled(
        width: f64,
        height: f64,
        window: *mut *mut c_void,
    ) -> *const c_char;
    fn sp_host_test_window_close(window: *mut c_void) -> *const c_char;
}

fn native_error(text: *const c_char) -> Result<(), String> {
    if text.is_null() {
        Ok(())
    } else {
        // SAFETY: the host test library returns a static message.
        Err(unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned())
    }
}

/// A window with the title bar of a framework window, which closes when the value is dropped.
pub struct TitledWindow(pub *mut c_void);

impl TitledWindow {
    pub fn new() -> Result<TitledWindow, String> {
        let mut window: *mut c_void = std::ptr::null_mut();
        // SAFETY: the test runs on the main thread, and window receives the created window.
        native_error(unsafe { sp_host_test_window_create_titled(400.0, 300.0, &mut window) })?;
        Ok(TitledWindow(window))
    }

    pub fn handle(&self) -> Handle {
        self.0 as Handle
    }
}

impl Drop for TitledWindow {
    fn drop(&mut self) {
        // SAFETY: the window is open and closed once.
        if let Err(error) = native_error(unsafe { sp_host_test_window_close(self.0) }) {
            eprintln!("close the window: {error}");
        }
    }
}
