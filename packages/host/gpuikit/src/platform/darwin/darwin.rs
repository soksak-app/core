//! The macOS implementation of the platform interface of the GPUI framework adapter: the NSWindow operations of the port, the
//! wry web views with the soksak and app schemes in the content view of an NSWindow, the window notifications, the
//! application menu, the panels and the Apple event deep links.

use std::ffi::c_void;

use gpui_kit as gpui;
use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass as _, define_class, msg_send};
use objc2_app_kit::{NSApp, NSWindow, NSWindowStyleMask};
use objc2_foundation::{MainThreadMarker, NSString};
use raw_window_handle::{AppKitWindowHandle, HasWindowHandle, RawWindowHandle};
use soksak_host::framework::{
    self as port, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;
use wry::{Rect, WebView, WebViewBuilderExtMacos, WebViewExtMacOS};

use super::{Platform, WindowListener};

#[path = "menu.rs"]
mod menu;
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
/// web views of the host.
fn window_pointer(view: &objc2_app_kit::NSView) -> Result<*mut c_void, String> {
    let window: Option<Retained<NSWindow>> = unsafe { msg_send![view, window] };
    window
        .map(|window| Retained::into_raw(window) as *mut c_void)
        .ok_or_else(|| "the view is not in a window".to_string())
}

/// The window pointer of a view for the main-thread window test. Only the test-seam feature compiles it.
#[cfg(feature = "test-seam")]
pub fn window_pointer_for_test(view: &objc2_app_kit::NSView) -> Result<*mut c_void, String> {
    window_pointer(view)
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
    unsafe {
        PlatformWebview {
            webview: Retained::into_raw((*view).webview()) as *mut c_void,
            controller: Retained::into_raw((*view).manager()) as *mut c_void,
            window: Retained::into_raw((*view).ns_window()) as *mut c_void,
        }
    }
}

/// The shared configuration of every web view of a window, which holds the process pool, the data store and the
/// scheme handlers of the main web view.
fn shared_configuration(main: *mut WebView) -> Retained<objc2_web_kit::WKWebViewConfiguration> {
    unsafe { (*main).webview().configuration() }
}

/// Creates the main web view of the window in the GPUI window and registers it as the main web view of the native
/// window.
fn main_webview(
    window: &gpui::Window,
    app: port::AppHandle,
    label: &str,
    background: Option<port::Color>,
) -> Result<*mut WebView, String> {
    let ns_window = ns_window_of(window)?;
    let parent = ParentView(content_view(ns_window)?);
    let content = content_size(ns_window)?;
    let view = build_webview(
        parent,
        app,
        label,
        format!("{}/", crate::PAGE_APP_ORIGIN),
        background,
        true,
        None,
    )?;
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
        Some(shared_configuration(main)),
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

/// The raw WKWebView of a wry web view.
fn raw_wk(view: *mut WebView) -> *mut c_void {
    unsafe { Retained::into_raw((*view).webview()) as *mut c_void }
}

/// The content view of a window.
fn content_view(window: *mut c_void) -> Result<*mut c_void, String> {
    let view = ns_window(window)
        .contentView()
        .ok_or("the window has no content view")?;
    Ok(Retained::as_ptr(&view) as *mut c_void)
}

/// Builds one web view of the host in the parent view: the web view of the shared builder, which takes the first mouse click
/// of an inactive window and, for a child, the configuration of the main web view.
#[allow(clippy::too_many_arguments)]
fn build_webview(
    parent: ParentView,
    app: port::AppHandle,
    label: &str,
    url: String,
    background: Option<port::Color>,
    focused: bool,
    shared: Option<Retained<objc2_web_kit::WKWebViewConfiguration>>,
) -> Result<*mut WebView, String> {
    let base = crate::frontend::with_schemes(wry::WebViewBuilder::new(), app.clone());
    let mut builder = crate::frontend::webview_builder(base, app, label, url, background)
        .with_accept_first_mouse(true);
    if let Some(configuration) = shared {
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

// The window notifications of the port.

/// The listeners of the window events of each window, by the address of its NSWindow.
static LISTENERS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<usize, Vec<WindowListener>>>,
> = std::sync::OnceLock::new();

/// The windows whose notifications a block of this adapter already observes.
static OBSERVED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<usize>>> =
    std::sync::OnceLock::new();

/// The AppKit notifications of a window that the adapter observes, each with the port event that it reports.
pub fn window_notifications() -> Vec<(&'static objc2_foundation::NSString, WindowEvent)> {
    // SAFETY: the notification names are constant NSString objects of AppKit that live as long as the process.
    unsafe {
        vec![
            (
                objc2_app_kit::NSWindowDidResizeNotification,
                WindowEvent::Resized,
            ),
            (
                objc2_app_kit::NSWindowDidMoveNotification,
                WindowEvent::Moved,
            ),
            (
                objc2_app_kit::NSWindowDidBecomeKeyNotification,
                WindowEvent::Focused(true),
            ),
            (
                objc2_app_kit::NSWindowDidResignKeyNotification,
                WindowEvent::Focused(false),
            ),
            (
                objc2_app_kit::NSWindowWillCloseNotification,
                WindowEvent::Destroyed,
            ),
        ]
    }
}

/// Observes the resize, move, key and close notifications of the window and reports them as port events. The
/// observations live as long as the window; a listener that ends leaves its calls unused.
fn observe_window(window: *mut c_void, listener: WindowListener) {
    let key = window as usize;
    crate::frontend::locked(LISTENERS.get_or_init(Default::default), "window listeners")
        .entry(key)
        .or_default()
        .push(listener);
    let mut observed =
        crate::frontend::locked(OBSERVED.get_or_init(Default::default), "observed windows");
    if !observed.insert(key) {
        return;
    }
    unsafe {
        let center = objc2_foundation::NSNotificationCenter::defaultCenter();
        for (name, event) in window_notifications() {
            let block = block2::RcBlock::new(
                move |note: std::ptr::NonNull<objc2_foundation::NSNotification>| {
                    let note = note.as_ptr();
                    let window: *mut c_void = msg_send![note, object];
                    fire(window as usize, &event);
                },
            );
            // default: the note names its window, so the observer needs no object and fire chooses the listeners.
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block);
            // default: the observer lives as long as the window, which outlives the listeners of its pages.
            std::mem::forget(block);
        }
    }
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

// The handler of the GURL Apple events, which holds the application of the host.
define_class!(
    #[unsafe(super(objc2_foundation::NSObject))]
    #[thread_kind = AnyThread]
    #[ivars = port::AppHandle]
    struct LinkHandler;

    impl LinkHandler {
        #[unsafe(method(handleGURL:withReplyEvent:))]
        fn handle_gurl(
            &self,
            event: &objc2_foundation::NSAppleEventDescriptor,
            _reply: *mut objc2::runtime::AnyObject,
        ) {
            let url = event
                .descriptorForKeyword(0x4755_524c /* GURL */)
                .and_then(|descriptor| descriptor.stringValue().map(|text| text.to_string()));
            if let Some(url) = url {
                soksak_host::deep_link::open(self.ivars(), url);
            }
        }
    }
);

/// The handler of the GURL Apple events of the process, which the adapter installs once.
static LINK_HANDLER: std::sync::OnceLock<Retained<LinkHandler>> = std::sync::OnceLock::new();

/// Registers the Apple event handler of the GURL deep links, which the system sends for the link that launched the
/// application and for every link that arrives while it runs.
fn register_deep_links(app: port::AppHandle) {
    let handler = LINK_HANDLER.get_or_init(|| {
        let allocated = LinkHandler::alloc().set_ivars(app.clone());
        // default: the init of NSObject is the designated initializer of the handler.
        unsafe { objc2::msg_send![super(allocated), init] }
    });
    unsafe {
        let manager = objc2_foundation::NSAppleEventManager::sharedAppleEventManager();
        manager.setEventHandler_andSelector_forEventClass_andEventID(
            handler,
            objc2::sel!(handleGURL:withReplyEvent:),
            0x4755_524c, /* GURL, the event class of an Internet address */
            0x4755_524c, /* GURL, the event id of an open request */
        );
    }
}

// The panels and the directories.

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
    fn application(&self) -> Result<gpui::Application, String> {
        Ok(gpui::application())
    }

    /// AppKit runs the run loop of WebKit, which is the event loop of GPUI.
    fn start_main_context(&self, _cx: &mut gpui::App) -> Result<(), String> {
        Ok(())
    }

    /// The run loop of AppKit wakes for each source that any thread adds.
    fn wake_main_context(&self) {}

    /// WebKit loads the page files at the app scheme, so the page has the origin of `app://localhost`.
    fn page_origin(&self) -> &'static str {
        crate::PAGE_APP_ORIGIN
    }

    /// WebKit gives the handler the address that the page requests, `soksak://<owner>/<path>`.
    fn scheme_document(&self, address: &http::Uri) -> (String, String) {
        soksak_host::start::owner_in_host(address)
    }

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        ns_window_of(window)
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

    fn main_webview(
        &self,
        window: &gpui::Window,
        app: port::AppHandle,
        label: &str,
        background: Option<port::Color>,
    ) -> Result<*mut WebView, String> {
        main_webview(window, app, label, background)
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
        set_webview_auto_resize(view, auto_resize);
        Ok(())
    }

    fn set_menu(&self, app: &port::AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        menu::set_menu(app, menus)
    }

    fn register_deep_links(&self, app: port::AppHandle) -> Result<(), String> {
        register_deep_links(app);
        Ok(())
    }

    fn install_dock(
        &self,
        new_window: Box<dyn Fn()>,
        _open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String> {
        // The application delegate of GPUI answers the dock menu request, so the menu goes through the
        // dock menu of GPUI and its action runs the new window item.
        crate::framework::DOCK_NEW_WINDOW.with(|item| *item.borrow_mut() = Some(new_window));
        crate::service::post(Box::new(|cx: &mut gpui::App| {
            cx.set_dock_menu(vec![gpui::MenuItem::Action {
                name: "새 창".into(),
                action: Box::new(crate::framework::DockNewWindow),
                os_action: None,
                checked: false,
                disabled: false,
            }]);
        }))
    }

    /// AppKit shows a panel on the main thread.
    fn choose_folder(
        &self,
        window: *mut c_void,
        title: &str,
    ) -> Result<Option<std::path::PathBuf>, String> {
        let (window, title) = (window as usize, title.to_string());
        crate::service::on_main(move || choose_folder(window as *mut c_void, &title))?
    }

    /// AppKit shows a panel on the main thread.
    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<std::path::PathBuf>,
    ) -> Result<Option<std::path::PathBuf>, String> {
        let (window, name) = (window as usize, name.to_string());
        crate::service::on_main(move || save_file(window as *mut c_void, &name, directory))?
    }
}
