//! The observer of the layout transactions of the native library (host_api_layout.h, docs/spec/native-surfaces.md#layout-transaction).
//! The library reports the start and the end of the transaction of a window through the host callbacks native_layout_started
//! and native_layout_ended on the thread that runs the default GLib main context.

use std::sync::OnceLock;

use super::super::Handle;

unsafe extern "C" {
    fn nativeLayoutObserve();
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
