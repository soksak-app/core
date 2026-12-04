//! The window operations of the Windows implementation on the HWND of a GPUI window, and the window events that a subclass of
//! the window reads from its messages. Windows measures a window in physical pixels, so each size and position is converted
//! with the scale factor of the display of the window, which `GetDpiForWindow` gives at the moment of the operation.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use ::windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindow, IsZoomed, PostMessageW, SW_MAXIMIZE,
    SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowPos, SetWindowTextW, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_DESTROY,
    WM_MOVE, WM_SIZE, WS_CAPTION, WS_THICKFRAME,
};
use ::windows::core::HSTRING;
use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};

use super::super::WindowListener;

/// The DPI of a scale factor of 1.
const BASE_DPI: f64 = 96.0;

/// The HWND of a window of this implementation, or an error when the window no longer exists.
fn hwnd(window: *mut c_void) -> Result<HWND, String> {
    let handle = HWND(window);
    // SAFETY: IsWindow accepts any value and answers whether it names a window.
    if unsafe { IsWindow(Some(handle)) }.as_bool() {
        Ok(handle)
    } else {
        Err("the window is closed".to_string())
    }
}

pub fn title(window: *mut c_void) -> Result<String, String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window of this thread.
    let length = unsafe { GetWindowTextLengthW(handle) };
    let length =
        usize::try_from(length).map_err(|_| format!("Windows gave the title length {length}"))?;
    let mut text = vec![0u16; length + 1];
    // SAFETY: the buffer holds the title and its terminator.
    let copied = unsafe { GetWindowTextW(handle, &mut text) };
    let copied = usize::try_from(copied)
        .map_err(|_| format!("Windows copied {copied} characters of the title"))?;
    text.truncate(copied);
    String::from_utf16(&text).map_err(|error| format!("window title: {error}"))
}

pub fn set_title(window: *mut c_void, title: &str) -> Result<(), String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window of this thread.
    unsafe { SetWindowTextW(handle, &HSTRING::from(title)) }
        .map_err(|error| format!("window title: {error}"))
}

/// Restores a minimized window and brings it to the foreground, which makes it the active window that receives the keys.
pub fn focus_window(window: *mut c_void) -> Result<(), String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window of this thread.
    unsafe {
        if IsIconic(handle).as_bool() {
            // default: the answer of ShowWindow is the earlier visibility of the window, not a failure.
            let _ = ShowWindow(handle, SW_RESTORE);
        }
        if !SetForegroundWindow(handle).as_bool() {
            return Err("Windows did not bring the window to the foreground".to_string());
        }
    }
    Ok(())
}

pub fn is_focused(window: *mut c_void) -> Result<bool, String> {
    let handle = hwnd(window)?;
    // SAFETY: GetForegroundWindow reads the foreground window of the desktop.
    Ok(unsafe { GetForegroundWindow() } == handle)
}

/// Asks the window to close, as a person's click on its close button does, so the should-close handler of GPUI decides.
pub fn close_window(window: *mut c_void) -> Result<(), String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window, and WM_CLOSE carries no pointer.
    unsafe { PostMessageW(Some(handle), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .map_err(|error| format!("window close: {error}"))
}

pub fn scale_factor(window: *mut c_void) -> Result<f64, String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window.
    match unsafe { GetDpiForWindow(handle) } {
        0 => Err("Windows gave no DPI of the window".to_string()),
        dpi => Ok(f64::from(dpi) / BASE_DPI),
    }
}

fn window_rect(handle: HWND) -> Result<RECT, String> {
    let mut rect = RECT::default();
    // SAFETY: rect is valid for one write.
    unsafe { GetWindowRect(handle, &mut rect) }.map_err(|error| format!("window rect: {error}"))?;
    Ok(rect)
}

fn client_rect(handle: HWND) -> Result<RECT, String> {
    let mut rect = RECT::default();
    // SAFETY: rect is valid for one write.
    unsafe { GetClientRect(handle, &mut rect) }.map_err(|error| format!("client rect: {error}"))?;
    Ok(rect)
}

/// The size of the client area of the window, which GPUI draws and the web views cover, in logical pixels.
pub fn size(window: *mut c_void) -> Result<LogicalSize, String> {
    let scale = scale_factor(window)?;
    let rect = client_rect(hwnd(window)?)?;
    Ok(LogicalSize::new(
        f64::from(rect.right - rect.left) / scale,
        f64::from(rect.bottom - rect.top) / scale,
    ))
}

/// The top left of the window in the coordinates of the virtual screen, whose origin is the top left of the primary display,
/// in logical pixels.
pub fn position(window: *mut c_void) -> Result<LogicalPosition, String> {
    let scale = scale_factor(window)?;
    let rect = window_rect(hwnd(window)?)?;
    Ok(LogicalPosition::new(
        f64::from(rect.left) / scale,
        f64::from(rect.top) / scale,
    ))
}

/// A logical length in physical pixels.
fn physical(length: f64, scale: f64) -> i32 {
    // default: a window length is far inside the range of i32, so the conversion keeps its value.
    (length * scale).round() as i32
}

