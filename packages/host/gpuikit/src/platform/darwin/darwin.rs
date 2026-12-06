//! The macOS implementation of the platform interface of the GPUI framework adapter: the NSWindow operations of the port, the
//! wry web views with the soksak and app schemes in the content view of an NSWindow, the window notifications, the
//! application menu, the panels and the Apple event deep links. The adapter calls AppKit only through the functions of the
//! native library (`framework_window.h`, `framework_menu.h`, `framework_panel.h` and `framework_link.h`), which take the
//! NSWindow, NSView and WKWebView pointers that GPUI and wry give (docs/spec/hosts.md#gpuikit-host).

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::{Mutex, OnceLock};

use gpui_kit as gpui;
use raw_window_handle::{AppKitWindowHandle, HasWindowHandle, RawWindowHandle};
use soksak_host::framework::{
    self as port, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;
use wry::{Rect, WebView, WebViewBuilderExtMacos, WebViewExtMacOS};

use super::{Platform, WindowListener};

#[path = "menu.rs"]
mod menu;
pub use menu::{MENU_COMMAND, MENU_CONTROL, MENU_OPTION, MENU_SHIFT, key_equivalent};

/// The state of a window that `sp_framework_window_read` writes (`sp_framework_window_state` of `framework_window.h`).
#[repr(C)]
#[derive(Default)]
struct State {
    frame: [f64; 4],
    screen: [f64; 4],
    has_screen: bool,
    content: [f64; 2],
    scale: f64,
    key: bool,
    zoomed: bool,
    fullscreen: bool,
    minimized: bool,
}

/// The window events of `sp_framework_windows_observe` (`framework_window.h`), each with the port event that it reports.
const WINDOW_EVENTS: [(c_int, WindowEvent); 5] = [
    (0, WindowEvent::Resized),
    (1, WindowEvent::Moved),
    (2, WindowEvent::Focused(true)),
    (3, WindowEvent::Focused(false)),
    (4, WindowEvent::Destroyed),
];

type Changed = extern "C" fn(context: *mut c_void, window: *mut c_void, event: c_int);
type Opened = extern "C" fn(context: *mut c_void, url: *const c_char);

unsafe extern "C" {
    fn sp_framework_window_read(
        window: *mut c_void,
        state: *mut State,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_title(
        window: *mut c_void,
        title: *mut *mut c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_set_title(
        window: *mut c_void,
        title: *const c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_focus(window: *mut c_void, failure: *mut *mut c_char) -> bool;
    fn sp_framework_window_close(window: *mut c_void, failure: *mut *mut c_char) -> bool;
    fn sp_framework_window_set_size(
        window: *mut c_void,
        width: f64,
        height: f64,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_set_origin(
        window: *mut c_void,
        x: f64,
        y: f64,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_zoom(
        window: *mut c_void,
        zoomed: bool,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_content_view(
        window: *mut c_void,
        view: *mut *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_view_window(
        view: *mut c_void,
        window: *mut *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_view_autoresize(
        view: *mut c_void,
        resize: bool,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_webview_configuration(
        webview: *mut c_void,
        configuration: *mut *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_windows_observe(
        changed: Changed,
        context: *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_window_event_notification(event: c_int) -> *const c_char;
    fn sp_framework_deep_links_handle(
        opened: Opened,
        context: *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_choose_folder(
        window: *mut c_void,
        title: *const c_char,
        path: *mut *mut c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_save_file(
        window: *mut c_void,
        name: *const c_char,
        directory: *const c_char,
        path: *mut *mut c_char,
        failure: *mut *mut c_char,
    ) -> bool;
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

/// Runs a call of the native library that returns done and sets failure, and puts what before its error.
fn native(what: &str, call: impl FnOnce(*mut *mut c_char) -> bool) -> Result<(), String> {
    let mut failure: *mut c_char = std::ptr::null_mut();
    let done = call(&mut failure);
    match (done, failure.is_null()) {
        (true, true) => Ok(()),
        (_, false) => Err(format!("{what}: {}", owned_text(failure))),
        (false, true) => Err(format!("{what}: the native library gave no error text")),
    }
}

/// A text for the native library; a text with a NUL byte is an error.
fn c_text(text: &str, what: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| format!("the {what} contains a NUL byte"))
}

/// The macOS implementation of the platform interface.
pub(crate) struct Darwin;

/// Returns the macOS implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Darwin
}

/// The parent view of a web view of the adapter, which gives the raw window handle of wry.
struct ParentView(*mut c_void);

impl HasWindowHandle for ParentView {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        // default: the adapter creates a web view only with a view that it just read from a live window.
        let view = std::ptr::NonNull::new(self.0).expect("the parent view is not null");
        let raw = RawWindowHandle::AppKit(AppKitWindowHandle::new(view));
        // default: the handle of a real AppKit view is always borrowable.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

/// The state of the window.
fn read(window: *mut c_void) -> Result<State, String> {
    let mut state = State::default();
    native("window", |failure| unsafe {
        sp_framework_window_read(window, &mut state, failure)
    })?;
    Ok(state)
}

/// The frame of the screen of the window, or of the main screen for a window that no screen holds.
fn screen(state: &State) -> Result<[f64; 4], String> {
    if !state.has_screen {
        return Err("the window has no screen and the system has no main screen".to_string());
    }
    Ok(state.screen)
}

/// The raw NSWindow of a GPUI window, whose content view holds the web views of the host.
fn ns_window_of(window: &gpui::Window) -> Result<*mut c_void, String> {
    let handle =
        HasWindowHandle::window_handle(window).expect("the GPUI window has a raw handle");
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("the window is not an AppKit window".to_string());
    };
    window_pointer(handle.ns_view.as_ptr())
}

/// The raw NSWindow of an NSView, or an error when the view is not in a window: a view outside a window has no content view
/// for the web views of the host. The adapter keeps the reference that the library gives, so the address stays valid.
fn window_pointer(view: *mut c_void) -> Result<*mut c_void, String> {
    let mut window = std::ptr::null_mut();
    native("window", |failure| unsafe {
        sp_framework_view_window(view, &mut window, failure)
    })?;
    Ok(window)
}

/// The window pointer of an NSView for the main-thread window test. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn window_pointer_for_test(view: *mut c_void) -> Result<*mut c_void, String> {
    window_pointer(view)
}

/// The content view of a window.
fn content_view(window: *mut c_void) -> Result<*mut c_void, String> {
    let mut view = std::ptr::null_mut();
    native("content view", |failure| unsafe {
        sp_framework_window_content_view(window, &mut view, failure)
    })?;
    Ok(view)
}

/// The size of the content of the window, in points.
fn content_size(window: *mut c_void) -> Result<LogicalSize, String> {
    let state = read(window)?;
    Ok(LogicalSize::new(state.content[0], state.content[1]))
}

// The web view operations of the port.

/// The address of an object that wry gives with a reference. The reference is kept, so the native handles of the port stay
/// valid as long as the process runs.
fn kept<T: std::ops::Deref<Target: Sized>>(object: T) -> *mut c_void {
    // The pointer is the address of the object that the reference points to, which Deref gives, not the address of the
    // reference itself.
    let pointer = std::ptr::from_ref(std::ops::Deref::deref(&object))
        .cast_mut()
        .cast::<c_void>();
    std::mem::forget(object);
    pointer
}

/// The raw WKWebView of a wry web view.
fn raw_wk(view: *mut WebView) -> *mut c_void {
    kept(unsafe { (*view).webview() })
}

/// The raw NSWindow of the window of a wry web view.
fn raw_window(view: *mut WebView) -> *mut c_void {
    kept(unsafe { (*view).ns_window() })
}

fn set_webview_auto_resize(view: *mut WebView, auto_resize: bool) -> Result<(), String> {
    let webview = raw_wk(view);
    native("webview autoresizing", |failure| unsafe {
        sp_framework_view_autoresize(webview, auto_resize, failure)
    })
}

/// The native handles of a wry web view.
fn platform_webview(view: *mut WebView) -> PlatformWebview {
    PlatformWebview {
        webview: raw_wk(view),
        controller: kept(unsafe { (*view).manager() }),
        window: raw_window(view),
    }
}

/// Creates the main web view of the window in the GPUI window at the page address address and registers it as the main web
/// view of the native window.
fn main_webview(
    window: &gpui::Window,
    app: port::AppHandle,
    label: &str,
    address: String,
    background: Option<port::Color>,
) -> Result<*mut WebView, String> {
    let ns_window = ns_window_of(window)?;
    let parent = ParentView(content_view(ns_window)?);
    let content = content_size(ns_window)?;
    let view = build_webview(parent, app, label, address, background, true, None)?;
    let platform = soksak_host::platform::current()?;
    platform
        .set_main_webview(ns_window as usize, raw_wk(view) as usize)
        .map_err(|error| format!("main webview: {error}"))?;
    unsafe {
        (*view).set_bounds(Rect {
            position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(0.0, 0.0)),
            size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(
                content.width,
                content.height,
            )),
        })
    }
    .map_err(|error| format!("main webview: {error}"))?;
    Ok(view)
}

/// Adds a child web view to the window of the main web view main, with the configuration that the main web view
/// built.
fn add_child(
    main: *mut WebView,
    label: String,
    url: url::Url,
    background: Option<port::Color>,
    focused: bool,
    position: LogicalPosition,
    size: LogicalSize,
) -> Result<*mut WebView, String> {
    let app = crate::app();
    let parent = ParentView(content_view(raw_window(main))?);
    let webview = raw_wk(main);
    let mut configuration = std::ptr::null_mut();
    native("webview configuration", |failure| unsafe {
        sp_framework_webview_configuration(webview, &mut configuration, failure)
    })?;
    let view = build_webview(
        parent,
        app,
        &label,
        url.to_string(),
        background,
        focused,
        Some(configuration),
    )?;
    unsafe {
        (*view).set_bounds(Rect {
            position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(
                position.x, position.y,
            )),
            size: wry::dpi::Size::Logical(wry::dpi::LogicalSize::new(size.width, size.height)),
        })
    }
    .map_err(|error| format!("webview {label}: {error}"))?;
    Ok(view)
}

/// The owning reference of objc2 (`Retained`) that a parameter of wry takes, made from a pointer that holds one reference,
/// which the result owns. objc2 declares `Retained` `#[repr(transparent)]` over the non-null pointer of its object, so the two
/// have one layout; the size check refuses any other target type.
///
/// # Safety
///
/// `R` is the `Retained` of the class of the object, and the caller gives up the reference that the pointer holds.
unsafe fn retained<R>(object: std::ptr::NonNull<c_void>) -> R {
    assert_eq!(
        std::mem::size_of::<R>(),
        std::mem::size_of::<std::ptr::NonNull<c_void>>(),
        "an owning reference of objc2 is one pointer"
    );
    // SAFETY: the caller states the type, and the size check holds the layout of one pointer.
    unsafe { std::mem::transmute_copy::<std::ptr::NonNull<c_void>, R>(&object) }
}

/// Builds one web view of the host in the parent view: the web view of the shared builder, which takes the first mouse click
/// of an inactive window and, for a child, the shared configuration of the main web view, a WKWebViewConfiguration with the
/// reference that `sp_framework_webview_configuration` gave.
#[allow(clippy::too_many_arguments)]
fn build_webview(
    parent: ParentView,
    app: port::AppHandle,
    label: &str,
    url: String,
    background: Option<port::Color>,
    focused: bool,
    shared: Option<*mut c_void>,
) -> Result<*mut WebView, String> {
    let base = crate::frontend::with_schemes(wry::WebViewBuilder::new(), app.clone());
    let mut builder = crate::frontend::webview_builder(base, app, label, url, background)
        .with_accept_first_mouse(true);
    if let Some(configuration) = shared {
        let configuration = std::ptr::NonNull::new(configuration)
            .ok_or_else(|| format!("webview {label}: the shared configuration is missing"))?;
        // SAFETY: the parameter type of with_webview_configuration is the Retained of objc2, which owns one reference of the
        // object, and the library gave this reference to the adapter, which passes it on once.
        builder = builder.with_webview_configuration(unsafe { retained(configuration) });
    }
    let view = builder
        .build_as_child(&parent)
        .map_err(|error| format!("webview {label}: {error}"))?;
    if !focused {
        view.focus()
            .map_err(|error| format!("webview {label}: focus: {error}"))?;
    }
    Ok(Box::into_raw(Box::new(view)))
}

// The window notifications of the port.

/// The listeners of the window events of each window, by the address of its NSWindow.
static LISTENERS: OnceLock<Mutex<HashMap<usize, Vec<WindowListener>>>> = OnceLock::new();

/// Whether the observation of the window events of the process started. One observation reports every window, so the
/// adapter starts it once.
static OBSERVING: Mutex<bool> = Mutex::new(false);

/// The AppKit notification of each window event that the adapter observes, with the port event that it reports.
pub fn window_notifications() -> Vec<(String, WindowEvent)> {
    WINDOW_EVENTS
        .iter()
        .map(|(number, event)| {
            let name = unsafe { sp_framework_window_event_notification(*number) };
            assert!(
                !name.is_null(),
                "the native library names window event {number}"
            );
            // SAFETY: the name is a constant text of the library.
            let name = unsafe { CStr::from_ptr(name) }
                .to_string_lossy()
                .into_owned();
            (name, *event)
        })
        .collect()
}

/// Reports a window event of the native observation to the listeners of its window.
extern "C" fn window_changed(_context: *mut c_void, window: *mut c_void, number: c_int) {
    let Some((_, event)) = WINDOW_EVENTS.iter().find(|(known, _)| *known == number) else {
        soksak_host::application_log::log_error(
            "window events",
            format!("the native library reported unknown window event {number}"),
        );
        return;
    };
    fire(window as usize, event);
}

/// Adds the listener of the resize, move, key and close events of the window, and starts the observation of the window events
/// of the process before the first listener. The listeners live as long as the window; a listener that ends leaves its calls
/// unused.
fn observe_window(window: *mut c_void, listener: WindowListener) -> Result<(), String> {
    let mut observing = crate::frontend::locked(&OBSERVING, "window observation");
    if !*observing {
        native("window observation", |failure| unsafe {
            sp_framework_windows_observe(window_changed, std::ptr::null_mut(), failure)
        })?;
        *observing = true;
    }
    crate::frontend::locked(LISTENERS.get_or_init(Default::default), "window listeners")
        .entry(window as usize)
        .or_default()
        .push(listener);
    Ok(())
}

/// Reports event to every listener of the window with the address key.
fn fire(key: usize, event: &WindowEvent) {
    let listeners =
        crate::frontend::locked(LISTENERS.get_or_init(Default::default), "window listeners");
    let Some(listeners) = listeners.get(&key) else {
        return;
    };
    for listener in listeners {
        listener(event);
    }
}

// The deep links.

/// The application of the host that receives the deep links.
static LINK_APP: Mutex<Option<port::AppHandle>> = Mutex::new(None);

/// Opens the deep link of a GURL Apple event in the application of the host.
extern "C" fn link_opened(_context: *mut c_void, url: *const c_char) {
    // SAFETY: the library gives the URL of the event as a NUL-terminated text for the duration of the call.
    let url = unsafe { CStr::from_ptr(url) }
        .to_string_lossy()
        .into_owned();
    let app = crate::frontend::locked(&LINK_APP, "deep link application").clone();
    match app {
        Some(app) => soksak_host::deep_link::open(&app, url),
        None => soksak_host::application_log::log_error(
            "deep link",
            "a deep link arrived before the application was registered",
        ),
    }
}

/// Registers the Apple event handler of the GURL deep links, which the system sends for the link that launched the
/// application and for every link that arrives while it runs.
fn register_deep_links(app: port::AppHandle) -> Result<(), String> {
    *crate::frontend::locked(&LINK_APP, "deep link application") = Some(app);
    native("deep links", |failure| unsafe {
        sp_framework_deep_links_handle(link_opened, std::ptr::null_mut(), failure)
    })
}

// The panels and the directories.

/// The path that a panel chose, `None` when the person cancelled.
fn chosen_path(path: *mut c_char) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStringExt as _;
    if path.is_null() {
        return None;
    }
    // SAFETY: the library gives a NUL-terminated text that it allocated with malloc, which is freed once here.
    let bytes = unsafe { CStr::from_ptr(path) }.to_bytes().to_vec();
    unsafe { free(path.cast()) };
    Some(std::path::PathBuf::from(std::ffi::OsString::from_vec(
        bytes,
    )))
}

/// Shows the folder panel attached to the window and returns the chosen path.
fn choose_folder(window: *mut c_void, title: &str) -> Result<Option<std::path::PathBuf>, String> {
    let title = c_text(title, "panel title")?;
    let mut path = std::ptr::null_mut();
    native("folder panel", |failure| unsafe {
        sp_framework_choose_folder(window, title.as_ptr(), &mut path, failure)
    })?;
    Ok(chosen_path(path))
}

/// Shows the save panel attached to the window and returns the chosen path.
fn save_file(
    window: *mut c_void,
    name: &str,
    directory: Option<std::path::PathBuf>,
) -> Result<Option<std::path::PathBuf>, String> {
    use std::os::unix::ffi::OsStrExt as _;
    let name = c_text(name, "file name")?;
    let directory = directory
        .map(|directory| {
            CString::new(directory.as_os_str().as_bytes())
                .map_err(|_| "the directory contains a NUL byte".to_string())
        })
        .transpose()?;
    let mut path = std::ptr::null_mut();
    native("save panel", |failure| unsafe {
        sp_framework_save_file(
            window,
            name.as_ptr(),
            directory
                .as_ref()
                .map_or(std::ptr::null(), |directory| directory.as_ptr()),
            &mut path,
            failure,
        )
    })?;
    Ok(chosen_path(path))
}

impl Platform for Darwin {
    fn application(&self) -> Result<gpui::Application, String> {
        Ok(gpui::application())
    }

    /// AppKit runs the run loop of WebKit, which is the event loop of GPUI.
    fn start_main_context(&self, _cx: &mut gpui::App) -> Result<(), String> {
        Ok(())
    }

    /// The run loop of AppKit wakes for each source that any thread adds.
    fn wake_main_context(&self) {}

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        ns_window_of(window)
    }

    /// A window on macOS still shows the page workbench in its main web view, until the composition of K2 above the content view of
    /// GPUI replaces it (docs/spec/hosts.md#gpuikit-decisions).
    fn main_page(&self) -> bool {
        true
    }

    fn composition_window(
        &self,
        _window: &gpui::Window,
        _inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String> {
        Err(
            "the window composition without a main web view is not implemented on darwin"
                .to_string(),
        )
    }

    fn title(&self, window: *mut c_void) -> Result<String, String> {
        let mut title = std::ptr::null_mut();
        native("window title", |failure| unsafe {
            sp_framework_window_title(window, &mut title, failure)
        })?;
        Ok(owned_text(title))
    }

    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String> {
        let title = c_text(title, "window title")?;
        native("window title", |failure| unsafe {
            sp_framework_window_set_title(window, title.as_ptr(), failure)
        })
    }

    fn focus_window(&self, window: *mut c_void) -> Result<(), String> {
        native("window focus", |failure| unsafe {
            sp_framework_window_focus(window, failure)
        })
    }

    fn is_focused(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(read(window)?.key)
    }

    fn close_window(&self, window: *mut c_void) -> Result<(), String> {
        native("window close", |failure| unsafe {
            sp_framework_window_close(window, failure)
        })
    }

    /// AppKit reports the close of the window (`NSWindowWillCloseNotification`) before it closes the window, and the web
    /// views close with their window, so GPUI closes the window now.
    fn end_window(
        &self,
        _window: *mut c_void,
        _views: Box<dyn FnOnce() -> Vec<*mut WebView>>,
        _remove: Box<dyn FnOnce() + Send>,
    ) -> bool {
        true
    }

    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String> {
        Ok(read(window)?.scale)
    }

    /// AppKit gives the size of the content in points, which are the logical pixels of the port.
    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String> {
        content_size(window)
    }

    /// AppKit places the origin of a frame at the lower left of the primary screen, and the port at the top left of the screen
    /// of the window.
    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String> {
        let state = read(window)?;
        let [x, y, _, height] = state.frame;
        let screen = screen(&state)?;
        Ok(LogicalPosition::new(x, screen[1] + screen[3] - y - height))
    }

    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String> {
        native("window size", |failure| unsafe {
            sp_framework_window_set_size(window, size.width, size.height, failure)
        })
    }

    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
        let state = read(window)?;
        let screen = screen(&state)?;
        let y = (screen[1] + screen[3]) - position.y - state.frame[3];
        native("window position", |failure| unsafe {
            sp_framework_window_set_origin(window, position.x, y, failure)
        })
    }

    fn maximize(&self, window: *mut c_void) -> Result<(), String> {
        native("window zoom", |failure| unsafe {
            sp_framework_window_zoom(window, true, failure)
        })
    }

    fn unmaximize(&self, window: *mut c_void) -> Result<(), String> {
        native("window zoom", |failure| unsafe {
            sp_framework_window_zoom(window, false, failure)
        })
    }

    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(read(window)?.zoomed)
    }

    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(read(window)?.fullscreen)
    }

    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(read(window)?.minimized)
    }

    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String> {
        observe_window(window, listener)
    }

    fn main_webview(
        &self,
        window: &gpui::Window,
        app: port::AppHandle,
        label: &str,
        address: String,
        background: Option<port::Color>,
    ) -> Result<*mut WebView, String> {
        main_webview(window, app, label, address, background)
    }

    fn add_child(
        &self,
        main: *mut WebView,
        label: String,
        url: url::Url,
        background: Option<port::Color>,
        focused: bool,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> Result<*mut WebView, String> {
        add_child(main, label, url, background, focused, position, size)
    }

    fn close_webview(&self, view: *mut WebView) {
        drop(unsafe { Box::from_raw(view) });
    }

    fn platform_webview(&self, view: *mut WebView) -> Result<PlatformWebview, String> {
        Ok(platform_webview(view))
    }

    fn set_webview_auto_resize(&self, view: *mut WebView, auto_resize: bool) -> Result<(), String> {
        set_webview_auto_resize(view, auto_resize)
    }

    fn set_menu(&self, app: &port::AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        menu::set_menu(app, menus)
    }

    fn register_deep_links(&self, app: port::AppHandle) -> Result<(), String> {
        register_deep_links(app)
    }

    fn install_dock(
        &self,
        new_window_title: &str,
        new_window: Box<dyn Fn()>,
        _open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String> {
        // The application delegate of GPUI answers the dock menu request, so the menu goes through the
        // dock menu of GPUI and its action runs the new window item.
        crate::framework::DOCK_NEW_WINDOW.with(|item| *item.borrow_mut() = Some(new_window));
        let name = gpui::SharedString::from(new_window_title.to_owned());
        crate::service::post(Box::new(move |cx: &mut gpui::App| {
            cx.set_dock_menu(vec![gpui::MenuItem::Action {
                name,
                action: Box::new(crate::framework::DockNewWindow),
                os_action: None,
                checked: false,
                disabled: false,
            }]);
        }))
    }

    /// The panel runs modal through runModal, which answers before the call returns.
    fn choose_folder(&self, window: *mut c_void, title: &str, answer: super::PanelAnswer) {
        answer(choose_folder(window, title));
    }

    /// The panel runs modal through runModal, which answers before the call returns.
    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<std::path::PathBuf>,
        answer: super::PanelAnswer,
    ) {
        answer(save_file(window, name, directory));
    }
}
