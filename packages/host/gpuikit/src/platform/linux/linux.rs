//! The Linux implementation of the platform interface of the GPUI framework adapter: GPUI on X11 alone, GTK with the X11
//! backend of GDK, the GLib main context inside the event loop of GPUI, the window operations on the X window of a GPUI window
//! and the composition window of the native library inside it (docs/spec/hosts.md#linux-state). A window of this implementation
//! is the X window id of a GPUI window, and the window that the host library reads is its composition window; Linux has no main
//! page. The application menu is the menu bar of the native library at the top of the composition window of each GPUI window, the
//! deep links arrive through the session bus, and the folder panel and the save panel are file choosers of GTK that are transient
//! for the GPUI window.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use gpui_kit as gpui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use soksak_host::framework::{AppHandle, LogicalPosition, LogicalSize};
use soksak_host::menu::Menu;

use super::{MainPage, Platform, WindowListener};

#[path = "main_context.rs"]
mod main_context;
#[path = "menu.rs"]
pub mod menu;
#[path = "panels.rs"]
mod panels;
#[path = "top_layer.rs"]
mod top_layer;
// The main-thread window test reads and changes the GPUI window through these operations; only the test-seam feature exposes them.
#[path = "foreign_top.rs"]
#[cfg(feature = "test-seam")]
pub mod foreign_top;
#[path = "foreign_top.rs"]
#[cfg(not(feature = "test-seam"))]
mod foreign_top;

/// The Linux implementation of the platform interface.
pub(crate) struct Linux;

/// Returns the Linux implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Linux
}

/// The X window id of a window of this implementation.
fn xid(window: *mut c_void) -> u32 {
    window as usize as u32
}

/// The X window id of a GPUI window, the parent of its composition window and of its panels.
pub struct ParentWindow(u32);

#[cfg(feature = "test-seam")]
impl ParentWindow {
    /// The X window id of the GPUI window, which the main-thread window test compares with the parent of a panel. Only the
    /// test-seam feature compiles it.
    pub fn id(&self) -> u32 {
        self.0
    }
}

/// The parent window of the composition window and the panels of a GPUI window, whose scale factor the window operations use
/// from then on.
pub fn parent_window(window: &gpui::Window) -> Result<ParentWindow, String> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| format!("the GPUI window has no window handle: {error}"))?;
    let RawWindowHandle::Xcb(handle) = handle.as_raw() else {
        return Err("the GPUI window is not an X11 window".to_string());
    };
    let id = handle.window.get();
    foreign_top::set_scale(id, f64::from(window.scale_factor()));
    Ok(ParentWindow(id))
}

/// The GPUI application on X11 alone, with GTK started on the X11 backend of GDK in the calling thread, which becomes the main
/// thread of both. GPUI selects Wayland when WAYLAND_DISPLAY is set and the composition window lies inside the X window of a GPUI
/// window, so both take the display that DISPLAY names (docs/spec/hosts.md#x11-display).
pub fn application() -> Result<gpui::Application, String> {
    application_with_assets(crate::workbench::WorkbenchAssets::default())
}

fn application_with_assets(
    assets: crate::workbench::WorkbenchAssets,
) -> Result<gpui::Application, String> {
    match std::env::var_os("DISPLAY") {
        Some(display) if !display.is_empty() => {}
        _ => {
            return Err("the GPUI host runs on an X11 display, and DISPLAY names none".to_string());
        }
    }
    // default: a second application of the same process, as in a test, keeps the provider that the first gave.
    let _ = soksak_host::top_layer::provide(&top_layer::LinuxTopLayer);
    // GPUI does not start GTK, so the shared native library selects the X11 backend, starts GTK and checks the default display.
    soksak_host::platform::start_display()?;
    Ok(gpui::platform::linux(gpui::WindowingModes::X11).with_assets(assets))
}

unsafe extern "C" {
    fn main_sp_composition_window_open(
        gpui: std::ffi::c_ulong,
        inset: Inset,
        context: *mut c_void,
        error: *mut *mut std::ffi::c_char,
    ) -> *mut c_void;
    fn main_sp_composition_window_close(
        window: *mut c_void,
        error: *mut *mut std::ffi::c_char,
    ) -> bool;
    fn free(pointer: *mut c_void);
}