/// Sets the size of the client area of the window. The frame around the client area keeps its size, which the window rect
/// and the client rect give: GPUI draws its own title bar in the client area, so the frame of the window style does not.
pub fn set_size(window: *mut c_void, size: LogicalSize) -> Result<(), String> {
    let scale = scale_factor(window)?;
    let handle = hwnd(window)?;
    let (outer, inner) = (window_rect(handle)?, client_rect(handle)?);
    let width =
        (outer.right - outer.left) - (inner.right - inner.left) + physical(size.width, scale);
    let height =
        (outer.bottom - outer.top) - (inner.bottom - inner.top) + physical(size.height, scale);
    // SAFETY: the handle names a window of this thread.
    unsafe {
        SetWindowPos(
            handle,
            None,
            0,
            0,
            width,
            height,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|error| format!("window size: {error}"))
}

pub fn set_position(window: *mut c_void, position: LogicalPosition) -> Result<(), String> {
    let scale = scale_factor(window)?;
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window of this thread.
    unsafe {
        SetWindowPos(
            handle,
            None,
            physical(position.x, scale),
            physical(position.y, scale),
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|error| format!("window position: {error}"))
}

pub fn maximize(window: *mut c_void) -> Result<(), String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window of this thread.
    unsafe {
        if !IsZoomed(handle).as_bool() {
            // default: the answer of ShowWindow is the earlier visibility of the window, not a failure.
            let _ = ShowWindow(handle, SW_MAXIMIZE);
        }
    }
    Ok(())
}

pub fn unmaximize(window: *mut c_void) -> Result<(), String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window of this thread.
    unsafe {
        if IsZoomed(handle).as_bool() {
            // default: the answer of ShowWindow is the earlier visibility of the window, not a failure.
            let _ = ShowWindow(handle, SW_RESTORE);
        }
    }
    Ok(())
}

pub fn is_maximized(window: *mut c_void) -> Result<bool, String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window.
    Ok(unsafe { IsZoomed(handle) }.as_bool())
}

/// Whether the window is in full screen. GPUI puts a window in full screen by removing its caption and its sizing frame and
/// placing it over the whole display (`toggle_fullscreen` of gpui-pre-windows), so a window is in full screen when it has
/// neither and its rect is the rect of its display.
pub fn is_fullscreen(window: *mut c_void) -> Result<bool, String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window.
    let style = unsafe { GetWindowLongPtrW(handle, GWL_STYLE) } as u32;
    if style & (WS_CAPTION.0 | WS_THICKFRAME.0) != 0 {
        return Ok(false);
    }
    // SAFETY: the handle names a window, so the nearest display exists.
    let monitor = unsafe { MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info is valid for one write and holds its size.
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("Windows gave no display of the window".to_string());
    }
    Ok(window_rect(handle)? == info.rcMonitor)
}

pub fn is_minimized(window: *mut c_void) -> Result<bool, String> {
    let handle = hwnd(window)?;
    // SAFETY: the handle names a window.
    Ok(unsafe { IsIconic(handle) }.as_bool())
}

// The window events.

thread_local! {
    /// The listeners of the observed windows of the main thread, by HWND. A subclass procedure runs on the thread of its
    /// window, which is the main thread of GPUI.
    static OBSERVED: RefCell<HashMap<usize, Vec<Rc<WindowListener>>>> = RefCell::default();
}

/// The identifier of the subclass of this implementation.
const SUBCLASS: usize = 1;

/// Reports the resize, move, activation and close of the window to listener for as long as the window lives. The first
/// observation of a window installs a subclass procedure on it, which reads these events from the messages that the window
/// receives after GPUI handled them.
pub fn observe(window: *mut c_void, listener: WindowListener) -> Result<(), String> {
    let handle = hwnd(window)?;
    let installed = OBSERVED.with(|observed| {
        let mut observed = observed.borrow_mut();
        let known = observed.contains_key(&(window as usize));
        observed
            .entry(window as usize)
            .or_default()
            .push(Rc::new(listener));
        known
    });
    if installed {
        return Ok(());
    }
    // SAFETY: the handle names a window of this thread, and the procedure stays valid for the life of the process.
    if unsafe { SetWindowSubclass(handle, Some(subclass), SUBCLASS, 0) }.as_bool() {
        Ok(())
    } else {
        OBSERVED.with(|observed| observed.borrow_mut().remove(&(window as usize)));
        Err("Windows did not install the window event subclass".to_string())
    }
}

/// The port event of a window message, or None.
fn event_of(message: u32, wparam: WPARAM) -> Option<WindowEvent> {
    match message {
        WM_SIZE => Some(WindowEvent::Resized),
        WM_MOVE => Some(WindowEvent::Moved),
        // The low word of the parameter is the activation state; the high word is the minimized state.
        WM_ACTIVATE => Some(WindowEvent::Focused(
            u32::from(wparam.0 as u16) != WA_INACTIVE,
        )),
        WM_DESTROY => Some(WindowEvent::Destroyed),
        // default: the other messages of the window are no event of the port.
        _ => None,
    }
}

/// Calls the listeners of the window with event. The listeners are copied out of the table first, so a listener may observe
/// the window again.
fn fire(window: HWND, event: &WindowEvent) {
    let listeners = OBSERVED.with(|observed| observed.borrow().get(&(window.0 as usize)).cloned());
    for listener in listeners.into_iter().flatten() {
        listener(event);
    }
}

/// The subclass procedure of an observed window: GPUI handles the message first, so a listener reads the state after it.
unsafe extern "system" fn subclass(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let event = event_of(message, wparam);
    if event == Some(WindowEvent::Destroyed) {
        fire(window, &WindowEvent::Destroyed);
        OBSERVED.with(|observed| observed.borrow_mut().remove(&(window.0 as usize)));
        // SAFETY: the subclass of this procedure is installed on the window, which is still alive in WM_DESTROY.
        if !unsafe { RemoveWindowSubclass(window, Some(subclass), SUBCLASS) }.as_bool() {
            soksak_host::application_log::log_error(
                "window events",
                "Windows did not remove the window event subclass",
            );
        }
        // SAFETY: the procedure passes the message of its window on.
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    // SAFETY: the procedure passes the message of its window on.
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if let Some(event) = event {
        fire(window, &event);
    }
    result
}
