//! The title bar of a window on Windows. The page draws the first row of the window, and the platform draws the window buttons over its
//! right end (window_buttons.rs), as the mygo fork draws the buttons of a window with a hidden title bar
//! (docs/spec/hosts.md#window-buttons): the caption buttons of the system keep the caption height of the system and lie under the drawing
//! of the window. The platform makes the whole window its client area (WM_NCCALCSIZE) and extends no frame of the desktop window manager, so the desktop window manager
//! draws no caption buttons, and the window keeps its caption and its sizing frame, from which the desktop window manager draws its
//! shadow. It answers the hit test of the window (WM_NCHITTEST): the sizing border at the edges, and the caption in the first row, where
//! no child window of the page takes the pointer, so a drag moves the window and the system menu, the double click and Snap work; the
//! window of the buttons answers the hit test of the buttons.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use ::windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_BUTTON_BOUNDS, DwmGetWindowAttribute};
use ::windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
};
use ::windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GWL_STYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HTBOTTOM,
    HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, IsWindow, IsZoomed, NCCALCSIZE_PARAMS, SM_CXFRAME, SM_CXPADDEDBORDER, SM_CYCAPTION,
    SM_CYFRAME, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SYSTEM_METRICS_INDEX, SetWindowPos, WM_ACTIVATE, WM_CREATE, WM_DESTROY, WM_DPICHANGED,
    WM_NCCALCSIZE, WM_NCHITTEST, WM_PARENTNOTIFY, WM_SIZE, WS_CAPTION,
};

use super::window_buttons::{buttons_area, create_buttons, layout_buttons, paint_buttons};
use crate::platform::{Frame, Handle};

/// The identifier of the subclass procedure of a window with a title bar of the page.
const SUBCLASS: usize = 0x736f_6b74;

/// The failure of a title bar operation on a window without the caption of the system, which holds the buttons.
const NO_TITLEBAR: &str = "the window has no standard buttons or content view for a title bar";

/// The title bar of a window whose title bar or window buttons the page sets.
#[derive(Clone, Copy)]
pub(super) struct Titlebar {
    /// The title bar height (pt) that the page set, 0 while it set none.
    pub(super) height: f64,
    /// The window of the window buttons, none until the page sets a height.
    pub(super) buttons: Option<HWND>,
    /// The scheme of the theme of the page.
    pub(super) dark: bool,
    /// Whether the window is the active window.
    pub(super) active: bool,
    /// The index of the button under the pointer and that of the pressed button.
    pub(super) hot: Option<usize>,
    pub(super) pressed: Option<usize>,
    /// Whether the leave of the pointer is tracked.
    pub(super) tracking: bool,
}

thread_local! {
    /// The title bar of each window of the UI thread whose title bar or window buttons the page sets.
    static TITLEBARS: RefCell<HashMap<Handle, Titlebar>> = RefCell::default();
}

/// The title bar of window, none for a window whose title bar the page did not touch.
pub(super) fn titlebar_of(window: HWND) -> Option<Titlebar> {
    TITLEBARS.with_borrow(|titlebars| titlebars.get(&(window.0 as Handle)).copied())
}

/// Changes the title bar of window and answers what change answers, none for a window whose title bar the page did not touch. change
/// runs while the title bars are borrowed, so it sends no message.
pub(super) fn update_titlebar<R>(
    window: HWND,
    change: impl FnOnce(&mut Titlebar) -> R,
) -> Option<R> {
    TITLEBARS.with_borrow_mut(|titlebars| titlebars.get_mut(&(window.0 as Handle)).map(change))
}

/// The title bar of window, which it records and whose subclass procedure it installs at the first call, so the destruction of the window
/// forgets it. Call it on the UI thread.
pub(super) fn titlebar_state(window: HWND) -> Result<Titlebar, String> {
    existing(window.0 as Handle)?;
    if let Some(titlebar) = titlebar_of(window) {
        return Ok(titlebar);
    }
    // A window of another thread is no active window of this one.
    let titlebar = Titlebar {
        height: 0.0,
        buttons: None,
        dark: false,
        active: unsafe { GetForegroundWindow() } == window,
        hot: None,
        pressed: None,
        tracking: false,
    };
    TITLEBARS.with_borrow_mut(|titlebars| titlebars.insert(window.0 as Handle, titlebar));
    if !unsafe { SetWindowSubclass(window, Some(procedure), SUBCLASS, 0) }.as_bool() {
        TITLEBARS.with_borrow_mut(|titlebars| titlebars.remove(&(window.0 as Handle)));
        return Err(format!(
            "the window {:#x} was not subclassed for its title bar",
            window.0 as Handle
        ));
    }
    Ok(titlebar)
}

