//! The title bar of a window on Windows. The page draws the first row of the window, and the caption buttons stay the buttons of the
//! system, as AppKit keeps its own buttons on macOS (docs/spec/hosts.md#window-buttons): the Snap layouts of Windows 11 open on the
//! hover of the maximize button of the system, which a button that the page draws does not receive. The platform extends the frame of
//! the desktop window manager into the client area by the height of the title bar (DwmExtendFrameIntoClientArea), so the desktop window
//! manager keeps drawing the minimize, maximize and close buttons there, and makes the whole window its client area (WM_NCCALCSIZE), so
//! the page covers the first row. It answers the hit test of the window (WM_NCHITTEST): the buttons through DwmDefWindowProc, the sizing
//! border at the edges, and the caption in the first row, where no child window of the page takes the pointer, so a drag moves the
//! window and the system menu, the double click and Snap work. The platform draws nothing.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use ::windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_BUTTON_BOUNDS, DwmDefWindowProc, DwmExtendFrameIntoClientArea,
    DwmGetWindowAttribute,
};
use ::windows::Win32::Graphics::Gdi::{
    ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, GetMonitorInfoW, HRGN,
    MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow, RGN_DIFF, RGN_ERROR, SetWindowRgn,
};
use ::windows::Win32::UI::Controls::MARGINS;
use ::windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GW_CHILD, GW_HWNDNEXT, GWL_STYLE, GetWindow, GetWindowLongPtrW, GetWindowRect, HTBOTTOM,
    HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, IsWindow, IsZoomed, NCCALCSIZE_PARAMS, SM_CXFRAME, SM_CXPADDEDBORDER, SM_CYCAPTION,
    SM_CYFRAME, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SYSTEM_METRICS_INDEX, SetWindowPos, WM_ACTIVATE, WM_CREATE, WM_DESTROY, WM_DPICHANGED,
    WM_NCCALCSIZE, WM_NCHITTEST, WM_PARENTNOTIFY, WM_SIZE, WS_CAPTION,
};

use crate::platform::{Frame, Handle};

/// The identifier of the subclass procedure of a window with a title bar of the page.
const SUBCLASS: usize = 0x736f_6b74;

/// The failure of a title bar operation on a window without the caption of the system, which holds the buttons.
const NO_TITLEBAR: &str = "the window has no standard buttons or content view for a title bar";

