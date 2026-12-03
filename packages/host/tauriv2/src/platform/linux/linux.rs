//! The Linux functions of the framework adapter. The language host library has no Linux platform implementation
//! (docs/spec/hosts.md#linux-state), so each function returns a "not implemented on linux" error.

use std::ffi::c_void;

use soksak_host::framework::{self as port, PlatformWebview};

/// Returns an error that contains operation in its name.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on linux"))
}

pub(crate) fn prepare_window<'a>(
    builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
) -> Result<tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>, String> {
    drop(builder);
    missing("window preparation")
}

pub(crate) fn platform_webview(
    _webview: &tauri::webview::PlatformWebview,
) -> port::Result<PlatformWebview> {
    missing("native web view handles").map_err(port::Error::from)
}

pub(crate) fn ns_window(_window: &tauri::Window) -> port::Result<*mut c_void> {
    missing("native window handle").map_err(port::Error::from)
}

pub(crate) fn show_window(_window: &tauri::Window) -> port::Result<()> {
    missing("window show").map_err(port::Error::from)
}

pub(crate) fn watch_page_process_end(
    builder: tauri::Builder<tauri::Wry>,
    _ended: impl Fn(&tauri::Webview) + Send + Sync + 'static,
) -> Result<tauri::Builder<tauri::Wry>, String> {
    drop(builder);
    missing("the watch of the end of a page process")
}

pub(crate) fn launch_activation(
    builder: tauri::Builder<tauri::Wry>,
    _ignore_other_apps: bool,
) -> Result<tauri::Builder<tauri::Wry>, String> {
    drop(builder);
    missing("launch activation")
}
