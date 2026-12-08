//! The macOS implementation of the platform interface of the Tauri framework adapter.

use std::ffi::c_void;

use soksak_host::application_log::log_error;
use soksak_host::framework::{self as port, PlatformWebview};
use tauri_plugin_deep_link::DeepLinkExt;

use super::{PageProcessEnd, Platform};

/// The macOS implementation of the platform interface.
pub(crate) struct Darwin;

/// Returns the macOS implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Darwin
}

impl Platform for Darwin {
    /// Overlays the title bar of the project window on the page and hides the title. A click on an inactive window is also
    /// passed to the webview.
    fn prepare_window<'a>(
        &self,
        builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
    ) -> Result<tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>, String> {
        Ok(builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .accept_first_mouse(true))
    }

    fn platform_webview(
        &self,
        webview: &tauri::webview::PlatformWebview,
    ) -> port::Result<PlatformWebview> {
        Ok(PlatformWebview {
            webview: webview.inner(),
            controller: webview.controller(),
            window: webview.ns_window(),
        })
    }

    fn ns_window(&self, window: &tauri::Window) -> port::Result<*mut c_void> {
        window.ns_window().map_err(crate::framework::error)
    }

    /// Puts a window on the screen through the show of the library, because tao makes every window that it shows key and
    /// orders it front (docs/spec/hosts.md#launch-activation).
    fn show_window(&self, window: &tauri::Window) -> port::Result<()> {
        let handle = self.ns_window(window)? as usize;
        window
            .run_on_main_thread(move || {
                let shown =
                    soksak_host::platform::current().and_then(|system| system.show_window(handle));
                if let Err(error) = shown {
                    soksak_host::application_log::log_error("window show", error);
                }
            })
            .map_err(crate::framework::error)
    }

    /// Tauri offers this hook only on macOS and iOS.
    fn watch_page_process_end(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ended: PageProcessEnd,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        Ok(builder.on_web_content_process_terminate(ended))
    }

    /// macOS has one window system, so there is no display backend to select.
    fn select_display_backend(&self) -> Result<(), String> {
        Ok(())
    }

    /// macOS has one window system, so the display that the framework opened is the one that the host needs.
    fn check_display(&self) -> Result<(), String> {
        Ok(())
    }

    /// WebKit loads the main page at its custom scheme, so the page has the origin of `tauri://localhost`.
    fn page_origin(&self) -> &'static str {
        "tauri://localhost"
    }

    /// WebKit gives the handler the address that the page requests, `soksak://<owner>/<path>`.
    fn scheme_document(&self, address: &tauri::http::Uri) -> (String, String) {
        soksak_host::start::owner_in_host(address)
    }

    fn launch_activation(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ignore_other_apps: bool,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        Ok(builder.activate_ignoring_other_apps(ignore_other_apps))
    }

    /// The menu bar of the screen shows the application menu, so a window places nothing.
    fn place_application_menu(&self, _window: &tauri::Window) -> Result<(), String> {
        Ok(())
    }

    /// The official plugin `tauri-plugin-deep-link` reads the `soksak` scheme from the bundle `Info.plist` and receives the
    /// links of the URL handler of macOS.
    fn add_deep_link_plugin(
        &self,
        builder: tauri::Builder<tauri::Wry>,
    ) -> tauri::Builder<tauri::Wry> {
        builder.plugin(tauri_plugin_deep_link::init())
    }

    /// The plugin passes each later link through `on_open_url` and the link that started the application through
    /// `get_current`.
    fn receive_deep_links(&self, app: &tauri::AppHandle, host: &port::AppHandle) {
        let opened = host.clone();
        app.deep_link().on_open_url(move |event| {
            for url in event.urls() {
                soksak_host::deep_link::open(&opened, url.to_string());
            }
        });
        match app.deep_link().get_current() {
            Ok(Some(urls)) => {
                for url in urls {
                    soksak_host::deep_link::open(host, url.to_string());
                }
            }
            Ok(None) => {}
            Err(error) => log_error("deep link", format!("launch URL: {error}")),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/darwin/darwin_test.rs"]
mod tests;