fn hwnd(window: Handle) -> HWND {
    HWND(window as *mut c_void)
}

/// Fails for a handle that names no window.
fn existing(window: Handle) -> Result<HWND, String> {
    let native = hwnd(window);
    if unsafe { IsWindow(Some(native)) }.as_bool() {
        Ok(native)
    } else {
        Err(format!("the window {window:#x} is gone"))
    }
}

/// Whether window has the caption of the system.
fn has_caption(window: HWND) -> bool {
    // A window that is gone answers the style 0, which has no caption; the callers check that the window exists.
    (unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_CAPTION.0) != 0
}

/// The frame of window in screen pixels.
fn frame_of(window: HWND) -> Result<RECT, String> {
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }
        .map_err(|e| format!("window {:#x} frame: {e}", window.0 as Handle))?;
    Ok(frame)
}

/// Whether window shows in full screen: it has no caption and covers its monitor, as a framework puts a window in full screen on Windows.
pub(super) fn full_screen(window: HWND) -> Result<bool, String> {
    if has_caption(window) {
        return Ok(false);
    }
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Ok(false);
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err(format!(
            "monitor {:?}: {}",
            monitor.0,
            ::windows::core::Error::from_thread()
        ));
    }
    Ok(frame_of(window)? == info.rcMonitor)
}

/// The system metric index at the DPI of window.
fn metric(window: HWND, index: SYSTEM_METRICS_INDEX) -> i32 {
    unsafe { GetSystemMetricsForDpi(index, GetDpiForWindow(window)) }
}

/// The width of the sizing border of window in pixels.
pub(super) fn frame_thickness(window: HWND) -> i32 {
    metric(window, SM_CXFRAME) + metric(window, SM_CXPADDEDBORDER)
}

/// The scale of window: its DPI over the 96 DPI of a scale of 1.
pub(super) fn scale(window: HWND) -> Result<f64, String> {
    match unsafe { GetDpiForWindow(window) } {
        0 => Err(format!("the window {:#x} has no DPI", window.0 as Handle)),
        dpi => Ok(f64::from(dpi) / 96.0),
    }
}

/// Returns the title bar height (pt) of the window: the height that the page set, the caption of the system while the page set none, and
/// 0 in full screen, where the window shows no title bar. A window without a caption fails. Call it on the UI thread.
pub fn titlebar_height(window: Handle) -> Result<f64, String> {
    let native = existing(window)?;
    if full_screen(native)? {
        return Ok(0.0);
    }
    if !has_caption(native) {
        return Err(NO_TITLEBAR.into());
    }
    if let Some(titlebar) = titlebar_of(native).filter(|titlebar| titlebar.height > 0.0) {
        return Ok(titlebar.height);
    }
    let caption = metric(native, SM_CYCAPTION)
        + metric(native, SM_CYFRAME)
        + metric(native, SM_CXPADDEDBORDER);
    Ok(f64::from(caption) / scale(native)?)
}

/// Sets the title bar of the window to height (pt): the first row of the page covers it and the window buttons fill it at its right
/// end. A height outside 32 through 200 points and a window without a caption fail; a window in full screen
/// shows no title bar, so the call succeeds without a change. Call it on the UI thread.
pub fn set_titlebar_height(window: Handle, height: f64) -> Result<(), String> {
    if !height.is_finite() || !(32.0..=200.0).contains(&height) {
        return Err("title bar height must be a finite number from 32 through 200 points".into());
    }
    let native = existing(window)?;
    if full_screen(native)? {
        return Ok(());
    }
    if !has_caption(native) {
        return Err(NO_TITLEBAR.into());
    }
    let before = titlebar_state(native)?;
    // The buttons come first, so a window whose buttons fail keeps the title bar and the client area that it had.
    if before.buttons.is_none() {
        let buttons = create_buttons(native)?;
        update_titlebar(native, |titlebar| titlebar.buttons = Some(buttons));
    }
    update_titlebar(native, |titlebar| titlebar.height = height);
    if before.height == 0.0 {
        // The frame change makes the system ask the window for its client area again (WM_NCCALCSIZE).
        set_frame_changed(native)?;
    }
    layout_buttons(native)
}

