//! The keyboard of a web view of the Linux module (src/platform/linux/webview.rs) against a real WebKitWebView in a GTK window on the
//! X server.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::rc::Rc;

use soksak_host::framework::PlatformWebview;

use super::gtk_window::{TestWindow, wait_until};

// The input registration of a web view in the native library (webview_input.h).
unsafe extern "C" {
    fn webviewInputRegistered(view: *mut c_void) -> bool;
}

// The input region that the native library keeps for a GdkWindow (webview_geometry.h): whether a point in the coordinates of the
// window is in it.
unsafe extern "C" {
    fn sp_window_input_holds(window: *mut c_void, x: c_int, y: c_int) -> bool;
}

#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_web_context_new() -> *mut c_void;
    fn webkit_web_view_new_with_context(context: *mut c_void) -> *mut c_void;
    fn webkit_web_view_load_html(view: *mut c_void, content: *const c_char, base: *const c_char);
    fn webkit_web_view_is_loading(view: *mut c_void) -> c_int;
    fn webkit_web_view_terminate_web_process(view: *mut c_void);
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut c_void) -> *mut c_void;
    fn gtk_container_add(container: *mut c_void, widget: *mut c_void);
    fn gtk_widget_show(widget: *mut c_void);
    fn gtk_widget_destroy(widget: *mut c_void);
    fn gtk_window_get_focus(window: *mut c_void) -> *mut c_void;
    fn gtk_container_child_get(
        container: *mut c_void,
        child: *mut c_void,
        first: *const c_char,
        ...
    );
    fn gtk_widget_get_size_request(widget: *mut c_void, width: *mut c_int, height: *mut c_int);
    fn gtk_widget_set_size_request(widget: *mut c_void, width: c_int, height: c_int);
    fn gtk_widget_get_realized(widget: *mut c_void) -> c_int;
    fn gtk_widget_get_parent_window(widget: *mut c_void) -> *mut c_void;
    fn gtk_widget_get_window(widget: *mut c_void) -> *mut c_void;
    fn gtk_entry_new() -> *mut c_void;
    fn gtk_label_new(text: *const c_char) -> *mut c_void;
    fn gtk_widget_grab_focus(widget: *mut c_void);
    fn gdk_window_get_parent(window: *mut c_void) -> *mut c_void;
    fn gdk_window_peek_children(window: *mut c_void) -> *mut GList;
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_ref_sink(object: *mut c_void) -> *mut c_void;
    fn g_object_unref(object: *mut c_void);
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_unix_fd_add_full(
        priority: c_int,
        fd: c_int,
        condition: c_uint,
        function: extern "C" fn(c_int, c_uint, *mut c_void) -> c_int,
        data: *mut c_void,
        notify: *const c_void,
    ) -> c_uint;
}

/// G_IO_IN of GIOCondition.
const G_IO_IN: c_uint = 1;

/// The platform web view of a WebKitWebView, as the framework adapter gives it to the host.
/// The first field of the GList of GLib, the list that gdk_window_peek_children returns with the topmost window first. The test
/// reads only the data of the first link.
#[repr(C)]
struct GList {
    data: *mut c_void,
}

/// Returns the GdkWindow of view and the topmost window beside it in their parent GdkWindow.
fn window_and_topmost(view: *mut c_void) -> (*mut c_void, *mut c_void) {
    // SAFETY: view is a widget of a shown window; a realized view has a GdkWindow whose parent holds at least that child.
    unsafe {
        let window = gtk_widget_get_window(view);
        if window.is_null() {
            return (window, window);
        }
        let children = gdk_window_peek_children(gdk_window_get_parent(window));
        (
            window,
            if children.is_null() {
                std::ptr::null_mut()
            } else {
                (*children).data
            },
        )
    }
}

fn platform_webview(view: *mut c_void, window: *mut c_void) -> PlatformWebview {
    PlatformWebview {
        webview: view,
        controller: std::ptr::null_mut(),
        window,
    }
}

