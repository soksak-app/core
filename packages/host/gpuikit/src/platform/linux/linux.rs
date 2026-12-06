//! The Linux implementation of the platform interface of the GPUI framework adapter: GPUI on X11 alone, GTK with the X11
//! backend of GDK, the GLib main context inside the event loop of GPUI, the window operations on the X window of a GPUI window
//! and the wry web views that a child X window of the GPUI window holds (docs/spec/hosts.md#linux-state). A window of this
//! implementation is the X window id of a GPUI window, and the window that the host library reads is the GtkWindow that holds
//! the main web view. The application menu is the menu bar of the native library at the top of the composition window of each
//! GPUI window, the deep links arrive through the session bus, and
//! the folder panel and the save panel are file choosers of GTK that are transient for the GPUI window.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use gpui_kit as gpui;
use gtk::glib::object::ObjectType as _;
use gtk::prelude::{Cast as _, ObjectExt as _, WidgetExt as _};
use raw_window_handle::{HasWindowHandle, RawWindowHandle, XlibWindowHandle};
use soksak_host::framework::{
    AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;
use wry::{Rect, WebContext, WebView, WebViewExtUnix as _};

use super::{Platform, WindowListener};

#[path = "main_context.rs"]
mod main_context;
#[path = "menu.rs"]
pub mod menu;
#[path = "panels.rs"]
mod panels;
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

/// The parent window of a wry web view: the X window id of a GPUI window, given to wry as an Xlib window handle.
///
/// GPUI gives an Xcb window handle, and wry 0.58.2 creates a child web view only from an Xlib window handle, from which it
/// reads only the window id (`new_x11` in `src/webkitgtk/mod.rs`): it opens its own Xlib display through GDK and creates the
/// container window of the web view as a child of that id. An X window id names the same window on every connection to the
/// display, so the id of the Xcb handle is the window of an Xlib handle, and no change of wry is needed.
pub struct ParentWindow(u32);

#[cfg(feature = "test-seam")]
impl ParentWindow {
    /// The X window id of the GPUI window, which the main-thread window test compares with the parent of a panel. Only the
    /// test-seam feature compiles it.
    pub fn id(&self) -> u32 {
        self.0
    }
}

impl HasWindowHandle for ParentWindow {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the window id names a window of the display that GPUI opened and the record holds while it lives.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

/// The parent window of the web views of a GPUI window, whose scale factor the window operations use from then on.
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

/// Builds the web view of builder as a child of parent and places it at bounds.
///
/// wry 0.58.2 sizes the container window of a new child web view with a scale factor that it computes from the size of the
/// screen in millimetres (`scale_factor_from_x11` in `src/webkitgtk/mod.rs`), while GDK and WebKit draw with the scale factor
/// of the GDK display, and `set_bounds` converts with the scale factor of the web view. On a screen whose millimetres do not
/// give 96 dots per inch, such as the default screen of Xvfb, bounds given at the creation make a web view whose size differs
/// from its logical size, so the host places the web view with `set_bounds` after the creation, as it does on macOS.
pub fn build_child(
    builder: wry::WebViewBuilder<'_>,
    parent: &ParentWindow,
    bounds: Rect,
) -> Result<WebView, String> {
    let view = builder
        .build_as_child(parent)
        .map_err(|error| error.to_string())?;
    view.set_bounds(bounds)
        .map_err(|error| format!("bounds: {error}"))?;
    Ok(view)
}

/// The GPUI application on X11 alone, with GTK started on the X11 backend of GDK in the calling thread, which becomes the main
/// thread of both. GPUI selects Wayland when WAYLAND_DISPLAY is set and wry creates a child web view only on X11, so both
/// take the display that DISPLAY names (docs/spec/hosts.md#x11-display).
pub fn application() -> Result<gpui::Application, String> {
    match std::env::var_os("DISPLAY") {
        Some(display) if !display.is_empty() => {}
        _ => {
            return Err("the GPUI host runs on an X11 display, and DISPLAY names none".to_string());
        }
    }
    // GPUI does not start GTK, so the shared native library selects the X11 backend, starts GTK and checks the default display.
    soksak_host::platform::start_display()?;
    // gtk-rs records the start of GTK only in gtk::init, and the wry web views of this adapter call gtk-rs functions that assert
    // it, so the adapter tells gtk-rs that the library started GTK on this thread.
    // SAFETY: the library initialized GTK on the calling thread, which is the main thread of the process.
    unsafe { gtk::set_initialized() };
    Ok(gpui::platform::linux(gpui::WindowingModes::X11))
}

/// The GtkWindow that holds the WebKitWebView of view. wry gives a child web view a GtkWindow whose own `GdkWindow` is the
/// container, reparented into the X window of the GPUI window (`new_x11` in `src/webkitgtk/mod.rs`), so the web view has a
/// GTK top level as in a window of the other hosts.
fn gtk_window(view: &WebView) -> Result<gtk::Window, String> {
    gtk_window_of(&view.webview())
}

/// The GtkWindow that holds webview, or an error when no window holds it: a web view outside a window has no window that the host
/// library reads.
fn gtk_window_of(webview: &webkit2gtk::WebView) -> Result<gtk::Window, String> {
    webview
        .toplevel()
        .ok_or("the web view is in no window")?
        .downcast::<gtk::Window>()
        .map_err(|widget| {
            format!(
                "the top level widget of the web view is a {}, not a window",
                widget.type_().name()
            )
        })
}

/// The GtkWindow of a web view for the main-thread window test. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn gtk_window_for_test(webview: &webkit2gtk::WebView) -> Result<gtk::Window, String> {
    gtk_window_of(webview)
}

unsafe extern "C" {
    fn main_sp_container_window_keyboard(
        window: *mut c_void,
        named: bool,
        error: *mut *mut std::ffi::c_char,
    ) -> bool;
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

/// Makes the GtkWindow of view take the keyboard of its GPUI window whenever a widget in it takes the focus, and at once when
/// named is true (`sp_container_window_keyboard` of `composition_window.h`). GPUI keeps the X input focus of its window on its
/// focus proxy unless `_GPUI_FOCUS_TARGET` names another child window, and the X server gives a key to the focus window alone
/// when the window under the pointer lies outside it, so a web view receives no key of a person until the library names its
/// container (docs/spec/hosts.md#gpuikit-host, K2).
fn follow_keyboard(view: &WebView, named: bool) -> Result<(), String> {
    let window = gtk_window(view)?;
    let mut error = std::ptr::null_mut();
    // SAFETY: the wry web view holds the GtkWindow during the call, and the library writes the error.
    let done =
        unsafe { main_sp_container_window_keyboard(window.as_ptr().cast(), named, &mut error) };
    if error.is_null() {
        return if done {
            Ok(())
        } else {
            Err("keyboard: the native library gave no error text".to_string())
        };
    }
    // SAFETY: the library gives a NUL-terminated text that it allocated with malloc, which is freed once here.
    let text = unsafe { std::ffi::CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    Err(format!("keyboard: {text}"))
}

/// Registers view as the main web view of its window in the shared native library and returns that window, the GtkWindow
/// that holds the web view, which the host library reads as the window of the GPUI window. The shared native library registers
/// the web view in the GtkWindow that it receives, so the X window of the GPUI window, which GTK does not own, is no window of
/// the library. The main web view shows the page workbench, so it takes the keyboard of the GPUI window at once.
pub fn register_main(view: &WebView) -> Result<*mut c_void, String> {
    let gtk_window = gtk_window(view)?;
    // The addresses stay valid after these references drop: the wry web view holds the GtkWindow, which holds the web view.
    let window = gtk_window.as_ptr() as usize;
    let webview = view.webview().as_ptr() as usize;
    soksak_host::platform::current()
        .and_then(|platform| platform.set_main_webview(window, webview))
        .map_err(|error| format!("main webview: {error}"))?;
    follow_keyboard(view, true)?;
    Ok(window as *mut c_void)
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

// The web views.

thread_local! {
    /// The web context of every web view of the process, which holds the scheme handlers, the web process and the website
    /// data, as the configuration of the main web view holds them on macOS. wry gives each web view without a context a new
    /// WebKitWebContext (`WebContext::default` builds one), so the host gives its own.
    static WEB_CONTEXT: RefCell<WebContext> = RefCell::new(WebContext::default());
}

/// The window id of each web view and whether the web view follows the size of its window.
struct Placement {
    window: u32,
    auto_resize: bool,
}

static PLACEMENTS: OnceLock<Mutex<HashMap<usize, Placement>>> = OnceLock::new();

fn placements() -> std::sync::MutexGuard<'static, HashMap<usize, Placement>> {
    crate::frontend::locked(
        PLACEMENTS.get_or_init(Default::default),
        "web view placements",
    )
}

/// Builds a web view of the host as a child of window, at bounds, in the web context of the process. The first web view
/// registers the schemes of the host in the context.
fn build_webview(
    window: u32,
    app: AppHandle,
    label: &str,
    url: String,
    background: Option<Color>,
    bounds: Rect,
) -> Result<*mut WebView, String> {
    let observer = app.clone();
    let view = WEB_CONTEXT.with(|context| {
        let mut context = context.borrow_mut();
        let registered = context.is_custom_protocol_registered("soksak");
        let mut base = wry::WebViewBuilder::new_with_web_context(&mut context);
        if !registered {
            base = crate::frontend::with_schemes(base, app.clone());
        }
        build_child(
            crate::frontend::webview_builder(base, app, label, url, background),
            &ParentWindow(window),
            bounds,
        )
        .map_err(|error| format!("webview {label}: {error}"))
    })?;
    watch_page_process_end(&view, observer, label)?;
    follow_keyboard(&view, false).map_err(|error| format!("webview {label}: {error}"))?;
    let view = Box::into_raw(Box::new(view));
    placements().insert(
        view as usize,
        Placement {
            window,
            auto_resize: false,
        },
    );
    Ok(view)
}

/// Observes the end of the web process of view, which wry does not report, through the host library, and hands each end to
/// the host as the Tauri host does (docs/spec/diagnostics.md): the host writes the error line and loads the page again. The
/// observation ends with the web view.
fn watch_page_process_end(view: &WebView, app: AppHandle, label: &str) -> Result<(), String> {
    let ended_label = label.to_string();
    // The address stays valid while the observation lives, because the observation ends with the web view.
    let address = view.webview().as_ptr() as usize;
    soksak_host::platform::observe_web_process_end(
        address,
        Box::new(move |reason| {
            soksak_host::application_log::log_info(
                "web view process",
                format!("{ended_label}: page process ended: {reason}"),
            );
            match crate::frontend::context(&app, &ended_label) {
                Some((_, webview)) => soksak_host::web_content_process_terminated(&webview),
                None => soksak_host::application_log::log_error(
                    "web view process",
                    format!("{ended_label}: no window holds the web view whose page process ended"),
                ),
            }
        }),
    )
    .map_err(|error| format!("webview {label}: {error}"))
}

/// The bounds of a web view at position with size, in logical pixels.
fn logical_bounds(position: LogicalPosition, size: LogicalSize) -> Rect {
    Rect {
        position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(
            position.x, position.y,
        )),
        size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(size.width, size.height)),
    }
}

/// Places the web views of window that follow its size over the whole window after it changed.
fn window_changed(window: u32, event: &WindowEvent) {
    if *event != WindowEvent::Resized {
        return;
    }
    let size = match foreign_top::size(window) {
        Ok(size) => size,
        Err(error) => {
            soksak_host::application_log::log_error("web view resize", error);
            return;
        }
    };
    let views: Vec<usize> = placements()
        .iter()
        .filter(|(_, placement)| placement.window == window && placement.auto_resize)
        .map(|(view, _)| *view)
        .collect();
    for view in views {
        let bounds = logical_bounds(LogicalPosition::new(0.0, 0.0), size);
        if let Err(error) = unsafe { (*(view as *mut WebView)).set_bounds(bounds) } {
            soksak_host::application_log::log_error("web view resize", error.to_string());
        }
    }
}

/// Closes a web view of the host and frees it.
///
/// The drop of the wry web view destroys its `GtkWindow`, which owns the `GdkWindow` of the container, so GTK destroys the
/// widgets, the `GdkWindow`s and the container X window itself, and the X window of the GPUI window stays as it was.
fn close_webview(view: *mut WebView) {
    placements().remove(&(view as usize));
    // SAFETY: view is a web view that build_webview boxed, and its caller gives it up here.
    drop(unsafe { Box::from_raw(view) });
}

/// The X windows of the GPUI windows that end_window ends, until their GPUI window is removed.
static ENDING: OnceLock<Mutex<std::collections::HashSet<u32>>> = OnceLock::new();

/// Ends the GPUI window whose X window is window after its closing hook allowed its close, while GPUI still holds the
/// window, and returns false, so GPUI keeps the window until remove removes it.
///
/// GPUI destroys its X window when it removes the window, and the X server destroys the containers of the web views, child
/// windows of that X window, with it. GDK did not destroy them, so it warns about each `GdkWindow` in them, and a later
/// destruction of a container or of a widget in it through Xlib or GDK names a window that no longer exists and ends the
/// process with the X error `BadWindow`. The adapter therefore reports the destruction to the listeners of the window first,
/// while its web views exist, as AppKit reports the close of a window before it closes it. The host library queues the end
/// of the natives of the window on the main-thread queue of the shared native library, which runs its work in order, so
/// the adapter queues after it the close of the web views that views gives and then remove. GDK and GPUI send their
/// requests on connections of their own, and Xlib holds the requests of GDK in its buffer, so the X server could run the
/// destruction of GPUI before the requests of the close; the close therefore ends with a round trip of GDK
/// (`gdk_display_sync`), after which the X server has run every request of the close. The queue attaches its source to the
/// GLib main context, and GPUI calls the closing hook and a task calls this function outside a dispatch of that context, so
/// GLib does not wake the context for the source; the adapter wakes it after the queue, and the close runs without waiting
/// for another event of the context.
pub fn end_window(
    window: u32,
    views: Box<dyn FnOnce() -> Vec<*mut WebView>>,
    remove: Box<dyn FnOnce() + Send>,
) -> bool {
    let first = crate::frontend::locked(ENDING.get_or_init(Default::default), "ending windows")
        .insert(window);
    if !first {
        // A second close request of a window that ends keeps it for the removal that the first request queued.
        return false;
    }
    foreign_top::report_destroyed(window);
    let views: Vec<usize> = views().into_iter().map(|view| view as usize).collect();
    let end = move || {
        for view in views {
            close_webview(view as *mut WebView);
        }
        if let Err(error) = end_composition(window) {
            soksak_host::application_log::log_error("window close", error);
        }
        match gtk::gdk::Display::default() {
            Some(display) => display.sync(),
            None => soksak_host::application_log::log_error("window close", "GDK has no display"),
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
                    format!("the close of the web views is not queued: {error}"),
                );
            }
            main_context::wake();
        }
        // Without the shared native library no end of natives was queued, so the web views close at once.
        Err(error) => {
            soksak_host::application_log::log_error("window close", error);
            end();
        }
    }
    false
}

