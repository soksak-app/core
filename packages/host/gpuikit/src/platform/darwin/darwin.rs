//! The macOS implementation of the platform interface of the GPUI framework adapter: the NSWindow operations of the port, the
//! main page (`page.rs`), whose wry web views with the soksak and app schemes lie in the content view of an NSWindow and whose
//! page runtime calls `bindings.rs` routes, the window events, the application menu, the panels and the deep links. The window events and the deep links come from GPUI; the other operations call AppKit through
//! objc2, which GPUI brings on macOS, where GPUI gives no interface that meets the port (docs/spec/hosts.md#host-function-sources):
//! GPUI gives no NSWindow content view for the child web views of wry, the window of GPUI has no position setter, no minimized
//! state and no close through the closing hook (`remove_window` skips it), and the port calls these operations with the native
//! window outside an update of GPUI. The menu (`menu.rs`) and the panels state the requirements that the GPUI interfaces miss.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;

use gpui_kit as gpui;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_app_kit::{NSApp, NSEvent, NSEventMask, NSWindow, NSWindowStyleMask};
use objc2_foundation::{MainThreadMarker, NSString};
use raw_window_handle::{AppKitWindowHandle, HasWindowHandle, RawWindowHandle};
use soksak_host::framework::{
    self as port, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;
use wry::{Rect, WebView, WebViewBuilderExtMacos, WebViewExtMacOS};

use super::{MainPage, Platform, WindowListener};

#[path = "bindings.rs"]
mod bindings;
#[path = "menu.rs"]
mod menu;
#[path = "page.rs"]
mod page;
pub use menu::key_equivalent;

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
        let view = std::ptr::NonNull::new(self.0.cast()).expect("the parent view is not null");
        let raw = RawWindowHandle::AppKit(AppKitWindowHandle::new(view));
        // default: the handle of a real AppKit view is always borrowable.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

thread_local! {
    /// The last press of the primary button that a window of the application received, from which a drag request of the page
    /// moves its window. Only the main thread receives events, so only its value is ever set.
    static LAST_PRESS: RefCell<Option<Retained<NSEvent>>> = const { RefCell::new(None) };
}

/// Starts to record each press of the primary button in LAST_PRESS, once for the process, before the first main web view takes a
/// press. The message of the page that asks for a drag arrives after the press went through the event loop, when the current
/// event of the application is another event, and AppKit starts the move of a window only from the press that began it.
fn watch_presses() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(|| {
        let record = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit passes a live event to the monitor for the duration of the call.
            let press = unsafe { Retained::retain(event.as_ptr()) };
            LAST_PRESS.with(|last| *last.borrow_mut() = press);
            event.as_ptr()
        });
        // SAFETY: the block returns the event that it received, which AppKit then dispatches as before.
        let monitor = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                NSEventMask::LeftMouseDown,
                &record,
            )
        };
        // The monitor records presses for the life of the process, so it is never removed.
        std::mem::forget(monitor);
    });
}

/// Moves the window of the press of the primary button that is still held, as the title bar of AppKit does, for the request of
/// the page (page::WINDOW_DRAG) of the web view webview. A release before the request arrives was a click and moves nothing. Each
/// request that it decides writes `host.window.drag` with its result: `started` when AppKit takes the press, `not-held` when the
/// person holds no primary button, which a click and a synthetic press of `sok input` both leave, because AppKit reports the buttons
/// of a synthetic press only while that press is delivered (docs/spec/exposure.md#named-pointers).
fn start_window_drag(webview: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        soksak_host::application_log::log_error(
            "window drag",
            "the request of the page arrived off the main thread",
        );
        return;
    };
    if NSEvent::pressedMouseButtons() & 1 == 0 {
        drag_result(webview, "not-held");
        return;
    }
    let Some(press) = LAST_PRESS.with(|last| last.borrow().clone()) else {
        soksak_host::application_log::log_error(
            "window drag",
            "no press of the primary button was recorded for the request of the page",
        );
        return;
    };
    let Some(window) = press.window(mtm) else {
        soksak_host::application_log::log_error(
            "window drag",
            "the press of the request of the page belongs to no window",
        );
        return;
    };
    drag_result(webview, "started");
    window.performWindowDragWithEvent(&press);
}

