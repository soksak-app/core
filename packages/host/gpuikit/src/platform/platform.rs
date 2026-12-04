//! The platform interface of the GPUI framework adapter: the operations that need the native window or the native web view of
//! one operating system. GPUI and wry give no interface of every system for them, so each `<os>/` implements `Platform`, and
//! `current` returns the implementation of the target system. The other files of the adapter call these operations only
//! through `current`.

use std::ffi::c_void;
use std::path::PathBuf;

use gpui_kit as gpui;
use soksak_host::framework::{
    AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;
use wry::WebView;

/// A listener of the window events of one window.
pub(crate) type WindowListener = Box<dyn Fn(&WindowEvent) + Send + Sync>;

/// The operations of one operating system. A window is the native window that `native_window` read from a GPUI window, and a
/// web view is a wry web view that `main_webview` or `add_child` created; each operation runs on the main thread, except the
/// panels, which run on the calling thread and show the panel on the thread that the system requires.
pub(crate) trait Platform: Send + Sync {
    /// The GPUI application of the system, with the toolkit of the web views prepared for its windows.
    fn application(&self) -> Result<gpui::Application, String>;
    /// Runs the main loop of the toolkit of the web views inside the event loop of GPUI, where the toolkit has its own loop.
    fn start_main_context(&self, cx: &mut gpui::App) -> Result<(), String>;
    /// Tells the main loop of the toolkit that the main thread ran host work outside it, which may have added sources to it.
    fn wake_main_context(&self);
    /// The origin that the web view of the system gives the page files `app://localhost`, which the start documents of the soksak
    /// scheme allow with CORS (docs/spec/native-host.md#page-start).
    fn page_origin(&self) -> &'static str;
    /// The owner and the path of a request of the soksak scheme in the form that the web view of the system gives the handler
    /// (docs/spec/native-host.md#application-addresses).
    fn scheme_document(&self, address: &http::Uri) -> (String, String);
    /// The native window of a GPUI window, whose content view holds the web views of the host.
    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String>;
    fn title(&self, window: *mut c_void) -> Result<String, String>;
    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String>;
    /// Makes the window the key window and activates the application.
    fn focus_window(&self, window: *mut c_void) -> Result<(), String>;
    fn is_focused(&self, window: *mut c_void) -> Result<bool, String>;
    fn close_window(&self, window: *mut c_void) -> Result<(), String>;
    /// Ends a GPUI window whose closing hook allowed its close, while GPUI still holds the window. Returns true when GPUI
    /// closes the window now; on false the platform reports the close to the listeners of the window, closes the web views
    /// that `views` takes from the window and then runs `remove`, which removes the GPUI window.
    fn end_window(
        &self,
        window: *mut c_void,
        views: Box<dyn FnOnce() -> Vec<*mut WebView>>,
        remove: Box<dyn FnOnce() + Send>,
    ) -> bool;
    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String>;
    /// The size of the content of the window in logical pixels.
    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String>;
    /// The top left of the window in screen coordinates whose origin is the top left of the screen of the window.
    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String>;
    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String>;
    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String>;
    fn maximize(&self, window: *mut c_void) -> Result<(), String>;
    fn unmaximize(&self, window: *mut c_void) -> Result<(), String>;
    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String>;
    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String>;
    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String>;
    /// Reports the resize, move, focus and close of the window to listener for as long as the window lives.
    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String>;
    /// Creates the main web view of the window in the GPUI window and registers it as the main web view of the native window.
    fn main_webview(
        &self,
        window: &gpui::Window,
        app: AppHandle,
        label: &str,
        background: Option<Color>,
    ) -> Result<*mut WebView, String>;
    /// Adds a child web view to the window of the main web view main, in the configuration of the main web view.
    #[allow(clippy::too_many_arguments)]
    fn add_child(
        &self,
        main: *mut WebView,
        label: String,
        url: url::Url,
        background: Option<Color>,
        focused: bool,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> Result<*mut WebView, String>;
    /// Drops the web view, which removes it from its window.
    fn close_webview(&self, view: *mut WebView);
    /// The native handles of a web view.
    fn platform_webview(&self, view: *mut WebView) -> Result<PlatformWebview, String>;
    /// Whether the web view follows the size of its window.
    fn set_webview_auto_resize(&self, view: *mut WebView, auto_resize: bool) -> Result<(), String>;
    /// Installs the application menu of menus.
    fn set_menu(&self, app: &AppHandle, menus: Vec<Menu>) -> Result<(), String>;
    /// Delivers the deep links that the system sends to the application to the host.
    fn register_deep_links(&self, app: AppHandle) -> Result<(), String>;
    /// Installs the Dock menu of the system, whose new window item runs new_window on the main thread. On Linux the installation
    /// also passes the address of each deep link of the desktop to open_link; on macOS `register_deep_links` receives them.
    fn install_dock(
        &self,
        new_window: Box<dyn Fn()>,
        open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String>;
    /// Shows the folder panel attached to the window and returns the chosen path.
    fn choose_folder(&self, window: *mut c_void, title: &str) -> Result<Option<PathBuf>, String>;
    /// Shows the save panel attached to the window and returns the chosen path.
    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
    ) -> Result<Option<PathBuf>, String>;
}

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
#[cfg(feature = "test-seam")]
pub mod darwin;

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
#[cfg(not(feature = "test-seam"))]
mod darwin;

// The muda menu that the Linux and the Windows implementations show as the menu bar of their windows.
#[cfg(any(target_os = "linux", windows))]
#[path = "menu_bar.rs"]
mod menu_bar;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
#[cfg(feature = "test-seam")]
pub mod linux;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
#[cfg(not(feature = "test-seam"))]
mod linux;

// `current` returns the implementation of the target system. `key_equivalent` and `window_notifications` are the AppKit
// facts that the macOS tests read.
#[cfg(target_os = "macos")]
pub(crate) use darwin::current;

#[cfg(target_os = "macos")]
pub use darwin::{key_equivalent, window_notifications};

#[cfg(target_os = "linux")]
pub(crate) use linux::current;

#[cfg(windows)]
#[path = "windows/windows.rs"]
#[cfg(feature = "test-seam")]
pub mod windows;

#[cfg(windows)]
#[path = "windows/windows.rs"]
#[cfg(not(feature = "test-seam"))]
mod windows;

#[cfg(windows)]
pub(crate) use self::windows::current;
