//! The Windows implementation of the platform interface of the GPUI framework adapter: GPUI on its Windows backend, whose
//! message loop of the main thread also runs the WebView2 controllers of the wry web views. The operations that this
//! implementation does not implement return `<operation> is not implemented on windows` from unsupported.rs.

use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit as gpui;
use soksak_host::framework::{AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview};
use soksak_host::menu::Menu;
use wry::WebView;

use super::{Platform, WindowListener};

#[path = "unsupported.rs"]
mod unsupported;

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

    fn native_window(&self, _window: &gpui::Window) -> Result<*mut c_void, String> {
        unsupported::native_window()
    }

    fn title(&self, window: *mut c_void) -> Result<String, String> {
        unsupported::title(window)
    }

    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String> {
        unsupported::set_title(window, title)
    }

    fn focus_window(&self, window: *mut c_void) -> Result<(), String> {
        unsupported::focus_window(window)
    }

    fn is_focused(&self, window: *mut c_void) -> Result<bool, String> {
        unsupported::is_focused(window)
    }

    fn close_window(&self, window: *mut c_void) -> Result<(), String> {
        unsupported::close_window(window)
    }

    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String> {
        unsupported::scale_factor(window)
    }

    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String> {
        unsupported::size(window)
    }

    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String> {
        unsupported::position(window)
    }

    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String> {
        unsupported::set_size(window, size)
    }

    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
        unsupported::set_position(window, position)
    }

    fn maximize(&self, window: *mut c_void) -> Result<(), String> {
        unsupported::maximize(window)
    }

    fn unmaximize(&self, window: *mut c_void) -> Result<(), String> {
        unsupported::unmaximize(window)
    }

    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String> {
        unsupported::is_maximized(window)
    }

    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String> {
        unsupported::is_fullscreen(window)
    }

    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String> {
        unsupported::is_minimized(window)
    }

    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String> {
        unsupported::observe_window(window, listener)
    }

    fn main_webview(
        &self,
        _window: &gpui::Window,
        app: AppHandle,
        label: &str,
        background: Option<Color>,
    ) -> Result<*mut WebView, String> {
        unsupported::main_webview(app, label, background)
    }

    fn add_child(
        &self,
        main: *mut WebView,
        _label: String,
        _url: url::Url,
        _background: Option<Color>,
        _focused: bool,
        _position: LogicalPosition,
        _size: LogicalSize,
    ) -> Result<*mut WebView, String> {
        unsupported::add_child(main)
    }

    fn close_webview(&self, view: *mut WebView) {
        drop(unsafe { Box::from_raw(view) });
    }

    fn platform_webview(&self, view: *mut WebView) -> Result<PlatformWebview, String> {
        unsupported::platform_webview(view)
    }

    fn set_webview_auto_resize(&self, view: *mut WebView, auto_resize: bool) -> Result<(), String> {
        unsupported::set_webview_auto_resize(view, auto_resize)
    }

    fn set_menu(&self, app: &AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        unsupported::set_menu(app, menus)
    }

    fn register_deep_links(&self, app: AppHandle) -> Result<(), String> {
        unsupported::register_deep_links(app)
    }

    fn choose_folder(&self, window: *mut c_void, title: &str) -> Result<Option<PathBuf>, String> {
        unsupported::choose_folder(window, title)
    }

    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
    ) -> Result<Option<PathBuf>, String> {
        unsupported::save_file(window, name, directory)
    }
}
