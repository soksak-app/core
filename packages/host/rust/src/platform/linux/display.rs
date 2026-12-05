//! The X11 display check of the start of the host (docs/spec/hosts.md#x11-display), the function `sp_x11_display_check` of the
//! native library (x11_display.h).

use std::ffi::{CStr, c_char, c_void};

unsafe extern "C" {
    fn main_sp_x11_display_check() -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Checks that the default display that the framework opened is an X11 display; otherwise it returns the error of the library,
/// which names the display type that it found or states that no display is open. Call it on the main thread after the framework
/// started GTK, before the host opens a window.
pub fn check_display() -> Result<(), String> {
    super::native::start()?;
    // SAFETY: the function takes no arguments and answers NULL or a text that the caller frees.
    let failure = unsafe { main_sp_x11_display_check() };
    if failure.is_null() {
        return Ok(());
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
    let message = unsafe { CStr::from_ptr(failure) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(failure.cast()) };
    Err(message)
}