/// The processes whose parent is this process, read from the process table of /proc.
fn child_processes() -> Result<Vec<i32>, String> {
    let own = std::process::id().to_string();
    let mut children = Vec::new();
    for entry in
        std::fs::read_dir("/proc").map_err(|error| format!("/proc cannot be read: {error}"))?
    {
        let entry = entry.map_err(|error| format!("/proc cannot be read: {error}"))?;
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else {
            continue;
        };
        // A process that ended after the read of the folder has no stat file.
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let after = stat
            .rsplit_once(')')
            .map(|(_, after)| after)
            .ok_or_else(|| format!("/proc/{pid}/stat holds no name: {stat}"))?;
        let parent = after
            .split_whitespace()
            .nth(1)
            .ok_or_else(|| format!("/proc/{pid}/stat holds no parent: {stat}"))?;
        if parent == own {
            children.push(pid);
        }
    }
    Ok(children)
}

extern "C" fn exited(fd: c_int, _condition: c_uint, running: *mut c_void) -> c_int {
    // SAFETY: fd is the pidfd that ended_processes opened for this source, which closes it once.
    unsafe { libc::close(fd) };
    // SAFETY: running is the counter of ended_processes, which waits until every source ran.
    let running = unsafe { &*(running as *const Cell<usize>) };
    running.set(running.get() - 1);
    0
}

/// Waits until every child process of this process exited: the web and network processes that WebKit started for the web context
/// of the test end once the context is released. A pidfd becomes readable when its process exits and does not reap it, so GLib,
/// which started the processes for WebKit, still takes their wait status.
pub fn wait_for_child_processes() -> Result<(), String> {
    let running = Cell::new(0usize);
    for pid in child_processes()? {
        // SAFETY: pidfd_open takes a pid and flags and returns a new descriptor.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as c_int;
        if fd < 0 {
            let error = std::io::Error::last_os_error();
            // A process that ended after the read of the table has no pidfd.
            if error.raw_os_error() == Some(libc::ESRCH) {
                continue;
            }
            return Err(format!("pidfd_open of the child process {pid}: {error}"));
        }
        running.set(running.get() + 1);
        // SAFETY: the counter outlives the sources, because the wait below returns only after each of them ran.
        unsafe {
            g_unix_fd_add_full(
                0,
                fd,
                G_IO_IN,
                exited,
                &running as *const Cell<usize> as *mut c_void,
                std::ptr::null(),
            )
        };
    }
    wait_until(|| (running.get() == 0).then_some(()));
    Ok(())
}

// The host gives the keyboard of the window to a web view in it, and a web view that is in no shown window is refused with the
// reason of the library.
pub fn the_host_gives_the_keyboard_to_a_web_view() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web views are destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys the web view with
    // itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), view);
        gtk_widget_show(view);
        view
    };
    let focused = platform.focus_webview(&platform_webview(view, handle));
    // SAFETY: the window is alive.
    let holder = unsafe { gtk_window_get_focus(handle) };
    // SAFETY: the floating reference becomes the reference of the test, which it drops after the destroy.
    let loose = unsafe { g_object_ref_sink(webkit_web_view_new_with_context(context)) };
    let refused = platform.focus_webview(&platform_webview(loose, std::ptr::null_mut()));
    drop(window);
    // SAFETY: loose and context hold the references of the test, and no web view of the context is left after the destroys.
    unsafe {
        gtk_widget_destroy(loose);
        g_object_unref(loose);
        g_object_unref(context);
    }
    wait_for_child_processes()?;
    focused?;
    if holder != view {
        return Err("the web view does not hold the keyboard of its window after the focus".into());
    }
    match refused {
        Err(reason) if reason == "the web view is not in a shown window" => Ok(()),
        other => Err(format!(
            "a web view outside a window answered {other:?} for the focus"
        )),
    }
}

