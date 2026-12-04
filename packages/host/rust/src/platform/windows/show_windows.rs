//! A window show that does not take the front. The framework that owns a window may show it with SW_SHOW, which activates it, so the rule is
//! also held in the position change that the show makes.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, SET_WINDOW_POS_FLAGS,
    SHOW_WINDOW_CMD, ShowWindow, WINDOWPOS, WM_WINDOWPOSCHANGING,
};

use crate::platform::Handle;
use crate::platform::show::{show_command, shown_position_flags};

/// Whether the foreground window belongs to this process. No foreground window means that it does not.
fn holds_foreground() -> bool {
    let mut process = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    process == unsafe { GetCurrentProcessId() }
}

/// The hold of the next show of a window that is not on the screen (hold_next_show): set while it waits for a show, and the held
/// window once a show was held.
struct ShowHold {
    set: bool,
    held: Handle,
    report: Option<Box<dyn FnOnce(Handle) + Send>>,
}

static SHOW_HOLD: Mutex<ShowHold> = Mutex::new(ShowHold {
    set: false,
    held: 0,
    report: None,
});

fn show_hold() -> MutexGuard<'static, ShowHold> {
    // default: a poisoned lock still holds the hold that the panicking thread left, which the next show reads.
    SHOW_HOLD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Holds the next show of a window that is not shown: show_window leaves that window off the screen and calls held with it. It fails
/// while a hold is set or a window is held.
#[cfg(feature = "diagnostics")]
pub(super) fn hold_next_show(held: Box<dyn FnOnce(Handle) + Send>) -> bool {
    let mut hold = show_hold();
    if hold.set || hold.held != 0 {
        return false;
    }
    hold.set = true;
    hold.report = Some(held);
    true
}

/// Ends the hold and returns the held window, 0 when no show was held; the caller shows that window.
#[cfg(feature = "diagnostics")]
pub(super) fn release_held_show() -> Handle {
    let mut hold = show_hold();
    let window = hold.held;
    *hold = ShowHold {
        set: false,
        held: 0,
        report: None,
    };
    window
}

/// Shows window without taking the front from another application.
pub(super) fn show_now(window: Handle) {
    let command = SHOW_WINDOW_CMD(show_command(holds_foreground()));
    // default: ShowWindow answers whether the window was shown before, which is no failure and no event of the window, so the show
    // records nothing, as in the Go host.
    let _was_shown = unsafe { ShowWindow(HWND(window as *mut _), command) };
}

/// Shows a window whose owner reads its visibility from the system. Call it on the UI thread. The show of a window that is not shown
/// while a hold is set is held (hold_next_show).
pub fn show_window(window: Handle) -> Result<(), String> {
    let mut hold = show_hold();
    let shown = unsafe { IsWindowVisible(HWND(window as *mut _)) }.as_bool();
    if hold.set && hold.held == 0 && !shown {
        hold.held = window;
        let report = hold.report.take();
        drop(hold);
        if let Some(report) = report {
            report(window);
        }
        return Ok(());
    }
    drop(hold);
    show_now(window);
    Ok(())
}

unsafe extern "system" fn keep_front(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_WINDOWPOSCHANGING {
        // SAFETY: the system passes this message a valid WINDOWPOS, which a handler may change.
        let position = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
        position.flags =
            SET_WINDOW_POS_FLAGS(shown_position_flags(position.flags.0, holds_foreground()));
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Makes every later show of a window keep the front, whoever shows it. A framework that holds the visibility of its window shows it through
/// its own call, so that its state stays true. Call it on the UI thread of the window; a second call changes nothing.
pub fn keep_front_on_show(window: Handle) -> Result<(), String> {
    let installed =
        unsafe { SetWindowSubclass(HWND(window as *mut _), Some(keep_front), 1, 0) }.as_bool();
    if installed {
        Ok(())
    } else {
        Err(format!(
            "window show: the window {window:#x} did not take its position rule"
        ))
    }
}

#[cfg(test)]
#[path = "show_windows_test.rs"]
mod tests;
