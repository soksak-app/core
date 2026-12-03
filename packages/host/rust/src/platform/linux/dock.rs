//! The system preferred language (host_api_dock.h) and the Dock menu. Linux has no Dock, so the host installs no Dock menu and its
//! new window item is reached through the application menu; the reads of the Dock items return "not implemented on linux"
//! (unsupported).

use std::ffi::{CStr, c_char, c_void};

unsafe extern "C" {
    fn main_sp_preferred_language() -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Returns the main tag of the system preferred language. The caller decides whether that tag is a language of the contract
/// table.
pub fn preferred_language() -> Result<String, String> {
    // SAFETY: the function takes no arguments.
    let value = unsafe { main_sp_preferred_language() };
    if value.is_null() {
        return Ok(String::new());
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
    let tag = unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(value.cast()) };
    Ok(tag)
}

/// Installs nothing: Linux has no Dock that holds a menu, so the new window item exists only in the application menu.
pub fn install_menu(_new_window: Box<dyn Fn()>) -> Result<(), String> {
    Ok(())
}