// The host places a surface host in the window composition of the registered main web view: the frame of the host is the declared
// frame on the logical pixels of GTK, a surface that awaits its region holds the keyboard, and a shape is created, placed, styled and
// destroyed over it; a window without a main web view creates no surface host.
// contract: platform.linux.refused-surface-host-or-shape-is-an-error, platform.linux.surface-host-frame-is-the-frame-of-the-library
pub fn the_host_places_surface_hosts_and_shapes() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys the web view with
    // itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), view);
        gtk_widget_show(view);
        view
    };
    let placed = (|| -> Result<(), String> {
        platform.set_main_webview(window.window, view as usize)?;
        let surface = platform.create_surface(window.window)?;
        platform.place_surface(surface, 20.4, 30.6, 100.0, 60.0)?;
        let frame = platform.surface_frame(surface)?;
        if frame != [20.0, 31.0, 100.0, 60.0] {
            return Err(format!(
                "the surface host took the frame {frame:?} for the declared frame (20.4, 30.6, 100, 60)"
            ));
        }
        platform.set_surface_hidden_handle(surface, false)?;
        platform.set_surface_alpha_handle(surface, 0.5)?;
        platform.set_surface_overlays(surface, &[])?;
        platform.set_window_overlays(view as usize, &[])?;
        platform.mark_dialog_surface(surface)?;
        platform.focus_surface_for_region(surface)?;
        // SAFETY: the window is alive.
        if unsafe { gtk_window_get_focus(handle) } as usize != surface {
            return Err("a surface that awaits its region does not hold the keyboard".into());
        }
        platform.focus_surface(surface)?;
        // SAFETY: the window is alive.
        if unsafe { gtk_window_get_focus(handle) } != view {
            return Err(
                "a surface without a region does not give the keyboard to the main web view".into(),
            );
        }
        let shape = platform.create_shape(window.window, (10.0, 10.0, 20.0, 20.0))?;
        platform.place_shape(shape, (30.0, 30.0, 20.0, 20.0))?;
        platform.style_shape(shape, 4.0, 1.0, [1.0, 0.0, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0])?;
        platform.destroy_shape(shape)?;
        platform.close_surface(surface)
    })();
    let plain = TestWindow::new(60, 60);
    let refused = platform.create_surface(plain.window);
    drop(plain);
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    placed?;
    match refused {
        Err(_) => Ok(()),
        Ok(surface) => Err(format!(
            "a window without a main web view created the surface host {surface:#x}"
        )),
    }
}

// The host places a web view of the framework in the GtkFixed of its window at a frame in the coordinates of the main page, on the
// logical pixels of GTK, and a web view in no container of a framework is refused with the reason of the library.
pub fn the_host_places_a_web_view_of_the_framework() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web views are destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web views, and the window destroys them with itself.
    let (fixed, main, view) = unsafe {
        let fixed = gtk_bin_get_child(handle);
        let main = webkit_web_view_new_with_context(context);
        gtk_container_add(fixed, main);
        gtk_widget_show(main);
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(fixed, view);
        gtk_widget_show(view);
        (fixed, main, view)
    };
    let placed = platform
        .set_main_webview(window.window, main as usize)
        .and_then(|()| {
            platform.place_webview(&platform_webview(view, handle), 30.0, 40.4, 100.0, 60.2)
        });
    let (mut x, mut y, mut width, mut height): (c_int, c_int, c_int, c_int) = (0, 0, 0, 0);
    // SAFETY: the web view is a child of the GtkFixed, whose child properties x and y are integers, and the list ends with NULL.
    unsafe {
        gtk_container_child_get(
            fixed,
            view,
            c"x".as_ptr(),
            &mut x,
            c"y".as_ptr(),
            &mut y,
            std::ptr::null::<c_char>(),
        );
        gtk_widget_get_size_request(view, &mut width, &mut height);
    }
    // SAFETY: the floating reference becomes the reference of the test, which it drops after the destroy.
    let loose = unsafe { g_object_ref_sink(webkit_web_view_new_with_context(context)) };
    let refused = platform.place_webview(
        &platform_webview(loose, std::ptr::null_mut()),
        0.0,
        0.0,
        10.0,
        10.0,
    );
    drop(window);
    // SAFETY: loose and context hold the references of the test, and no web view of the context is left after the destroys.
    unsafe {
        gtk_widget_destroy(loose);
        g_object_unref(loose);
        g_object_unref(context);
    }
    wait_for_child_processes()?;
    placed?;
    if (x, y, width, height) != (30, 40, 100, 61) {
        return Err(format!(
            "the web view took the place ({x}, {y}) and the size {width} x {height} for the frame (30, 40.4, 100, 60.2)"
        ));
    }
    match refused {
        Err(reason)
            if reason == "the web view is neither in a GtkFixed nor in a container window" =>
        {
            Ok(())
        }
        other => Err(format!(
            "a web view in no container answered {other:?} for the placement"
        )),
    }
}

