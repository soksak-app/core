//! The Windows implementation of the platform interface of the GPUI framework adapter: GPUI on its Windows backend, whose
//! message loop of the main thread also runs the WebView2 controllers of the wry web views, the window operations on the
//! HWND of a GPUI window, which is the window of this implementation, and the wry web views, WebView2 controllers in container
//! windows that wry creates as children of that HWND; the window that the host library reads is the container of the main web
//! view. The application menu is the menu bar of each GPUI window (menu.rs), and the folder and the save panels are the file
//! dialogs of the system owned by the window (panels.rs).

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor};
use ::windows::core::Interface as _;
use gpui_kit as gpui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle, Win32WindowHandle};
use soksak_host::framework::{
    AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
use wry::{Rect, WebView, WebViewBuilderExtWindows as _, WebViewExtWindows as _};

use super::{Platform, WindowListener};

#[path = "menu.rs"]
pub mod menu;
#[path = "panels.rs"]
pub mod panels;
#[path = "window.rs"]
pub mod window;

/// The Windows implementation of the platform interface.
pub(crate) struct Windows;

/// Returns the Windows implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Windows
}

/// The GPUI application on the Windows backend of GPUI, which starts OLE on the calling thread as a single-threaded apartment,
/// the apartment that WebView2 requires, and makes the thread the main thread of GPUI. The backend is created here and not
/// through `gpui_kit::platform::application`, which panics when the backend does not start, so the error of the start is
/// returned to the host.
pub fn application() -> Result<gpui::Application, String> {
    let platform = gpui_windows::WindowsPlatform::new(false)
        .map_err(|error| format!("the Windows backend of GPUI did not start: {error:#}"))?;
    Ok(gpui::Application::with_platform(Rc::new(platform)))
}

/// The parent window of a wry web view: the HWND of a GPUI window, given to wry as a Win32 window handle.
pub struct ParentWindow(HWND);

impl HasWindowHandle for ParentWindow {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let handle = std::num::NonZeroIsize::new(self.0.0 as isize)
            .ok_or(raw_window_handle::HandleError::Unavailable)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
        // SAFETY: the handle names the window of a GPUI window, which lives while the record of the window holds it.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl ParentWindow {
    /// The HWND of the parent window, as a window of this implementation.
    pub fn window(&self) -> *mut c_void {
        self.0.0
    }
}

/// The parent window of the web views of a GPUI window: its HWND.
pub fn parent_window(window: &gpui::Window) -> Result<ParentWindow, String> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| format!("the GPUI window has no window handle: {error}"))?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("the GPUI window is not a Win32 window".to_string());
    };
    Ok(ParentWindow(HWND(handle.hwnd.get() as *mut c_void)))
}

// The web views.

/// Builds the web view of builder as a child of parent at bounds. WebView2 places the controller of the web view in the client
/// area of its parent window, above the drawing of GPUI, whose DirectComposition target is not topmost.
pub fn build_child(
    builder: wry::WebViewBuilder<'_>,
    parent: &ParentWindow,
    bounds: Rect,
) -> Result<WebView, String> {
    builder
        .with_bounds(bounds)
        .build_as_child(parent)
        .map_err(|error| error.to_string())
}

/// The window of each web view of the host and whether the web view follows the size of its window.
struct Placement {
    window: usize,
    auto_resize: bool,
}

static PLACEMENTS: OnceLock<Mutex<HashMap<usize, Placement>>> = OnceLock::new();

/// The windows whose resize places the web views that follow their size.
static FOLLOWED: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn placements() -> std::sync::MutexGuard<'static, HashMap<usize, Placement>> {
    crate::frontend::locked(
        PLACEMENTS.get_or_init(Default::default),
        "web view placements",
    )
}

/// Records view as a web view of the host in window.
pub fn place(view: *mut WebView, window: *mut c_void) {
    placements().insert(
        view as usize,
        Placement {
            window: window as usize,
            auto_resize: false,
        },
    );
}

