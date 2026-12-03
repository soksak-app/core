//! The identity of a web view in the input chain of a window, the appearance and the file drop of the main web view and the
//! keyboard of the workbench (host_api_webview.h).

use std::ffi::{CStr, c_char, c_void};

use crate::framework::PlatformWebview;

use super::super::Handle;

unsafe extern "C" {
    fn windowFileDrop(main: *mut c_void, context: usize) -> bool;
    fn main_sp_window_focus_workbench(window: usize);
    fn main_sp_window_keys_decided(window: usize);
    fn main_sp_window_keys_page_ended(window: usize);
    fn main_sp_window_modal_hold(window: usize);
    fn main_sp_window_modal_hold_end(window: usize);
    fn sp_window_keyboard_after_modal(window: *mut c_void, closing: *mut c_void) -> bool;
    fn sp_window_focus_webview(view: *mut c_void, error: *mut *mut c_char) -> bool;
    fn main_sp_window_main_webview(window: usize) -> *mut c_void;
    fn nativeWindowConfigureMain(window: usize, dark: bool) -> bool;
}

/// Returns the address of the `WebKitWebView` widget of the web view, the widget to which GTK gives the input of the web view.
/// It is compared with the widget addresses of the input chain to identify the web view.
pub fn id(webview: &PlatformWebview) -> Handle {
    webview.inner() as Handle
}

/// Applies the light or the dark appearance to the main web view through the configuration of its window
/// (nativeWindowConfigureMain). GTK 3 has one theme for the windows of a process, the `GtkSettings` of the screen, from which
/// WebKitGTK derives `prefers-color-scheme` of its pages, so the appearance applies to every window of the process
/// (docs/spec/hosts.md#linux-state).
pub fn set_main_appearance(view: &PlatformWebview, dark: bool) -> Result<(), String> {
    let window = view.ns_window() as usize;
    // SAFETY: window is the address of the GtkWindow of the web view.
    let main = unsafe { main_sp_window_main_webview(window) };
    if main != view.inner() {
        return Err("the web view is not the registered main web view of its window".into());
    }
    // SAFETY: window is the address of the GtkWindow of the web view.
    if !unsafe { nativeWindowConfigureMain(window, dark) } {
        return Err("the window has no registered main web view".into());
    }
    Ok(())
}

/// The function that receives the files dropped on the main web view. It stays alive while the library uses it, and the library
/// returns it through the host callback file_drop_released.
struct FileDropReceiver(Box<dyn Fn(String)>);

/// Gives the JSON of the files dropped on the main web view to receive; the library delivers them through the host callback
/// file_dropped and releases receive through file_drop_released.
pub fn file_drop(main: Handle, receive: Box<dyn Fn(String)>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(FileDropReceiver(receive)));
    // SAFETY: main is the address of the main web view, and the library holds the context until it releases it.
    if unsafe { windowFileDrop(main as *mut c_void, receiver as usize) } {
        Ok(())
    } else {
        // SAFETY: the library refused the context, so it holds no reference to it.
        drop(unsafe { Box::from_raw(receiver) });
        Err("the main web view has no window for file drops".into())
    }
}

/// The callback file_dropped: gives the JSON of the dropped files to the receiver of the context.
pub extern "C" fn dropped(context: usize, json: *mut c_char) {
    // SAFETY: the context is a receiver of file_drop that the library has not released.
    let receiver = unsafe { &*(context as *const FileDropReceiver) };
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    let json = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    (receiver.0)(json);
}

/// The callback file_drop_released: releases the receiver of the context.
pub extern "C" fn released(context: usize) {
    // SAFETY: the library releases each context of file_drop once.
    drop(unsafe { Box::from_raw(context as *mut FileDropReceiver) });
}

/// Gives the keyboard of window to the workbench, or records the move while a modal holds the keyboard.
pub fn focus_workbench(window: Handle) {
    // SAFETY: window is the GtkWindow of the framework, which the library checks before it uses it.
    unsafe { main_sp_window_focus_workbench(window) }
}

/// Gives the keys of window that waited for the decision of its workbench.
pub fn keys_decided(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_keys_decided(window) }
}

/// Gives the keys of window that waited for the decision of its workbench, which ended with its page.
pub fn keys_page_ended(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_keys_page_ended(window) }
}

/// Returns the keyboard of window to the last move after its modal closed. The host calls it on the main thread, as the macOS
/// module calls the function of the same name, so it calls the library function itself and not a main_ entry point.
pub fn keyboard_after_modal(window: Handle) {
    // The answer false tells that another modal holds the keyboard, which then keeps it; that is the state the call asks about,
    // not a failure. The modal left the window before this call, so no closing modal is named.
    // SAFETY: as in focus_workbench; the library checks the window on the main thread.
    unsafe { sp_window_keyboard_after_modal(window as *mut c_void, std::ptr::null_mut()) };
}

/// Gives the keyboard of the window of the web view to the web view, as the host does for a modal web view that takes it. Call it
/// on the main thread, as the macOS module calls the function of the same name, so it calls the library function itself.
pub fn focus(webview: &PlatformWebview) -> Result<(), String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    if unsafe { sp_window_focus_webview(webview.inner(), &mut error) } {
        return Ok(());
    }
    if error.is_null() {
        return Err("sp_window_focus_webview refused the web view without its reason".into());
    }
    // SAFETY: the library returns a NUL-terminated text that malloc allocated, which the caller frees.
    let text = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: error came from malloc in the library and is freed once.
    unsafe { libc::free(error.cast()) };
    Err(text)
}

/// Lets the keys of window wait for its modal.
pub fn modal_hold(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_modal_hold(window) }
}

/// Ends the wait of the keys of window for its modal.
pub fn modal_hold_end(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_modal_hold_end(window) }
}
