//! The action of a person is delivered through SendInput, the input of the system: the system puts the mouse input in its input
//! stream as the driver of a mouse does, moves the system cursor and delivers each event to the window under the pointer, as it
//! delivers the mouse of a person. Windows has no call that hands one window a mouse event as the input of a person: a posted
//! WM_LBUTTONDOWN passes neither the input stream nor the hit test of the system, and the web view of the window runs in its own
//! process.

use std::ffi::c_void;

use ::windows::Win32::Foundation::{HWND, POINT};
use ::windows::Win32::Graphics::Gdi::ClientToScreen;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    SendInput,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, IsIconic, IsWindowVisible, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use super::input::PERSON_MARK;
use crate::platform::Handle;

/// WHEEL_DELTA, one notch of the wheel of a mouse.
pub const WHEEL_DELTA: i32 = 120;

/// The virtual desktop, the rectangle of every display, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Desktop {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// One mouse input of an action of a person: dx and dy are the absolute coordinates of the virtual desktop, from 0 to 65535, data
/// the wheel distance and flags the MOUSEEVENTF flags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PersonEvent {
    pub dx: i32,
    pub dy: i32,
    pub data: i32,
    pub flags: u32,
}

/// The coordinate from 0 to 65535 of the pixel at offset from the origin of a virtual desktop length pixels long. The system maps
/// the coordinate n to the pixel n * length / 65536, rounded down, so the smallest n of the pixel is that quotient rounded up.
pub fn absolute(offset: i32, length: i32) -> i32 {
    let n = (i64::from(offset) * 65536 + i64::from(length) - 1) / i64::from(length);
    n.clamp(0, 65535) as i32
}

/// The inputs of action at the screen pixel x, y of the virtual desktop: a move to the point, then for press the down and the up of
/// the left button, and for scroll one notch of the wheel toward the person, which scrolls the content down as the scroll of the
/// other systems does. The pointer comes to the point first, as the mouse of a person moves before it presses.
pub fn person_events(
    action: &str,
    x: i32,
    y: i32,
    screen: Desktop,
) -> Result<Vec<PersonEvent>, String> {
    if !matches!(action, "press" | "move" | "scroll") {
        return Err("action must be press, move or scroll".into());
    }
    if screen.width <= 0 || screen.height <= 0 {
        return Err("the virtual desktop has no size".into());
    }
    let place = (MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK).0;
    let at = |flags: u32, data: i32| PersonEvent {
        dx: absolute(x - screen.left, screen.width),
        dy: absolute(y - screen.top, screen.height),
        data,
        flags,
    };
    let mut events = vec![at(place, 0)];
    match action {
        "press" => {
            events.push(at(place | MOUSEEVENTF_LEFTDOWN.0, 0));
            events.push(at(place | MOUSEEVENTF_LEFTUP.0, 0));
        }
        "scroll" => events.push(at(place | MOUSEEVENTF_WHEEL.0, -WHEEL_DELTA)),
        _ => {}
    }
    Ok(events)
}

/// The refusal of action in a window: a window that is not shown takes no action, and a press only in the foreground window, the
/// key window of Windows, because the system activates a window that a person presses.
pub fn person_refusal(action: &str, shown: bool, foreground: bool) -> Result<(), String> {
    if !shown {
        return Err("the window is not shown".into());
    }
    if action == "press" && !foreground {
        return Err("a press of a person reaches only the key window".into());
    }
    Ok(())
}

/// The rectangle of every display. GetSystemMetrics answers 0 when it fails, and person_events refuses a width or a height of 0.
fn virtual_desktop() -> Desktop {
    unsafe {
        Desktop {
            left: GetSystemMetrics(SM_XVIRTUALSCREEN),
            top: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

/// The screen pixel of the point x, y of the content of window, in points as input.pointer takes them.
fn screen_pixel(window: HWND, x: f64, y: f64) -> Result<(i32, i32), String> {
    let mut origin = POINT::default();
    if !unsafe { ClientToScreen(window, &mut origin) }.as_bool() {
        return Err(format!(
            "window {:#x} client origin: {}",
            window.0 as Handle,
            ::windows::core::Error::from_thread()
        ));
    }
    let scale = match unsafe { GetDpiForWindow(window) } {
        0 => return Err(format!("the window {:#x} has no DPI", window.0 as Handle)),
        dpi => f64::from(dpi) / 96.0,
    };
    Ok((origin.x + (x * scale) as i32, origin.y + (y * scale) as i32))
}

/// Delivers a press, a move or a scroll of a person at the point x, y of the content of window through the input of the system
/// (docs/spec/endpoint.md). It answers after the system took the inputs into its input stream. Call it on the UI thread.
pub fn dispatch(window: Handle, action: &str, x: f64, y: f64) -> Result<(), String> {
    if !matches!(action, "press" | "move" | "scroll") {
        return Err("action must be press, move or scroll".into());
    }
    let native = HWND(window as *mut c_void);
    let shown =
        unsafe { IsWindowVisible(native) }.as_bool() && !unsafe { IsIconic(native) }.as_bool();
    person_refusal(action, shown, unsafe { GetForegroundWindow() } == native)?;
    let (pixel_x, pixel_y) = screen_pixel(native, x, y)?;
    let inputs: Vec<INPUT> = person_events(action, pixel_x, pixel_y, virtual_desktop())?
        .into_iter()
        .map(|event| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: event.dx,
                    dy: event.dy,
                    mouseData: event.data as u32,
                    dwFlags: MOUSE_EVENT_FLAGS(event.flags),
                    time: 0,
                    dwExtraInfo: PERSON_MARK,
                },
            },
        })
        .collect();
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        // The system refuses the input of a process whose integrity is below that of the foreground window (UIPI) without a reason.
        return Err(format!(
            "SendInput inserted {sent} of the {} inputs of the action of a person: {}",
            inputs.len(),
            ::windows::core::Error::from_thread()
        ));
    }
    Ok(())
}
