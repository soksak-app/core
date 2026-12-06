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

/// The receiver of the answer of a panel: the chosen path, `None` when the person cancelled, or the error of the panel. It runs
/// once on the main thread.
pub type PanelAnswer = Box<dyn FnOnce(Result<Option<PathBuf>, String>)>;

/// The operations of one operating system. A window is the native window that `native_window` read from a GPUI window, and a
/// web view is a wry web view that `main_webview` or `add_child` created; each operation runs on the main thread.
pub(crate) trait Platform: Send + Sync {
    /// The GPUI application of the system, with the toolkit of the web views prepared for its windows.
    fn application(&self) -> Result<gpui::Application, String>;
    /// Runs the main loop of the toolkit of the web views inside the event loop of GPUI, where the toolkit has its own loop.
    fn start_main_context(&self, cx: &mut gpui::App) -> Result<(), String>;
    /// Tells the main loop of the toolkit that the main thread ran host work outside it, which may have added sources to it.
    fn wake_main_context(&self);
    /// The native window of a GPUI window, whose content view holds the web views of the host.
    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String>;
    /// Whether a window of the system shows the page workbench in a main web view (`main_webview`); a window without one holds the
    /// window composition of the native library (`composition_window`) and draws the workbench in GPUI.
    fn main_page(&self) -> bool;
    /// Creates the window composition of the native library for a GPUI window without a main web view and returns the window that
    /// the host library reads as the window of the GPUI window. inset receives the height below the menu bar of the window at which
    /// the composition starts, each time it changes, which the root of the workbench takes as its top inset.
    fn composition_window(
        &self,
        window: &gpui::Window,
        inset: Box<dyn Fn(f64)>,
    ) -> Result<*mut c_void, String>;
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
    /// Starts the observation of the GPUI window of the native window native when the window opens, on a system whose window
    /// events of `observe_window` come from GPUI; a system that reads them from the native window observes nothing here.
    fn watch_window(
        &self,
        native: *mut c_void,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<crate::Shell>,
    );
    /// Creates the main web view of the window in the GPUI window at the page address address and registers it as the main web
    /// view of the native window.
    fn main_webview(
        &self,
        window: &gpui::Window,
        app: AppHandle,
        label: &str,
        address: String,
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
    /// Installs the Dock menu of the system, whose new window item has the title new_window_title and runs new_window on the main
    /// thread. On Linux the installation also passes the address of each deep link of the desktop to open_link; on macOS the
    /// GPUI application of `application` receives them.
    fn install_dock(
        &self,
        new_window_title: &str,
        new_window: Box<dyn Fn()>,
        open_link: Box<dyn Fn(String)>,
    ) -> Result<(), String>;
    /// Shows the folder panel attached to the window and gives answer the chosen path when the panel closes.
    fn choose_folder(&self, window: *mut c_void, title: &str, answer: PanelAnswer);
    /// Shows the save panel attached to the window and gives answer the chosen path when the panel closes.
    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
        answer: PanelAnswer,
    );
}

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
#[cfg(feature = "test-seam")]
pub mod darwin;

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
#[cfg(not(feature = "test-seam"))]
mod darwin;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
#[cfg(feature = "test-seam")]
pub mod linux;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
#[cfg(not(feature = "test-seam"))]
mod linux;

// `current` returns the implementation of the target system. `key_equivalent` and `bounds_events` are the macOS facts that the
// macOS tests read.
#[cfg(target_os = "macos")]
pub(crate) use darwin::current;

#[cfg(target_os = "macos")]
pub use darwin::{bounds_events, key_equivalent};

#[cfg(target_os = "linux")]
pub(crate) use linux::current;