thread_local! {
    /// The title bar height (pt) of each window of the UI thread whose title bar the page sets.
    static TITLEBARS: RefCell<HashMap<Handle, f64>> = RefCell::default();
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
fn full_screen(window: HWND) -> Result<bool, String> {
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
fn scale(window: HWND) -> Result<f64, String> {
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
    if let Some(height) = TITLEBARS.with(|titlebars| titlebars.borrow().get(&window).copied()) {
        return Ok(height);
    }
    let caption = metric(native, SM_CYCAPTION)
        + metric(native, SM_CYFRAME)
        + metric(native, SM_CXPADDEDBORDER);
    Ok(f64::from(caption) / scale(native)?)
}

/// Sets the title bar of the window to height (pt): the first row of the page covers it and the desktop window manager draws the caption
/// buttons of the system in it. A height outside 32 through 200 points and a window without a caption fail; a window in full screen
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
    let subclassed = TITLEBARS
        .with(|titlebars| titlebars.borrow_mut().insert(window, height))
        .is_some();
    if !subclassed && !unsafe { SetWindowSubclass(native, Some(procedure), SUBCLASS, 0) }.as_bool()
    {
        TITLEBARS.with(|titlebars| titlebars.borrow_mut().remove(&window));
        return Err(format!(
            "the window {window:#x} was not subclassed for its title bar"
        ));
    }
    extend_frame(native)?;
    // The frame change makes the system ask the window for its client area again (WM_NCCALCSIZE).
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
    .map_err(|e| format!("window {window:#x} frame change: {e}"))?;
    uncover_buttons(native)
}

/// Sets the title bar of the window to height (pt) when a new page starts and calls ready with the result of the set. The platform has no
/// layout transaction to commit the title bar with the first display of the new page; the change is shown at once, and the caption
/// buttons, which the desktop window manager draws at the top of the row at the size of the system, keep their place, so the previous
/// page shows only its row under a caption of the new height until the new page draws. Call it on the UI thread.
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
fn titlebar_pixels(window: HWND) -> Result<i32, String> {
    match TITLEBARS.with(|titlebars| titlebars.borrow().get(&(window.0 as Handle)).copied()) {
        Some(height) => Ok((height * scale(window)?).round() as i32),
        None => Ok(0),
    }
}

/// Extends the frame of the desktop window manager into the client area of window by its title bar, where the desktop window manager
/// draws the caption buttons.
fn extend_frame(window: HWND) -> Result<(), String> {
    let margins = MARGINS {
        cyTopHeight: titlebar_pixels(window)?,
        ..Default::default()
    };
    unsafe { DwmExtendFrameIntoClientArea(window, &margins) }
        .map_err(|e| format!("DwmExtendFrameIntoClientArea: {e}"))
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

/// The subclass procedure of a window whose title bar the page sets.
unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_NCCALCSIZE if wparam.0 != 0 => {
            // The whole window is the client area, so the page covers the first row; a maximized window, which the system places with
            // its sizing border outside the monitor, keeps its client area on the monitor.
            if unsafe { IsZoomed(window) }.as_bool() {
                let inset = frame_thickness(window);
                // SAFETY: the system passes NCCALCSIZE_PARAMS when wParam is true, whose first rectangle is the new window frame.
                let area = unsafe { &mut (*(lparam.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0] };
                area.left += inset;
                area.top += inset;
                area.right -= inset;
                area.bottom -= inset;
            }
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let mut answer = LRESULT(0);
            if unsafe { DwmDefWindowProc(window, message, wparam, lparam, &mut answer) }.as_bool() {
                return answer;
            }
            let (x, y) = (
                i32::from(lparam.0 as u16 as i16),
                i32::from((lparam.0 >> 16) as u16 as i16),
            );
            match hit(window, x, y) {
                Ok(area) => return LRESULT(area as isize),
                Err(failure) => crate::application_log::log_error("title bar", failure),
            }
        }
        WM_SIZE | WM_PARENTNOTIFY
            if message == WM_SIZE || (wparam.0 & 0xFFFF) as u32 == WM_CREATE =>
        {
            // A resize moves the caption buttons, and a new child window, such as the window of a WebView2, covers them until its
            // region leaves them out; the parent notice of a press or a destruction of a child changes neither.
            let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            if let Err(failure) = uncover_buttons(window) {
                crate::application_log::log_error("title bar", failure);
            }
            return result;
        }
        WM_ACTIVATE | WM_DPICHANGED => {
            // The frame of the desktop window manager is extended again at each activation, as its composition asks, and at each change
            // of the DPI, which changes the title bar in pixels.
            if let Err(failure) = extend_frame(window) {
                crate::application_log::log_error("title bar", failure);
            }
        }
        WM_DESTROY => {
            TITLEBARS.with(|titlebars| titlebars.borrow_mut().remove(&(window.0 as Handle)));
            // The removal of a subclass that the system already removed fails, and the window leaves either way.
            let _removed = unsafe { RemoveWindowSubclass(window, Some(procedure), SUBCLASS) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Returns the area of the caption buttons of the system in page coordinates (pt), which the desktop window manager reports in the
/// coordinates of the window (DWMWA_CAPTION_BUTTON_BOUNDS); the page reserves it in its first row. Call it on the UI thread.
pub fn window_controls(window: Handle) -> Result<Frame, String> {
    caption_buttons(window).map_err(|e| format!("window controls: {e}"))
}

/// The area of the caption buttons of window in the client coordinates of window in points.
pub(super) fn caption_buttons(window: Handle) -> Result<Frame, String> {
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

/// Whether window has the caption of the system, which holds the caption buttons.
pub(super) fn has_buttons(window: Handle) -> bool {
    has_caption(hwnd(window))
}

/// Gives each child window of window a region without the caption buttons, so a press on a button is delivered to the window, whose hit
/// test answers the button through the desktop window manager, and the buttons show above the page. A child window, such as the window of
/// the main web view, takes the pointer wherever it lies, and the region of a window also bounds its descendant windows, the windows of
/// the browser process of a WebView2 among them.
fn uncover_buttons(window: HWND) -> Result<(), String> {
    let buttons = caption_buttons_on_screen(window)?;
    // default: GetWindow answers a null window, which windows reports as an error, after the last child window; that ends the walk.
    let mut child = unsafe { GetWindow(window, GW_CHILD) }.ok();
    while let Some(each) = child {
        leave_out(each, &buttons)?;
        // default: as above, the null window after the last child window ends the walk.
        child = unsafe { GetWindow(each, GW_HWNDNEXT) }.ok();
    }
    Ok(())
}

/// The area of the caption buttons of window in screen pixels.
pub(super) fn caption_buttons_on_screen(window: HWND) -> Result<RECT, String> {
    let mut bounds = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            (&raw mut bounds).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .map_err(|e| format!("DwmGetWindowAttribute(DWMWA_CAPTION_BUTTON_BOUNDS): {e}"))?;
    let frame = frame_of(window)?;
    Ok(RECT {
        left: bounds.left + frame.left,
        top: bounds.top + frame.top,
        right: bounds.right + frame.left,
        bottom: bounds.bottom + frame.top,
    })
}

/// Sets the region of child to its whole frame without area, in screen pixels.
fn leave_out(child: HWND, area: &RECT) -> Result<(), String> {
    let frame = frame_of(child)?;
    let whole = unsafe { CreateRectRgn(0, 0, frame.right - frame.left, frame.bottom - frame.top) };
    let hole = unsafe {
        CreateRectRgn(
            area.left - frame.left,
            area.top - frame.top,
            area.right - frame.left,
            area.bottom - frame.top,
        )
    };
    if whole.is_invalid() || hole.is_invalid() {
        let failure = ::windows::core::Error::from_thread();
        delete_region(whole);
        delete_region(hole);
        return Err(format!(
            "region of window {:#x}: {failure}",
            child.0 as Handle
        ));
    }
    let kind = unsafe { CombineRgn(Some(whole), Some(whole), Some(hole), RGN_DIFF) };
    delete_region(hole);
    if kind == RGN_ERROR {
        delete_region(whole);
        return Err(format!(
            "region of window {:#x}: CombineRgn failed",
            child.0 as Handle
        ));
    }
    // The system owns the region after SetWindowRgn succeeded.
    if unsafe { SetWindowRgn(child, Some(whole), true) } == 0 {
        let failure = ::windows::core::Error::from_thread();
        delete_region(whole);
        return Err(format!(
            "region of window {:#x}: {failure}",
            child.0 as Handle
        ));
    }
    Ok(())
}

/// Frees a region that this module made, unless it is none.
fn delete_region(region: HRGN) {
    if !region.is_invalid() {
        // DeleteObject of a region that this module made frees it; its result names only whether it was an object.
        let _deleted = unsafe { DeleteObject(region.into()) };
    }
}

#[cfg(test)]
#[path = "titlebar_test.rs"]
mod tests;
