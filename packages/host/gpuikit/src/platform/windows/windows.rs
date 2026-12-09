//! The Windows implementation of the platform interface of the GPUI framework adapter: GPUI on its Windows backend, the window
//! operations on the HWND of a GPUI window, which is the window of this implementation, and the window composition of the host
//! library (`composition_window`, K2 of docs/spec/hosts.md#gpuikit-decisions). A window of Windows has no main page: GPUI draws the
//! workbench, and the views and the document regions lie in the native view of the host library, a child window of the GPUI window
//! over its client area below the window buttons. The application menu is the hidden menu bar of each GPUI window (menu.rs), the
//! folder and the save panels are the file dialogs of the system owned by the window (panels.rs), and the deep links of this start
//! and of each later start arrive through deep_links.rs.

use std::collections::HashSet;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use ::windows::Win32::Foundation::HWND;
use gpui_kit as gpui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use soksak_host::framework::{AppHandle, LogicalPosition, LogicalSize, WindowEvent};
use soksak_host::menu::Menu;

use super::{MainPage, PanelAnswer, Platform, WindowListener};

#[path = "deep_links.rs"]
pub mod deep_links;
#[path = "menu.rs"]
pub mod menu;
#[path = "menu_bar.rs"]
mod menu_bar;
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

/// The HWND of a GPUI window.
pub struct ParentWindow(HWND);

impl ParentWindow {
    /// The HWND of the parent window, as a window of this implementation.
    pub fn window(&self) -> *mut c_void {
        self.0.0
    }
}

/// The HWND of a GPUI window, the parent of its native view.
pub fn parent_window(window: &gpui::Window) -> Result<ParentWindow, String> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| format!("the GPUI window has no window handle: {error}"))?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("the GPUI window is not a Win32 window".to_string());
    };
    Ok(ParentWindow(HWND(handle.hwnd.get() as *mut c_void)))
}

// The window composition.

/// The GPUI windows whose resize places their native view again, by HWND.
static COMPOSED: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn composed() -> std::sync::MutexGuard<'static, HashSet<usize>> {
    crate::frontend::locked(COMPOSED.get_or_init(Default::default), "composed windows")
}

/// Places the native view of the composed window again after a resize, and forgets the window when it closes.
fn composed_window_changed(window: usize, event: &WindowEvent) {
    match event {
        WindowEvent::Destroyed => {
            composed().remove(&window);
        }
        WindowEvent::Resized => {
            if let Err(error) = soksak_host::platform::fill_native_view(window) {
                soksak_host::application_log::log_error("window composition", error);
            }
        }
        // default: the other events of the window leave the native view where it is.
        _ => {}
    }
}

/// Creates the window composition of a GPUI window: the native view of the host library, which this function places over the client
/// area of the GPUI window directly below the window buttons and shows, and places again at each resize of the window. The first
/// composition of a window also shows the application menu in it. inset receives 0, because the menu bar of a window is hidden and
/// the composition starts at the top of the client area. Returns the GPUI window, the window that the host library reads; a second
/// composition of a window places the same view again.
pub fn compose(window: &gpui::Window, inset: Box<dyn Fn(f64)>) -> Result<*mut c_void, String> {
    let native = parent_window(window)?.window();
    let key = native as usize;
    soksak_host::platform::fill_native_view(key)?;
    if composed().insert(key) {
        let added = window::observe(
            native,
            Box::new(move |event| composed_window_changed(key, event)),
        )
        .and_then(|()| menu::add_window(native));
        if let Err(error) = added {
            composed().remove(&key);
            return Err(error);
        }
    }
    inset(0.0);
    Ok(native)
}

impl Platform for Windows {
    fn application(&self) -> Result<gpui::Application, String> {
        application()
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

    /// The adapter holds no web view on Windows: the host library ends the WebView2 controllers of the document regions and of the
    /// HTML views with their surfaces.
    fn end_application(&self) {}

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        parent_window(window).map(|parent| parent.window())
    }

    /// A window of Windows holds the window composition of the host library and draws the workbench in GPUI.
    fn main_page(&self) -> Option<&'static dyn MainPage> {
        None
    }

    fn composition_window(
        &self,
        window: &gpui::Window,
        inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String> {
        compose(window, inset)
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