fn window_of(view: *mut WebView) -> Result<u32, String> {
    placements()
        .get(&(view as usize))
        .map(|placement| placement.window)
        .ok_or_else(|| "the web view is not a web view of the host".to_string())
}

impl Platform for Linux {
    fn application(&self) -> Result<gpui::Application, String> {
        application()
    }

    fn start_main_context(&self, cx: &mut gpui::App) -> Result<(), String> {
        start_main_context(cx)
    }

    fn wake_main_context(&self) {
        main_context::wake();
    }

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        parent_window(window).map(|parent| parent.0 as usize as *mut c_void)
    }

    /// A window on Linux holds the composition window of the native library and no main web view (K2).
    fn main_page(&self) -> bool {
        false
    }

    fn composition_window(
        &self,
        window: &gpui::Window,
        inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String> {
        composition_window(&parent_window(window)?, inset)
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

    fn end_window(
        &self,
        window: *mut c_void,
        views: Box<dyn FnOnce() -> Vec<*mut WebView>>,
        remove: Box<dyn FnOnce() + Send>,
    ) -> bool {
        end_window(xid(window), views, remove)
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
        foreign_top::observe(xid(window), Some(listener))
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

    fn main_webview(
        &self,
        window: &gpui::Window,
        app: AppHandle,
        label: &str,
        address: String,
        background: Option<Color>,
    ) -> Result<*mut WebView, String> {
        let window = parent_window(window)?.0;
        let size = foreign_top::size(window)?;
        let view = build_webview(
            window,
            app,
            label,
            address,
            background,
            logical_bounds(LogicalPosition::new(0.0, 0.0), size),
        )?;
        if let Err(error) = register_main(unsafe { &*view }) {
            self.close_webview(view);
            return Err(error);
        }
        Ok(view)
    }

    fn add_child(
        &self,
        main: *mut WebView,
        label: String,
        url: url::Url,
        background: Option<Color>,
        focused: bool,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> Result<*mut WebView, String> {
        let view = build_webview(
            window_of(main)?,
            crate::app(),
            &label,
            url.to_string(),
            background,
            logical_bounds(position, size),
        )?;
        if focused {
            unsafe { (*view).focus() }
                .map_err(|error| format!("webview {label}: focus: {error}"))?;
        }
        Ok(view)
    }

    fn close_webview(&self, view: *mut WebView) {
        close_webview(view);
    }

    /// The WebKitWebView, its WebKitUserContentManager and the GtkWindow that holds the web view, the window that the host
    /// library reads.
    fn platform_webview(&self, view: *mut WebView) -> Result<PlatformWebview, String> {
        window_of(view)?;
        let window = gtk_window(unsafe { &*view })?;
        let webview = unsafe { (*view).webview() };
        let manager = webkit2gtk::WebViewExt::user_content_manager(&webview)
            .ok_or("the web view has no user content manager")?;
        // The pointers are borrowed: the wry web view holds the WebKitWebView, and the web view holds its manager.
        Ok(PlatformWebview {
            webview: webview.as_ptr().cast(),
            controller: manager.as_ptr().cast(),
            window: window.as_ptr().cast(),
        })
    }

    fn set_webview_auto_resize(&self, view: *mut WebView, auto_resize: bool) -> Result<(), String> {
        let window = {
            let mut placements = placements();
            let placement = placements
                .get_mut(&(view as usize))
                .ok_or("the web view is not a web view of the host")?;
            placement.auto_resize = auto_resize;
            placement.window
        };
        if auto_resize {
            foreign_top::observe(window, None)?;
        }
        Ok(())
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
