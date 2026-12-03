//! The mouse button watch of the main thread (host_api_mouse_buttons.h).

use std::ffi::c_ulonglong;
use std::sync::OnceLock;

unsafe extern "C" {
    fn watchButtons() -> bool;
}

/// The function that receives the mouse button mask. The watch is one per process, so only one is kept.
static RECEIVER: OnceLock<Box<dyn Fn(u64) + Send + Sync>> = OnceLock::new();

/// Installs the watch with watchButtons of the library, which runs it on the main thread; the library delivers each mask
/// through the host callback mouse_buttons_changed.
pub fn watch(receive: Box<dyn Fn(u64) + Send + Sync>) -> Result<(), String> {
    RECEIVER
        .set(receive)
        .map_err(|_| "the mouse buttons are already watched".to_string())?;
    // SAFETY: watchButtons takes no argument and runs the watch on the main thread of the library.
    if unsafe { watchButtons() } {
        Ok(())
    } else {
        Err("the X server did not select the raw button events of XInput2 for the mouse button watch".into())
    }
}

/// The callback mouse_buttons_changed: gives the mask of the held mouse buttons to the receiver.
pub extern "C" fn changed(_context: usize, mask: c_ulonglong) {
    if let Some(receive) = RECEIVER.get() {
        receive(mask);
    }
}
