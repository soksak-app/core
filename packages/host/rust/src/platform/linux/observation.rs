//! The observations of the first responder, the cursor and the sheets of a window (host_api_window.h). The library calls the
//! host callback of an observation (native_responder_changed, native_cursor_changed, native_sheet_changed) with the context
//! that the observation took; the context is the function of the observation, which the host frees after the end of the
//! observation, because the library delivers no release of it.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, PoisonError};

use super::super::Handle;

unsafe extern "C" {
    fn nativeWindowObserveResponder(window: usize, callback: usize) -> *mut c_void;
    fn nativeWindowObserveCursor(window: usize, callback: usize) -> *mut c_void;
    fn nativeWindowObserveSheet(window: usize, callback: usize) -> *mut c_void;
    fn main_sp_window_end_responder_observation(observation: *mut c_void);
    fn main_sp_input_virtual_end_cursor_observation(observation: *mut c_void);
    fn main_sp_window_end_sheet_observation(observation: *mut c_void);
}

/// The function of an observation, which each change calls.
struct Changed(Box<dyn Fn()>);

/// The context of each observation that has not ended, by the observation.
static CONTEXTS: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);

/// The kinds of observation.
#[derive(Clone, Copy)]
pub enum Kind {
    Responder,
    Cursor,
    Sheet,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Responder => "first responder",
            Kind::Cursor => "cursor",
            Kind::Sheet => "sheet",
        }
    }
}

/// Starts an observation of window and returns it; changed runs on the main thread after each change.
pub fn observe(kind: Kind, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
    let context = Box::into_raw(Box::new(Changed(changed))) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library keeps the context until the observation ends.
    let observation = unsafe {
        match kind {
            Kind::Responder => nativeWindowObserveResponder(window, context),
            Kind::Cursor => nativeWindowObserveCursor(window, context),
            Kind::Sheet => nativeWindowObserveSheet(window, context),
        }
    };
    if observation.is_null() {
        // SAFETY: the library refused the observation, so it holds no reference to the context.
        drop(unsafe { Box::from_raw(context as *mut Changed) });
        return Err(format!(
            "the {} of the window cannot be observed",
            kind.name()
        ));
    }
    CONTEXTS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the contexts, which this call extends; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(observation as usize, context);
    Ok(observation as Handle)
}

/// Ends an observation that observe returned and frees its function.
pub fn end(kind: Kind, observation: Handle) {
    // SAFETY: observation is an observation of the kind that has not ended.
    unsafe {
        match kind {
            Kind::Responder => main_sp_window_end_responder_observation(observation as *mut c_void),
            Kind::Cursor => {
                main_sp_input_virtual_end_cursor_observation(observation as *mut c_void)
            }
            Kind::Sheet => main_sp_window_end_sheet_observation(observation as *mut c_void),
        }
    }
    let context = CONTEXTS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the contexts, from which this call removes one; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .and_then(|contexts| contexts.remove(&observation));
    match context {
        // SAFETY: the observation ended, so the library no longer calls with the context.
        Some(context) => drop(unsafe { Box::from_raw(context as *mut Changed) }),
        None => eprintln!(
            "the end of the {} observation {observation:#x} found no function of it",
            kind.name()
        ),
    }
}

/// The callbacks native_responder_changed, native_cursor_changed and native_sheet_changed: call the function of the context.
pub extern "C" fn changed(context: usize) {
    // SAFETY: the context is the function of an observation that has not ended.
    let changed = unsafe { &*(context as *const Changed) };
    (changed.0)();
}
