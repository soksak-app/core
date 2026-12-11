//! The platform interface of the GPUI framework adapter: the operations that need the native window or the native web view of
//! one operating system. GPUI gives no interface of every system for them, so each `<os>/` implements `Platform`, and
//! `current` returns the implementation of the target system. The other files of the adapter call these operations only
//! through `current`. A system whose windows show the page workbench in a main web view gives its `MainPage`, which only that
//! system builds, with the wry web views, the page runtime bindings and the page files of the host.

use std::ffi::c_void;
use std::path::PathBuf;

use gpui_kit as gpui;
use soksak_host::framework::{
    AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview, WindowEvent,
};
use soksak_host::menu::Menu;

/// A listener of the window events of one window.
pub(crate) type WindowListener = Box<dyn Fn(&WindowEvent) + Send + Sync>;

/// The receiver of the answer of a panel: the chosen path, `None` when the person cancelled, or the error of the panel. It runs
/// once on the main thread.
pub type PanelAnswer = Box<dyn FnOnce(Result<Option<PathBuf>, String>)>;

/// A web view of a main page: the handle that `MainPage::main_webview` or `MainPage::add_child` gave, which only the main page
/// of its system reads.
pub(crate) type View = *mut c_void;

/// The operations of one operating system. A window is the native window that `native_window` read from a GPUI window; each
/// operation runs on the main thread.
pub(crate) trait Platform: Send + Sync {
    /// The GPUI application of the system, with the toolkit of the native library prepared for its windows and the workbench assets installed.
    fn application(
        &self,
        assets: crate::workbench::WorkbenchAssets,
    ) -> Result<gpui::Application, String>;
    /// Runs the main loop of the toolkit of the native library inside the event loop of GPUI, where the toolkit has its own loop.
    fn start_main_context(&self, cx: &mut gpui::App) -> Result<(), String>;
    /// Tells the main loop of the toolkit that the main thread ran host work outside it, which may have added sources to it.
    fn wake_main_context(&self);
    /// Ends what the closed web views of the application held outside the process, after the quit closed every web view and before
    /// GPUI ends the application.
    fn end_application(&self);
    /// The native window of a GPUI window, which holds the natives of the host.
    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String>;
    /// The main page of the system, whose main web view shows the page workbench in each window, or `None` where a window holds
    /// the window composition of the native library (`composition_window`) and draws the workbench in GPUI.
    fn main_page(&self) -> Option<&'static dyn MainPage>;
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
    /// closes the window now; on false the platform reports the close to the listeners of the window, ends the natives that it
    /// holds for the window and then runs `remove`, which removes the GPUI window.
    fn end_window(&self, window: *mut c_void, remove: Box<dyn FnOnce() + Send>) -> bool;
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

/// The main page of a system: the wry web views of a window, whose main web view shows the page workbench at the address of the
/// window relative to the page files that the app scheme serves. Each operation runs on the main thread.
pub(crate) trait MainPage: Send + Sync {
    /// Holds the page files that the app scheme of the web views serves.
    fn hold_assets(&self, assets: soksak_host::assets::ReportingAssets);
    /// Creates the main web view of the window in the GPUI window at the address url of the window and registers it as the main
    /// web view of the native window.
    fn main_webview(
        &self,
        window: &gpui::Window,
        app: AppHandle,
        label: &str,
        url: &str,
        background: Option<Color>,
    ) -> Result<View, String>;
    /// Adds a child web view to the window of the main web view main, in the configuration of the main web view.
    #[allow(clippy::too_many_arguments)]
    fn add_child(
        &self,
        main: View,
        label: String,
        url: url::Url,
        background: Option<Color>,
        focused: bool,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> Result<View, String>;
    /// Drops the web view, which removes it from its window.
    fn close_webview(&self, view: View);
    /// The native handles of a web view.
    fn platform_webview(&self, view: View) -> Result<PlatformWebview, String>;
    /// Whether the web view follows the size of its window.
    fn set_webview_auto_resize(&self, view: View, auto_resize: bool) -> Result<(), String>;
    /// Runs script in the web view.
    fn evaluate(&self, view: View, script: &str) -> Result<(), String>;
    /// Sets the background colour of a web view that is already open, the colour that a new web view takes at its creation.
    fn set_background(&self, view: View, background: Color) -> Result<(), String>;
    fn navigate(&self, view: View, url: &str) -> Result<(), String>;
    fn url(&self, view: View) -> Result<url::Url, String>;
    fn reload(&self, view: View) -> Result<(), String>;
    fn set_visible(&self, view: View, visible: bool) -> Result<(), String>;
    fn focus(&self, view: View) -> Result<(), String>;
}

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
#[cfg(feature = "test-seam")]
pub mod darwin;

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
#[cfg(not(feature = "test-seam"))]
mod darwin;

// The region of the items of the top layer, which the layer windows of Linux and Windows take.
#[cfg(any(target_os = "linux", windows))]
#[path = "top_layer_region.rs"]
pub(crate) mod top_layer_region;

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
