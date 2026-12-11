//! The Windows implementation of the platform interface of the GPUI framework adapter: GPUI on its Windows backend, whose
//! message loop of the main thread also runs the WebView2 controllers of the wry web views, the window operations on the
//! HWND of a GPUI window, which is the window of this implementation, and the wry web views, WebView2 controllers in container
//! windows that wry creates as children of that HWND; the window that the host library reads is the container of the main web
//! view. The main page of the web views is page.rs, whose calls the bindings of the main page route to the library (the
//! bindings of the main page, `../darwin/bindings.rs`, which hold no macOS code). The application menu is the menu bar of
//! each GPUI window (menu.rs), the folder and the save panels are the file dialogs of the system owned by the window
//! (panels.rs), and the deep links of this start and of each later start arrive through deep_links.rs.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use ::windows::Win32::Foundation::{CloseHandle, HWND, WAIT_OBJECT_0};
use ::windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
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

use super::{MainPage, PanelAnswer, Platform, WindowListener};

#[path = "../darwin/bindings.rs"]
mod bindings;
#[path = "deep_links.rs"]
pub mod deep_links;
#[path = "menu.rs"]
pub mod menu;
#[path = "menu_bar.rs"]
mod menu_bar;
#[path = "page.rs"]
mod page;
#[path = "panels.rs"]
pub mod panels;
#[path = "top_layer.rs"]
mod top_layer;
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
    application_with_assets(crate::workbench::WorkbenchAssets::default())
}

fn application_with_assets(
    assets: crate::workbench::WorkbenchAssets,
) -> Result<gpui::Application, String> {
    // default: a second application of the same process, as in a test, keeps the provider that the first gave.
    let _ = soksak_host::top_layer::provide(&top_layer::WindowsTopLayer);
    let platform = gpui_windows::WindowsPlatform::new(false)
        .map_err(|error| format!("the Windows backend of GPUI did not start: {error:#}"))?;
    Ok(gpui::Application::with_platform(Rc::new(platform)).with_assets(assets))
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
/// area of its parent window, above the drawing of GPUI, whose DirectComposition target is not topmost. The browser process of the
/// web view is recorded for `end_browsers`.
pub fn build_child(
    builder: wry::WebViewBuilder<'_>,
    parent: &ParentWindow,
    bounds: Rect,
) -> Result<WebView, String> {
    let view = builder
        .with_bounds(bounds)
        .build_as_child(parent)
        .map_err(|error| error.to_string())?;
    match browser_process(&view) {
        Ok(process) => {
            crate::frontend::locked(BROWSERS.get_or_init(Default::default), "browser processes")
                .insert(process);
        }
        Err(error) => soksak_host::application_log::log_error("web view", error),
    }
    Ok(view)
}

/// The time for which the end of the application waits for the browser processes of its closed web views.
const BROWSER_END: std::time::Duration = std::time::Duration::from_secs(5);

/// The browser processes of the web views that `build_child` built, which `end_browsers` waits for.
static BROWSERS: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();

/// The identifier of the browser process of WebView2 that holds the web view: the process of its environment and its user data
/// folder, which ends after the last web view of that environment closes.
pub fn browser_process(view: &WebView) -> Result<u32, String> {
    let mut process = 0u32;
    // SAFETY: the ICoreWebView2 is valid while the web view lives, and process is valid for one write.
    unsafe { view.webview().BrowserProcessId(&mut process) }
        .map_err(|error| format!("the web view names no browser process: {error}"))?;
    Ok(process)
}

/// Waits up to limit for the browser processes of the web views that `build_child` built to end, after the web views closed. A
/// browser process ends on its own after the last web view of its environment closes, but not at once: a host that exits right after
/// the close leaves it running for a while, with its crashpad handler and its GPU process. Each process is waited for once; one
/// that still runs at the limit is named in the error. Call it after every web view closed, because a browser process of an open
/// web view runs on.
pub fn end_browsers(limit: std::time::Duration) -> Result<(), String> {
    let deadline = std::time::Instant::now() + limit;
    let processes: Vec<u32> =
        crate::frontend::locked(BROWSERS.get_or_init(Default::default), "browser processes")
            .drain()
            .collect();
    let mut running = Vec::new();
    for process in processes {
        // default: a process that cannot be opened ended, and Windows released its identifier.
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process) }) else {
            continue;
        };
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        // default: a time left over u32::MAX milliseconds waits the longest wait of WaitForSingleObject, which the deadline still ends.
        let milliseconds = u32::try_from(left.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: the handle was just opened with SYNCHRONIZE.
        let waited = unsafe { WaitForSingleObject(handle, milliseconds) };
        // SAFETY: the handle was opened above and is closed once.
        if let Err(error) = unsafe { CloseHandle(handle) } {
            soksak_host::application_log::log_error(
                "browser process",
                format!("close process {process}: {error}"),
            );
        }
        if waited != WAIT_OBJECT_0 {
            running.push(process);
        }
    }
    if running.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the browser processes {running:?} of the closed web views still run after {} ms",
        limit.as_millis()
    ))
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
/// so every web view takes them (page.rs); a child web view takes the environment of the main web view of its window, which holds the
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
    let mut base = page::with_schemes(wry::WebViewBuilder::new(), app.clone());
    if let Some(environment) = environment {
        base = base.with_environment(environment);
    }
    let view = build_child(
        page::webview_builder(base, app, label, url, background),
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
    let window = top_level(handles.window)?;
    let main = soksak_host::platform::current()?.view_id(&handles)?;
    Ok((window as usize, main))
}

