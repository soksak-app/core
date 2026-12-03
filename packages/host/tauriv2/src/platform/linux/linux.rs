//! The Linux implementation of the platform interface of the Tauri framework adapter. The language host library has no Linux
//! platform implementation (docs/spec/hosts.md#linux-state), so each operation returns a "not implemented on linux" error.

use std::ffi::c_void;

use soksak_host::framework::{self as port, PlatformWebview};

use super::{PageProcessEnd, Platform};

/// The Linux implementation of the platform interface.
pub(crate) struct Linux;

/// Returns the Linux implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Linux
}

/// Returns an error that contains operation in its name.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on linux"))
}

impl Platform for Linux {
    fn prepare_window<'a>(
        &self,
        builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
    ) -> Result<tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>, String> {
        drop(builder);
        missing("window preparation")
    }

    fn platform_webview(
        &self,
        _webview: &tauri::webview::PlatformWebview,
    ) -> port::Result<PlatformWebview> {
        missing("native web view handles").map_err(port::Error::from)
    }

    fn ns_window(&self, _window: &tauri::Window) -> port::Result<*mut c_void> {
        missing("native window handle").map_err(port::Error::from)
    }

    fn show_window(&self, _window: &tauri::Window) -> port::Result<()> {
        missing("window show").map_err(port::Error::from)
    }

    fn watch_page_process_end(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        _ended: PageProcessEnd,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        drop(builder);
        missing("the watch of the end of a page process")
    }

    fn launch_activation(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        _ignore_other_apps: bool,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        drop(builder);
        missing("launch activation")
    }
}