/// The text of the error that a function of the native library wrote, which this call frees, after prefix; a call that wrote none
/// names that.
fn native_error(prefix: &str, error: *mut std::ffi::c_char) -> String {
    if error.is_null() {
        return format!("{prefix}: the native library gave no error text");
    }
    // SAFETY: the library gives a NUL-terminated text that it allocated with malloc, which is freed once here.
    let text = unsafe { std::ffi::CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    format!("{prefix}: {text}")
}

/// The call of the top inset of a composition window (`sp_composition_window_inset` of `composition_window.h`).
type Inset = extern "C" fn(context: *mut c_void, inset: f64);

/// The receiver of the top inset of a composition window, which the adapter holds with its window.
type InsetReceiver = Box<dyn Fn(f64)>;

/// The top inset of a composition window, which the library reports on the worker, the calling thread of the main thread.
extern "C" fn inset_reported(context: *mut c_void, inset: f64) {
    // SAFETY: context is the receiver that `composition_window` boxed, which lives until the close of its window.
    let receiver = unsafe { &*context.cast::<InsetReceiver>() };
    receiver(inset);
}

/// An open composition window: the GtkWindow of the library and the receiver of its top inset, which lives until the close.
struct Composition {
    window: *mut c_void,
    inset: *mut InsetReceiver,
}

thread_local! {
    /// The composition window of each GPUI window by the X window id of the GPUI window, which the adapter holds until the GPUI
    /// window ends (`end_window`).
    static COMPOSITIONS: RefCell<HashMap<u32, Composition>> = RefCell::new(HashMap::new());
}

/// The X window id of the GPUI window whose composition window is composition, the window that the host library reads.
pub(super) fn gpui_of_composition(composition: *mut c_void) -> Option<u32> {
    COMPOSITIONS.with(|compositions| {
        compositions
            .borrow()
            .iter()
            .find(|(_, open)| open.window == composition)
            .map(|(gpui, _)| *gpui)
    })
}

/// Creates the composition window of the GPUI window parent through the native library and returns it, the GtkWindow that the host
/// library reads as the window of the GPUI window (docs/spec/hosts.md#gpuikit-decisions, K2). The library reads the focus proxy that
/// GPUI names in `_GPUI_FOCUS_PROXY`, and a GPUI window without one fails the creation. The menu bar of the application goes to the
/// top of the box of the composition window, and inset receives the height at which GTK places the composition below the bar each
/// time GTK lays out the window, which the root of the workbench takes as its top inset, so the window points of the workbench and
/// of the composition agree.
pub fn composition_window(
    parent: &ParentWindow,
    inset: Box<dyn Fn(f64)>,
) -> Result<*mut c_void, String> {
    let receiver = Box::into_raw(Box::new(inset));
    let mut error = std::ptr::null_mut();
    // SAFETY: the receiver lives until the close of the window, after which the library reports no inset, and the library writes
    // the error when it returns no window.
    let window = unsafe {
        main_sp_composition_window_open(
            std::ffi::c_ulong::from(parent.0),
            inset_reported,
            receiver.cast(),
            &mut error,
        )
    };
    if window.is_null() {
        // SAFETY: the library opened no window, so it holds no pointer to the receiver.
        drop(unsafe { Box::from_raw(receiver) });
        return Err(native_error("composition window", error));
    }
    COMPOSITIONS.with(|compositions| {
        compositions.borrow_mut().insert(
            parent.0,
            Composition {
                window,
                inset: receiver,
            },
        )
    });
    Ok(window)
}

/// Destroys the composition window of the GPUI window whose X window is window, before GPUI destroys its X window, under which GDK
/// would lose the X window of the composition window.
fn end_composition(window: u32) -> Result<(), String> {
    let Some(composition) =
        COMPOSITIONS.with(|compositions| compositions.borrow_mut().remove(&window))
    else {
        return Ok(());
    };
    let mut error = std::ptr::null_mut();
    // SAFETY: the window ends with its GPUI window, and the host library ended the natives in it before this step.
    let closed = unsafe { main_sp_composition_window_close(composition.window, &mut error) };
    // SAFETY: the close destroyed the window and its native view, so the library reports no further inset; a refused close
    // leaves a window that is no composition window, which reports none either.
    drop(unsafe { Box::from_raw(composition.inset) });
    if closed {
        return Ok(());
    }
    Err(native_error("composition window", error))
}

/// Runs the GLib main context of GTK inside the event loop of GPUI.
pub fn start_main_context(cx: &mut gpui::App) -> Result<(), String> {
    main_context::start(cx)
}

// The panels.

/// Shows the folder panel with title for window and returns at once; the panel gives answer the chosen folder, or `None` when
/// the person cancels.
pub fn choose_folder(window: &ParentWindow, title: &str, answer: super::PanelAnswer) {
    panels::choose_folder(window.0, title, answer);
}

/// Shows the save panel for window with name in directory and returns at once; the panel gives answer the chosen path, or
/// `None` when the person cancels.
pub fn save_file(
    window: &ParentWindow,
    name: &str,
    directory: Option<PathBuf>,
    answer: super::PanelAnswer,
) {
    panels::save_file(window.0, name, directory, answer);
}

/// The X windows of the GPUI windows that end_window ends, until their GPUI window is removed.
static ENDING: OnceLock<Mutex<std::collections::HashSet<u32>>> = OnceLock::new();

/// Ends the GPUI window whose X window is window after its closing hook allowed its close, while GPUI still holds the
/// window, and returns false, so GPUI keeps the window until remove removes it.
///
/// GPUI destroys its X window when it removes the window, and the X server destroys the X window of the composition window, a
/// child window of that X window, with it. GDK did not destroy it, so it warns about each `GdkWindow` in it, and a later
/// destruction of the composition window or of a widget in it through Xlib or GDK names a window that no longer exists and ends
/// the process with the X error `BadWindow`. The adapter therefore reports the destruction to the listeners of the window first,
/// while its composition window exists, as AppKit reports the close of a window before it closes it. The host library queues the
/// end of the natives of the window on the main-thread queue of the shared native library, which runs its work in order, so
/// the adapter queues after it the close of the composition window and then remove. GDK and GPUI send their
/// requests on connections of their own, and Xlib holds the requests of GDK in its buffer, so the X server could run the
/// destruction of GPUI before the requests of the close; the close of the library therefore ends with a round trip of GDK
/// (`gdk_display_sync`), after which the X server has run every request of the close. The queue attaches its source to the
/// GLib main context, and GPUI calls the closing hook and a task calls this function outside a dispatch of that context, so
/// GLib does not wake the context for the source; the adapter wakes it after the queue, and the close runs without waiting
/// for another event of the context.
pub fn end_window(window: u32, remove: Box<dyn FnOnce() + Send>) -> bool {
    let first = crate::frontend::locked(ENDING.get_or_init(Default::default), "ending windows")
        .insert(window);
    if !first {
        // A second close request of a window that ends keeps it for the removal that the first request queued.
        return false;
    }
    foreign_top::report_destroyed(window);
    let end = move || {
        if let Err(error) = end_composition(window) {
            soksak_host::application_log::log_error("window close", error);
        }
        crate::frontend::locked(ENDING.get_or_init(Default::default), "ending windows")
            .remove(&window);
        remove();
    };
    match soksak_host::platform::current() {
        Ok(platform) => {
            if let Err(error) = platform.enqueue_ui(Box::new(end)) {
                soksak_host::application_log::log_error(
                    "window close",
                    format!("the close of the composition window is not queued: {error}"),
                );
            }
            main_context::wake();
        }
        // Without the shared native library no end of natives was queued, so the composition window closes at once.
        Err(error) => {
            soksak_host::application_log::log_error("window close", error);
            end();
        }
    }
    false
}

impl Platform for Linux {
    fn application(&self, assets: crate::workbench::WorkbenchAssets) -> Result<gpui::Application, String> {
        application_with_assets(assets)
    }

    fn start_main_context(&self, cx: &mut gpui::App) -> Result<(), String> {
        start_main_context(cx)
    }

    fn wake_main_context(&self) {
        main_context::wake();
    }

    /// A WebKitGTK web view holds its web process for as long as the web view lives, so a closed web view holds nothing more.
    fn end_application(&self) {}

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        parent_window(window).map(|parent| parent.0 as usize as *mut c_void)
    }

    /// A window on Linux holds the composition window of the native library and no main web view (K2).
    fn main_page(&self) -> Option<&'static dyn MainPage> {
        None
    }

    fn composition_window(
        &self,
        window: &gpui::Window,
        inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String> {
        let parent = parent_window(window)?;
        // The top layer of the window covers the whole GPUI window, so it takes the top inset of the composition too.
        let gpui = parent.0;
        let inset = Box::new(move |top: f64| {
            top_layer::set_inset(gpui, top);
            inset(top);
        });
        composition_window(&parent, inset)
    }

    fn title(&self, window: *mut c_void) -> Result<String, String> {
        foreign_top::title(xid(window))
    }

    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String> {
        foreign_top::set_title(xid(window), title)
    }

    fn focus_window(&self, window: *mut c_void) -> Result<(), String> {
        foreign_top::focus(xid(window))
    }

    fn is_focused(&self, window: *mut c_void) -> Result<bool, String> {
        foreign_top::is_focused(xid(window))
    }

    fn close_window(&self, window: *mut c_void) -> Result<(), String> {
        foreign_top::close(xid(window))
    }

    fn end_window(&self, window: *mut c_void, remove: Box<dyn FnOnce() + Send>) -> bool {
        end_window(xid(window), remove)
    }

    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String> {
        foreign_top::scale(xid(window))
    }

    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String> {
        foreign_top::size(xid(window))
    }

    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String> {
        foreign_top::position(xid(window))
    }

    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String> {
        foreign_top::set_size(xid(window), size)
    }

    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
        foreign_top::set_position(xid(window), position)
    }

    fn maximize(&self, window: *mut c_void) -> Result<(), String> {
        foreign_top::set_maximized(xid(window), true)
    }

    fn unmaximize(&self, window: *mut c_void) -> Result<(), String> {
        foreign_top::set_maximized(xid(window), false)
    }

    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String> {
        foreign_top::is_maximized(xid(window))
    }

    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String> {
        foreign_top::is_fullscreen(xid(window))
    }

    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String> {
        foreign_top::is_minimized(xid(window))
    }

    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String> {
        foreign_top::observe(xid(window), listener)
    }

    /// The window events of Linux are the X events of the window, which `observe_window` reads through the foreign top-level
    /// window functions, so GPUI is not observed.
    fn watch_window(
        &self,
        _native: *mut c_void,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<crate::Shell>,
    ) {
    }

    /// Installs the menu bar and then binds the keys of its items in GPUI in a task of the service, because the setup of the
    /// library installs the menu inside the start callback of GPUI, where the application cannot be updated again.
    fn set_menu(&self, app: &AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        let app = app.clone();
        menu::set_menu(menus, move |id| {
            if id == "quit" {
                app.quit();
            } else {
                soksak_host::menu_event(&app, id);
            }
        })?;
        crate::service::post(Box::new(|cx| {
            if let Err(error) = menu::bind_keys(cx) {
                soksak_host::application_log::log_error("menu", error);
            }
        }))
    }

    /// Installs the launcher actions of the application identifier of the build, the Dock menu of Linux, through the host
    /// platform operation, as the other hosts install them (docs/spec/hosts.md#launcher-actions); its application passes the
    /// deep links of the desktop to open_link (docs/spec/hosts.md#linux-deep-links).
    fn install_dock(
        &self,
        new_window_title: &str,
        new_window: Box<dyn Fn()>,
        open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String> {
        soksak_host::platform::current()?.install_dock_menu(
            soksak_sok::identity::identity(),
            new_window_title,
            new_window,
            open_link,
        )
    }

    fn choose_folder(&self, window: *mut c_void, title: &str, answer: super::PanelAnswer) {
        choose_folder(&ParentWindow(xid(window)), title, answer);
    }

    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
        answer: super::PanelAnswer,
    ) {
        save_file(&ParentWindow(xid(window)), name, directory, answer);
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/linux/linux_test.rs"]
mod linux_test;
