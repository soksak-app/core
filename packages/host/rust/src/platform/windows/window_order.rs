//! The order of a window among the windows of its level and its minimize on Windows (host.window.raise, host.window.lower and
//! host.window.minimize).
use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::WindowsAndMessaging::{
    HWND_BOTTOM, HWND_TOP, IsIconic, IsWindowVisible, SHOW_WINDOW_CMD, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPos, ShowWindow,
};

use crate::platform::Handle;
use crate::platform::show::minimize_command;

fn hwnd(window: Handle) -> HWND {
    HWND(window as *mut _)
}

/// Places the window at the front or the back of the windows of its level without activating it; a window that is not visible or
/// is minimized is not ordered in.
fn order(window: Handle, place: HWND) -> Result<(), String> {
    let handle = hwnd(window);
    // SAFETY: IsWindowVisible and IsIconic read the state of any window handle.
    let ordered_in = unsafe { IsWindowVisible(handle).as_bool() && !IsIconic(handle).as_bool() };
    if !ordered_in {
        return Err("the window is gone or not ordered in".into());
    }
    // SAFETY: SetWindowPos changes only the order of the window.
    unsafe {
        SetWindowPos(
            handle,
            Some(place),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| format!("order the window: {e}"))
}

pub(super) fn raise(window: Handle) -> Result<(), String> {
    order(window, HWND_TOP)
}

pub(super) fn lower(window: Handle) -> Result<(), String> {
    order(window, HWND_BOTTOM)
}

/// Minimizes the window with SW_MINIMIZE or restores it with SW_RESTORE; a window in the asked state stays as it is.
pub(super) fn minimize(window: Handle, minimized: bool) -> Result<(), String> {
    let handle = hwnd(window);
    // SAFETY: IsWindowVisible and IsIconic read the state of any window handle.
    let (visible, iconic) = unsafe {
        (
            IsWindowVisible(handle).as_bool(),
            IsIconic(handle).as_bool(),
        )
    };
    if !visible {
        return Err("the window is gone".into());
    }
    if let Some(command) = minimize_command(minimized, iconic) {
        // SAFETY: ShowWindow answers whether the window was visible before, not a failure.
        let _was_visible = unsafe { ShowWindow(handle, SHOW_WINDOW_CMD(command)) };
    }
    Ok(())
}
