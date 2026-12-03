//! The GLib main context of GTK inside the event loop of GPUI. wry and WebKitGTK attach their sources to the default main
//! context and run their callbacks there, and GPUI runs its own calloop loop on the main thread, so the main thread
//! acquires the default context for the life of the process and runs its iterations step by step
//! (docs/spec/hosts.md#linux-state).
//!
//! GPUI keeps its calloop loop handle private (`loop_handle` of the X11 client of gpui-pre-linux 0.3.15 is `pub(crate)`, and
//! `LinuxPlatform::run` takes the loop out of the platform), so no GLib file descriptor can be a calloop source. A watch
//! thread therefore waits in `g_poll` on the file descriptors and the timeout that `g_main_context_query` gave, and the main
//! thread runs `g_main_context_check` and `g_main_context_dispatch` in a foreground task of GPUI when the wait ends. The watch
//! thread waits on the file descriptors of the sources; it neither repeats a wait on a timer nor reads a source itself.
//!
//! GLib wakes the context only when a thread that does not own it attaches a source. A source that the main thread attaches
//! outside a dispatch, in a task of the host or at the start, wakes nobody, so `wake` signals the context after such work and
//! the next iteration queries the sources again.

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit as gpui;
use gtk::glib::ffi;

/// The file descriptors of one iteration and the priority that `g_main_context_prepare` gave.
struct Iteration {
    fds: Vec<ffi::GPollFD>,
    priority: i32,
}

// GPollFD holds a file descriptor and two masks, which any thread may read.
unsafe impl Send for Iteration {}

/// Acquires the default main context on the calling thread, which is the main thread of GPUI, and runs its iterations in
/// the event loop of GPUI until the application ends.
pub(super) fn start(cx: &mut gpui::App) -> Result<(), String> {
    let context = unsafe { ffi::g_main_context_default() };
    if unsafe { ffi::g_main_context_acquire(context) } == ffi::GFALSE {
        return Err("the GLib main context is owned by another thread".to_string());
    }
    let (wait, waits) = std::sync::mpsc::channel::<(Iteration, i32)>();
    let (ready, mut readies) = mpsc::unbounded::<Iteration>();
    std::thread::Builder::new()
        .name("glib-watch".to_string())
        .spawn(move || {
            // The thread ends when the main thread drops its sender, at the end of the application.
            while let Ok((mut iteration, timeout)) = waits.recv() {
                let count = iteration.fds.len() as u32;
                let answer = unsafe { ffi::g_poll(iteration.fds.as_mut_ptr(), count, timeout) };
                if answer < 0 {
                    let error = std::io::Error::last_os_error();
                    if error.kind() != std::io::ErrorKind::Interrupted {
                        soksak_host::application_log::log_error(
                            "glib main context",
                            format!("poll: {error}"),
                        );
                        return;
                    }
                }
                if ready.unbounded_send(iteration).is_err() {
                    return;
                }
            }
        })
        .map_err(|error| format!("the GLib watch thread did not start: {error}"))?;
    wait.send(query(context))
        .map_err(|_| "the GLib watch thread ended at its start".to_string())?;
    cx.spawn(async move |_cx| {
        while let Some(mut iteration) = readies.next().await {
            unsafe {
                let count = iteration.fds.len() as i32;
                if ffi::g_main_context_check(
                    context,
                    iteration.priority,
                    iteration.fds.as_mut_ptr(),
                    count,
                ) != ffi::GFALSE
                {
                    ffi::g_main_context_dispatch(context);
                }
            }
            if wait.send(query(context)).is_err() {
                soksak_host::application_log::log_error(
                    "glib main context",
                    "the watch thread ended; GTK runs no further callbacks",
                );
                return;
            }
        }
    })
    .detach();
    Ok(())
}

/// Prepares the next iteration of the context, which the main thread owns, and returns its file descriptors with the
/// timeout of its wait in milliseconds (-1 waits without a limit).
fn query(context: *mut ffi::GMainContext) -> (Iteration, i32) {
    let mut priority = 0;
    let mut timeout = -1;
    let mut fds: Vec<ffi::GPollFD> = Vec::new();
    unsafe {
        ffi::g_main_context_prepare(context, &mut priority);
        loop {
            let capacity = fds.len() as i32;
            let needed = ffi::g_main_context_query(
                context,
                priority,
                &mut timeout,
                fds.as_mut_ptr(),
                capacity,
            );
            if needed <= capacity {
                fds.truncate(needed as usize);
                break;
            }
            fds.resize(
                needed as usize,
                ffi::GPollFD {
                    fd: -1,
                    events: 0,
                    revents: 0,
                },
            );
        }
    }
    (Iteration { fds, priority }, timeout)
}

/// Wakes the wait of the context, so the next iteration queries the sources that the main thread attached outside a dispatch.
pub(super) fn wake() {
    unsafe { ffi::g_main_context_wakeup(ffi::g_main_context_default()) };
}