/// The host puts a web view of the framework in a GtkFixed on top of the web views beside it, and refuses a web view in no
/// container of the framework.
pub fn the_host_raises_a_web_view_of_the_framework() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web views are destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web views, and the window destroys them with itself.
    let (earlier, later) = unsafe {
        let fixed = gtk_bin_get_child(handle);
        let earlier = webkit_web_view_new_with_context(context);
        gtk_container_add(fixed, earlier);
        gtk_widget_show(earlier);
        let later = webkit_web_view_new_with_context(context);
        gtk_container_add(fixed, later);
        gtk_widget_show(later);
        (earlier, later)
    };
    let (later_window, topmost_before) = window_and_topmost(later);
    let raised = platform.raise_webview(&platform_webview(earlier, handle));
    let (earlier_window, topmost_after) = window_and_topmost(earlier);
    // SAFETY: the floating reference becomes the reference of the test, which it drops after the destroy.
    let loose = unsafe { g_object_ref_sink(webkit_web_view_new_with_context(context)) };
    let refused = platform.raise_webview(&platform_webview(loose, std::ptr::null_mut()));
    drop(window);
    // SAFETY: loose and context hold the references of the test, and no web view of the context is left after the destroys.
    unsafe {
        gtk_widget_destroy(loose);
        g_object_unref(loose);
        g_object_unref(context);
    }
    wait_for_child_processes()?;
    if later_window.is_null() || topmost_before != later_window {
        return Err("the later web view was not on top before the raise".into());
    }
    raised?;
    if earlier_window.is_null() || topmost_after != earlier_window {
        return Err("the raised web view is not on top of the web views beside it".into());
    }
    match refused {
        Err(reason)
            if reason == "the web view is neither in a GtkFixed nor in a container window" =>
        {
            Ok(())
        }
        other => Err(format!(
            "a web view in no container answered {other:?} for the raise"
        )),
    }
}

/// The host rounds the corners of a web view of the framework and refuses a radius that is no finite number of at least 0.
pub fn the_host_rounds_the_corners_of_a_web_view() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys it with itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), view);
        gtk_widget_show(view);
        view
    };
    let webview = platform_webview(view, handle);
    let rounded = platform.round_corners(&webview, 12.0);
    let square = platform.round_corners(&webview, 0.0);
    let negative = platform.round_corners(&webview, -1.0);
    let infinite = platform.round_corners(&webview, f64::INFINITY);
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    rounded?;
    square?;
    for (radius, answer) in [("-1", negative), ("infinity", infinite)] {
        match answer {
            Err(reason) if reason == "the corner radius is not a finite number of at least 0" => {}
            other => return Err(format!("the radius {radius} answered {other:?}")),
        }
    }
    Ok(())
}