/// Writes the result of a drag request of the page of the web view webview.
fn drag_result(webview: &str, result: &str) {
    soksak_host::event_record::emit_host(
        soksak_host::event_log::Level::Info,
        "host.window.drag",
        serde_json::json!({"webview": webview, "result": result}),
    );
}

/// The NSWindow of a raw NSWindow pointer. The record of the window holds the NSWindow for its lifetime.
fn ns_window(handle: *mut c_void) -> &'static NSWindow {
    unsafe { &*handle.cast::<NSWindow>() }
}

/// The raw NSWindow of a GPUI window, whose content view holds the web views of the host.
fn ns_window_of(window: &gpui::Window) -> Result<*mut c_void, String> {
    unsafe {
        let handle =
            HasWindowHandle::window_handle(window).expect("the GPUI window has a raw handle");
        let view = handle.as_raw();
        let RawWindowHandle::AppKit(handle) = view else {
            return Err("the window is not an AppKit window".to_string());
        };
        let view: &objc2_app_kit::NSView = &*handle.ns_view.as_ptr().cast();
        window_pointer(view)
    }
}

/// The raw NSWindow of a view, or an error when the view is not in a window: a view outside a window has no content view for the
/// web views of the host. GPUI holds the window until its close, so the pointer keeps no reference: a reference that it kept would
/// keep the closed window, its content view and the page of its main web view.
fn window_pointer(view: &objc2_app_kit::NSView) -> Result<*mut c_void, String> {
    let window: Option<Retained<NSWindow>> = unsafe { msg_send![view, window] };
    window
        .map(|window| Retained::as_ptr(&window) as *mut c_void)
        .ok_or_else(|| "the view is not in a window".to_string())
}

/// The window pointer of a view for the main-thread window test. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn window_pointer_for_test(view: &objc2_app_kit::NSView) -> Result<*mut c_void, String> {
    window_pointer(view)
}

/// The GPUI application of macOS as the adapter starts it, without the deep links, which the application receives through the
/// bound framework, for the main-thread keyboard test. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn application_for_test() -> Result<gpui::Application, String> {
    gpui_application()
}

/// Whether the GPUI view of window offers an input context while a text view beside it holds the keyboard of the window, and
/// whether it offers one when it holds the keyboard again, for the main-thread keyboard test. Only the test-seam feature compiles
/// it.
#[cfg(feature = "test-seam")]
pub fn input_contexts_beside_a_text_view_for_test(
    window: &gpui::Window,
) -> Result<(bool, bool), String> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| format!("the GPUI window has no raw handle: {error}"))?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("the window is not an AppKit window".to_string());
    };
    // SAFETY: the raw handle of a GPUI window on macOS names its live GPUI view.
    let gpui_view: &objc2_app_kit::NSView = unsafe { &*handle.ns_view.as_ptr().cast() };
    let window = ns_window(window_pointer(gpui_view)?);
    let content = window
        .contentView()
        .ok_or("the window of the test has no content view")?;
    // SAFETY: a new text view on the main thread, which the test owns.
    let text: Retained<objc2_app_kit::NSView> =
        unsafe { msg_send![objc2::class!(NSTextView), new] };
    content.addSubview(&text);
    let read = || -> bool {
        // SAFETY: the GPUI view is live, and inputContext answers an input context or nil.
        let context: *mut objc2::runtime::AnyObject = unsafe { msg_send![gpui_view, inputContext] };
        !context.is_null()
    };
    let result = if !window.makeFirstResponder(Some(&text)) {
        Err("the text view of the test did not take the keyboard".to_string())
    } else {
        let beside = read();
        if window.makeFirstResponder(Some(gpui_view)) {
            Ok((beside, read()))
        } else {
            Err("the GPUI view did not take the keyboard again".to_string())
        }
    };
    text.removeFromSuperview();
    result
}