/// The top-level window of container, the window of a web view on which the host library acts.
fn top_level(container: *mut c_void) -> Result<*mut c_void, String> {
    // SAFETY: GetAncestor accepts any window handle and answers no window for a handle that names none.
    let window = unsafe { GetAncestor(HWND(container), GA_ROOT) };
    if window.is_invalid() {
        return Err(format!(
            "the container {container:?} of the web view has no top-level window"
        ));
    }
    Ok(window.0)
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

/// Creates the main web view of the GPUI window at the page address url over the whole client area and registers it as the main
/// web view of its window.
fn main_webview(
    window: &gpui::Window,
    app: AppHandle,
    label: &str,
    url: String,
    background: Option<Color>,
) -> Result<*mut WebView, String> {
    let window = parent_window(window)?.window();
    let size = window::size(window)?;
    let view = build_webview(
        window,
        app,
        label,
        url,
        background,
        logical_bounds(LogicalPosition::new(0.0, 0.0), size),
        None,
    )?;
    if let Err(error) = register_main(unsafe { &*view }) {
        close_webview(view);
        return Err(error);
    }
    Ok(view)
}

/// Adds a child web view to the window of the main web view main, in the environment of the main web view.
fn add_child(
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
        unsafe { (*view).focus() }.map_err(|error| format!("webview {label}: focus: {error}"))?;
    }
    Ok(view)
}

/// Forgets the placement of the web view and drops it, which removes it from its window.
fn close_webview(view: *mut WebView) {
    placements().remove(&(view as usize));
    // SAFETY: view is a web view that build_webview boxed, and its caller gives it up here.
    drop(unsafe { Box::from_raw(view) });
}

/// The native handles of a web view of the host. Its window is the GPUI window, the top-level window of its container, because the
/// host library reads it as the window of the web view (`native_window` of the framework) and acts on a top-level window, as the
/// window of a Tauri web view on Windows is its top-level window.
fn platform_webview(view: *mut WebView) -> Result<PlatformWebview, String> {
    window_of(view)?;
    let handles = webview_handles(unsafe { &*view })?;
    Ok(PlatformWebview {
        window: top_level(handles.window)?,
        ..handles
    })
}