/// The host keeps the page of a web view from giving the web view the keyboard: a focus of the web view outside an input event,
/// the way WebKitGTK focuses a web view for its page, leaves the keyboard where it is. A handle that is no web view is refused.
pub fn the_host_ignores_the_page_focus_of_a_web_view() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the entry and the web view, and the window destroys them with
    // itself.
    let (entry, view) = unsafe {
        let fixed = gtk_bin_get_child(handle);
        let entry = gtk_entry_new();
        gtk_container_add(fixed, entry);
        gtk_widget_show(entry);
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(fixed, view);
        gtk_widget_show(view);
        gtk_widget_grab_focus(entry);
        (entry, view)
    };
    let ignored = platform.ignore_page_focus(&platform_webview(view, handle));
    // SAFETY: view is a widget of the window, and GTK runs on this thread.
    let focus = unsafe {
        gtk_widget_grab_focus(view);
        gtk_window_get_focus(handle)
    };
    // SAFETY: the floating reference becomes the reference of the test, which it drops after the destroy.
    let label = unsafe { g_object_ref_sink(gtk_label_new(c"label".as_ptr())) };
    let refused = platform.ignore_page_focus(&platform_webview(label, std::ptr::null_mut()));
    drop(window);
    // SAFETY: label and context hold the references of the test, and no web view of the context is left after the destroy.
    unsafe {
        gtk_widget_destroy(label);
        g_object_unref(label);
        g_object_unref(context);
    }
    wait_for_child_processes()?;
    if !ignored? {
        return Err("the host reports that the page focus of the web view is not ignored".into());
    }
    if focus != entry {
        return Err(
            "a focus of the web view outside an input event moved the keyboard of the window"
                .into(),
        );
    }
    match refused {
        Err(reason) if reason == "the page focus names no web view" => Ok(()),
        other => Err(format!("a handle that is no web view answered {other:?}")),
    }
}

/// The host registers the input of a web view of the framework: the web view has an input registration after the call, a second
/// call keeps it, and a handle that is no web view is refused.
pub fn the_host_registers_the_input_of_a_web_view() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys it with itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), view);
        gtk_widget_show(view);
        view
    };
    let webview = platform_webview(view, handle);
    let first = platform.register_input(&webview);
    let again = platform.register_input(&webview);
    // SAFETY: view is a web view of the window, and GTK runs on this thread.
    let registered = unsafe { webviewInputRegistered(view) };
    // SAFETY: the floating reference becomes the reference of the test, which it drops after the destroy.
    let label = unsafe { g_object_ref_sink(gtk_label_new(c"label".as_ptr())) };
    let refused = platform.register_input(&platform_webview(label, std::ptr::null_mut()));
    drop(window);
    // SAFETY: label and context hold the references of the test, and no web view of the context is left after the destroy.
    unsafe {
        gtk_widget_destroy(label);
        g_object_unref(label);
        g_object_unref(context);
    }
    wait_for_child_processes()?;
    if !first? {
        return Err("the host reports that the input of the web view is not registered".into());
    }
    if !again? {
        return Err("a second registration of the web view reports no registration".into());
    }
    if !registered {
        return Err("the web view has no input registration after the host registered it".into());
    }
    match refused {
        Err(reason) if reason == "the input registration needs a web view" => Ok(()),
        other => Err(format!("a handle that is no web view answered {other:?}")),
    }
}

/// The host ends the input registration of a web view: the main web view that the registration of the window registered has no
/// input registration after the call.
pub fn the_host_ends_the_input_registration_of_a_web_view() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys it with itself.
    let main = unsafe {
        let main = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), main);
        gtk_widget_show(main);
        main
    };
    let registered = platform.set_main_webview(window.window, main as usize);
    // SAFETY: main is a web view of the window, and GTK runs on this thread.
    let before = unsafe { webviewInputRegistered(main) };
    let ended = platform.unregister_input(&platform_webview(main, handle));
    // SAFETY: as before.
    let after = unsafe { webviewInputRegistered(main) };
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    registered?;
    if !before {
        return Err("the registration of the main web view gave it no input registration".into());
    }
    ended?;
    if after {
        return Err("the web view keeps its input registration after the host ended it".into());
    }
    Ok(())
}

/// The host takes the request that a web view render while its window is occluded, and its end, and refuses a handle that is no
/// web view.
pub fn the_host_renders_a_web_view_while_occluded() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    // SAFETY: the window holds the GtkFixed of TestWindow, which takes the web view, and the window destroys it with itself.
    let view = unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(handle), view);
        gtk_widget_show(view);
        view
    };
    let webview = platform_webview(view, handle);
    let rendered = platform.render_occluded(&webview, true);
    let ended = platform.render_occluded(&webview, false);
    // SAFETY: the floating reference becomes the reference of the test, which it drops after the destroy.
    let label = unsafe { g_object_ref_sink(gtk_label_new(c"label".as_ptr())) };
    let refused = platform.render_occluded(&platform_webview(label, std::ptr::null_mut()), true);
    drop(window);
    // SAFETY: label and context hold the references of the test, and no web view of the context is left after the destroy.
    unsafe {
        gtk_widget_destroy(label);
        g_object_unref(label);
        g_object_unref(context);
    }
    wait_for_child_processes()?;
    rendered?;
    ended?;
    match refused {
        Err(reason) if reason == "the rendering while occluded names no web view" => Ok(()),
        other => Err(format!("a handle that is no web view answered {other:?}")),
    }
}