/// Runs work with a wry web view in a new window of the test and the content view of that window, and closes both after it,
/// for the main-thread window test. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
fn with_test_webview<T>(
    work: impl FnOnce(*mut WebView, &objc2_app_kit::NSView) -> Result<T, String>,
) -> Result<T, String> {
    let mtm = MainThreadMarker::new().ok_or("the test runs off the main thread")?;
    // SAFETY: a new window on the main thread, which the test owns.
    let window = unsafe { NSWindow::new(mtm) };
    // SAFETY: the test owns the window and closes it at its end, so AppKit must not release it a second time.
    unsafe { window.setReleasedWhenClosed(false) };
    let content = window
        .contentView()
        .ok_or("the window of the test has no content view")?;
    let parent = ParentView(Retained::as_ptr(&content) as *mut c_void);
    let built = wry::WebViewBuilder::new()
        .with_html("<!doctype html>")
        .build_as_child(&parent)
        .map_err(|error| format!("the web view of the test: {error}"))?;
    let view = Box::into_raw(Box::new(built));
    let result = work(view, &content);
    // SAFETY: view is the web view that this function boxed, and it closes here.
    drop(unsafe { Box::from_raw(view) });
    window.close();
    result
}

/// The retain counts of the objects that read names before and after `reads` more runs of read, each count read after the
/// autorelease pool of the runs before it drained, so an object that a run only autoreleased is not counted.
#[cfg(feature = "test-seam")]
fn retains_around<const N: usize>(
    reads: usize,
    mut read: impl FnMut() -> [*mut c_void; N],
) -> ([usize; N], [usize; N]) {
    let first = objc2::rc::autoreleasepool(|_| read());
    // SAFETY: each pointer is a live object that the web view or the window of the test holds.
    let counts = || -> [usize; N] {
        first.map(|object| unsafe {
            msg_send![object as *mut objc2::runtime::AnyObject, retainCount]
        })
    };
    let before = objc2::rc::autoreleasepool(|_| counts());
    objc2::rc::autoreleasepool(|_| {
        for _ in 0..reads {
            read();
        }
    });
    let after = objc2::rc::autoreleasepool(|_| counts());
    (before, after)
}

/// The retain counts of the WKWebView, its content controller and its window of a web view in a window before and after `reads`
/// reads of its platform web view, for the main-thread window test. A read that kept a reference would keep the web view, and its
/// web process, after the close of the web view. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn retains_around_platform_reads_for_test(
    reads: usize,
) -> Result<([usize; 3], [usize; 3]), String> {
    with_test_webview(|view, _| {
        Ok(retains_around(reads, || {
            let read = platform_webview(view);
            [read.webview, read.controller, read.window]
        }))
    })
}

/// The retain counts of the WKWebView of a web view in a window and of that window before and after `reads` reads of the raw
/// WKWebView (`raw_wk`) and of the window of the content view (`window_pointer`), which the open of each window reads, for the
/// main-thread window test. A read that kept a reference would keep the window and its main web view after the close of the
/// window. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn retains_around_window_reads_for_test(
    reads: usize,
) -> Result<([usize; 2], [usize; 2]), String> {
    with_test_webview(|view, content| {
        let mut failure = None;
        let counts = retains_around(reads, || match window_pointer(content) {
            Ok(window) => [raw_wk(view), window],
            Err(error) => {
                failure = Some(error);
                [std::ptr::null_mut(); 2]
            }
        });
        match failure {
            Some(error) => Err(error),
            None => Ok(counts),
        }
    })
}

/// The screen of the window, or the main screen of a window that no screen holds.
fn screen(window: *mut c_void) -> Result<Retained<objc2_app_kit::NSScreen>, String> {
    let mtm = MainThreadMarker::new().ok_or("the adapter reads screens on the main thread")?;
    ns_window(window)
        .screen()
        .or(objc2_app_kit::NSScreen::mainScreen(mtm))
        .ok_or_else(|| "the window has no screen and the system has no main screen".to_string())
}

/// The size of the content of the window, in points.
fn content_size(window: *mut c_void) -> Result<LogicalSize, String> {
    let frame = ns_window(window)
        .contentView()
        .ok_or("the window has no content view")?
        .frame();
    Ok(LogicalSize::new(frame.size.width, frame.size.height))
}

// The web view operations of the port.

fn set_webview_auto_resize(view: *mut WebView, auto_resize: bool) {
    use objc2_app_kit::NSAutoresizingMaskOptions;
    unsafe {
        let view = (*view).webview();
        let mask = if auto_resize {
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable
        } else {
            NSAutoresizingMaskOptions::empty()
        };
        view.setAutoresizingMask(mask);
    }
}

