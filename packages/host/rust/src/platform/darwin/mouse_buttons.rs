//! The mouse button watch calls of packages/native.

use std::ffi::c_void;
use std::sync::{Arc, Mutex, PoisonError};

type Changed = extern "C" fn(context: *mut c_void, mask: u64);

unsafe extern "C" {
    fn sp_mouse_buttons_watch(changed: Changed, context: *mut c_void) -> bool;
}

/// A function that receives the mouse button mask.
type Receiver = Arc<dyn Fn(u64) + Send + Sync>;

/// The function that receives the mouse button mask. The watch is one per process, so only one is kept, and a watch that the
/// library refuses keeps none, as the Go host keeps none.
static RECEIVER: Mutex<Option<Receiver>> = Mutex::new(None);

/// The receiver in force; the lock is not held while it runs, because the library calls changed during the start of the watch.
fn receiver() -> Option<Receiver> {
    RECEIVER
        .lock()
        // default: a lock that a panicking thread poisoned still holds the receiver, which one assignment replaces whole.
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

extern "C" fn changed(_context: *mut c_void, mask: u64) {
    if let Some(receive) = receiver() {
        receive(mask);
    }
}

/// Installs the watch with sp_mouse_buttons_watch of packages/native. Call it on the main thread.
pub fn watch(receive: Box<dyn Fn(u64) + Send + Sync>) -> Result<(), String> {
    {
        // default: a lock that a panicking thread poisoned still holds the receiver, which one assignment replaces whole.
        let mut held = RECEIVER.lock().unwrap_or_else(PoisonError::into_inner);
        if held.is_some() {
            return Err("the mouse buttons are already watched".to_string());
        }
        *held = Some(Arc::from(receive));
    }
    // SAFETY: changed lives for the process and the library ignores the null context.
    if unsafe { sp_mouse_buttons_watch(changed, std::ptr::null_mut()) } {
        Ok(())
    } else {
        // default: a lock that a panicking thread poisoned still holds the receiver, which one assignment replaces whole.
        *RECEIVER.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Err("AppKit did not install the mouse button event monitors (sp_mouse_buttons_watch must run once on the main thread)".into())
    }
}
