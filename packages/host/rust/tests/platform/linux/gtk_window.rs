//! The GTK windows of the Linux platform tests and the wait of the main thread. A test runs on the main thread of its process, the
//! thread that runs the default GLib main context, as the framework adapter runs it; GTK 3 and the X11 backend of GDK give the
//! windows, as the framework adapter gives them to the host.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: *mut c_int, argv: *mut *mut *mut c_char) -> c_int;
    fn gtk_window_new(kind: c_int) -> *mut c_void;
    fn gtk_fixed_new() -> *mut c_void;
    fn gtk_container_add(container: *mut c_void, widget: *mut c_void);
    fn gtk_window_move(window: *mut c_void, x: c_int, y: c_int);
    fn gtk_window_set_default_size(window: *mut c_void, width: c_int, height: c_int);
    #[cfg(feature = "diagnostics")]
    fn gtk_window_set_transient_for(window: *mut c_void, parent: *mut c_void);
    fn gtk_widget_show_all(widget: *mut c_void);
    fn gtk_widget_hide(widget: *mut c_void);
    fn gtk_widget_destroy(widget: *mut c_void);
    #[cfg(feature = "diagnostics")]
    fn gtk_widget_get_window(widget: *mut c_void) -> *mut c_void;
    fn gtk_window_is_active(window: *mut c_void) -> c_int;
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_set_allowed_backends(backends: *const c_char);
    #[cfg(feature = "diagnostics")]
    fn gdk_x11_window_get_xid(window: *mut c_void) -> c_ulong;
    fn gdk_event_get_keyval(event: *const c_void, keyval: *mut c_uint) -> c_int;
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_main_context_iteration(context: *mut c_void, may_block: c_int) -> c_int;
    #[cfg(feature = "diagnostics")]
    fn g_main_context_wakeup(context: *mut c_void);
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_connect_data(
        instance: *mut c_void,
        signal: *const c_char,
        handler: *const c_void,
        data: *mut c_void,
        destroy: *const c_void,
        flags: c_int,
    ) -> c_ulong;
}

/// GTK_WINDOW_TOPLEVEL of GtkWindowType.
const GTK_WINDOW_TOPLEVEL: c_int = 0;

/// Initializes GTK on the X11 backend of GDK on the calling thread, the main thread of the process. The display is the X server of
/// DISPLAY, which xvfb-run gives the test.
pub fn start() -> Result<(), String> {
    // SAFETY: the backend name is a static NUL-terminated text.
    unsafe { gdk_set_allowed_backends(c"x11".as_ptr()) };
    // SAFETY: GTK takes no arguments.
    if unsafe { gtk_init_check(std::ptr::null_mut(), std::ptr::null_mut()) } == 0 {
        return Err("GTK did not open the X11 display of DISPLAY".into());
    }
    Ok(())
}

/// What the signals of a window recorded: whether the X server mapped the window and the keyval of each key press.
#[derive(Default)]
struct Heard {
    mapped: Cell<bool>,
    keys: RefCell<Vec<u32>>,
}

/// A toplevel GtkWindow of 320 x 200 with a GtkFixed child, the view that holds the surfaces of a window (host_api_window.c). The
/// window is destroyed when the value is dropped.
pub struct TestWindow {
    pub window: usize,
    heard: Box<Heard>,
}

extern "C" fn mapped(_widget: *mut c_void, _event: *mut c_void, heard: *mut c_void) -> c_int {
    // SAFETY: heard is the record of the window, which lives until the window is destroyed.
    unsafe { &*(heard as *const Heard) }.mapped.set(true);
    0
}

extern "C" fn key_pressed(_widget: *mut c_void, event: *mut c_void, heard: *mut c_void) -> c_int {
    let mut keyval: c_uint = 0;
    // SAFETY: event is the GdkEventKey of the signal.
    if unsafe { gdk_event_get_keyval(event, &mut keyval) } != 0 {
        // SAFETY: heard is the record of the window, which lives until the window is destroyed.
        unsafe { &*(heard as *const Heard) }
            .keys
            .borrow_mut()
            .push(keyval);
    }
    0
}

