//! The windows of the Windows platform.

use std::ffi::c_void;

use ::windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use ::windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use ::windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};
use ::windows::core::BOOL;

use crate::framework::Window;
use crate::platform::Handle;

/// Changes nothing for the process. Windows sends a window its new size at once, and the animation of a maximize or a minimize is a
/// transition of the desktop window manager that each window has on its own, so no setting before the first window shortens it; the
/// preparation of each window turns its transitions off (docs/spec/hosts.md#windows-state).
pub fn instant_window_resize() -> Result<(), String> {
    Ok(())
}

/// Turns the maximize and minimize transitions of the desktop window manager off for window, so a maximize does not show the transition
/// that stretches the picture of the window. The registration of the main web view of a window prepares it, before the host shows the
/// window for the first time; a window keeps the attribute, so a later preparation changes nothing.
pub fn prepare(window: Handle) -> Result<(), String> {
    set_flag(
        window,
        DWMWA_TRANSITIONS_FORCEDISABLED,
        true,
        "DWMWA_TRANSITIONS_FORCEDISABLED",
    )
    .map_err(|e| format!("window preparation: {e}"))
}

/// Sets a BOOL attribute of the desktop window manager of window; name names the attribute in an error.
fn set_flag(
    window: Handle,
    attribute: DWMWINDOWATTRIBUTE,
    on: bool,
    name: &str,
) -> Result<(), String> {
    let value = BOOL::from(on);
    unsafe {
        DwmSetWindowAttribute(
            HWND(window as *mut c_void),
            attribute,
            (&raw const value).cast(),
            std::mem::size_of::<BOOL>() as u32,
        )
    }
    .map_err(|e| format!("DwmSetWindowAttribute({name}): {e}"))
}

/// Cloaks window or ends its cloak. The desktop window manager composes no picture of a cloaked window, while the window counts as shown
/// for the system and for the WebView2 in it, which draws its page.
pub(super) fn set_cloaked(window: Handle, cloaked: bool) -> Result<(), String> {
    set_flag(window, DWMWA_CLOAK, cloaked, "DWMWA_CLOAK")
}

/// The origin of a frame of width and height centered in work. A frame higher than the work area keeps its top edge at the top of the
/// work area, so its caption stays in the work area.
fn centered_origin(work: &RECT, width: i32, height: i32) -> (i32, i32) {
    (
        work.left + (work.right - work.left - width) / 2,
        work.top + ((work.bottom - work.top - height) / 2).max(0),
    )
}

/// The state of an enumeration of front_window.
struct FrontSearch {
    exclude: HWND,
    process: u32,
    found: Option<HWND>,
}

/// Takes the first top-level window, in the order from the front, that belongs to this process, is shown, is not minimized and is not the
/// excluded window, and ends the enumeration there.
unsafe extern "system" fn front_candidate(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: front_window passes its FrontSearch, which lives until EnumWindows returns.
    let search = unsafe { &mut *(search.0 as *mut FrontSearch) };
    if window == search.exclude {
        return true.into();
    }
    let mut process = 0u32;
    // A window that closed during the enumeration names no process and is skipped.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    let shown =
        unsafe { IsWindowVisible(window) }.as_bool() && !unsafe { IsIconic(window) }.as_bool();
    if process != search.process || !shown {
        return true.into();
    }
    search.found = Some(window);
    false.into()
}

/// The frontmost shown window of this process other than exclude, or None when the process shows no other window. A cloaked window counts
/// as shown, as a window that waits for its reveal is placed on the screen.
fn front_window(exclude: HWND) -> Result<Option<HWND>, String> {
    let mut search = FrontSearch {
        exclude,
        process: unsafe { GetCurrentProcessId() },
        found: None,
    };
    let enumerated =
        unsafe { EnumWindows(Some(front_candidate), LPARAM(&raw mut search as isize)) };
    // EnumWindows reports a failure also when the callback ends the enumeration, which it does only after it found the window.
    match (enumerated, search.found) {
        (_, Some(found)) => Ok(Some(found)),
        (Ok(()), None) => Ok(None),
        (Err(e), None) => Err(format!("window enumeration: {e}")),
    }
}

/// The monitor that holds the most of front, or the primary monitor when there is no front window.
fn placement_monitor(front: Option<HWND>) -> HMONITOR {
    match front {
        Some(front) => unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) },
        None => unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) },
    }
}

/// The work area of monitor: the monitor without the taskbar and the bars that applications reserve.
fn work_area(monitor: HMONITOR) -> Result<RECT, String> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        Ok(info.rcWork)
    } else {
        Err(format!(
            "monitor {:?}: {}",
            monitor.0,
            ::windows::core::Error::from_thread()
        ))
    }
}

/// The frame of window in screen coordinates.
fn window_rect(window: HWND) -> Result<RECT, String> {
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }
        .map_err(|e| format!("window {:?} frame: {e}", window.0))?;
    Ok(frame)
}

/// Centers a new window, before it shows, in the work area of the monitor of the frontmost shown window of this process, or of the
/// primary monitor when the process shows no other window. A framework places a new window where the system puts it, which for a process
/// with windows on several monitors need not be the monitor of its front window. The host moves or sizes the window after this call when
/// it restores a stored frame. Call it on the UI thread.
pub fn place_new_window(window: Handle) -> Result<(), String> {
    let native = HWND(window as *mut c_void);
    let placed = front_window(native).and_then(|front| {
        let work = work_area(placement_monitor(front))?;
        let frame = window_rect(native)?;
        let (x, y) = centered_origin(&work, frame.right - frame.left, frame.bottom - frame.top);
        unsafe {
            SetWindowPos(
                native,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .map_err(|e| format!("window {window:#x} move: {e}"))
    });
    placed.map_err(|e| format!("new window placement: {e}"))
}

/// Cloaks the window until the first navigation of its main web view completed, and ends the cloak then; the window shows its page while
/// the WebView2 drew it. The caller shows the window after this call, which counts as shown while cloaked. A load that ended before the
/// call reveals the window at once, and a call while a reveal waits changes nothing. Call it on the UI thread.
pub fn reveal_after_load(window: Handle) -> Result<(), String> {
    let view = super::webview::view_of(window).map_err(|e| format!("window reveal: {e}"))?;
    if view.loaded.get() || view.reveal_pending.get() {
        return Ok(());
    }
    set_cloaked(window, true).map_err(|e| format!("window reveal: {e}"))?;
    view.reveal_pending.set(true);
    Ok(())
}

/// Returns the HWND that the framework gives for window.
pub fn handle(window: &Window) -> Result<Handle, String> {
    native_handle(window.native_window().map_err(|e| e.to_string())?)
}

/// The handle of the native window at native. An address that names no window, such as the window of a closed framework window, is
/// an error.
fn native_handle(native: *mut c_void) -> Result<Handle, String> {
    if unsafe { IsWindow(Some(HWND(native))) }.as_bool() {
        Ok(native as Handle)
    } else {
        Err(format!("native window handle: {native:p} is no window"))
    }
}

#[cfg(test)]
#[path = "window_test.rs"]
pub(super) mod tests;
