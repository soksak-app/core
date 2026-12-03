//! Window settings through the window functions of the native library (host_api_window.h, host_api_webview.h). A window is the
//! address of its `GtkWindow`, which the framework adapter gives as the native window.

use std::ffi::{CStr, c_char, c_void};

use crate::framework::Window;

use super::super::Handle;

unsafe extern "C" {
    fn nativeWindowSetMainWebview(window: usize) -> *mut c_char;
    fn main_sp_window_main_webview(window: usize) -> *mut c_void;
    fn main_sp_window_show(window: usize);
    fn main_sp_window_place_new(window: usize, error: *mut *mut c_char) -> bool;
    fn main_sp_window_reveal_after_load(window: usize, error: *mut *mut c_char) -> bool;
    fn main_windowResizeInstant();
    fn free(pointer: *mut c_void);
}

/// Returns the GtkWindow address of the window.
pub fn handle(window: &Window) -> Result<Handle, String> {
    window
        .native_window()
        .map(|h| h as Handle)
        .map_err(|e| e.to_string())
}

/// Takes the text of the library, which the caller frees with free. A failure without a text is a defect of the library, which
/// the returned text names.
fn owned_text(text: *mut c_char) -> String {
    if text.is_null() {
        return "the native library reported a failure without its error text".into();
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc.
    let message = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { free(text.cast()) };
    message
}

/// Registers the main web view of window. The library finds the web view of the window itself, so the registration is checked
/// against the web view that the host named.
pub fn set_main_webview(window: Handle, main: Handle) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    let failure = unsafe { nativeWindowSetMainWebview(window) };
    if !failure.is_null() {
        return Err(format!(
            "the main web view was not registered: {}",
            owned_text(failure)
        ));
    }
    // SAFETY: window is the address of a GtkWindow.
    let registered = unsafe { main_sp_window_main_webview(window) } as Handle;
    if registered != main {
        return Err(format!(
            "the main web view was not registered: the library registered the web view {registered:#x} of the window, not {main:#x}"
        ));
    }
    Ok(())
}

pub fn show_window(window: Handle) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    unsafe { main_sp_window_show(window) };
    Ok(())
}

pub fn place_new_window(window: Handle) -> Result<(), String> {
    let mut error = std::ptr::null_mut();
    // SAFETY: window is the address of a GtkWindow, and error receives a text of the library on a failure.
    if unsafe { main_sp_window_place_new(window, &mut error) } {
        return Ok(());
    }
    Err(owned_text(error))
}

pub fn reveal_after_load(window: Handle) -> Result<(), String> {
    let mut error = std::ptr::null_mut();
    // SAFETY: window is the address of a GtkWindow, and error receives a text of the library on a failure.
    if unsafe { main_sp_window_reveal_after_load(window, &mut error) } {
        return Ok(());
    }
    Err(owned_text(error))
}

/// Makes the resize of a window take effect without an animation of the window frame.
pub fn instant_resize() -> Result<(), String> {
    // SAFETY: the function takes no arguments.
    unsafe { main_windowResizeInstant() };
    Ok(())
}
