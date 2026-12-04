//! The Windows implementation of the platform interface of the GPUI framework adapter: GPUI on its Windows backend, whose
//! message loop of the main thread also runs the WebView2 controllers of the wry web views, and the window operations on the
//! HWND of a GPUI window, which is the window of this implementation. The operations that this implementation does not
//! implement return `<operation> is not implemented on windows` from unsupported.rs.

use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;

use ::windows::Win32::Foundation::HWND;
use gpui_kit as gpui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle, Win32WindowHandle};
use soksak_host::framework::{AppHandle, Color, LogicalPosition, LogicalSize, PlatformWebview};
use soksak_host::menu::Menu;
use wry::WebView;

use super::{Platform, WindowListener};

#[path = "unsupported.rs"]
mod unsupported;
#[path = "window.rs"]
pub mod window;

/// The Windows implementation of the platform interface.
pub(crate) struct Windows;

/// Returns the Windows implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Windows
}

/// The GPUI application on the Windows backend of GPUI, which starts OLE on the calling thread as a single-threaded apartment,
/// the apartment that WebView2 requires, and makes the thread the main thread of GPUI. The backend is created here and not
/// through `gpui_kit::platform::application`, which panics when the backend does not start, so the error of the start is
/// returned to the host.
pub fn application() -> Result<gpui::Application, String> {
    let platform = gpui_windows::WindowsPlatform::new(false)
        .map_err(|error| format!("the Windows backend of GPUI did not start: {error:#}"))?;
    Ok(gpui::Application::with_platform(Rc::new(platform)))
}

/// The parent window of a wry web view: the HWND of a GPUI window, given to wry as a Win32 window handle.
pub struct ParentWindow(HWND);

impl HasWindowHandle for ParentWindow {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let handle = std::num::NonZeroIsize::new(self.0.0 as isize)
            .ok_or(raw_window_handle::HandleError::Unavailable)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
        // SAFETY: the handle names the window of a GPUI window, which lives while the record of the window holds it.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl ParentWindow {
    /// The HWND of the parent window, as a window of this implementation.
    pub fn window(&self) -> *mut c_void {
        self.0.0
    }
}

/// The parent window of the web views of a GPUI window: its HWND.
pub fn parent_window(window: &gpui::Window) -> Result<ParentWindow, String> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| format!("the GPUI window has no window handle: {error}"))?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("the GPUI window is not a Win32 window".to_string());
    };
    Ok(ParentWindow(HWND(handle.hwnd.get() as *mut c_void)))
}

impl Platform for Windows {
    fn application(&self) -> Result<gpui::Application, String> {
        application()
    }

    /// WebView2 delivers its events as window messages of the thread that created it, which the message loop of GPUI already
    /// dispatches, so no loop of a toolkit runs inside GPUI.
    fn start_main_context(&self, _cx: &mut gpui::App) -> Result<(), String> {
        Ok(())
    }

    /// The message loop of GPUI dispatches the messages of WebView2, so host work outside it leaves nothing to wake.
    fn wake_main_context(&self) {}

    fn native_window(&self, window: &gpui::Window) -> Result<*mut c_void, String> {
        parent_window(window).map(|parent| parent.window())
    }

    fn title(&self, window: *mut c_void) -> Result<String, String> {
        window::title(window)
    }

    fn set_title(&self, window: *mut c_void, title: &str) -> Result<(), String> {
        window::set_title(window, title)
    }

    fn focus_window(&self, window: *mut c_void) -> Result<(), String> {
        window::focus_window(window)
    }

    fn is_focused(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_focused(window)
    }

    fn close_window(&self, window: *mut c_void) -> Result<(), String> {
        window::close_window(window)
    }

    fn scale_factor(&self, window: *mut c_void) -> Result<f64, String> {
        window::scale_factor(window)
    }

    fn size(&self, window: *mut c_void) -> Result<LogicalSize, String> {
        window::size(window)
    }

    fn position(&self, window: *mut c_void) -> Result<LogicalPosition, String> {
        window::position(window)
    }

    fn set_size(&self, window: *mut c_void, size: LogicalSize) -> Result<(), String> {
        window::set_size(window, size)
    }

    fn set_position(&self, window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
        window::set_position(window, position)
    }

    fn maximize(&self, window: *mut c_void) -> Result<(), String> {
        window::maximize(window)
    }

    fn unmaximize(&self, window: *mut c_void) -> Result<(), String> {
        window::unmaximize(window)
    }

    fn is_maximized(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_maximized(window)
    }

    fn is_fullscreen(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_fullscreen(window)
    }

    fn is_minimized(&self, window: *mut c_void) -> Result<bool, String> {
        window::is_minimized(window)
    }

    fn observe_window(&self, window: *mut c_void, listener: WindowListener) -> Result<(), String> {
        window::observe(window, listener)
    }

    fn main_webview(
        &self,
        _window: &gpui::Window,
        app: AppHandle,
        label: &str,
        background: Option<Color>,
    ) -> Result<*mut WebView, String> {
        unsupported::main_webview(app, label, background)
    }

    fn add_child(
        &self,
        main: *mut WebView,
        _label: String,
        _url: url::Url,
        _background: Option<Color>,
        _focused: bool,
        _position: LogicalPosition,
        _size: LogicalSize,
    ) -> Result<*mut WebView, String> {
        unsupported::add_child(main)
    }

    fn close_webview(&self, view: *mut WebView) {
        drop(unsafe { Box::from_raw(view) });
    }

    fn platform_webview(&self, view: *mut WebView) -> Result<PlatformWebview, String> {
        unsupported::platform_webview(view)
    }

    fn set_webview_auto_resize(&self, view: *mut WebView, auto_resize: bool) -> Result<(), String> {
        unsupported::set_webview_auto_resize(view, auto_resize)
    }

    fn set_menu(&self, app: &AppHandle, menus: Vec<Menu>) -> Result<(), String> {
        unsupported::set_menu(app, menus)
    }

    fn register_deep_links(&self, app: AppHandle) -> Result<(), String> {
        unsupported::register_deep_links(app)
    }

    fn choose_folder(&self, window: *mut c_void, title: &str) -> Result<Option<PathBuf>, String> {
        unsupported::choose_folder(window, title)
    }

    fn save_file(
        &self,
        window: *mut c_void,
        name: &str,
        directory: Option<PathBuf>,
    ) -> Result<Option<PathBuf>, String> {
        unsupported::save_file(window, name, directory)
    }
}
