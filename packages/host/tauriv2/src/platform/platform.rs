//! The platform interface of the Tauri framework adapter: the operations that need the native window or the native web view of
//! one operating system. Tauri gives no interface of every system for them, so each `<os>/` implements `Platform`, and
//! `current` returns the implementation of the target system. The other files of the adapter call these operations only
//! through `current`.

use std::ffi::c_void;

use soksak_host::framework::{self as port, PlatformWebview};

/// The call that receives a web view whose page process ended.
pub(crate) type PageProcessEnd = Box<dyn Fn(&tauri::Webview) + Send + Sync>;

/// The operations of one operating system. Each operation that the system lacks returns
/// `<operation> is not implemented on <os>`.
pub(crate) trait Platform: Send + Sync {
    /// Gives the builder of a window the platform options that every window of the host has.
    fn prepare_window<'a>(
        &self,
        builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
    ) -> Result<tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>, String>;
    /// The native handles of a Tauri web view.
    fn platform_webview(
        &self,
        webview: &tauri::webview::PlatformWebview,
    ) -> port::Result<PlatformWebview>;
    /// The native window of a Tauri window.
    fn ns_window(&self, window: &tauri::Window) -> port::Result<*mut c_void>;
    /// Puts a window on the screen without taking the front.
    fn show_window(&self, window: &tauri::Window) -> port::Result<()>;
    /// Calls ended when the process of the page of a web view ended.
    fn watch_page_process_end(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ended: PageProcessEnd,
    ) -> Result<tauri::Builder<tauri::Wry>, String>;
    /// Selects the display backend of the toolkit before the framework initializes it, which `tauri::Builder::build` does
    /// (docs/spec/hosts.md#x11-display).
    fn select_display_backend(&self) -> Result<(), String>;
    /// Checks the display that the framework opened, after it initialized the toolkit (docs/spec/hosts.md#x11-display).
    fn check_display(&self) -> Result<(), String>;
    /// The origin that the web view of the system gives the main page `tauri://localhost`, which the start document allows with
    /// CORS (docs/spec/native-host.md#page-start).
    fn page_origin(&self) -> &'static str;
    /// The owner and the path of a request of the soksak scheme in the form that the web view of the system gives the handler
    /// (docs/spec/native-host.md#application-addresses).
    fn scheme_document(&self, address: &tauri::http::Uri) -> (String, String);
    /// Activates the application at launch, ignoring other applications when ignore_other_apps is true.
    fn launch_activation(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ignore_other_apps: bool,
    ) -> Result<tauri::Builder<tauri::Wry>, String>;
    /// Places the application menu of the framework in a window after Tauri installed it there, at the creation of the window
    /// and at each `set_menu` (docs/spec/hosts.md#menu-titles).
    fn place_application_menu(&self, window: &tauri::Window) -> Result<(), String>;
    /// Registers the plugin of the framework that receives the deep links, on a system whose framework delivers them
    /// (docs/spec/native-host.md#deep-links).
    fn add_deep_link_plugin(
        &self,
        builder: tauri::Builder<tauri::Wry>,
    ) -> tauri::Builder<tauri::Wry>;
    /// Passes each deep link that the framework receives, and the link that started the application, to the deep link queue of
    /// host, in the order of arrival.
    fn receive_deep_links(&self, app: &tauri::AppHandle, host: &port::AppHandle);
}

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
mod darwin;

#[cfg(windows)]
#[path = "windows/windows.rs"]
mod windows;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod linux;

#[cfg(target_os = "macos")]
pub(crate) use darwin::current;

#[cfg(windows)]
pub(crate) use windows::current;

#[cfg(target_os = "linux")]
pub(crate) use linux::current;
