//! The selection and the check of the X11 display of the start of the host (docs/spec/hosts.md#x11-display): the functions
//! `sp_x11_display_select` and `sp_x11_display_check` of the native library (x11_display.h).

use std::ffi::{CStr, c_char, c_void};

unsafe extern "C" {
    fn sp_x11_display_select();
    fn main_sp_x11_display_check() -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Allows only the X11 backend of GDK. Call it before the framework initializes GTK, which opens the display with the allowed
/// backends. The function stores the allowed backends before any thread uses GDK, so it needs no main-thread function and does
/// not start the library.
pub fn select_display_backend() {
    // SAFETY: the function takes no arguments and only stores the allowed backends of GDK.
    unsafe { sp_x11_display_select() };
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
