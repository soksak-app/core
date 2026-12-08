//! The Linux implementation of the platform interface of the Tauri framework adapter. tao and wry build on GTK 3 and WebKitGTK
//! 4.1, so a native window is the address of the `GtkWindow` of a Tauri window and a native web view the address of its
//! `WebKitWebView` (docs/spec/hosts.md#linux-state).

use std::ffi::c_void;
use std::sync::Arc;

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use soksak_host::application_log::{log_error, log_info};
use soksak_host::framework::{self as port, PlatformWebview};
use webkit2gtk::WebViewExt;

use super::{PageProcessEnd, Platform};

/// The Linux implementation of the platform interface.
pub(crate) struct Linux;

/// Returns the Linux implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Linux
}

impl Platform for Linux {
    /// Returns the builder unchanged: the overlaid title bar and the click that passes to an inactive window are options of
    /// AppKit, and the window manager decides the place and the focus of a new window.
    fn prepare_window<'a>(
        &self,
        builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
    ) -> Result<tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>, String> {
        Ok(builder)
    }

    /// The web view is the `WebKitWebView`, the controller its `WebKitUserContentManager`, which holds the user scripts and the
    /// script message handlers as `WKUserContentController` does on macOS, and the window the `GtkWindow` that holds the web view.
    fn platform_webview(
        &self,
        webview: &tauri::webview::PlatformWebview,
    ) -> port::Result<PlatformWebview> {
        let view = webview.inner();
        let manager = view.user_content_manager().ok_or_else(|| {
            port::Error::from("the web view has no user content manager".to_string())
        })?;
        let window = view
            .toplevel()
            .ok_or_else(|| port::Error::from("the web view is in no window".to_string()))?
            .downcast::<gtk::Window>()
            .map_err(|widget| {
                port::Error::from(format!(
                    "the top level widget of the web view is a {}, not a window",
                    widget.type_().name()
                ))
            })?;
        // The addresses stay valid after these references drop: the window holds the web view, and the web view its manager.
        let webview_address: *mut webkit2gtk::ffi::WebKitWebView = view.to_glib_none().0;
        let manager_address: *mut webkit2gtk::ffi::WebKitUserContentManager =
            manager.to_glib_none().0;
        let window_address: *mut gtk::ffi::GtkWindow = window.to_glib_none().0;
        Ok(PlatformWebview {
            webview: webview_address.cast(),
            controller: manager_address.cast(),
            window: window_address.cast(),
        })
    }

    /// The `GtkWindow` of the window; tao creates a `GtkApplicationWindow`, a subclass of it.
    fn ns_window(&self, window: &tauri::Window) -> port::Result<*mut c_void> {
        let gtk_window = window.gtk_window().map_err(crate::framework::error)?;
        // The window holds the GtkApplicationWindow until it closes, so the address stays valid after this reference drops.
        let address: *mut gtk::ffi::GtkApplicationWindow = gtk_window.to_glib_none().0;
        Ok(address.cast())
    }

    /// Puts a window on the screen through the show of the library, which holds the show rule of the host
    /// (docs/spec/hosts.md#launch-activation).
    fn show_window(&self, window: &tauri::Window) -> port::Result<()> {
        let handle = self.ns_window(window)? as usize;
        window
            .run_on_main_thread(move || {
                let shown =
                    soksak_host::platform::current().and_then(|system| system.show_window(handle));
                if let Err(error) = shown {
                    log_error("window show", error);
                }
            })
            .map_err(crate::framework::error)
    }

    /// Tauri offers the end of a page process only on macOS and iOS, so a plugin observes the end of the web process of each web
    /// view through the native library. Every reason ends the page of the web view: a crash, the memory limit and a termination by
    /// the API.
    fn watch_page_process_end(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ended: PageProcessEnd,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        Ok(builder.plugin(page_process_plugin(ended)))
    }

    /// Selects the X11 backend of GDK through the native library. tao initializes GTK when `tauri::Builder::build` creates its
    /// event loop, so the call before the build comes before `gtk_init`.
    fn select_display_backend(&self) -> Result<(), String> {
        soksak_host::platform::select_display_backend();
        Ok(())
    }

    fn check_display(&self) -> Result<(), String> {
        soksak_host::platform::check_display()
    }

    /// WebKitGTK loads the main page at its custom scheme, so the page has the origin of `tauri://localhost`.
    fn page_origin(&self) -> &'static str {
        "tauri://localhost"
    }

    /// WebKitGTK gives the handler the address that the page requests, `soksak://<owner>/<path>`.
    fn scheme_document(&self, address: &tauri::http::Uri) -> (String, String) {
        soksak_host::start::owner_in_host(address)
    }

    /// Linux has no activation of an application: the window manager decides which window takes the focus. The launch without
    /// activation needs no step, and an activation that ignores other applications has no counterpart.
    fn launch_activation(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ignore_other_apps: bool,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        if ignore_other_apps {
            drop(builder);
            return Err(
                "launch activation that ignores other applications is not implemented on linux"
                    .to_string(),
            );
        }
        Ok(builder)
    }

    /// The window shows the menu bar of the application above its web view, so a window places nothing.
    fn place_application_menu(&self, _window: &tauri::Window) -> Result<(), String> {
        Ok(())
    }

    /// Returns the builder unchanged: on Linux `tauri-plugin-deep-link` reads a link only from an argument of the process, which
    /// the application arguments refuse, and a later link only through the single instance plugin, so the adapter does not
    /// register it (docs/spec/hosts.md#linux-deep-links).
    fn add_deep_link_plugin(
        &self,
        builder: tauri::Builder<tauri::Wry>,
    ) -> tauri::Builder<tauri::Wry> {
        builder
    }

    /// Does nothing: the shared native library receives the links and passes them to the function that the installation of the
    /// Dock menu takes (docs/spec/hosts.md#linux-deep-links).
    fn receive_deep_links(&self, _app: &tauri::AppHandle, _host: &port::AppHandle) {}
}

/// The plugin that watches the end of the page process of every web view through the observation of the host library
/// (`soksak_host::platform::observe_web_process_end`). ended receives a web view whose page ended.
fn page_process_plugin(ended: PageProcessEnd) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let ended = Arc::new(ended);
    tauri::plugin::Builder::<tauri::Wry>::new("web-view-process")
        .on_webview_ready(move |webview| {
            let ended = ended.clone();
            let watched = webview.clone();
            let handled = webview.with_webview(move |view| {
                let address: *mut webkit2gtk::ffi::WebKitWebView = view.inner().to_glib_none().0;
                let observed = soksak_host::platform::observe_web_process_end(
                    address as usize,
                    Box::new(move |reason| {
                        log_info(
                            "web view process",
                            format!("{}: page process ended: {reason}", watched.label()),
                        );
                        ended(&watched);
                    }),
                );
                if let Err(error) = observed {
                    log_error("web view process", error);
                }
            });
            if let Err(error) = handled {
                log_error("web view process", error);
            }
        })
        .build()
}

#[cfg(test)]
#[path = "../../../tests/platform/linux/linux_test.rs"]
mod tests;
