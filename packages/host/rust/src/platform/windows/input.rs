//! Pointer and key input of a WebView2. The pointer and the keys of an application that is not active go through its DevTools
//! protocol, which uses no real input and needs no system focus, so a window behind others takes them; the keys of the foreground
//! window go through the input of the system (system_keys.rs).

use std::sync::{OnceLock, mpsc};
use std::time::Duration;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use ::windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint, ScreenToClient};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GA_ROOT, GetAncestor, GetMessageW, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, SetForegroundWindow, SetWindowsHookExW, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
    WindowFromPoint,
};
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;

use super::activity_observers::window_process;
use super::application_log::{log_error, log_info};
use super::foreground_wait_windows::foreground_of_ui_thread;
use super::surface::scale_of;
use super::system_keys::{KeyRoute, foreground_key_route, send_keys, system_keys};
use super::ui_thread::{error, post};
use super::webview::{view_of, views_with_presses};
use crate::platform::devtools_input::{
    Answer, Call, PHASE_PRESS, end_virtual_key, key_call, pointer_delivery, push_input, text_calls,
};
use crate::platform::{Delivery, Handle, Key, Pointer, TextInput};

/// How long a key may stay uncompleted before the next input reports it.
const KEY_WAIT: Duration = Duration::from_secs(10);

/// Delivers a pointer input. Call it on the UI thread.
pub fn pointer(
    window: Handle,
    pointer: Pointer,
    receive: Duration,
    done: Box<dyn FnOnce(Delivery, Option<Handle>) + Send>,
) -> Result<(), String> {
    let view = view_of(window)?;
    let interrupted =
        view.presses
            .borrow_mut()
            .interruption(&pointer.pointer, pointer.phase, pointer.button);
    if let Some(message) = interrupted {
        done(Delivery::Interrupted(message), None);
        return Ok(());
    }
    let call = match view.presses.borrow().call(&pointer) {
        Ok(call) => call,
        Err(delivery) => {
            done(delivery, None);
            return Ok(());
        }
    };
    // A press of the window ends the wait for the decision of the workbench, so the keys that waited go before the press
    // (docs/spec/native-surfaces.md#keyboard-of-a-surface).
    if pointer.phase == PHASE_PRESS {
        // The input of a person ends the press, so the hook that sees it is in place before the press opens.
        watch_persons()?;
        super::keyboard::pressed(window);
    }
    let held = view.clone();
    let answer: Answer = Box::new(move |result| {
        match &result {
            Ok(()) => held.presses.borrow_mut().delivered(
                &pointer.pointer,
                pointer.phase,
                pointer.button,
                pointer.x,
                pointer.y,
            ),
            Err(failure) => {
                super::application_log::log_error("input.pointer", format!("{failure:?}"))
            }
        }
        // The web view of a Windows window holds the whole page; no native web view of a surface receives a press.
        done(pointer_delivery(&result), None);
    });
    push_input(&view.queue, call, receive, Some(answer))
}

/// Delivers a key input. In the foreground window it gives the system the keys of a person (system_keys.rs), while another window of
/// the application is the foreground window it refuses the key, and in an application that is not active it queues the key through
/// the DevTools protocol of the web view of the window; the next input reports a protocol call that failed, because this call answers
/// on the UI thread before the call ends. While the keys of the window wait, the key waits with them and goes when
/// the wait ends (keyboard.rs). Call it on the UI thread.
pub fn key(window: Handle, key: &Key) -> Result<Delivery, String> {
    let view = view_of(window)?;
    match foreground_key_route(window) {
        KeyRoute::System => {
            // default: a key without given text types the text of the key itself
            let text = key.text.as_deref().unwrap_or("");
            let events = match system_keys(&key.key, text, key.modifiers, key.down) {
                Ok(events) => events,
                Err(reason) => return Ok(Delivery::Rejected(reason)),
            };
            if super::keyboard::keys_wait(window) {
                super::keyboard::wait_key(
                    window,
                    Box::new(move || {
                        if let Err(failure) = send_keys(&events) {
                            super::application_log::log_error("input.key", failure);
                        }
                    }),
                );
                return Ok(Delivery::Delivered);
            }
            send_keys(&events)?;
            return Ok(Delivery::Delivered);
        }
        KeyRoute::Refused => return Ok(Delivery::Inactive),
        KeyRoute::Protocol => {}
    }
    let call = match key_call(key) {
        Ok(call) => call,
        Err(delivery) => return Ok(delivery),
    };
    if super::keyboard::keys_wait(window) {
        super::keyboard::wait_key(window, Box::new(move || deliver_waited_key(window, call)));
        return Ok(Delivery::Delivered);
    }
    push_input(&view.queue, call, KEY_WAIT, None)?;
    Ok(Delivery::Delivered)
}

