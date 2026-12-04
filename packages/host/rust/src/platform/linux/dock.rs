//! The system preferred language (host_api_dock.h), the application menu, the main window and the Dock menu. The application menu
//! is the GtkMenuBar of a window, and the main window is the active window or the frontmost window of the application
//! (window_facts.h); the library reads both on the main thread. Linux has no Dock, so the host installs no Dock menu and its new
//! window item is reached through the application menu; the reads of the Dock items return "not implemented on linux"
//! (unsupported).

use std::ffi::{CStr, CString, c_char, c_void};

use serde_json::Value;

use super::super::Handle;

unsafe extern "C" {
    fn main_sp_preferred_language() -> *mut c_char;
    fn main_sp_menu_items() -> *mut c_char;
    fn main_sp_menu_select(
        window: usize,
        menu: *const c_char,
        title: *const c_char,
    ) -> *const c_char;
    fn main_sp_app_main_window() -> usize;
    fn sp_facts_free(text: *mut c_char);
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

/// The application menu of the main window in the host.menu format.
pub fn menu() -> Result<Value, String> {
    // SAFETY: the function takes no arguments.
    let text = unsafe { main_sp_menu_items() };
    if text.is_null() {
        return Err("application menu: the native library read no menu".into());
    }
    // SAFETY: the library answers a NUL-terminated JSON text.
    let parsed = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
        .map_err(|e| format!("application menu: {e}"));
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { sp_facts_free(text) };
    parsed
}

/// Performs the item with the title title in the submenu with the title menu of the menu bar of window. The library answers a
/// failure in a static text, which is not freed.
pub fn menu_select(window: Handle, menu: &str, title: &str) -> Result<(), String> {
    let menu_text = CString::new(menu).map_err(|e| format!("menu title: {e}"))?;
    let title_text = CString::new(title).map_err(|e| format!("menu item title: {e}"))?;
    // SAFETY: both texts are NUL-terminated and live through the call, and the library checks that window is a GtkWindow.
    let failure = unsafe { main_sp_menu_select(window, menu_text.as_ptr(), title_text.as_ptr()) };
    if failure.is_null() {
        return Ok(());
    }
    // SAFETY: the library answers a static NUL-terminated text.
    let reason = unsafe { CStr::from_ptr(failure) }.to_string_lossy();
    Err(format!(
        "window {window} application menu {menu:?} item {title:?}: {reason}"
    ))
}

/// The main window of the application, or 0 when the application shows no window.
pub fn main_window() -> Handle {
    // SAFETY: the function takes no arguments.
    unsafe { main_sp_app_main_window() }
}