/// Makes the system ask window for its client area again.
fn set_frame_changed(native: HWND) -> Result<(), String> {
    unsafe {
        SetWindowPos(
            native,
            None,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
    }
    .map_err(|e| format!("window {:#x} frame change: {e}", native.0 as Handle))
}

/// Sets the title bar of the window to height (pt) when a new page starts and calls ready with the result of the set. The platform has no
/// layout transaction to commit the title bar with the first display of the new page; the change and the window buttons of the new height
/// are shown at once, so the previous page shows its row under a title bar of the new height until the new page draws. Call it on the UI
/// thread.
pub fn start_page_titlebar(
    window: Handle,
    _ticket: u64,
    height: f64,
    ready: Box<dyn Fn(Result<(), String>)>,
) -> Result<(), String> {
    ready(set_titlebar_height(window, height));
    Ok(())
}

/// The title bar height of window in pixels, 0 for a window whose title bar the page does not set.
pub(super) fn titlebar_pixels(window: HWND) -> Result<i32, String> {
    match titlebar_of(window).filter(|titlebar| titlebar.height > 0.0) {
        Some(titlebar) => Ok((titlebar.height * scale(window)?).round() as i32),
        None => Ok(0),
    }
}

/// Answers the hit test of the screen point (x, y) of window: the sizing border at the edges of a window that is not maximized, the
/// caption in the first row, and the client area below it.
pub(super) fn hit(window: HWND, x: i32, y: i32) -> Result<u32, String> {
    let frame = frame_of(window)?;
    let row = titlebar_pixels(window)?;
    let border = if unsafe { IsZoomed(window) }.as_bool() {
        0
    } else {
        frame_thickness(window)
    };
    let (left, right) = (x < frame.left + border, x >= frame.right - border);
    let (top, bottom) = (y < frame.top + border, y >= frame.bottom - border);
    Ok(match (top, bottom, left, right) {
        (true, _, true, _) => HTTOPLEFT,
        (true, _, _, true) => HTTOPRIGHT,
        (_, true, true, _) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (_, _, true, _) => HTLEFT,
        (_, _, _, true) => HTRIGHT,
        (true, _, _, _) => HTTOP,
        (_, true, _, _) => HTBOTTOM,
        _ if y < frame.top + row => HTCAPTION,
        _ => HTCLIENT,
    })
}

/// The subclass procedure of a window whose title bar or window buttons the page sets.
unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    let set = titlebar_of(window).is_some_and(|titlebar| titlebar.height > 0.0);
    match message {
        WM_NCCALCSIZE if wparam.0 != 0 && set => {
            // SAFETY: the system passes NCCALCSIZE_PARAMS when wParam is true, whose first rectangle is the new window frame.
            let params = lparam.0 as *mut NCCALCSIZE_PARAMS;
            if unsafe { IsZoomed(window) }.as_bool() {
                // A maximized window, which the system places with its sizing border outside the monitor, keeps its client area on
                // the monitor.
                let inset = frame_thickness(window);
                let area = unsafe { &mut (*params).rgrc[0] };
                area.left += inset;
                area.top += inset;
                area.right -= inset;
                area.bottom -= inset;
            } else {
                // The window keeps the sizing border of the default window procedure at the left, the right and the bottom, which
                // Windows 10 and later draw invisible outside the visible frame, and the client area reaches the top of the window, so
                // the page covers the first row and the window buttons end at the visible right edge, as the mygo fork and GPUI compute
                // the client area of a window with a hidden title bar.
                let top = unsafe { (*params).rgrc[0].top };
                let _area = unsafe { DefWindowProcW(window, message, wparam, lparam) };
                unsafe { (*params).rgrc[0].top = top };
            }
            return LRESULT(0);
        }
        WM_NCHITTEST if set => {
            let (x, y) = (
                i32::from(lparam.0 as u16 as i16),
                i32::from((lparam.0 >> 16) as u16 as i16),
            );
            match hit(window, x, y) {
                Ok(area) => return LRESULT(area as isize),
                Err(failure) => super::application_log::log_error("title bar", failure),
            }
        }
        WM_SIZE | WM_DPICHANGED | WM_PARENTNOTIFY
            if message != WM_PARENTNOTIFY || (wparam.0 & 0xFFFF) as u32 == WM_CREATE =>
        {
            // A resize moves the window buttons and changes the glyph of maximize and restore, a change of the DPI changes their pixels,
            // and a new child window, such as the window of a WebView2, covers them until they rise again; the parent notice of a press
            // or a destruction of a child changes none of them.
            let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            if let Err(failure) = layout_buttons(window) {
                super::application_log::log_error("window buttons", failure);
            }
            return result;
        }
        WM_ACTIVATE => {
            // The buttons of an inactive window draw fainter glyphs.
            let active = wparam.0 & 0xFFFF != 0;
            if update_titlebar(window, |titlebar| titlebar.active = active).is_some()
                && let Err(failure) = paint_buttons(window)
            {
                super::application_log::log_error("window buttons", failure);
            }
        }
        WM_DESTROY => {
            TITLEBARS.with_borrow_mut(|titlebars| titlebars.remove(&(window.0 as Handle)));
            // The removal of a subclass that the system already removed fails, and the window leaves either way.
            let _removed = unsafe { RemoveWindowSubclass(window, Some(procedure), SUBCLASS) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Returns the area of the window buttons in page coordinates (pt): the room of the buttons that the platform draws in a window whose
/// title bar the page set, which is empty in full screen, and the caption buttons of the system, which the desktop window manager reports
/// in the coordinates of the window (DWMWA_CAPTION_BUTTON_BOUNDS), before the page set it; the page reserves it in its first row. Call it
/// on the UI thread.
pub fn window_controls(window: Handle) -> Result<Frame, String> {
    controls(window).map_err(|e| format!("window controls: {e}"))
}

/// The area of the window buttons of window in the client coordinates of window in points.
pub(super) fn controls(window: Handle) -> Result<Frame, String> {
    let native = existing(window)?;
    if titlebar_of(native)
        .and_then(|titlebar| titlebar.buttons)
        .is_none()
    {
        return caption_buttons(window);
    }
    if full_screen(native)? {
        return Ok((0.0, 0.0, 0.0, 0.0));
    }
    let (left, width, height) = buttons_area(native)?;
    let scale = scale(native)?;
    Ok((
        f64::from(left) / scale,
        0.0,
        f64::from(width) / scale,
        f64::from(height) / scale,
    ))
}

/// The area of the caption buttons of the system of window in the client coordinates of window in points.
fn caption_buttons(window: Handle) -> Result<Frame, String> {
    let native = existing(window)?;
    let mut bounds = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            native,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            (&raw mut bounds).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .map_err(|e| format!("DwmGetWindowAttribute(DWMWA_CAPTION_BUTTON_BOUNDS): {e}"))?;
    let frame = frame_of(native)?;
    // The client area starts at the screen point of its origin, which the frame and the border of the window offset from the window.
    let mut origin = POINT::default();
    if !unsafe { ClientToScreen(native, &mut origin) }.as_bool() {
        return Err(format!(
            "window {window:#x} client origin: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let scale = scale(native)?;
    let (offset_x, offset_y) = (origin.x - frame.left, origin.y - frame.top);
    Ok((
        f64::from(bounds.left - offset_x) / scale,
        f64::from(bounds.top - offset_y) / scale,
        f64::from(bounds.right - bounds.left) / scale,
        f64::from(bounds.bottom - bounds.top) / scale,
    ))
}

/// Whether window has the caption of the system, which holds the window buttons.
pub(super) fn has_buttons(window: Handle) -> bool {
    has_caption(hwnd(window))
}

#[cfg(test)]
#[path = "titlebar_test.rs"]
mod tests;