/// Queues a key that waited to the web view that the window has when the wait ends; a key that cannot go is reported.
fn deliver_waited_key(window: Handle, call: Call) {
    if let Err(failure) =
        view_of(window).and_then(|view| push_input(&view.queue, call, KEY_WAIT, None))
    {
        super::application_log::log_error("input.key", failure);
    }
}

/// Queues one step of a composition through the DevTools protocol of the web view of the window (text_calls), which gives it to the
/// focused element of the page in any window, as the input method gives it. The next input reports a call that failed, because this
/// call answers on the UI thread before the call ends. Call it on the UI thread.
pub fn text(window: Handle, input: &TextInput) -> Result<Delivery, String> {
    let view = view_of(window)?;
    let (calls, marked) = match text_calls(input, &view.marked.borrow()) {
        Ok(step) => step,
        Err(delivery) => return Ok(delivery),
    };
    for call in calls {
        push_input(&view.queue, call, KEY_WAIT, None)?;
    }
    *view.marked.borrow_mut() = marked;
    Ok(Delivery::Delivered)
}

/// Ends the virtual key window, the web view whose page the DevTools protocol makes count as active, with the reason of its ender;
/// without one it does nothing (end_virtual_key). Call it on the UI thread.
pub fn virtual_key_end(reason: &str) -> Result<(), String> {
    end_virtual_key(reason, KEY_WAIT)
}

/// Records that the system refused the foreground that activate asked for, as the record native.record.info of both hosts. The
/// refusal is no failure: a run that a person checks asks for the foreground, and the wait of activate answers whether it came.
fn foreground_asked(set: bool) {
    if !set {
        super::application_log::log_info("activation", "the system refused the foreground");
    }
}

/// Asks the system for the foreground and gives the web view the focus. Input does not need it: a run that a person checks asks for it. The
/// system refuses a process that is not in front, and that refusal is the answer after timeout. Call it on the UI thread.
pub fn activate(
    window: Handle,
    timeout: Duration,
    done: Box<dyn FnOnce(Result<(), String>) + Send>,
) -> Result<(), String> {
    let view = view_of(window)?;
    foreground_asked(unsafe { SetForegroundWindow(view.window) }.as_bool());
    let window = view.window;
    crate::platform::foreground_wait::wait_foreground(
        window,
        foreground_of_ui_thread(),
        timeout,
        Box::new(move |result| {
            done(result.and_then(|()| {
                unsafe {
                    view.controller
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
                }
                .map_err(|e| error("web view focus", e))
            }))
        }),
    );
    Ok(())
}

// The input of a person ends every open synthetic press (docs/spec/exposure.md#named-pointers). The host sees it through a low-level
// mouse hook on a thread of its own: the system calls the hook for each mouse input of the session before it delivers the input to a
// window, and the hook only posts the input to the UI thread, so the input of a person waits for no work of the host. The raw input of
// mouse_watch_windows.rs names no injected input, so it cannot tell the input of a person from the input that SendInput sends.

/// The extra information of the mouse inputs of diagnostics.input.person. SendInput marks every input that it inserts as injected, so
/// this mark makes an injected input the input of a person; an injected input without it is the input of a program.
pub(super) const PERSON_MARK: usize = 0x736F_6B70; // "sokp"

/// The action of the message of a mouse input in the message of an interruption; an up ends nothing, because it follows a down of
/// the person, which ended the gestures already.
fn person_action(message: u32) -> Option<&'static str> {
    match message {
        WM_LBUTTONDOWN => Some("down of the left button"),
        WM_RBUTTONDOWN => Some("down of the right button"),
        WM_MBUTTONDOWN | WM_XBUTTONDOWN => Some("down of the other button"),
        WM_MOUSEMOVE => Some("move"),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Some("scroll"),
        _ => None,
    }
}

/// The procedure of the low-level mouse hook. It posts the action of a person to the UI thread and passes every input on.
unsafe extern "system" fn person_hook(code: i32, message: WPARAM, input: LPARAM) -> LRESULT {
    if code >= 0 {
        // The system passes the MSLLHOOKSTRUCT of the input, valid during the call.
        let event = unsafe { &*(input.0 as *const MSLLHOOKSTRUCT) };
        if let Some(action) = person_action(message.0 as u32)
            && (event.flags & LLMHF_INJECTED == 0 || event.dwExtraInfo == PERSON_MARK)
        {
            let point = event.pt;
            if let Err(failure) = post(Box::new(move || interrupt_gestures(action, point))) {
                log_error(
                    "input inject",
                    format!(
                        "the {action} of a person at the screen pixel ({}, {}) was not posted: {failure}",
                        point.x, point.y
                    ),
                );
            }
        }
    }
    unsafe { CallNextHookEx(None, code, message, input) }
}

