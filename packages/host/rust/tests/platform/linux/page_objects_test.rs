//! The count of the objects of a page of the Linux module (src/platform/linux/page_objects.rs) against a real WebKitWebView in a GTK
//! window on the X server; the library answers through the diagnostic callback page_objects_counted.

use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void};
use std::sync::mpsc;

use super::gtk_window::{TestWindow, wait_until};
use super::webview_test::wait_for_child_processes;

#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_web_context_new() -> *mut c_void;
    fn webkit_web_view_new_with_context(context: *mut c_void) -> *mut c_void;
    fn webkit_web_view_load_html(view: *mut c_void, content: *const c_char, base: *const c_char);
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut c_void) -> *mut c_void;
    fn gtk_container_add(container: *mut c_void, widget: *mut c_void);
    fn gtk_widget_show(widget: *mut c_void);
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(object: *mut c_void);
    fn g_signal_connect_data(
        instance: *mut c_void,
        signal: *const c_char,
        handler: *const c_void,
        data: *mut c_void,
        destroy: *const c_void,
        flags: c_int,
    ) -> std::ffi::c_ulong;
}

/// WEBKIT_LOAD_FINISHED of WebKitLoadEvent.
const WEBKIT_LOAD_FINISHED: c_int = 3;

extern "C" fn load_changed(_view: *mut c_void, event: c_int, finished: *mut c_void) {
    // SAFETY: finished is the flag of the test, which outlives the web view.
    let finished = unsafe { &*(finished as *const Cell<bool>) };
    if event == WEBKIT_LOAD_FINISHED {
        finished.set(true);
    }
}

// The count of a loaded page holds its elements and its documents, and the count of a widget that is no web view fails with the
// reason of the library.
// contract: platform.linux.page-object-count-goes-through-the-library
pub fn the_objects_of_a_page_are_counted_through_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the window destroyed the web view.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let finished = Cell::new(false);
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the flag outlives the web view.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(window.window as *mut c_void), view);
        gtk_widget_show(view);
        g_signal_connect_data(
            view,
            c"load-changed".as_ptr(),
            load_changed as *const c_void,
            &finished as *const Cell<bool> as *mut c_void,
            std::ptr::null(),
            0,
        );
        webkit_web_view_load_html(
            view,
            c"<!doctype html><body><div></div><div></div></body>".as_ptr(),
            std::ptr::null(),
        );
        view
    };
    wait_until(|| finished.get().then_some(()));
    let (sender, answers) = mpsc::channel();
    // The refusal of the window answers during the call and the page count answers later, so each answer carries its view.
    for handle in [view as usize, window.window] {
        let sender = sender.clone();
        platform.count_page_objects(
            handle,
            false,
            Box::new(move |counts| sender.send((handle, counts)).expect("the test waits")),
        )?;
    }
    let first = wait_until(|| answers.try_recv().ok());
    let second = wait_until(|| answers.try_recv().ok());
    let (page, refused) = if first.0 == view as usize {
        (first.1, second.1)
    } else {
        (second.1, first.1)
    };
    drop(window);
    // SAFETY: the window destroyed the web view, so the context holds no web view of the test.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    let page = page?;
    if (page.elements, page.documents) != (5, 1) {
        return Err(format!(
            "the page of two divs counted {} elements and {} documents",
            page.elements, page.documents
        ));
    }
    match refused {
        Err(reason) if reason.contains("is no web view") => Ok(()),
        other => Err(format!("a window that is no web view answered {other:?}")),
    }
}