impl TestWindow {
    /// Creates a window at x, y without showing it.
    pub fn new(x: i32, y: i32) -> Self {
        let heard = Box::new(Heard::default());
        let data = &*heard as *const Heard as *mut c_void;
        // SAFETY: GTK runs on this thread, and the handlers take the record, which outlives the window (Drop).
        let window = unsafe {
            let window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
            gtk_container_add(window, gtk_fixed_new());
            gtk_window_set_default_size(window, 320, 200);
            gtk_window_move(window, x, y);
            g_signal_connect_data(
                window,
                c"map-event".as_ptr(),
                mapped as *const c_void,
                data,
                std::ptr::null(),
                0,
            );
            g_signal_connect_data(
                window,
                c"key-press-event".as_ptr(),
                key_pressed as *const c_void,
                data,
                std::ptr::null(),
                0,
            );
            window
        };
        Self {
            window: window as usize,
            heard,
        }
    }

    /// Creates a window at x, y and returns once the X server mapped it.
    pub fn shown(x: i32, y: i32) -> Self {
        let window = Self::new(x, y);
        window.show();
        window
    }

    /// Shows the window and returns once the X server mapped it.
    pub fn show(&self) {
        // SAFETY: the window is alive.
        unsafe { gtk_widget_show_all(self.window as *mut c_void) };
        wait_until(|| self.heard.mapped.get().then_some(()));
    }

    /// Hides the window.
    pub fn hide(&self) {
        self.heard.mapped.set(false);
        // SAFETY: the window is alive.
        unsafe { gtk_widget_hide(self.window as *mut c_void) };
    }

    #[cfg(feature = "diagnostics")]
    /// Makes the window transient for parent, as a dialog of parent.
    pub fn transient_for(&self, parent: &TestWindow) {
        // SAFETY: both windows are alive.
        unsafe {
            gtk_window_set_transient_for(self.window as *mut c_void, parent.window as *mut c_void)
        };
    }

    #[cfg(feature = "diagnostics")]
    /// The X window number of the realized window.
    pub fn number(&self) -> isize {
        // SAFETY: the window is realized, so it has a GdkWindow of the X11 backend.
        unsafe {
            gdk_x11_window_get_xid(gtk_widget_get_window(self.window as *mut c_void)) as isize
        }
    }

    #[cfg(feature = "diagnostics")]
    /// Whether the X server mapped the window since it was shown last.
    pub fn mapped(&self) -> bool {
        self.heard.mapped.get()
    }

    /// Whether GTK reports the window as active.
    pub fn active(&self) -> bool {
        // SAFETY: the window is alive.
        unsafe { gtk_window_is_active(self.window as *mut c_void) != 0 }
    }

    /// The keyval of each key press that the window received.
    pub fn keys(&self) -> Vec<u32> {
        self.heard.keys.borrow().clone()
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // SAFETY: the window is alive until this call, which ends its handlers before the record is freed.
        unsafe { gtk_widget_destroy(self.window as *mut c_void) };
    }
}

/// Runs the default GLib main context on the calling thread until ready answers a value. Each iteration blocks until a source of
/// the context dispatched, so the wait follows the events of the X server, the UI queue of the library and the wakes of other
/// threads (wake).
pub fn wait_until<T>(mut ready: impl FnMut() -> Option<T>) -> T {
    loop {
        if let Some(value) = ready() {
            return value;
        }
        // SAFETY: the calling thread runs the default main context.
        unsafe { g_main_context_iteration(std::ptr::null_mut(), 1) };
    }
}

#[cfg(feature = "diagnostics")]
/// Wakes the default GLib main context, so a wait_until of the main thread checks its condition again after another thread changed
/// it.
pub fn wake() {
    // SAFETY: the default main context exists for the life of the process.
    unsafe { g_main_context_wakeup(std::ptr::null_mut()) };
}
