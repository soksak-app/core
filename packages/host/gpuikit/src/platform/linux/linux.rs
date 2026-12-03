//! The Linux implementation of the platform interface of the GPUI framework adapter. The language host library has no Linux
//! platform and wry creates no web view in a GPUI window on Linux, so each operation returns
//! `<operation> is not implemented on linux`.

use std::ffi::c_void;
use std::path::PathBuf;

use gpui_kit as gpui;
use soksak_host::framework::{AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview};
use soksak_host::menu::Menu;
use wry::WebView;

use super::{Platform, WindowListener};

/// The Linux implementation of the platform interface.
pub(crate) struct Linux;

/// Returns the Linux implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Linux
}

/// The error of an operation that Linux does not implement.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on linux"))
}

impl Platform for Linux {
    fn native_window(&self, _window: &gpui::Window) -> Result<*mut c_void, String> {
        missing("native window")
    }

    fn title(&self, _window: *mut c_void) -> Result<String, String> {
        missing("window title")
    }

    fn set_title(&self, _window: *mut c_void, _title: &str) -> Result<(), String> {
        missing("window title")
    }

    fn focus_window(&self, _window: *mut c_void) -> Result<(), String> {
        missing("window focus")
    }

    fn is_focused(&self, _window: *mut c_void) -> Result<bool, String> {
        missing("window focus")
    }

    fn close_window(&self, _window: *mut c_void) -> Result<(), String> {
        missing("window close")
    }

    fn scale_factor(&self, _window: *mut c_void) -> Result<f64, String> {
        missing("window scale factor")
    }

    fn size(&self, _window: *mut c_void) -> Result<LogicalSize, String> {
        missing("window size")
    }

    fn position(&self, _window: *mut c_void) -> Result<LogicalPosition, String> {
        missing("window position")
    }

    fn set_size(&self, _window: *mut c_void, _size: LogicalSize) -> Result<(), String> {
        missing("window size")
    }

    fn set_position(&self, _window: *mut c_void, _position: LogicalPosition) -> Result<(), String> {
        missing("window position")
    }

    fn maximize(&self, _window: *mut c_void) -> Result<(), String> {
        missing("window maximize")
    }

    fn unmaximize(&self, _window: *mut c_void) -> Result<(), String> {
        missing("window maximize")
    }

    fn is_maximized(&self, _window: *mut c_void) -> Result<bool, String> {
        missing("window maximize")
    }

    fn is_fullscreen(&self, _window: *mut c_void) -> Result<bool, String> {
        missing("window fullscreen")
    }

    fn is_minimized(&self, _window: *mut c_void) -> Result<bool, String> {
        missing("window minimize")
    }

    fn observe_window(
        &self,
        _window: *mut c_void,
        _listener: WindowListener,
    ) -> Result<(), String> {
        missing("window events")
    }

    fn main_webview(
        &self,
        _window: &gpui::Window,
        _app: AppHandle,
        _label: &str,
        _background: Option<Color>,
    ) -> Result<*mut WebView, String> {
        missing("main web view")
    }

    fn add_child(
        &self,
        _main: *mut WebView,
        _label: String,
        _url: url::Url,
        _background: Option<Color>,
        _focused: bool,
        _position: LogicalPosition,
        _size: LogicalSize,
    ) -> Result<*mut WebView, String> {
        missing("child web view")
    }

    fn platform_webview(&self, _view: *mut WebView) -> Result<PlatformWebview, String> {
        missing("web view handles")
    }

    fn set_webview_auto_resize(
        &self,
        _view: *mut WebView,
        _auto_resize: bool,
    ) -> Result<(), String> {
        missing("web view auto resize")
    }

    fn set_menu(&self, _app: &AppHandle, _menus: Vec<Menu>) -> Result<(), String> {
        missing("application menu")
    }

    fn register_deep_links(&self, _app: AppHandle) -> Result<(), String> {
        missing("deep links")
    }

    fn choose_folder(&self, _window: *mut c_void, _title: &str) -> Result<Option<PathBuf>, String> {
        missing("folder panel")
    }

    fn save_file(
        &self,
        _window: *mut c_void,
        _name: &str,
        _directory: Option<PathBuf>,
    ) -> Result<Option<PathBuf>, String> {
        missing("save panel")
    }
}
