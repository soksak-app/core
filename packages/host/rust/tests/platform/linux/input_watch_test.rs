//! The watch of the left button over the surface hosts of the Linux module (src/platform/linux/input.rs) against a real
//! WebKitWebView in a GTK window on the X server. XTEST stands for the person: it makes the press in the X server that a person's
//! mouse makes, and the library itself uses no XTEST. The library answers through the callbacks surface_pressed and surface_point
//! on the main thread.

use std::cell::Cell;
use std::ffi::{c_char, c_int, c_ulong, c_void};
use std::sync::mpsc;

use super::gtk_window::{TestWindow, wait_until};
use super::webview_test::wait_for_child_processes;

#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_web_context_new() -> *mut c_void;
    fn webkit_web_view_new_with_context(context: *mut c_void) -> *mut c_void;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut c_void) -> *mut c_void;
    fn gtk_container_add(container: *mut c_void, widget: *mut c_void);
    fn gtk_drawing_area_new() -> *mut c_void;
    fn gtk_fixed_put(fixed: *mut c_void, widget: *mut c_void, x: c_int, y: c_int);
    fn gtk_widget_add_events(widget: *mut c_void, events: c_int);
    fn gtk_widget_get_window(widget: *mut c_void) -> *mut c_void;
    fn gtk_widget_set_size_request(widget: *mut c_void, width: c_int, height: c_int);
    fn gtk_widget_show(widget: *mut c_void);
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_display_get_default() -> *mut c_void;
    fn gdk_window_get_origin(window: *mut c_void, x: *mut c_int, y: *mut c_int) -> c_int;
    fn gdk_x11_display_get_xdisplay(display: *mut c_void) -> *mut c_void;
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XSync(display: *mut c_void, discard: c_int) -> c_int;
}

#[link(name = "Xtst")]
unsafe extern "C" {
    fn XTestFakeMotionEvent(
        display: *mut c_void,
        screen: c_int,
        x: c_int,
        y: c_int,
        delay: c_ulong,
    ) -> c_int;
    fn XTestFakeButtonEvent(
        display: *mut c_void,
        button: u32,
        down: c_int,
        delay: c_ulong,
    ) -> c_int;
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
    ) -> c_ulong;
}

extern "C" fn drawn(_widget: *mut c_void, _cairo: *mut c_void, flag: *mut c_void) -> c_int {
    // SAFETY: flag is the flag of the test, which outlives the region.
    unsafe { &*(flag as *const Cell<bool>) }.set(true);
    0
}

/// GDK_BUTTON_PRESS_MASK, GDK_BUTTON_RELEASE_MASK and GDK_BUTTON1_MOTION_MASK of GdkEventMask.
const BUTTON_EVENTS: c_int = (1 << 8) | (1 << 9) | (1 << 5);

#[derive(Debug, PartialEq)]
enum Report {
    Pressed(Vec<usize>),
    Point(u8, f64, f64),
}

// A press over a widget of a surface host reports the host and the steps of its drag in the coordinates of the page of the main
// web view; the end of the watch frees it, a second end is refused, and a widget that is no window takes no watch.
// contract: platform.linux.surface-input-watch-takes-the-press-and-the-drag
pub fn a_press_over_a_surface_host_reaches_the_watch() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys the web view with
    // itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_widget_set_size_request(view, 320, 200);
        gtk_container_add(gtk_bin_get_child(window.window as *mut c_void), view);
        gtk_widget_show(view);
        view
    };
    let painted = Cell::new(false);
    let watched = (|| -> Result<(usize, Vec<Report>), String> {
        platform.set_main_webview(window.window, view as usize)?;
        let surface = platform.create_surface(window.window)?;
        platform.place_surface(surface, 100.0, 60.0, 120.0, 80.0)?;
        platform.set_surface_hidden_handle(surface, false)?;
        // SAFETY: the surface host is a GtkFixed that takes the region; the region selects the left button as a widget that takes
        // presses does, and the flag outlives the region, which the window destroys.
        unsafe {
            let region = gtk_drawing_area_new();
            gtk_widget_add_events(region, BUTTON_EVENTS);
            gtk_widget_set_size_request(region, 60, 80);
            g_signal_connect_data(
                region,
                c"draw".as_ptr(),
                drawn as *const c_void,
                &painted as *const Cell<bool> as *mut c_void,
                std::ptr::null(),
                0,
            );
            gtk_fixed_put(surface as *mut c_void, region, 0, 0);
            gtk_widget_show(region);
        }
        // The region draws once the X server shows its window.
        wait_until(|| painted.get().then_some(()));
        let (sender, reports) = mpsc::channel();
        let pointing = sender.clone();
        let monitor = platform.watch_input(
            window.window,
            Box::new(move |chain| {
                sender.send(Report::Pressed(chain)).expect("the test waits");
                true
            }),
            Box::new(move |phase, x, y| {
                pointing
                    .send(Report::Point(phase, x, y))
                    .expect("the test waits")
            }),
        )?;
        let (mut left, mut top) = (0, 0);
        // SAFETY: the web view is realized in the shown window; the display is the display of GDK, whose requests reach the X
        // server in order, so the server mapped the region before it takes the press.
        unsafe {
            gdk_window_get_origin(gtk_widget_get_window(view), &mut left, &mut top);
            let display = gdk_x11_display_get_xdisplay(gdk_display_get_default());
            XTestFakeMotionEvent(display, -1, left + 130, top + 90, 0);
            XTestFakeButtonEvent(display, 1, 1, 0);
            XTestFakeButtonEvent(display, 1, 0, 0);
            XTestFakeMotionEvent(display, -1, 1000, 700, 0);
            XSync(display, 0);
        }
        let mut heard = Vec::new();
        while heard.len() < 3 {
            heard.push(wait_until(|| reports.try_recv().ok()));
        }
        platform.unwatch_input(monitor)?;
        if platform.unwatch_input(monitor).is_ok() {
            return Err("a second end of the watch was accepted".into());
        }
        if platform
            .watch_input(view as usize, Box::new(|_| true), Box::new(|_, _, _| {}))
            .is_ok()
        {
            return Err("a web view took a watch as a window".into());
        }
        Ok((surface, heard))
    })();
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    let (surface, heard) = watched?;
    let expected = [
        Report::Pressed(vec![surface]),
        Report::Point(0, 130.0, 90.0),
        Report::Point(2, 130.0, 90.0),
    ];
    if heard != expected {
        return Err(format!("the watch heard {heard:?}, want {expected:?}"));
    }
    Ok(())
}
