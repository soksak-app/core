//! The GLib main context of GTK inside the event loop of GPUI. GTK and WebKitGTK attach their sources to the default main
//! context and run their callbacks there, and GPUI runs its own calloop loop on the main thread and gives no GLib integration,
//! so the shared native library runs the iterations step by step (`main_context.h`, docs/spec/hosts.md#linux-state): its watch
//! thread waits on the sources and calls `ready`, which hands the event to a foreground task of GPUI, and the task runs the
//! dispatch of the library on the main thread.

use std::ffi::{c_char, c_void};

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit as gpui;

use super::foreign_top::owned_text;

type Ready = extern "C" fn(context: *mut c_void);

unsafe extern "C" {
    fn main_sp_main_context_start(
        ready: Ready,
        context: *mut c_void,
        error: *mut *mut c_char,
    ) -> bool;
    fn main_sp_main_context_dispatch(error: *mut *mut c_char) -> bool;
    fn main_sp_main_context_wake();
}

/// The call of the library after each wait of its watch thread, in a task of the worker on that thread; context is the sender
/// that `start` leaked for the life of the process.
extern "C" fn ready(context: *mut c_void) {
    // SAFETY: context is the sender that `start` leaked, which lives as long as the process.
    let ready = unsafe { &*context.cast::<mpsc::UnboundedSender<()>>() };
    if ready.unbounded_send(()).is_err() {
        soksak_host::application_log::log_error(
            "glib main context",
            "the task of GPUI that dispatches the main context ended; GTK runs no further callbacks",
        );
    }
}

/// The result of a call of the library that returned done and set error.
fn answered(what: &str, done: bool, error: *mut c_char) -> Result<(), String> {
    match (done, error.is_null()) {
        (true, true) => Ok(()),
        (_, false) => Err(format!("{what}: {}", owned_text(error))),
        (false, true) => Err(format!("{what}: the native library gave no error text")),
    }
}

/// Has the library acquire the default main context on the calling thread, which is the main thread of GPUI, and runs its
/// iterations in the event loop of GPUI until the application ends.
pub(super) fn start(cx: &mut gpui::App) -> Result<(), String> {
    let (sender, mut readies) = mpsc::unbounded::<()>();
    // The library may call ready with this context until a later start replaces it, so the sender lives as long as the process.
    let context = Box::into_raw(Box::new(sender)).cast::<c_void>();
    let mut error = std::ptr::null_mut();
    // SAFETY: ready and context live as long as the process, and the library writes the error.
    let done = unsafe { main_sp_main_context_start(ready, context, &mut error) };
    answered("glib main context", done, error)?;
    cx.spawn(async move |_cx| {
        while readies.next().await.is_some() {
            let mut error = std::ptr::null_mut();
            // SAFETY: the library writes the error.
            let done = unsafe { main_sp_main_context_dispatch(&mut error) };
            if let Err(error) = answered("dispatch", done, error) {
                soksak_host::application_log::log_error("glib main context", error);
                return;
            }
        }
    })
    .detach();
    Ok(())
}

/// Wakes the wait of the context, so the next iteration queries the sources that the main thread attached outside a dispatch.
pub(super) fn wake() {
    // SAFETY: the function takes no arguments.
    unsafe { main_sp_main_context_wake() };
}

#[cfg(test)]
#[path = "../../../tests/platform/linux/main_context_test.rs"]
mod main_context_test;