/// Creates a WebKitWebView of context in the GtkFixed of window and shows it; the window destroys the web view with itself.
fn shown_web_view(context: *mut c_void, window: &TestWindow) -> *mut c_void {
    // SAFETY: GTK runs on this thread, and the window holds the GtkFixed of TestWindow, which takes the web view.
    unsafe {
        let view = webkit_web_view_new_with_context(context);
        gtk_container_add(gtk_bin_get_child(window.window as *mut c_void), view);
        gtk_widget_show(view);
        view
    }
}

/// Loads a page into view and returns once WebKit ended the load, so the web process of the view runs.
fn load_page(view: *mut c_void) {
    // SAFETY: view is a live WebKitWebView, and the page is a static NUL-terminated text.
    unsafe {
        webkit_web_view_load_html(
            view,
            c"<!doctype html><html><body>page</body></html>".as_ptr(),
            std::ptr::null(),
        )
    };
    // SAFETY: as above.
    wait_until(|| (unsafe { webkit_web_view_is_loading(view) } == 0).then_some(()));
}

/// Counts the drops of the receiver of a process end observation, so a test reads when the module released it.
struct Dropped(Rc<Cell<usize>>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

// The host gives the visible window overlays of a window to the library, whose window composition then passes the pointer to the
// main web view inside each of them, and refuses the window overlays of the handle 0, which names no registered main web view,
// before the library.
// contract: platform.linux.window-overlays-are-given-to-the-library
pub fn the_host_gives_the_window_overlays_to_the_library() -> Result<(), String> {
    use soksak_host::platform::WindowOverlay;

    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let main = shown_web_view(context, &window);
    // The main web view fills the window, as the main web view of a framework window does.
    // SAFETY: main is a live widget.
    unsafe { gtk_widget_set_size_request(main, 320, 200) };
    let given = (|| -> Result<(), String> {
        platform.set_main_webview(window.window, main as usize)?;
        let surface = platform.create_surface(window.window)?;
        platform.place_surface(surface, 20.0, 30.0, 100.0, 60.0)?;
        platform.set_surface_hidden_handle(surface, false)?;
        // SAFETY: surface is the GtkFixed of a live surface host.
        wait_until(|| {
            (unsafe { gtk_widget_get_realized(surface as *mut c_void) } != 0).then_some(())
        });
        // The container of the surface hosts fills the GdkWindow that the window composition gives it, whose input region the
        // library sets from the window overlays; the main web view takes the pointer where that region holds no point.
        // SAFETY: the surface host is realized, so its parent window is the window of the container.
        let layer = unsafe { gtk_widget_get_parent_window(surface as *mut c_void) };
        if layer.is_null() {
            return Err("the container of the surface hosts has no window".into());
        }
        // SAFETY: layer is the live GdkWindow of the container.
        let in_main = |x: i32, y: i32| !unsafe { sp_window_input_holds(layer, x, y) };
        let shown = WindowOverlay {
            x: 30.0,
            y: 40.0,
            w: 20.0,
            h: 20.0,
            visible: true,
            cut: false,
        };
        let hidden = WindowOverlay {
            x: 70.0,
            y: 40.0,
            w: 20.0,
            h: 20.0,
            visible: false,
            cut: false,
        };
        let before = in_main(40, 50);
        platform.set_window_overlays(main as usize, &[shown, hidden])?;
        let answers = [in_main(40, 50), in_main(80, 50), in_main(60, 50)];
        platform.set_window_overlays(main as usize, &[])?;
        let ended = in_main(40, 50);
        platform.close_surface(surface)?;
        if before {
            return Err("the main web view takes the pointer over the surface hosts before any window overlay".into());
        }
        if answers != [true, false, false] || ended {
            return Err(format!(
                "the main web view takes the pointer {answers:?} in the visible overlay, in the hidden overlay and outside \
                 them, and {ended} after the overlays ended; want [true, false, false] and false"
            ));
        }
        Ok(())
    })();
    let refused = platform.set_window_overlays(0, &[]);
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    given?;
    match refused {
        Err(reason)
            if reason == "cannot set window overlays without the registered main web view" =>
        {
            Ok(())
        }
        other => Err(format!(
            "the window overlays of the handle 0 answered {other:?}"
        )),
    }
}

// The host sends the JavaScript garbage collection request of a web view to the library, and a view that the library refuses,
// one that is no web view, is an error.
// contract: platform.linux.refused-collection-request-is-an-error
pub fn the_host_sends_the_collection_request_of_a_web_view() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let handle = window.window as *mut c_void;
    let view = shown_web_view(context, &window);
    load_page(view);
    let sent = platform.collect_garbage(&platform_webview(view, handle));
    let refused = platform.collect_garbage(&platform_webview(handle, handle));
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    sent?;
    match refused {
        Err(reason)
            if reason
                == "the JavaScript garbage collection request is refused: the application log states the reason" =>
        {
            Ok(())
        }
        other => Err(format!("a view that is no web view answered {other:?}")),
    }
}

