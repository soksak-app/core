//! The observer of the layout transactions of the native library (host_api_layout.h, docs/spec/native-surfaces.md#layout-transaction)
//! and the start of a page of a window. The library reports the start and the end of the transaction of a window through the host
//! callbacks native_layout_started and native_layout_ended on the thread that runs the default GLib main context.

use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

use super::super::Handle;

unsafe extern "C" {
    fn nativeLayoutObserve();
    fn nativeWindowStartPage(window: usize, ticket: u64, height: f64, callback: usize);
}

/// The function that receives the window of each ended transaction. The library keeps one observer, so only one is kept.
static ENDED: OnceLock<Box<dyn Fn(Handle) + Send + Sync>> = OnceLock::new();

/// Calls ended with the window each time a layout transaction of a window ends. Call it once.
pub fn watch_ends(ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String> {
    ENDED
        .set(ended)
        .map_err(|_| "the ends of the layout transactions are already watched".to_string())?;
    // SAFETY: the function takes no arguments and runs its body on the main thread.
    unsafe { nativeLayoutObserve() };
    Ok(())
}

/// The callback native_layout_started. The platform interface reports only the ends of the transactions, so a start needs no
/// step of the host.
pub extern "C" fn started(_window: usize) {}

/// The callback native_layout_ended: gives the window to the function of watch_ends.
pub extern "C" fn ended(window: usize) {
    match ENDED.get() {
        Some(ended) => ended(window as Handle),
        None => {
            eprintln!(
                "native callback native_layout_ended arrived before the ends of the layout transactions were watched"
            );
            std::process::abort();
        }
    }
}

/// The function that receives the result of a start of a page. The library returns it through the host callback
/// native_start_page_ready, once.
struct StartPage(Box<dyn Fn(Result<(), String>)>);

/// Sets the title bar of the window to height (pt) when a new page starts, which on Linux checks the height and the registration
/// of the main web view, because no title bar lies in the page (packages/native/src/platform/linux/webview.c). The result is
/// passed to ready.
pub fn start_page(
    window: Handle,
    ticket: u64,
    height: f64,
    ready: Box<dyn Fn(Result<(), String>)>,
) {
    let context = Box::into_raw(Box::new(StartPage(ready))) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library returns the context once through native_start_page_ready.
    unsafe { nativeWindowStartPage(window, ticket, height, context) };
}

/// The callback native_start_page_ready: gives the result of a start of a page to its function and releases it.
pub extern "C" fn start_page_ready(context: usize, failure: *mut c_char) {
    // SAFETY: the context is a StartPage of start_page, which the library returns once.
    let start = unsafe { Box::from_raw(context as *mut StartPage) };
    if failure.is_null() {
        (start.0)(Ok(()));
    } else {
        // SAFETY: the library passes a NUL-terminated text that lives during the call.
        (start.0)(Err(unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned()));
    }
}