impl Platform for Windows {
    fn application(&self, assets: crate::workbench::WorkbenchAssets) -> Result<gpui::Application, String> {
        application_with_assets(assets)
    }

    /// WebView2 delivers its events as window messages of the thread that created it, which the message loop of GPUI already
    /// dispatches, so no loop of a toolkit runs inside GPUI.
    ///
    /// The start also registers the program for the deep link scheme of the current user and delivers the address of this start
    /// and of each later start to the host, before the host opens the configuration directory, whose lock the running process
    /// holds. When another process of the application identifier receives the deep links, such as a run of the same build with
    /// another configuration directory, a start with an address delivers it to that process and ends with status 0, and a start
    /// without one runs without deep links, as on Linux.
    fn start_main_context(&self, _cx: &mut gpui::App) -> Result<(), String> {
        let app = crate::app();
        let id = soksak_sok::identity::identity();
        let opened = app.clone();
        let (registration, running) =
            deep_links::register(id, soksak_host::deep_link::SCHEME, move |url| {
                soksak_host::deep_link::open(&opened, url);
            })?;
        let launch = soksak_host::launch_deep_link();
        match (registration, running, launch) {
            (deep_links::Registration::Primary, _, Some(url)) => {
                soksak_host::deep_link::open(&app, url.to_string());
                Ok(())
            }
            (deep_links::Registration::Primary, _, None) => Ok(()),
            (deep_links::Registration::Remote, Some(window), Some(url)) => {
                deep_links::send(window, url)?;
                soksak_host::application_log::log_info(
                    "deep link",
                    format!("the running process of {id} received the deep link of this start"),
                );
                std::process::exit(0);
            }
            (deep_links::Registration::Remote, _, _) => {
                soksak_host::application_log::log_info(
                    "deep link",
                    format!("another process of {id} receives the deep links"),
                );
                Ok(())
            }
        }
    }

    /// The message loop of GPUI dispatches the messages of WebView2, so host work outside it leaves nothing to wake.
    fn wake_main_context(&self) {}

    /// The browser process of WebView2 ends a while after the last web view of its environment closed, so the end waits for the
    /// browser processes of the closed web views, up to `BROWSER_END`; one that still runs then is recorded as an error.
    fn end_application(&self) {
        if let Err(error) = end_browsers(BROWSER_END) {
            soksak_host::application_log::log_error("application end", error);
        }
    }

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        parent_window(window).map(|parent| parent.window())
    }

    /// Each window shows the page workbench in the main web view of the main page of Windows.
    fn main_page(&self) -> Option<&'static dyn MainPage> {
        Some(&page::Page)
    }

    /// A window of Windows always holds the main web view of the main page, so the framework asks for no window composition.
    fn composition_window(
        &self,
        _window: &gpui::Window,
        _inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String> {
        Err("a window of Windows shows the main page and holds no window composition".to_string())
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
    fn end_window(&self, _window: *mut c_void, _remove: Box<dyn FnOnce() + Send>) -> bool {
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

    /// The subclass of the native window reports its events (`window.rs`), so nothing observes the GPUI window.
    fn watch_window(
        &self,
        _native: *mut c_void,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<crate::Shell>,
    ) {
    }

    fn set_menu(&self, app: &AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        menu::set_menu(menus, menu_bar::host_items(app))
    }

    /// Installs the jump list of the application identifier of the build, the Dock menu of Windows, through the host platform
    /// operation, as the other hosts install it; on Windows `start_main_context` receives the deep links (deep_links.rs).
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

    /// The dialog of a panel runs on a thread of its own, and answer receives its answer on the main thread.
    fn choose_folder(&self, window: *mut c_void, title: &str, answer: PanelAnswer) {
        panels::show_folder(window, title, answer);
    }

    /// The dialog of a panel runs on a thread of its own, and answer receives its answer on the main thread.
    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
        answer: PanelAnswer,
    ) {
        panels::show_save(window, name, directory, answer);
    }
}
