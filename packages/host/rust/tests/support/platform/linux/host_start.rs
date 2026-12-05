//! The start of a host on Linux: GTK on the main thread of the process, which runs the default GLib main context, and the start on
//! another thread, as the framework adapter runs them. The native library runs each call that concerns GTK on the thread of the
//! default main context (main_thread_linux.h), so a start that no main context serves waits without an end.

use std::ffi::{c_char, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: *mut c_int, argv: *mut *mut *mut c_char) -> c_int;
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_set_allowed_backends(backends: *const c_char);
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_main_context_iteration(context: *mut c_void, may_block: c_int) -> c_int;
    fn g_main_context_wakeup(context: *mut c_void);
}

/// The sources of the activity observers that the native library of Linux registers at the start of a host
/// (packages/native/src/platform/linux/activity_observers.c): the focus, the unmap and the state of the windows, the focus of the
/// foreign top-level windows, the screen and the keymap.
pub const ACTIVITY_SOURCES: &[&str] = &[
    "activity.window_focus",
    "activity.window_unmap",
    "activity.top_focus",
    "activity.window_state",
    "activity.screen",
    "activity.input_source",
];

/// Initializes GTK on the X11 backend of GDK on the calling thread, which is the main thread of the process, runs start on a thread
/// of its own and runs the default GLib main context on the main thread until start returned. The display is the X server of
/// DISPLAY, which the display run of the tests gives the test.
pub fn run(start: fn() -> Result<(), String>) -> Result<(), String> {
    // SAFETY: the backend name is a static NUL-terminated text.
    unsafe { gdk_set_allowed_backends(c"x11".as_ptr()) };
    // SAFETY: GTK takes no arguments.
    if unsafe { gtk_init_check(std::ptr::null_mut(), std::ptr::null_mut()) } == 0 {
        return Err("GTK did not open the X11 display of DISPLAY".into());
    }
    let ended = Arc::new(AtomicBool::new(false));
    let thread_ended = Arc::clone(&ended);
    let thread = std::thread::spawn(move || {
        // A panic of start becomes an error, so the thread sets the flag in every case and the main thread ends its loop.
        let result = std::panic::catch_unwind(start)
            .unwrap_or_else(|_| Err("the start of the host ended with a panic".to_string()));
        thread_ended.store(true, Ordering::Release);
        // SAFETY: the default main context exists for the life of the process.
        unsafe { g_main_context_wakeup(std::ptr::null_mut()) };
        result
    });
    while !ended.load(Ordering::Acquire) {
        // SAFETY: the calling thread is the main thread, which runs the default main context.
        unsafe { g_main_context_iteration(std::ptr::null_mut(), 1) };
    }
    thread
        .join()
        .map_err(|_| "the thread of the start of the host ended with a panic".to_string())?
}
