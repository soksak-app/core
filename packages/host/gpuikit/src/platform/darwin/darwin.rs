//! The macOS implementation of the platform interface of the GPUI framework adapter: the NSWindow operations of the port, the
//! window composition of the native library above the content view of GPUI (`composition_window`, docs/spec/hosts.md#gpuikit-decisions,
//! K2), the window events, the application menu, the panels and the deep links. A window on macOS has no main page: GPUI draws
//! the workbench, and the views and the document regions lie in the composition. The window events and the deep links come from
//! GPUI; the other operations call AppKit through objc2, which GPUI brings on macOS, where GPUI gives no interface that meets the
//! port (docs/spec/hosts.md#host-function-sources): the window of GPUI has no position setter, no minimized state and no close
//! through the closing hook (`remove_window` skips it), and the port calls these operations with the native window outside an
//! update of GPUI. The menu (`menu.rs`) and the panels state the requirements that the GPUI interfaces miss.

use std::ffi::c_void;

use gpui_kit as gpui;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_app_kit::{NSApp, NSWindow, NSWindowStyleMask};
use objc2_foundation::{MainThreadMarker, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use soksak_host::framework::{self as port, LogicalPosition, LogicalSize, WindowEvent};
use soksak_host::menu::Menu;

use super::{MainPage, Platform, WindowListener};

#[path = "dealloc_record.rs"]
mod dealloc_record;
#[path = "menu.rs"]
mod menu;
#[path = "top_layer.rs"]
mod top_layer;
pub use dealloc_record::record_dealloc_failures;
pub use menu::key_equivalent;

/// The macOS implementation of the platform interface.
pub(crate) struct Darwin;

/// Returns the macOS implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Darwin
}

/// The NSWindow of a raw NSWindow pointer. The record of the window holds the NSWindow for its lifetime.
fn ns_window(handle: *mut c_void) -> &'static NSWindow {
    unsafe { &*handle.cast::<NSWindow>() }
}

/// The raw NSWindow of a GPUI window, whose content view holds the window composition of the host.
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
/// window composition of the host. GPUI holds the window until its close, so the pointer keeps no reference: a reference that it
/// kept would keep the closed window and its content view.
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

/// The content view of the GPUI window window, the NSView that GPUI draws in, which the top layer moves into the window of the layer
/// ([top layer](top_layer.rs)).
fn ns_view_of(window: &gpui::Window) -> Result<*mut c_void, String> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| format!("the GPUI window has no raw handle: {error}"))?;
    match handle.as_raw() {
        RawWindowHandle::AppKit(handle) => Ok(handle.ns_view.as_ptr()),
        _ => Err("the window is not an AppKit window".to_string()),
    }
}

unsafe extern "C" {
    fn sp_composition_view_open(
        window: *mut c_void,
        error: *mut *mut std::ffi::c_char,
    ) -> *mut c_void;
    fn free(pointer: *mut c_void);
}

/// Places the window composition of the native library in the content view of the NSWindow window above the view of GPUI and
/// returns the composition (`sp_composition_view_open` of `composition_view.h`, docs/spec/hosts.md#gpuikit-decisions, K2). GPUI
/// adds its view as a subview of the plain content view of AppKit, and the library refuses a window in which no view below the
/// content view takes the first responder, so the keyboard of the workbench always has the view of GPUI below the composition.
/// Call it on the main thread.
fn compose(window: *mut c_void) -> Result<*mut c_void, String> {
    if MainThreadMarker::new().is_none() {
        return Err("the window composition opens on the main thread".to_string());
    }
    let mut error = std::ptr::null_mut();
    // SAFETY: window is a live NSWindow on the main thread, and the library writes the error when it returns no view.
    let view = unsafe { sp_composition_view_open(window, &mut error) };
    if !view.is_null() {
        return Ok(view);
    }
    if error.is_null() {
        return Err("composition window: the native library gave no error text".to_string());
    }
    // SAFETY: the library gives a NUL-terminated text that it allocated with malloc, which is freed once here.
    let text = unsafe { std::ffi::CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    Err(format!("composition window: {text}"))
}

/// Places the window composition in the NSWindow window of the main-thread window test, whose content view stands for the view of
/// GPUI, and returns it. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn compose_for_test(window: *mut c_void) -> Result<*mut c_void, String> {
    compose(window)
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

impl Platform for Darwin {
    fn application(
        &self,
        assets: crate::workbench::WorkbenchAssets,
    ) -> Result<gpui::Application, String> {
        let application = gpui::application().with_assets(assets);
        receive_deep_links(&application);
        soksak_host::application_log::log_failure(
            "gpui dealloc",
            record_dealloc_failures(|text| {
                soksak_host::application_log::log_error("gpui dealloc", text);
            }),
        );
        // The second GPUI view of each window is its top layer ([top layer](top_layer.rs)).
        // default: a second application of the same process, as in a test, keeps the provider that the first gave.
        let _ = soksak_host::top_layer::provide(&top_layer::DarwinTopLayer);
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

    /// A window on macOS holds the window composition of the native library above the content view of GPUI and no main web view
    /// (K2).
    fn main_page(&self) -> Option<&'static dyn MainPage> {
        None
    }

    /// Places the composition above the content view of GPUI and returns the NSWindow of GPUI, which the host library reads as the
    /// window of its natives: the composition and the view of GPUI lie in that one window. The menu bar of macOS lies outside the
    /// window and the title bar of GPUI is transparent over its content, so the composition starts at the top of the content view
    /// and the top inset of the workbench stays 0, which the root starts with; inset is never called.
    fn composition_window(
        &self,
        window: &gpui::Window,
        _inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String> {
        let native = ns_window_of(window)?;
        compose(native)?;
        Ok(native)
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
    /// the adapter ends the record of the window after this function (frontend::end); the window releases its composition with
    /// itself, after the host ended the natives in it.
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
