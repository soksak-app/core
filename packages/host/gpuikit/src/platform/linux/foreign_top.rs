//! The window operations of the Linux implementation on the X window of a GPUI window. GPUI keeps its X connection private, and
//! GDK keeps no window for an X window of another client, so the adapter reads and changes the window by its window id, which
//! every client of the display shares, through the foreign top-level window functions of the shared native library
//! (`foreign_top.h`), which act on it through the connection of GDK on which the native library also reads its window facts
//! (docs/spec/hosts.md#linux-state). The adapter keeps no X connection of its own.

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::{Mutex, OnceLock};

use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};

use super::super::WindowListener;

/// The state of a foreign top-level window in the pixels of the X server (`sp_foreign_top_state` of `foreign_top.h`).
#[repr(C)]
#[derive(Default)]
struct State {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    focused: bool,
    maximized: bool,
    fullscreen: bool,
    hidden: bool,
}

/// The changes that `sp_foreign_top_observe` reports (`foreign_top.h`).
const RESIZED: c_int = 0;
const MOVED: c_int = 1;
const FOCUSED: c_int = 2;
const UNFOCUSED: c_int = 3;
const DESTROYED: c_int = 4;

type Changed = extern "C" fn(context: *mut c_void, top: u32, change: c_int);

unsafe extern "C" {
    fn main_sp_foreign_top_read(top: u32, state: *mut State, failure: *mut *mut c_char) -> bool;
    fn main_sp_foreign_top_title(
        top: u32,
        title: *mut *mut c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn main_sp_foreign_top_set_title(
        top: u32,
        title: *const c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn main_sp_foreign_top_focus(top: u32, failure: *mut *mut c_char) -> bool;
    fn main_sp_foreign_top_close(top: u32, failure: *mut *mut c_char) -> bool;
    fn main_sp_foreign_top_resize(
        top: u32,
        width: u32,
        height: u32,
        failure: *mut *mut c_char,
    ) -> bool;
    fn main_sp_foreign_top_move(top: u32, x: i32, y: i32, failure: *mut *mut c_char) -> bool;
    fn main_sp_foreign_top_maximize(top: u32, maximized: bool, failure: *mut *mut c_char) -> bool;
    fn main_sp_foreign_top_observe(
        top: u32,
        changed: Changed,
        context: *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn main_sp_foreign_top_parent(
        top: u32,
        parent: *mut *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn main_sp_foreign_top_parent_release(parent: *mut c_void, failure: *mut *mut c_char) -> bool;
    fn free(pointer: *mut c_void);
}

/// Takes a text that the native library allocated and frees it.
fn owned_text(text: *mut c_char) -> String {
    // SAFETY: the library gives a NUL-terminated text that it allocated with malloc, which is freed once here.
    let value = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(text.cast()) };
    value
}

/// The result of a call of the native library that returned done and set failure.
///
/// Each call waits for replies on the connection of GDK in a task of GPUI, outside a dispatch of the GLib main context, and
/// XCB queues the events that arrive before a reply, such as the ConfigureNotify of a resize. The socket then holds no data,
/// so the watch thread of the main context, which polls with the sources that it prepared before the call, would not end
/// its wait for those events; the wake makes the next iteration prepare the sources again, and GDK finds the queued events.
fn answered(what: &str, done: bool, failure: *mut c_char) -> Result<(), String> {
    super::main_context::wake();
    match (done, failure.is_null()) {
        (true, true) => Ok(()),
        (_, false) => Err(format!("{what}: {}", owned_text(failure))),
        (false, true) => Err(format!("{what}: the native library gave no error text")),
    }
}

/// The scale factor of each window, by window id, which GPUI gave when the adapter read the window. The X11 client of GPUI
/// reads its scale factor once when it connects (`get_scale_factor` in `src/linux/x11/client.rs`), so the value holds for the
/// life of the window.
static SCALES: OnceLock<Mutex<HashMap<u32, f64>>> = OnceLock::new();

/// Records the scale factor that GPUI gave for the window.
pub fn set_scale(window: u32, scale: f64) {
    crate::frontend::locked(SCALES.get_or_init(Default::default), "window scales")
        .insert(window, scale);
}

/// The scale factor of the window.
pub fn scale(window: u32) -> Result<f64, String> {
    crate::frontend::locked(SCALES.get_or_init(Default::default), "window scales")
        .get(&window)
        .copied()
        .ok_or_else(|| format!("window {window} was not read from GPUI"))
}

/// The value in pixels of the X server of a logical value, which the X protocol carries in the range of the type `T`.
fn pixels<T: TryFrom<i64>>(logical: f64, scale: f64, what: &str) -> Result<T, String> {
    let value = (logical * scale).round();
    if !value.is_finite() || value < i64::MIN as f64 || value > i64::MAX as f64 {
        return Err(format!("{what} {logical} is no value in pixels"));
    }
    T::try_from(value as i64)
        .map_err(|_| format!("{what} {logical} is outside the range of the X protocol"))
}

fn state(window: u32) -> Result<State, String> {
    let mut state = State::default();
    let mut failure = std::ptr::null_mut();
    // SAFETY: the library writes the state and the failure.
    let done = unsafe { main_sp_foreign_top_read(window, &mut state, &mut failure) };
    answered("window state", done, failure)?;
    Ok(state)
}

/// The title of the window, from `_NET_WM_NAME`.
pub fn title(window: u32) -> Result<String, String> {
    let (mut title, mut failure) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: the library writes the title and the failure.
    let done = unsafe { main_sp_foreign_top_title(window, &mut title, &mut failure) };
    answered("title", done, failure)?;
    Ok(owned_text(title))
}

/// Sets `WM_NAME` and `_NET_WM_NAME`, as GPUI sets the title.
pub fn set_title(window: u32, title: &str) -> Result<(), String> {
    let text = std::ffi::CString::new(title)
        .map_err(|_| "title: the title holds a NUL character".to_string())?;
    let mut failure = std::ptr::null_mut();
    // SAFETY: the text lives during the call, and the library writes the failure.
    let done = unsafe { main_sp_foreign_top_set_title(window, text.as_ptr(), &mut failure) };
    answered("title", done, failure)
}

/// Raises the window and gives it the input focus, through a window manager when one runs.
pub fn focus(window: u32) -> Result<(), String> {
    let mut failure = std::ptr::null_mut();
    // SAFETY: the library writes the failure.
    let done = unsafe { main_sp_foreign_top_focus(window, &mut failure) };
    answered("focus", done, failure)
}

/// Whether the input focus of the display is the window or a window inside it, such as the container of a web view.
pub fn is_focused(window: u32) -> Result<bool, String> {
    Ok(state(window)?.focused)
}

/// Sends `WM_DELETE_WINDOW` to the window, the close request of a window manager, which GPUI answers with its close
/// handlers.
pub fn close(window: u32) -> Result<(), String> {
    let mut failure = std::ptr::null_mut();
    // SAFETY: the library writes the failure.
    let done = unsafe { main_sp_foreign_top_close(window, &mut failure) };
    answered("close", done, failure)
}

/// The size of the window in logical pixels.
pub fn size(window: u32) -> Result<LogicalSize, String> {
    let state = state(window)?;
    let scale = scale(window)?;
    Ok(LogicalSize::new(
        f64::from(state.width) / scale,
        f64::from(state.height) / scale,
    ))
}

/// The top left of the window on the root window in logical pixels.
pub fn position(window: u32) -> Result<LogicalPosition, String> {
    let state = state(window)?;
    let scale = scale(window)?;
    Ok(LogicalPosition::new(
        f64::from(state.x) / scale,
        f64::from(state.y) / scale,
    ))
}

pub fn set_size(window: u32, size: LogicalSize) -> Result<(), String> {
    let scale = scale(window)?;
    let width = pixels(size.width, scale, "width")?;
    let height = pixels(size.height, scale, "height")?;
    let mut failure = std::ptr::null_mut();
    // SAFETY: the library writes the failure.
    let done = unsafe { main_sp_foreign_top_resize(window, width, height, &mut failure) };
    answered("size", done, failure)
}

pub fn set_position(window: u32, position: LogicalPosition) -> Result<(), String> {
    let scale = scale(window)?;
    let x = pixels(position.x, scale, "x")?;
    let y = pixels(position.y, scale, "y")?;
    let mut failure = std::ptr::null_mut();
    // SAFETY: the library writes the failure.
    let done = unsafe { main_sp_foreign_top_move(window, x, y, &mut failure) };
    answered("position", done, failure)
}

/// Asks the window manager to add or remove the maximized states, as GPUI zooms a window.
pub fn set_maximized(window: u32, maximized: bool) -> Result<(), String> {
    let mut failure = std::ptr::null_mut();
    // SAFETY: the library writes the failure.
    let done = unsafe { main_sp_foreign_top_maximize(window, maximized, &mut failure) };
    answered("maximize", done, failure)
}

pub fn is_maximized(window: u32) -> Result<bool, String> {
    Ok(state(window)?.maximized)
}

pub fn is_fullscreen(window: u32) -> Result<bool, String> {
    Ok(state(window)?.fullscreen)
}

pub fn is_minimized(window: u32) -> Result<bool, String> {
    Ok(state(window)?.hidden)
}

/// The listeners of each observed window by window id.
static OBSERVED: OnceLock<Mutex<HashMap<u32, Vec<WindowListener>>>> = OnceLock::new();

fn observed() -> std::sync::MutexGuard<'static, HashMap<u32, Vec<WindowListener>>> {
    crate::frontend::locked(OBSERVED.get_or_init(Default::default), "observed windows")
}

/// Reports the resize, move, focus and destruction of the window to the web view placement of the adapter and to listener,
/// when one is given. The first observation of a window starts the observation of the native library, which reports each
/// change on the main thread.
pub fn observe(window: u32, listener: Option<WindowListener>) -> Result<(), String> {
    let first = {
        let mut observed = observed();
        let first = !observed.contains_key(&window);
        observed.entry(window).or_default().extend(listener);
        first
    };
    if first {
        let mut failure = std::ptr::null_mut();
        // SAFETY: the callback is a function of the process, which takes no context, and the library writes the failure.
        let done = unsafe {
            main_sp_foreign_top_observe(window, top_changed, std::ptr::null_mut(), &mut failure)
        };
        if let Err(error) = answered("window events", done, failure) {
            observed().remove(&window);
            return Err(error);
        }
    }
    Ok(())
}

/// Reports the destruction of the window to its listeners before its X window is destroyed and ends its observation, so the
/// destruction that the native library reports later reaches no listener.
pub fn report_destroyed(window: u32) {
    let listeners = observed().remove(&window);
    for listener in listeners.iter().flatten() {
        listener(&WindowEvent::Destroyed);
    }
}

/// The call of a change of an observed window, which the native library makes on the main thread inside a dispatch of the GLib
/// main context, which a task of GPUI runs outside an update of the application (main_context.rs), so the change reaches the
/// listeners there at once.
extern "C" fn top_changed(_context: *mut c_void, window: u32, change: c_int) {
    let event = match change {
        RESIZED => WindowEvent::Resized,
        MOVED => WindowEvent::Moved,
        FOCUSED => WindowEvent::Focused(true),
        UNFOCUSED => WindowEvent::Focused(false),
        DESTROYED => WindowEvent::Destroyed,
        other => {
            soksak_host::application_log::log_error(
                "window events",
                format!("window {window}: the native library reported the unknown change {other}"),
            );
            return;
        }
    };
    super::window_changed(window, &event);
    if event == WindowEvent::Destroyed {
        let listeners = observed().remove(&window);
        for listener in listeners.iter().flatten() {
            listener(&event);
        }
        return;
    }
    if let Some(listeners) = observed().get(&window) {
        for listener in listeners {
            listener(&event);
        }
    }
}

/// The parent of a dialog of the toolkit for the X window of a GPUI window: a GtkWindow on the foreign GdkWindow of that X window,
/// which `sp_foreign_top_parent` of the native library makes and never shows. GTK makes a dialog transient only for a GtkWindow,
/// and the X window of a GPUI window belongs to the X connection of GPUI. The release gives the GtkWindow back without destroying
/// the GdkWindow, because GDK destroys a foreign window by sending it the request to close (`foreign_top.h`).
pub(super) struct DialogParent {
    window: gtk::Window,
    released: bool,
}

impl DialogParent {
    pub(super) fn new(xid: u32) -> Result<Self, String> {
        let (mut parent, mut failure) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: the library writes the parent and the failure.
        let done = unsafe { main_sp_foreign_top_parent(xid, &mut parent, &mut failure) };
        answered("dialog parent", done, failure)?;
        // SAFETY: the library made a GtkWindow, which GTK holds as a toplevel until the release; the wrapper takes a reference
        // of its own.
        let window =
            unsafe { gtk::glib::translate::from_glib_none(parent as *mut gtk::ffi::GtkWindow) };
        Ok(Self {
            window,
            released: false,
        })
    }

    /// The GtkWindow for which a dialog is transient.
    pub(super) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Releases the parent through the native library.
    pub(super) fn release(mut self) -> Result<(), String> {
        self.released = true;
        release_parent(&self.window)
    }
}

impl Drop for DialogParent {
    /// Releases a parent that no response released, such as the parent of a panel that did not show; the application log
    /// keeps the error of that release, which no caller receives.
    fn drop(&mut self) {
        if !self.released
            && let Err(error) = release_parent(&self.window)
        {
            soksak_host::application_log::log_error("panel", error);
        }
    }
}

/// Releases window, a parent that `sp_foreign_top_parent` made, once.
fn release_parent(window: &gtk::Window) -> Result<(), String> {
    let mut failure = std::ptr::null_mut();
    // SAFETY: the window is a parent that the library made, which the caller releases once.
    let done = unsafe {
        main_sp_foreign_top_parent_release(
            gtk::glib::object::ObjectType::as_ptr(window).cast(),
            &mut failure,
        )
    };
    answered("dialog parent release", done, failure)
}
