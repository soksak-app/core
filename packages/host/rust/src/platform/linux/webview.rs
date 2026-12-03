//! The identity of a web view in the input chain of a window and the file drop of the main web view (host_api_webview.h).

use std::ffi::{CStr, c_char, c_void};

use crate::framework::PlatformWebview;

use super::super::Handle;

unsafe extern "C" {
    fn windowFileDrop(main: *mut c_void, context: usize) -> bool;
}

/// Returns the address of the `WebKitWebView` widget of the web view, the widget to which GTK gives the input of the web view.
/// It is compared with the widget addresses of the input chain to identify the web view.
pub fn id(webview: &PlatformWebview) -> Handle {
    webview.inner() as Handle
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