/// The native handles of a wry web view.
fn platform_webview(view: *mut WebView) -> PlatformWebview {
    // The pointers are valid during the work of the read (framework::PlatformWebview), while the web view holds each object, so
    // the read keeps no reference: a reference that it kept would keep the web view and its web process after its close.
    // SAFETY: view is a web view that build_webview boxed, and the main thread reads it while it is open.
    let (webview, controller, window) =
        unsafe { ((*view).webview(), (*view).manager(), (*view).ns_window()) };
    PlatformWebview {
        webview: Retained::as_ptr(&webview) as *mut c_void,
        controller: Retained::as_ptr(&controller) as *mut c_void,
        window: Retained::as_ptr(&window) as *mut c_void,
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
    watch_presses();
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
    let window = unsafe { (*main).ns_window() };
    let parent = ParentView(content_view(Retained::as_ptr(&window) as *mut c_void)?);
    let view = build_webview(
        parent,
        app,
        &label,
        url.to_string(),
        background,
        focused,
        Some(main),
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

/// The raw WKWebView of a wry web view. The wry web view holds the WKWebView until its close and the window registration of
/// native keeps it without a reference, so the pointer keeps none: a reference that it kept would keep the page of a closed window.
fn raw_wk(view: *mut WebView) -> *mut c_void {
    // SAFETY: view is a web view that the host boxed and has not closed.
    let webview = unsafe { (*view).webview() };
    Retained::as_ptr(&webview) as *mut c_void
}

/// The content view of a window.
fn content_view(window: *mut c_void) -> Result<*mut c_void, String> {
    let view = ns_window(window)
        .contentView()
        .ok_or("the window has no content view")?;
    Ok(Retained::as_ptr(&view) as *mut c_void)
}

/// Gives the configuration of a child web view of a main web view a content controller of its own. The configuration is a copy of
/// the configuration of the main web view, which shares its process pool, its data store and its scheme handlers. A copy shares the content controller of main,
/// whose script message handlers hold their names, so the input registration of the child would add a second handler of a name
/// that the registration of main holds, which WebKit refuses (F1798-458).
/// The native library sets the controller (sp_webview_configuration_own_controller of packages/native), and wry gives the
/// configuration in the WebKit type of objc2, which the adapter passes on without naming it.
fn own_controller<T: objc2::Message>(configuration: &Retained<T>) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_webview_configuration_own_controller(configuration: *mut c_void) -> bool;
    }
    if MainThreadMarker::new().is_none() {
        return Err("the adapter builds web views on the main thread".to_string());
    }
    // SAFETY: the configuration is a live WKWebViewConfiguration that no web view uses yet, and the call runs on the main thread.
    if unsafe {
        sp_webview_configuration_own_controller(Retained::as_ptr(configuration) as *mut c_void)
    } {
        Ok(())
    } else {
        Err(
            "the configuration of a child web view took no content controller of its own"
                .to_string(),
        )
    }
}

/// Builds one web view of the host in the parent view: the web view of the shared builder, which takes the first mouse click
/// of an inactive window and, for a child of the main web view main, the configuration of main, which holds the process pool,
/// the data store and the scheme handlers of the window. wry gives that configuration in the WebKit type of objc2, which wry
/// brings, so the adapter passes it on without naming the type.
#[allow(clippy::too_many_arguments)]
fn build_webview(
    parent: ParentView,
    app: port::AppHandle,
    label: &str,
    url: String,
    background: Option<port::Color>,
    focused: bool,
    main: Option<*mut WebView>,
) -> Result<*mut WebView, String> {
    let base = page::with_schemes(wry::WebViewBuilder::new(), app.clone());
    let mut builder =
        page::webview_builder(base, app, label, url, background).with_accept_first_mouse(true);
    if let Some(main) = main {
        // SAFETY: main is a web view that build_webview boxed, and the main thread builds web views.
        let configuration = unsafe { (*main).webview().configuration() };
        own_controller(&configuration)?;
        builder = builder.with_webview_configuration(configuration);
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

// The window events of the port.

/// The listeners of the window events of each window, by the address of its NSWindow.
static LISTENERS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<usize, Vec<WindowListener>>>,
> = std::sync::OnceLock::new();

/// Adds listener to the listeners of the window, which the GPUI observations of `watch_window` and the end of the window report
/// to.
fn observe_window(window: *mut c_void, listener: WindowListener) {
    crate::frontend::locked(LISTENERS.get_or_init(Default::default), "window listeners")
        .entry(window as usize)
        .or_default()
        .push(listener);
}

/// The port events of a change of the bounds of a window from previous to current, in screen points: a resize when the size
/// changed and a move when the origin changed. GPUI also reports bounds that did not change, as on a change of the key window,
/// which give no event.
pub fn bounds_events(
    previous: gpui::Bounds<gpui::Pixels>,
    current: gpui::Bounds<gpui::Pixels>,
) -> Vec<WindowEvent> {
    let mut events = Vec::new();
    if current.size != previous.size {
        events.push(WindowEvent::Resized);
    }
    if current.origin != previous.origin {
        events.push(WindowEvent::Moved);
    }
    events
}

/// Observes the bounds and the activation of the GPUI window of the native window through GPUI, once for the window, and reports
/// them to the listeners of the native window. The observations end with the root view of the window.
fn watch_window(
    native: *mut c_void,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<crate::Shell>,
) {
    let key = native as usize;
    let mut previous = window.bounds();
    cx.observe_window_bounds(window, move |_shell, window, _cx| {
        let current = window.bounds();
        for event in bounds_events(previous, current) {
            fire(key, &event);
        }
        previous = current;
    })
    .detach();
    cx.observe_window_activation(window, move |_shell, window, _cx| {
        fire(key, &WindowEvent::Focused(window.is_window_active()));
    })
    .detach();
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

/// Passes each URL that the system asks the application to open to the deep links of the host. GPUI receives the URLs in
/// `application:openURLs:` of its application delegate, which AppKit calls with the URL of each GURL Apple event, for the link that
/// launched the application and for every link that arrives while it runs; the handler is set before the application runs, so
/// the link of the launch finds it.
fn receive_deep_links(application: &gpui::Application) {
    let app = crate::framework::application();
    application.on_open_urls(move |urls| {
        for url in urls {
            soksak_host::deep_link::open(&app, url);
        }
    });
}

// The panels and the directories.
//
// GPUI shows its panels (`prompt_for_paths` and `prompt_for_new_path` of gpui-pre-macos 0.3.15) by
// `beginWithCompletionHandler:`, as panels that no window holds, sets only the label of the default button of the folder panel
// (`setPrompt:`) and requires a directory of the save panel, so it misses the panel attached to the window, the title of the
// folder panel and the save panel without a directory of the port; the adapter shows the AppKit panels itself.

/// Shows the folder panel attached to the window and returns the chosen path.
fn choose_folder(window: *mut c_void, title: &str) -> Result<Option<std::path::PathBuf>, String> {
    let mtm = MainThreadMarker::new().ok_or("the panel runs on the main thread")?;
    let panel = objc2_app_kit::NSOpenPanel::openPanel(mtm);
    panel.setTitle(Some(&*NSString::from_str(title)));
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setCanCreateDirectories(true);
    if ns_window(window).isVisible() {
        // default: a panel that its window cannot take runs by itself, which the modal answer of runModal holds.
        // The panel is an NSWindow subclass, so the upcast is always valid.
        let sheet: Retained<NSWindow> = unsafe { Retained::cast_unchecked(panel.clone()) };
        ns_window(window).beginSheet_completionHandler(&sheet, None);
    }
    let answer = panel.runModal();
    if answer != objc2_app_kit::NSModalResponseOK {
        return Ok(None);
    }
    match panel.URLs().iter().next() {
        Some(url) => chosen_path(&url).map(Some),
        None => Ok(None),
    }
}

/// The file path of a URL that a panel returned. A URL without a file path is an error, because no path can be chosen from it.
fn chosen_path(url: &objc2_foundation::NSURL) -> Result<std::path::PathBuf, String> {
    let path = url.path().ok_or("the chosen location has no file path")?;
    Ok(std::path::PathBuf::from(path.to_string()))
}

/// Shows the save panel attached to the window and returns the chosen path.
fn save_file(
    window: *mut c_void,
    name: &str,
    directory: Option<std::path::PathBuf>,
) -> Result<Option<std::path::PathBuf>, String> {
    let mtm = MainThreadMarker::new().ok_or("the panel runs on the main thread")?;
    let panel = objc2_app_kit::NSSavePanel::savePanel(mtm);
    panel.setNameFieldStringValue(&NSString::from_str(name));
    if let Some(directory) = directory {
        let url = objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str(
            directory.to_string_lossy().as_ref(),
        ));
        panel.setDirectoryURL(Some(&url));
    }
    if ns_window(window).isVisible() {
        // default: a panel that its window cannot take runs by itself, which the modal answer of runModal holds.
        // The panel is an NSWindow subclass, so the upcast is always valid.
        let sheet: Retained<NSWindow> = unsafe { Retained::cast_unchecked(panel.clone()) };
        ns_window(window).beginSheet_completionHandler(&sheet, None);
    }
    if panel.runModal() != objc2_app_kit::NSModalResponseOK {
        return Ok(None);
    }
    match panel.URL() {
        Some(url) => chosen_path(&url).map(Some),
        None => Ok(None),
    }
}

/// The GPUI application of macOS with the windows that the adapter needs: the view of each GPUI window offers its input context
/// only while it holds the keyboard of its window (`offer_input_context_with_keyboard`).
fn gpui_application() -> Result<gpui::Application, String> {
    let application = gpui::application();
    offer_input_context_with_keyboard()?;
    Ok(application)
}

/// The name of the class of the view that GPUI puts into each of its windows (`build_classes` of gpui-pre-macos 0.3.15).
const GPUI_VIEW_CLASS: &std::ffi::CStr = c"GPUIView";

/// Gives the view class of GPUI an input context only while the view is the first responder of its window, once for the process.
/// AppKit gives key input only to the input context of the first responder, and AppKit asks every view of the window to perform a
/// key equivalent, such as an arrow key, whatever view holds the keyboard. gpui-pre-macos 0.3.15 hands such a key that no binding of
/// GPUI takes to the input context of its view (`handle_key_event` of `window.rs`) also while a view beside it, as the web view of
/// a page, holds the keyboard; the input method then receives the key a second time, through a context that is not the current
/// one, and types the character of the key, U+001C to U+001F for the arrow keys, into the page that holds the keyboard (F1997).
/// GPUI gives no interface that keeps the key from its input context: the native views of GPUI skip it, and the views of the host
/// are no native views of GPUI (docs/spec/hosts.md#gpuikit-decisions, K2). The class of GPUI defines no `inputContext`, so the
/// added method overrides the one of NSView, which it calls while the view holds the keyboard; a class that defines one is
/// refused with an error, because the override would replace a method of GPUI.
fn offer_input_context_with_keyboard() -> Result<(), String> {
    static ADDED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    ADDED
        .get_or_init(|| {
            let class = objc2::runtime::AnyClass::get(GPUI_VIEW_CLASS)
                .ok_or("GPUI registered no view class GPUIView")?;
            // SAFETY: the function has the signature of inputContext, `@@:`, and the class is a class of the process that lives
            // until its end.
            let added = unsafe {
                objc2::ffi::class_addMethod(
                    (class as *const objc2::runtime::AnyClass).cast_mut(),
                    objc2::sel!(inputContext),
                    std::mem::transmute::<
                        extern "C-unwind" fn(
                            &objc2::runtime::AnyObject,
                            objc2::runtime::Sel,
                        ) -> *mut objc2::runtime::AnyObject,
                        objc2::runtime::Imp,
                    >(input_context_with_keyboard),
                    c"@@:".as_ptr(),
                )
            };
            if added.as_bool() {
                Ok(())
            } else {
                Err("the view class GPUIView of GPUI defines inputContext, which the adapter does not replace".to_string())
            }
        })
        .clone()
}

/// The input context of the GPUI view view: the input context of NSView while the view is the first responder of its window or
/// is in no window, and none while another view of its window holds the keyboard.
extern "C-unwind" fn input_context_with_keyboard(
    view: &objc2::runtime::AnyObject,
    _selector: objc2::runtime::Sel,
) -> *mut objc2::runtime::AnyObject {
    // SAFETY: view is a live GPUIView, an NSView, and AppKit calls inputContext on the main thread.
    unsafe {
        let window: *mut objc2::runtime::AnyObject = msg_send![view, window];
        if !window.is_null() {
            let first: *mut objc2::runtime::AnyObject = msg_send![window, firstResponder];
            if !std::ptr::eq(first, view) {
                return std::ptr::null_mut();
            }
        }
        msg_send![
            super(view, <objc2_app_kit::NSView as objc2::ClassType>::class()),
            inputContext
        ]
    }
}

impl Platform for Darwin {
    fn application(&self) -> Result<gpui::Application, String> {
        let application = gpui_application()?;
        receive_deep_links(&application);
        Ok(application)
    }

    /// AppKit runs the run loop of WebKit, which is the event loop of GPUI.
    fn start_main_context(&self, _cx: &mut gpui::App) -> Result<(), String> {
        Ok(())
    }

    /// The run loop of AppKit wakes for each source that any thread adds.
    fn wake_main_context(&self) {}

    /// A WKWebView holds its web content process for as long as the web view lives, so a closed web view holds nothing more.
    fn end_application(&self) {}

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        ns_window_of(window)
    }

    /// A window on macOS still shows the page workbench in its main web view, until the composition of K2 above the content view of
    /// GPUI replaces it (docs/spec/hosts.md#gpuikit-decisions).
    fn main_page(&self) -> Option<&'static dyn MainPage> {
        Some(&page::Page)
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
        Ok(ns_window(window).title().to_string())
    }

    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String> {
        ns_window(window).setTitle(&NSString::from_str(title));
        Ok(())
    }

    fn focus_window(&self, window: *mut c_void) -> Result<(), String> {
        let mtm =
            MainThreadMarker::new().ok_or("the adapter runs window work on the main thread")?;
        ns_window(window).makeKeyAndOrderFront(None);
        let app = NSApp(mtm);
        if !app.isActive() {
            app.activate();
        }
        Ok(())
    }

    fn is_focused(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(ns_window(window).isKeyWindow())
    }

    fn close_window(&self, window: *mut c_void) -> Result<(), String> {
        ns_window(window).performClose(None);
        Ok(())
    }

    /// Every close of a window of the adapter asks the closing hook of GPUI, whose allowed close calls this function before
    /// AppKit closes the window, so the close is reported to the listeners of the window here. GPUI closes the window now, and
    /// the adapter ends the record of the window and closes its web views after this function (frontend::end).
    fn end_window(&self, window: *mut c_void, _remove: Box<dyn FnOnce() + Send>) -> bool {
        fire(window as usize, &WindowEvent::Destroyed);
        crate::frontend::locked(LISTENERS.get_or_init(Default::default), "window listeners")
            .remove(&(window as usize));
        true
    }

    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String> {
        Ok(ns_window(window).backingScaleFactor())
    }

    /// AppKit gives the size of the content in points, which are the logical pixels of the port.
    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String> {
        content_size(window)
    }

    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String> {
        let frame = ns_window(window).frame();
        let visible = screen(window)?.frame();
        Ok(LogicalPosition::new(
            frame.origin.x,
            visible.origin.y + visible.size.height - frame.origin.y - frame.size.height,
        ))
    }

    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String> {
        let frame = ns_window(window).frame();
        let size = objc2_foundation::NSSize::new(size.width, size.height);
        let rect = objc2_foundation::NSRect::new(frame.origin, size);
        ns_window(window).setFrame_display(rect, true);
        Ok(())
    }

    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
        let frame = ns_window(window).frame();
        let visible = screen(window)?.frame();
        let origin = objc2_foundation::NSPoint::new(
            position.x,
            (visible.origin.y + visible.size.height) - position.y - frame.size.height,
        );
        ns_window(window).setFrameOrigin(origin);
        Ok(())
    }

    fn maximize(&self, window: *mut c_void) -> Result<(), String> {
        if !ns_window(window).isZoomed() {
            ns_window(window).zoom(None);
        }
        Ok(())
    }

    fn unmaximize(&self, window: *mut c_void) -> Result<(), String> {
        if ns_window(window).isZoomed() {
            ns_window(window).zoom(None);
        }
        Ok(())
    }

    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(ns_window(window).isZoomed())
    }

    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(ns_window(window)
            .styleMask()
            .contains(NSWindowStyleMask::FullScreen))
    }

    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String> {
        Ok(ns_window(window).isMiniaturized())
    }

    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String> {
        observe_window(window, listener);
        Ok(())
    }

    fn watch_window(
        &self,
        native: *mut c_void,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<crate::Shell>,
    ) {
        watch_window(native, window, cx);
    }

    fn set_menu(&self, app: &port::AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        menu::set_menu(app, menus)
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
