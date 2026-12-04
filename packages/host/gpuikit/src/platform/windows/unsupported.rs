//! The operations of the platform interface that the Windows implementation of the GPUI framework adapter does not implement.
//! Every function returns a "not implemented on windows" error.

use std::ffi::c_void;
use std::path::PathBuf;

use soksak_host::framework::{AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview};
use soksak_host::menu::Menu;
use wry::WebView;

use super::super::WindowListener;

/// Returns an error that names operation.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on windows"))
}

pub fn native_window() -> Result<*mut c_void, String> {
    missing("native window")
}

pub fn title(_window: *mut c_void) -> Result<String, String> {
    missing("window title")
}

pub fn set_title(_window: *mut c_void, _title: &str) -> Result<(), String> {
    missing("window title change")
}

pub fn focus_window(_window: *mut c_void) -> Result<(), String> {
    missing("window focus")
}

pub fn is_focused(_window: *mut c_void) -> Result<bool, String> {
    missing("window focus state")
}

pub fn close_window(_window: *mut c_void) -> Result<(), String> {
    missing("window close")
}

pub fn scale_factor(_window: *mut c_void) -> Result<f64, String> {
    missing("window scale factor")
}

pub fn size(_window: *mut c_void) -> Result<LogicalSize, String> {
    missing("window size")
}

pub fn position(_window: *mut c_void) -> Result<LogicalPosition, String> {
    missing("window position")
}

pub fn set_size(_window: *mut c_void, _size: LogicalSize) -> Result<(), String> {
    missing("window size change")
}

pub fn set_position(_window: *mut c_void, _position: LogicalPosition) -> Result<(), String> {
    missing("window position change")
}

pub fn maximize(_window: *mut c_void) -> Result<(), String> {
    missing("window maximize")
}

pub fn unmaximize(_window: *mut c_void) -> Result<(), String> {
    missing("window unmaximize")
}

pub fn is_maximized(_window: *mut c_void) -> Result<bool, String> {
    missing("window maximize state")
}

pub fn is_fullscreen(_window: *mut c_void) -> Result<bool, String> {
    missing("window full screen state")
}

pub fn is_minimized(_window: *mut c_void) -> Result<bool, String> {
    missing("window minimize state")
}

pub fn observe_window(_window: *mut c_void, _listener: WindowListener) -> Result<(), String> {
    missing("window events")
}

pub fn main_webview(
    _app: AppHandle,
    _label: &str,
    _background: Option<Color>,
) -> Result<*mut WebView, String> {
    missing("main webview")
}

pub fn add_child(_main: *mut WebView) -> Result<*mut WebView, String> {
    missing("child webview")
}

pub fn platform_webview(_view: *mut WebView) -> Result<PlatformWebview, String> {
    missing("platform webview")
}

pub fn set_webview_auto_resize(_view: *mut WebView, _auto_resize: bool) -> Result<(), String> {
    missing("webview auto resize")
}

pub fn set_menu(_app: &AppHandle, _menus: Vec<Menu>) -> Result<(), String> {
    missing("application menu")
}

pub fn register_deep_links(_app: AppHandle) -> Result<(), String> {
    missing("deep links")
}

pub fn choose_folder(_window: *mut c_void, _title: &str) -> Result<Option<PathBuf>, String> {
    missing("folder panel")
}

pub fn save_file(
    _window: *mut c_void,
    _name: &str,
    _directory: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    missing("save panel")
}