// The end of the web process of a web view is delivered to the receiver of its observation with the reason of the library, the
// end of the web view releases the receiver, and a view that is no web view is refused and keeps no receiver.
// contract: platform.linux.web-process-end-is-delivered-to-its-receiver
pub fn the_end_of_the_web_process_is_delivered_to_its_receiver() -> Result<(), String> {
    // SAFETY: GTK runs on this thread; the test holds the context until the web view is destroyed.
    let context = unsafe { webkit_web_context_new() };
    let window = TestWindow::shown(40, 40);
    let view = shown_web_view(context, &window);
    load_page(view);
    let reasons = Rc::new(RefCell::new(Vec::new()));
    let released = Rc::new(Cell::new(0));
    let (record, witness) = (reasons.clone(), Dropped(released.clone()));
    let observed = soksak_host::platform::observe_web_process_end(
        view as usize,
        Box::new(move |reason| {
            std::hint::black_box(&witness);
            record.borrow_mut().push(reason.to_string());
        }),
    );
    if observed.is_ok() {
        // SAFETY: view is a live WebKitWebView whose web process runs.
        unsafe { webkit_web_view_terminate_web_process(view) };
        wait_until(|| (!reasons.borrow().is_empty()).then_some(()));
    }
    let kept = released.get();
    let refused_released = Rc::new(Cell::new(0));
    let refused_witness = Dropped(refused_released.clone());
    let refused = soksak_host::platform::observe_web_process_end(
        window.window,
        Box::new(move |_| {
            std::hint::black_box(&refused_witness);
        }),
    );
    drop(window);
    // SAFETY: context holds the reference of the test, and no web view of the context is left after the destroy.
    unsafe { g_object_unref(context) };
    wait_for_child_processes()?;
    observed?;
    if *reasons.borrow() != ["terminated by the API"] {
        return Err(format!(
            "the receiver took the reasons {:?}, want the one reason \"terminated by the API\"",
            reasons.borrow()
        ));
    }
    if kept != 0 || released.get() != 1 {
        return Err(format!(
            "the receiver was released {kept} time(s) while the web view lived and {} time(s) after its end, want 0 and 1",
            released.get()
        ));
    }
    match refused {
        Err(reason)
            if reason
                == "the end of the web process cannot be observed: the view is no web view"
                && refused_released.get() == 1 =>
        {
            Ok(())
        }
        other => Err(format!(
            "a view that is no web view answered {other:?} and released its receiver {} time(s)",
            refused_released.get()
        )),
    }
}
