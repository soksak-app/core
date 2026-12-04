//! The windows of the Windows platform.

use std::ffi::c_void;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use ::windows::Win32::UI::WindowsAndMessaging::IsWindow;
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
    let disabled = BOOL::from(true);
    unsafe {
        DwmSetWindowAttribute(
            HWND(window as *mut c_void),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const disabled).cast(),
            std::mem::size_of::<BOOL>() as u32,
        )
    }
    .map_err(|e| {
        format!("window preparation: DwmSetWindowAttribute(DWMWA_TRANSITIONS_FORCEDISABLED): {e}")
    })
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