/// Sets whether view follows the size of its window. The first web view of a window that follows its size observes the window,
/// whose resize then places every such web view over its whole client area.
pub fn set_auto_resize(view: *mut WebView, auto_resize: bool) -> Result<(), String> {
    let window = {
        let mut placements = placements();
        let placement = placements
            .get_mut(&(view as usize))
            .ok_or("the web view is not a web view of the host")?;
        placement.auto_resize = auto_resize;
        placement.window
    };
    if !auto_resize {
        return Ok(());
    }
    let mut followed =
        crate::frontend::locked(FOLLOWED.get_or_init(Default::default), "followed windows");
    if !followed.insert(window) {
        return Ok(());
    }
    let observed = window::observe(
        window as *mut c_void,
        Box::new(move |event| window_changed(window, event)),
    );
    if observed.is_err() {
        followed.remove(&window);
    }
    observed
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

/// Places the web views of window that follow its size over its whole client area after it changed, and forgets the window
/// when it closes.
fn window_changed(window: usize, event: &WindowEvent) {
    if *event == WindowEvent::Destroyed {
        crate::frontend::locked(FOLLOWED.get_or_init(Default::default), "followed windows")
            .remove(&window);
        return;
    }
    if *event != WindowEvent::Resized {
        return;
    }
    let size = match window::size(window as *mut c_void) {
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

fn window_of(view: *mut WebView) -> Result<*mut c_void, String> {
    placements()
        .get(&(view as usize))
        .map(|placement| placement.window as *mut c_void)
        .ok_or_else(|| "the web view is not a web view of the host".to_string())
}

/// Builds a web view of the host as a child of window at bounds. WebView2 registers the schemes of the host for each web view,
/// so every web view takes them; a child web view takes the environment of the main web view of its window, which holds the
/// browser process and the user data folder, as the configuration of the main web view holds them on macOS.
fn build_webview(
    window: *mut c_void,
    app: AppHandle,
    label: &str,
    url: String,
    background: Option<Color>,
    bounds: Rect,
    environment: Option<ICoreWebView2Environment>,
) -> Result<*mut WebView, String> {
    let mut base = crate::frontend::with_schemes(wry::WebViewBuilder::new(), app.clone());
    if let Some(environment) = environment {
        base = base.with_environment(environment);
    }
    let view = build_child(
        crate::frontend::webview_builder(base, app, label, url, background),
        &ParentWindow(HWND(window)),
        bounds,
    )
    .map_err(|error| format!("webview {label}: {error}"))?;
    let view = Box::into_raw(Box::new(view));
    place(view, window);
    Ok(view)
}

/// The ICoreWebView2, the ICoreWebView2Controller and the parent HWND of the controller of a web view, as the Tauri adapter
/// gives them. wry creates that parent as a container child window of the GPUI window, so the window of a web view is its
/// container, as the window of a web view on Linux is the GtkWindow of its container, and the Windows host library derives the
/// same window from the controller when it registers the input of the web view.
pub fn webview_handles(view: &WebView) -> Result<PlatformWebview, String> {
    let controller = view.controller();
    let mut parent = HWND::default();
    // SAFETY: the controller is valid while the web view lives, and parent is valid for one write.
    unsafe { controller.ParentWindow(&mut parent) }
        .map_err(|error| format!("the web view has no parent window: {error}"))?;
    // The pointers are borrowed: the wry web view holds its controller and its ICoreWebView2 until it is dropped.
    Ok(PlatformWebview {
        webview: view.webview().as_raw(),
        controller: controller.as_raw(),
        window: parent.0,
    })
}

/// The window and the main web view that [`register_main`] passes to `set_main_webview` for view. The window is the GPUI window,
/// the top-level window of the container of the web view, because the window operations of the host, such as the preparation by the
/// desktop window manager, act on a top-level window. The main web view is the identity that the host gives the web view
/// (`view_id`): on Windows the host reads the main web view as an ICoreWebView2Controller, and the address of another interface
/// makes its calls run methods of that other interface.
pub fn main_registration(view: &WebView) -> Result<(usize, usize), String> {
    let handles = webview_handles(view)?;
    // SAFETY: GetAncestor accepts any window handle and answers no window for a handle that names none.
    let window = unsafe { GetAncestor(HWND(handles.window), GA_ROOT) };
    if window.is_invalid() {
        return Err(format!(
            "the container {:?} of the web view has no top-level window",
            handles.window
        ));
    }
    let main = soksak_host::platform::current()?.view_id(&handles)?;
    Ok((window.0 as usize, main))
}

/// Registers view as the main web view of its window in the host library, and shows the application menu in that window.
fn register_main(view: &WebView) -> Result<(), String> {
    let (window, main) =
        main_registration(view).map_err(|error| format!("main webview: {error}"))?;
    soksak_host::platform::current()
        .and_then(|platform| platform.set_main_webview(window, main))
        .map_err(|error| format!("main webview: {error}"))?;
    menu::add_window(window as *mut c_void)
}

impl Platform for Windows {
    fn application(&self) -> Result<gpui::Application, String> {
        application()
    }

    /// WebView2 delivers its events as window messages of the thread that created it, which the message loop of GPUI already
    /// dispatches, so no loop of a toolkit runs inside GPUI.
    fn start_main_context(&self, _cx: &mut gpui::App) -> Result<(), String> {
        Ok(())
    }

    /// The message loop of GPUI dispatches the messages of WebView2, so host work outside it leaves nothing to wake.
    fn wake_main_context(&self) {}

    /// WebView2 has no custom scheme here: wry serves each custom protocol `<scheme>://<host>` at `http://<scheme>.<host>`, because
    /// the adapter leaves its https form off, so the page files `app://localhost` have the origin `http://app.localhost`.
    fn page_origin(&self) -> &'static str {
        "http://app.localhost"
    }

    /// WebView2 refuses a cross-origin request of a scheme that is not http or https (`CorsDisabledScheme`), so the page requests a
    /// document `soksak://<owner>/<path>` at `http://soksak.<owner>.localhost/<path>`: wry serves a custom protocol
    /// `<scheme>://<rest>` at `http://<scheme>.<rest>`, which Tauri documents as `http://<scheme>.localhost/<path>`, and the owner
    /// under `localhost` keeps one origin for each owner on a loopback name. wry gives the handler that request as
    /// `soksak://<owner>.localhost/<path>`.
    fn scheme_document(&self, address: &http::Uri) -> (String, String) {
        soksak_host::start::owner_in_local_host(address)
    }

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        parent_window(window).map(|parent| parent.window())
    }

    fn title(&self, window: *mut c_void) -> Result<String, String> {
        window::title(window)
    }

    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String> {
        window::set_title(window, title)
    }

    fn focus_window(&self, window: *mut c_void) -> Result<(), String> {
        window::focus_window(window)
    }

    fn is_focused(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_focused(window)
    }

    fn close_window(&self, window: *mut c_void) -> Result<(), String> {
        window::close_window(window)
    }

    /// Windows destroys the child windows of a window with it, the WebView2 windows among them, and the subclass of the window
    /// reports its close to the listeners in WM_DESTROY (`window.rs`), so GPUI closes the window now.
    fn end_window(
        &self,
        _window: *mut c_void,
        _views: Box<dyn FnOnce() -> Vec<*mut WebView>>,
        _remove: Box<dyn FnOnce() + Send>,
    ) -> bool {
        true
    }

    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String> {
        window::scale_factor(window)
    }

    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String> {
        window::size(window)
    }

    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String> {
        window::position(window)
    }

    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String> {
        window::set_size(window, size)
    }

    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
        window::set_position(window, position)
    }

    fn maximize(&self, window: *mut c_void) -> Result<(), String> {
        window::maximize(window)
    }

    fn unmaximize(&self, window: *mut c_void) -> Result<(), String> {
        window::unmaximize(window)
    }

    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_maximized(window)
    }

    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_fullscreen(window)
    }

    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_minimized(window)
    }

    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String> {
        window::observe(window, listener)
    }

    fn main_webview(
        &self,
        window: &gpui::Window,
        app: AppHandle,
        label: &str,
        background: Option<Color>,
    ) -> Result<*mut WebView, String> {
        let window = parent_window(window)?.window();
        let size = window::size(window)?;
        let view = build_webview(
            window,
            app,
            label,
            format!("{}/", crate::PAGE_APP_ORIGIN),
            background,
            logical_bounds(LogicalPosition::new(0.0, 0.0), size),
            None,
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
        let window = window_of(main)?;
        let view = build_webview(
            window,
            crate::app(),
            &label,
            url.to_string(),
            background,
            logical_bounds(position, size),
            Some(unsafe { (*main).environment() }),
        )?;
        if focused {
            unsafe { (*view).focus() }
                .map_err(|error| format!("webview {label}: focus: {error}"))?;
        }
        Ok(view)
    }

    fn close_webview(&self, view: *mut WebView) {
        placements().remove(&(view as usize));
        drop(unsafe { Box::from_raw(view) });
    }

    fn platform_webview(&self, view: *mut WebView) -> Result<PlatformWebview, String> {
        window_of(view)?;
        webview_handles(unsafe { &*view })
    }

    fn set_webview_auto_resize(&self, view: *mut WebView, auto_resize: bool) -> Result<(), String> {
        set_auto_resize(view, auto_resize)
    }

    fn set_menu(&self, app: &AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        menu::set_menu(menus, super::menu_bar::host_items(app))
    }

    /// Receives the deep links of later starts through the host library, which registers the scheme of the current user and
    /// delivers the address of this start and of each later start; a later start with an address delivers it to the running
    /// process and ends with status 0, and one without an address runs without deep links, as on Linux.
    fn register_deep_links(&self, app: AppHandle) -> Result<(), String> {
        soksak_host::deep_link::receive_later_starts(&app)
    }

    /// Installs the jump list of the application identifier of the build, the Dock menu of Windows, through the host platform
    /// operation, as the other hosts install it; on Windows `register_deep_links` receives the deep links.
    fn install_dock(
        &self,
        new_window: Box<dyn Fn()>,
        open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String> {
        soksak_host::platform::current()?.install_dock_menu(
            soksak_sok::identity::identity(),
            new_window,
            open_link,
        )
    }

    /// The dialog of a panel runs on a thread of its own, and the calling thread waits for it.
    fn choose_folder(&self, window: *mut c_void, title: &str) -> Result<Option<PathBuf>, String> {
        panels::choose_folder(window, title)
    }

    /// The dialog of a panel runs on a thread of its own, and the calling thread waits for it.
    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
    ) -> Result<Option<PathBuf>, String> {
        panels::save_file(window, name, directory)
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/windows/scheme_test.rs"]
mod scheme_test;