/// Installs the low-level mouse hook on a thread of its own, whose message loop the system calls the hook in, once; a failed
/// installation answers its failure to every call. Call it on the UI thread, which the hook posts to.
pub(super) fn watch_persons() -> Result<(), String> {
    static WATCH: OnceLock<Result<(), String>> = OnceLock::new();
    WATCH
        .get_or_init(|| {
            let (sent, started) = mpsc::channel();
            crate::routine::spawn_named("person-input", move || {
                let hooked = unsafe { GetModuleHandleW(None) }
                    .map_err(|e| error("the module of the person hook", e))
                    .and_then(|instance| {
                        unsafe {
                            SetWindowsHookExW(
                                WH_MOUSE_LL,
                                Some(person_hook),
                                Some(instance.into()),
                                0,
                            )
                        }
                        .map_err(|e| error("the low-level mouse hook", e))
                    });
                let failed = hooked.is_err();
                // silent: the installation waits for this answer until it arrives, so the send fails only after the process ended it.
                let _answered = sent.send(hooked.map(|_| ()));
                if failed {
                    return;
                }
                let mut message = MSG::default();
                loop {
                    let got = unsafe { GetMessageW(&mut message, None, 0, 0) };
                    if got.0 <= 0 {
                        // Only WM_QUIT or a failure ends the loop, and nothing asks this thread to quit.
                        log_error(
                            "input inject",
                            format!(
                                "the thread of the person hook ended: {}",
                                ::windows::core::Error::from_thread()
                            ),
                        );
                        return;
                    }
                    // silent: the answer of a dispatch is the answer of the window procedure; this thread has no window.
                    unsafe { DispatchMessageW(&message) };
                }
            });
            started
                .recv()
                .map_err(|_| {
                    "the thread of the person hook ended before its hook was installed".to_string()
                })
                .and_then(|hooked| hooked)
        })
        .clone()
}

/// The place of the action of a person at the screen pixel point for a gesture of the window gesture, and the point of the action in
/// the points of the top-level window at the point, or in screen points outside the windows of the application.
fn person_place(gesture: HWND, point: POINT) -> Result<(&'static str, [f64; 2]), String> {
    // WindowFromPoint answers the window at the point, or no window, and sets no error.
    let hit = unsafe { WindowFromPoint(point) };
    let top = if hit.is_invalid() {
        hit
    } else {
        let root = unsafe { GetAncestor(hit, GA_ROOT) };
        if root.is_invalid() {
            return Err(format!(
                "the window of {:#x}: {}",
                hit.0 as Handle,
                ::windows::core::Error::from_thread()
            ));
        }
        root
    };
    if top.is_invalid() || window_process(top) != unsafe { GetCurrentProcessId() } {
        // MonitorFromPoint with MONITOR_DEFAULTTONEAREST answers a monitor for every point and sets no error.
        let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
        let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
            .map_err(|e| error("the DPI of the monitor", e))?;
        let scale = f64::from(dpi_x) / 96.0;
        return Ok((
            "on the screen outside the windows of the application",
            [f64::from(point.x) / scale, f64::from(point.y) / scale],
        ));
    }
    let mut local = point;
    if !unsafe { ScreenToClient(top, &mut local) }.as_bool() {
        return Err(format!(
            "the point in the window {:#x}: {}",
            top.0 as Handle,
            ::windows::core::Error::from_thread()
        ));
    }
    let scale = scale_of(top)?;
    let place = if top == gesture {
        "in the window of the gesture"
    } else {
        "in another window"
    };
    Ok((
        place,
        [f64::from(local.x) / scale, f64::from(local.y) / scale],
    ))
}

/// Ends every open synthetic press of the application for the action of a person at the screen pixel point: the web view of each
/// press receives its release, the interruption is recorded, and the next drag or up of the press answers its message. Call it on
/// the UI thread.
fn interrupt_gestures(action: &str, point: POINT) {
    for view in views_with_presses() {
        let at = match person_place(view.window, point) {
            Ok((place, [x, y])) => format!("at ({x}, {y}) {place}"),
            // The gesture still ends, because the person comes first; the message names the screen pixel and the failure.
            Err(failure) => format!(
                "at the screen pixel ({}, {}), whose place is unknown ({failure})",
                point.x, point.y
            ),
        };
        let ended = view.presses.borrow_mut().interrupt(|pointer, [x, y]| {
            format!(
                "a person's {action} {at} ended the synthetic gesture of pointer {pointer}, whose press was released at ({x}, {y})"
            )
        });
        for press in ended {
            if let Err(failure) = view.queue.push(press.release, super::RECEIVE_WAIT, None) {
                log_error(
                    "input inject",
                    format!(
                        "the release of the press of pointer {}: {failure}",
                        press.pointer
                    ),
                );
            }
            // The record has the members of the record of macOS.
            log_info(
                "input inject",
                serde_json::json!({"kind": "interruption", "pointer": press.pointer, "button": press.button, "message": press.message}),
            );
        }
    }
}

#[cfg(test)]
#[path = "input_test.rs"]
mod tests;
