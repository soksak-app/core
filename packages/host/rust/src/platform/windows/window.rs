//! The windows of the Windows platform.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use ::windows::Win32::Foundation::{HANDLE, HWND, LPARAM, POINT, RECT};
use ::windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAK, DWMWA_CLOAKED, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWINDOWATTRIBUTE, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use ::windows::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW,
    HDC, HMONITOR, IntersectRect, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
    MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW, MonitorFromPoint, MonitorFromWindow,
};
use ::windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetThreadDesktop,
    GetUserObjectInformationW, HDESK, OpenInputDesktop, UOI_NAME,
};
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use ::windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use ::windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EnumWindows,
    GA_ROOT, GUITHREADINFO, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetClientRect,
    GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    OBJID_WINDOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WINEVENT_OUTOFCONTEXT,
    WS_EX_TOPMOST,
};
use ::windows::core::{BOOL, Interface, PCWSTR};
use serde_json::{Value, json};
use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_COLOR, ICoreWebView2Controller2};

use crate::framework::Window;
use crate::platform::{Handle, WindowFactsRead};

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

/// Draws the caption and the frame of window, the caption buttons included, in the dark or the light colors.
pub(super) fn set_dark_caption(window: Handle, dark: bool) -> Result<(), String> {
    set_flag(
        window,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        dark,
        "DWMWA_USE_IMMERSIVE_DARK_MODE",
    )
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

/// Whether window names a window.
pub(super) fn exists(window: HWND) -> bool {
    unsafe { IsWindow(Some(window)) }.as_bool()
}

/// Whether the desktop window manager composes no picture of window: its application, the shell or the system cloaked it.
fn is_cloaked(window: HWND) -> Result<bool, String> {
    let mut value = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut value).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    }
    .map_err(|e| format!("DwmGetWindowAttribute(DWMWA_CLOAKED): {e}"))?;
    Ok(value != 0)
}

/// Whether some part of window can show on the screen: the window is shown, not minimized, not cloaked, and on a monitor. Windows reports
/// no cover of a window by other windows, so a window that other windows cover counts as on the screen.
pub(super) fn on_screen(window: HWND) -> Result<bool, String> {
    if !exists(window) {
        return Err(format!("the window {:#x} is gone", window.0 as Handle));
    }
    if !unsafe { IsWindowVisible(window) }.as_bool() || unsafe { IsIconic(window) }.as_bool() {
        return Ok(false);
    }
    if is_cloaked(window)? {
        return Ok(false);
    }
    Ok(!unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) }.is_invalid())
}

/// Whether some part of the window can show on the screen (on_screen). Call it on the UI thread.
pub fn window_on_screen(window: Handle) -> Result<bool, String> {
    on_screen(HWND(window as *mut c_void)).map_err(|e| format!("window on screen: {e}"))
}

/// The scale of window: its DPI over the 96 DPI of a scale of 1.
pub(super) fn scale(window: HWND) -> Result<f64, String> {
    match unsafe { GetDpiForWindow(window) } {
        0 => Err(format!("the window {:#x} has no DPI", window.0 as Handle)),
        dpi => Ok(f64::from(dpi) / 96.0),
    }
}

/// The size of the client area of window in points, its pixels divided by its scale.
pub(super) fn content_size(window: HWND) -> Result<(f64, f64), String> {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }.map_err(|e| {
        format!(
            "the window {:#x} has no client area: {e}",
            window.0 as Handle
        )
    })?;
    let scale = scale(window)?;
    Ok((
        f64::from(client.right - client.left) / scale,
        f64::from(client.bottom - client.top) / scale,
    ))
}

/// The index of the monitor that holds the most of window among the monitors in the order of EnumDisplayMonitors, or None when no
/// monitor holds it.
fn display_index(window: HWND) -> Result<Option<usize>, String> {
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Ok(None);
    }
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        // SAFETY: display_index passes its vector, which lives until EnumDisplayMonitors returns.
        unsafe { &mut *(found.0 as *mut Vec<HMONITOR>) }.push(monitor);
        true.into()
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    if !unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut monitors as isize)) }
        .as_bool()
    {
        return Err(format!(
            "monitor enumeration: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    monitors
        .iter()
        .position(|each| *each == monitor)
        .map(Some)
        .ok_or_else(|| {
            format!(
                "the monitor {:?} of the window {:#x} is not among the monitors",
                monitor.0, window.0 as Handle
            )
        })
}

/// The displays [{x, y, width, height, scale}]: the monitors of the desktop in the order of EnumDisplayMonitors, each with its rectangle
/// in pixels of the desktop divided by its scale, and its scale, its effective DPI over 96.
pub fn screens() -> Result<Value, String> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        // SAFETY: screens passes its vector, which lives until EnumDisplayMonitors returns.
        unsafe { &mut *(found.0 as *mut Vec<HMONITOR>) }.push(monitor);
        true.into()
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    if !unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut monitors as isize)) }
        .as_bool()
    {
        return Err(format!(
            "monitor enumeration: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let mut screens = Vec::with_capacity(monitors.len());
    for monitor in monitors {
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
        let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
            .map_err(|e| format!("DPI of monitor {:?}: {e}", monitor.0))?;
        if dpi_x == 0 {
            return Err(format!("monitor {:?} has no DPI", monitor.0));
        }
        let scale = f64::from(dpi_x) / 96.0;
        let frame = info.rcMonitor;
        screens.push(json!({
            "x": f64::from(frame.left) / scale,
            "y": f64::from(frame.top) / scale,
            "width": f64::from(frame.right - frame.left) / scale,
            "height": f64::from(frame.bottom - frame.top) / scale,
            "scale": scale,
        }));
    }
    Ok(Value::Array(screens))
}

/// The refresh rate (Hz) of the monitor that holds the most of window, or None when the window is on no monitor or the mode names the
/// default rate of the hardware. A handle that names no window is refused with an error.
pub fn window_refresh_rate(window: Handle) -> Result<Option<u64>, String> {
    let window = HWND(window as *mut c_void);
    if !unsafe { IsWindow(Some(window)) }.as_bool() {
        return Err(format!("the window {:#x} is no window", window.0 as Handle));
    }
    refresh_rate(window).map(|rate| rate.map(u64::from))
}

/// The refresh rate (Hz) of the current mode of the monitor that holds the most of window, or None when the window is on no monitor or
/// the mode names the default rate of the hardware, which the values 0 and 1 mean.
fn refresh_rate(window: HWND) -> Result<Option<u32>, String> {
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Ok(None);
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.as_bool() {
        return Err(format!(
            "monitor {:?}: {}",
            monitor.0,
            ::windows::core::Error::from_thread()
        ));
    }
    let mut mode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    if !unsafe {
        EnumDisplaySettingsW(
            PCWSTR(info.szDevice.as_ptr()),
            ENUM_CURRENT_SETTINGS,
            &mut mode,
        )
    }
    .as_bool()
    {
        return Err(format!(
            "display mode of {}: {}",
            String::from_utf16_lossy(&info.szDevice).trim_end_matches('\0'),
            ::windows::core::Error::from_thread()
        ));
    }
    Ok((mode.dmDisplayFrequency > 1).then_some(mode.dmDisplayFrequency))
}

/// The window that holds the keyboard focus inside window, or None when the focus is outside it. The focus of the foreground thread may
/// belong to another process, as to the browser process of a WebView2; the focus of the UI thread holds the focus of a window of this
/// process that is not in the foreground.
fn focus_in(window: HWND) -> Option<HWND> {
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let foreground = unsafe { GetGUIThreadInfo(0, &mut info) }
        // default: GetGUIThreadInfo of the foreground thread fails while no thread is in the foreground, which leaves the focus of
        // the UI thread.
        .ok()
        .map(|()| info.hwndFocus);
    let own = unsafe { GetFocus() };
    [foreground, Some(own)]
        .into_iter()
        .flatten()
        .find(|focus| !focus.is_invalid() && unsafe { GetAncestor(*focus, GA_ROOT) } == window)
}

/// The class name of window.
fn class_name(window: HWND) -> Result<String, String> {
    let mut name = [0u16; 256];
    match unsafe { GetClassNameW(window, &mut name) } {
        0 => Err(format!(
            "window {:#x} class: {}",
            window.0 as Handle,
            ::windows::core::Error::from_thread()
        )),
        length => Ok(String::from_utf16_lossy(&name[..length as usize])),
    }
}

/// The process of the thread that created window, 0 for a window that is gone.
fn process_of(window: HWND) -> u32 {
    let mut process = 0u32;
    // A window that closed meanwhile names no process, which leaves 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// The facts of the main web view of a window: its frame in the client area of the window in points, whether it is hidden and holds the
/// focus, and the alpha of its default background. The web view is the main web view of its window, so main is true.
fn webview_facts(
    view: &super::webview::View,
    scale: f64,
    focus: Option<HWND>,
) -> Result<Value, String> {
    let controller = &view.controller;
    let mut frame = RECT::default();
    unsafe { controller.Bounds(&mut frame) }.map_err(|e| format!("get_Bounds: {e}"))?;
    let mut visible = BOOL::default();
    unsafe { controller.IsVisible(&mut visible) }.map_err(|e| format!("get_IsVisible: {e}"))?;
    let mut color = COREWEBVIEW2_COLOR::default();
    unsafe {
        controller
            .cast::<ICoreWebView2Controller2>()
            .and_then(|controller| controller.DefaultBackgroundColor(&mut color))
    }
    .map_err(|e| format!("get_DefaultBackgroundColor: {e}"))?;
    let core = unsafe { controller.CoreWebView2() }.map_err(|e| format!("web view: {e}"))?;
    let mut browser = 0u32;
    unsafe { core.BrowserProcessId(&mut browser) }
        .map_err(|e| format!("get_BrowserProcessId: {e}"))?;
    let focused = focus.is_some_and(|focus| process_of(focus) == browser);
    Ok(json!({
        "view": controller.as_raw() as Handle as u64,
        "x": f64::from(frame.left) / scale,
        "y": f64::from(frame.top) / scale,
        "width": f64::from(frame.right - frame.left) / scale,
        "height": f64::from(frame.bottom - frame.top) / scale,
        "hidden": !visible.as_bool(),
        "focused": focused,
        "draws": color.A != 0,
        "alpha": f64::from(color.A) / 255.0,
        "main": true,
        "document": false,
    }))
}

/// The top-level windows, from the front to the back.
pub(super) fn top_level_windows() -> Result<Vec<HWND>, String> {
    unsafe extern "system" fn add(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: top_level_windows passes its vector, which lives until EnumWindows returns.
        unsafe { &mut *(found.0 as *mut Vec<HWND>) }.push(window);
        true.into()
    }
    let mut found = Vec::new();
    unsafe { EnumWindows(Some(add), LPARAM(&raw mut found as isize)) }
        .map_err(|e| format!("window enumeration: {e}"))?;
    Ok(found)
}

/// The number of shown top-level windows that window owns, its child OS windows.
fn owned_windows(window: HWND) -> Result<usize, String> {
    Ok(top_level_windows()?
        .into_iter()
        .filter(|each| {
            // default: a window without an owner answers an error, which leaves it out.
            unsafe { GetWindow(*each, GW_OWNER) }.ok() == Some(window)
                && unsafe { IsWindowVisible(*each) }.as_bool()
        })
        .count())
}

/// Whether window stands at the topmost level of windows.
fn topmost(window: HWND) -> bool {
    // A window that is gone answers the style 0, and the order skips such a window.
    (unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0) != 0
}

/// The place of window among the windows on the screen at its level, topmost or not, of every process: index is the number of such
/// windows in front of it, count the number of such windows, and otherInFront whether a window of another process in front of it covers
/// a part of its frame. A window that is not on the screen has no place, and the result is null.
fn window_order(window: HWND) -> Result<Value, String> {
    if !on_screen(window)? {
        return Ok(Value::Null);
    }
    let frame = window_rect(window)?;
    let (level, process) = (topmost(window), process_of(window));
    let (mut index, mut count, mut other_in_front, mut behind) = (0, 0, false, false);
    for each in top_level_windows()? {
        if each == window {
            behind = true;
            count += 1;
            continue;
        }
        if topmost(each) != level {
            continue;
        }
        let shown = match on_screen(each) {
            Ok(shown) => shown,
            // A window that closed during the order is no window on the screen.
            Err(_) if !exists(each) => false,
            Err(failure) => return Err(failure),
        };
        if !shown {
            continue;
        }
        count += 1;
        if behind {
            continue;
        }
        index += 1;
        if process_of(each) == process {
            continue;
        }
        let other = match window_rect(each) {
            Ok(other) => other,
            Err(_) if !exists(each) => continue,
            Err(failure) => return Err(failure),
        };
        let mut common = RECT::default();
        if unsafe { IntersectRect(&mut common, &frame, &other) }.as_bool() {
            other_in_front = true;
        }
    }
    Ok(json!({"index": index, "count": count, "otherInFront": other_in_front}))
}

/// Reads the facts of the window but its order on the UI thread, in the form of sp_window_facts (packages/native/include/window_facts.h):
/// the frame of the window and the pointer in the screen coordinates of Windows (pixels), the client area in points, the scale of the
/// window, its refresh rate, its states, the window that holds the focus inside it and the main web view. Windows attaches no sheet to a
/// window and sets no cursor for a virtual key window and keeps no counter of activation notifications, so sheet and cursor are null
/// and the activation observation is not registered; pageProcess is the renderer process of the main frame of the main web view, 0
/// before one runs it and in a window without a main web view. Call it on the UI thread.
pub fn window_facts_begin(window: Handle) -> Result<WindowFactsRead, String> {
    let facts =
        facts_begin(HWND(window as *mut c_void)).map_err(|e| format!("window state: {e}"))?;
    Ok(WindowFactsRead {
        read: Box::into_raw(Box::new(facts)) as usize,
        order: window as i64,
    })
}

/// The name of desktop, a desktop of the window station of the process (GetUserObjectInformationW with UOI_NAME).
fn desktop_name(desktop: HDESK) -> Result<String, String> {
    let mut name = [0u16; 256];
    unsafe {
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast()),
            std::mem::size_of_val(&name) as u32,
            None,
        )
    }
    .map_err(|e| format!("GetUserObjectInformationW: {e}"))?;
    let end = name
        .iter()
        .position(|&unit| unit == 0)
        // default: a name that fills the buffer has no NUL, and the whole buffer is the name.
        .unwrap_or(name.len());
    Ok(String::from_utf16_lossy(&name[..end]))
}

/// The name of the desktop that holds window: the desktop of its thread, which the system gives the thread with its first window.
fn window_desktop(window: HWND) -> Result<String, String> {
    thread_desktop(unsafe { GetWindowThreadProcessId(window, None) })
}

/// The name of the desktop of thread, which holds the windows of the thread.
pub(super) fn thread_desktop(thread: u32) -> Result<String, String> {
    // The handle of GetThreadDesktop belongs to the thread, so no caller closes it.
    let desktop =
        unsafe { GetThreadDesktop(thread) }.map_err(|e| format!("GetThreadDesktop: {e}"))?;
    desktop_name(desktop)
}

/// The name of the desktop that takes the input of the session: Default while the person works, the desktop of a screen saver while
/// it runs. OpenInputDesktop refuses the user the desktop Winlogon, which holds the lock screen and the secure desktop of a UAC prompt.
pub(super) fn input_desktop() -> Result<String, String> {
    let desktop = unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) }
        .map_err(|e| format!("OpenInputDesktop: {e}"))?;
    let name = desktop_name(desktop);
    let closed = unsafe { CloseDesktop(desktop) }.map_err(|e| format!("CloseDesktop: {e}"));
    let name = name?;
    closed?;
    Ok(name)
}

/// The pointer of the facts of window: its position on the screen, or what refused it.
fn pointer_facts(window: HWND) -> Result<Value, String> {
    let mut pointer = POINT::default();
    match unsafe { GetCursorPos(&mut pointer) } {
        Ok(()) => Ok(json!({"x": pointer.x, "y": pointer.y})),
        Err(failure) => refused_pointer(
            &failure.to_string(),
            &window_desktop(window),
            &input_desktop(),
        ),
    }
}

/// The pointer of the facts after GetCursorPos refused the position with failure, from own, the name of the desktop of the window or
/// the failure of its read, and input, the name of the input desktop or the failure of its read.
pub(super) fn refused_pointer(
    failure: &str,
    own: &Result<String, String>,
    input: &Result<String, String>,
) -> Result<Value, String> {
    match other_input_desktop(own, input) {
        Ok(Some(unknown)) => Ok(json!({"unknown": unknown})),
        Ok(None) => Err(format!("pointer: {failure}")),
        Err(desktop) => Err(format!("pointer: {failure}; {desktop}")),
    }
}

/// The text that names input, the input desktop or the failure of its read, while it is not own, the desktop of a window, or None
/// while own takes the input. A screen saver, the lock screen and a secure desktop take the input on desktops of their own, and while
/// they do Windows gives the threads of own no pointer position and the screen shows no window of own.
pub(super) fn other_input_desktop(
    own: &Result<String, String>,
    input: &Result<String, String>,
) -> Result<Option<String>, String> {
    let own = own
        .as_ref()
        .map_err(|e| format!("the desktop of the window: {e}"))?;
    Ok(match input {
        Ok(name) if name == own => None,
        Ok(name) => Some(format!(
            "the input desktop is \"{name}\", not \"{own}\", the desktop of the window"
        )),
        Err(failure) => Some(format!(
            "the input desktop is one that this user cannot open ({failure}), not \"{own}\", the desktop of the window"
        )),
    })
}

fn facts_begin(window: HWND) -> Result<Value, String> {
    if !exists(window) {
        return Err(format!("the window {:#x} is gone", window.0 as Handle));
    }
    let frame = window_rect(window)?;
    let scale = scale(window)?;
    let (width, height) = content_size(window)?;
    let shown = on_screen(window)?;
    let display = display_index(window)?;
    let rate = refresh_rate(window)?;
    let children = owned_windows(window)?;
    let pointer = pointer_facts(window)?;
    let foreground = unsafe { GetForegroundWindow() };
    let focus = focus_in(window);
    // The responder names no surface: the focus of a document or an image view in a surface host is read with F1798-90-8-3/4.
    let mut responder =
        json!({"class": "", "webview": 0, "surface": 0, "main": false, "reference": false});
    if let Some(focus) = focus {
        responder["class"] = Value::from(class_name(focus)?);
    }
    let mut controls = Vec::new();
    if super::titlebar::has_buttons(window.0 as Handle) {
        let (x, y, width, height) = super::titlebar::controls(window.0 as Handle)?;
        controls.push(json!({"x": x, "y": y, "width": width, "height": height, "hidden": false}));
    }
    let mut webviews = Vec::new();
    let mut main = 0u64;
    if let Ok(view) = super::webview::view_of(window.0 as Handle) {
        let facts = webview_facts(&view, scale, focus)?;
        main = view.controller.as_raw() as Handle as u64;
        if facts["focused"] == true {
            responder["webview"] = Value::from(main);
            responder["main"] = Value::from(true);
        }
        webviews.push(facts);
    }
    let active =
        !foreground.is_invalid() && process_of(foreground) == unsafe { GetCurrentProcessId() };
    Ok(json!({
        "activationObservation": {"registered": false, "count": "0"},
        "responder": responder,
        "main": main,
        "frame": {"x": frame.left, "y": frame.top, "width": frame.right - frame.left, "height": frame.bottom - frame.top},
        "pointer": pointer,
        "content": {"width": width, "height": height},
        "scale": scale,
        "refreshRate": rate,
        "zoomed": unsafe { IsZoomed(window) }.as_bool(),
        "key": foreground == window,
        "virtualKey": false,
        "cursor": null,
        "active": active,
        "occluded": !shown,
        "display": display,
        "children": children,
        "sheet": null,
        "pageProcess": super::webview::page_process(window.0 as Handle),
        "pagelessProcesses": null,
        "controls": controls,
        "appDomWebviews": webviews.len(),
        "webviews": webviews,
        "nativeSurfaces": super::surface::surface_facts(window, scale)?,
        "documentWebviews": 0,
    }))
}

/// Takes the facts that window_facts_begin read out of read, None for a read without facts.
pub(super) fn take_facts(read: &mut WindowFactsRead) -> Option<Value> {
    let facts = std::mem::replace(&mut read.read, 0) as *mut Value;
    // SAFETY: a nonzero read is the box of window_facts_begin, which only this function takes, once.
    (!facts.is_null()).then(|| *unsafe { Box::from_raw(facts) })
}

/// Adds the order of the window among the windows on the screen to the facts that window_facts_begin read. EnumWindows reads the order
/// on the calling thread.
pub fn window_facts_finish(mut read: WindowFactsRead) -> Result<Value, String> {
    let mut facts = take_facts(&mut read)
        .ok_or("window state: there is no read of the window facts to finish")?;
    facts["order"] =
        window_order(HWND(read.order as *mut c_void)).map_err(|e| format!("window state: {e}"))?;
    Ok(facts)
}

/// The occlusion observation of one window: its change, the state that it reported last, and its WinEvent hooks.
struct Occlusion {
    changed: Rc<dyn Fn(bool)>,
    on_screen: bool,
    hooks: Vec<HWINEVENTHOOK>,
}

thread_local! {
    /// The occlusion observations of the windows of the UI thread, by window.
    static OCCLUSIONS: RefCell<HashMap<Handle, Occlusion>> = RefCell::default();
}

/// The events of this process that change whether a window is on the screen, as ranges of WinEvents: the destruction, the show and the
/// hide of a window, the start and the end of its minimize, and its cloak and the end of its cloak.
const OCCLUSION_EVENTS: [(u32, u32); 3] = [
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];

/// Calls changed on the UI thread with whether the window is on the screen (on_screen) each time that state changes. Out-of-context
/// WinEvent hooks of this process, which the message loop of the UI thread delivers, judge the state again at each show, hide,
/// minimize and cloak of the window; the observation ends with the destruction of the window, and a later observation of the window
/// replaces it. Windows reports no cover of a window by other windows, so a cover changes nothing. Call it on the UI thread.
pub fn observe_occlusion(window: Handle, changed: Box<dyn Fn(bool)>) -> Result<(), String> {
    let native = HWND(window as *mut c_void);
    let on_screen = on_screen(native).map_err(|e| format!("window occlusion: {e}"))?;
    let mut hooks = Vec::new();
    for (first, last) in OCCLUSION_EVENTS {
        let hook = unsafe {
            SetWinEventHook(
                first,
                last,
                None,
                Some(occlusion_event),
                GetCurrentProcessId(),
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            let failure = ::windows::core::Error::from_thread();
            unhook(&hooks);
            return Err(format!(
                "window occlusion: SetWinEventHook({first:#x}..{last:#x}): {failure}"
            ));
        }
        hooks.push(hook);
    }
    let replaced = OCCLUSIONS.with(|occlusions| {
        occlusions.borrow_mut().insert(
            window,
            Occlusion {
                changed: Rc::from(changed),
                on_screen,
                hooks,
            },
        )
    });
    if let Some(replaced) = replaced {
        unhook(&replaced.hooks);
    }
    Ok(())
}

/// Removes WinEvent hooks of an occlusion observation.
fn unhook(hooks: &[HWINEVENTHOOK]) {
    for hook in hooks {
        // The unhook of a hook that the observation installed fails only for a hook that is gone, which calls nothing more.
        let _unhooked = unsafe { UnhookWinEvent(*hook) };
    }
}

/// Judges the window of an event of an occlusion observation again and calls its change when its state changed; the destruction of the
/// window ends its observation. The hooks run out of context, so an event of a window can arrive after the window is gone: the end of
/// a window ends its observation as its destruction does, and is no failure. An event of a window without an observation changes
/// nothing.
pub(super) fn occlusion_changed(event: u32, window: HWND) {
    let key = window.0 as Handle;
    if !OCCLUSIONS.with(|occlusions| occlusions.borrow().contains_key(&key)) {
        return;
    }
    if event == EVENT_OBJECT_DESTROY || !exists(window) {
        if let Some(ended) = OCCLUSIONS.with(|occlusions| occlusions.borrow_mut().remove(&key)) {
            unhook(&ended.hooks);
        }
        return;
    }
    let shown = match on_screen(window) {
        Ok(shown) => shown,
        Err(failure) => return super::application_log::log_error("window occlusion", failure),
    };
    let changed = OCCLUSIONS.with(|occlusions| {
        let mut occlusions = occlusions.borrow_mut();
        let observed = occlusions.get_mut(&key)?;
        (observed.on_screen != shown).then(|| {
            observed.on_screen = shown;
            observed.changed.clone()
        })
    });
    // The change runs after the registry is released, because it may observe the window again.
    if let Some(changed) = changed {
        changed(shown);
    }
}

unsafe extern "system" fn occlusion_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // An event of a part of a window, such as its caret or its scroll bar, changes nothing of the window.
    if object == OBJID_WINDOW.0 && child == CHILDID_SELF as i32 && !window.is_invalid() {
        occlusion_changed(event, window);
    }
}

// The hit test.

/// Whether the main web view of a window holds a point on the screen whose hit has chain, the hit window and its parent windows: its
/// controller is visible, the point lies in its bounds in its parent window, the chain holds that parent window, and no window of the
/// chain below it is a window of the host, whose classes start with `soksak-`, such as the native view, a surface host, a document
/// region or the window buttons. WebView2 names no window of its content, so the bounds and the parent window are what the host reads
/// (docs/spec/native-surfaces.md#document-regions-on-windows).
fn main_web_view_holds(
    controller: &::webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    point: POINT,
    chain: &[HWND],
) -> bool {
    let mut parent = HWND::default();
    let mut visible = BOOL::default();
    let mut bounds = RECT::default();
    // default: a controller that answers none of these (a closed one) holds no point.
    if unsafe { controller.ParentWindow(&mut parent) }.is_err()
        || unsafe { controller.IsVisible(&mut visible) }.is_err()
        || unsafe { controller.Bounds(&mut bounds) }.is_err()
    {
        return false;
    }
    let mut local = point;
    if !unsafe { ::windows::Win32::Graphics::Gdi::ScreenToClient(parent, &mut local) }.as_bool() {
        return false;
    }
    let inside = local.x >= bounds.left
        && local.x < bounds.right
        && local.y >= bounds.top
        && local.y < bounds.bottom;
    let Some(at) = chain.iter().position(|window| *window == parent) else {
        return false;
    };
    visible.as_bool()
        && inside
        && chain[..at].iter().all(|window| {
            // default: a window whose class cannot be read is no window of the host.
            !class_name(*window).is_ok_and(|class| class.starts_with("soksak-"))
        })
}

/// The hit of the point (x, y) in points of the client area of window: the deepest shown child window that holds the point, each
/// child window counted only inside its window region, or window itself where no child window holds it. The native view of window
/// passes the point through where none of its child windows holds it, as it answers a hit test with HTTRANSPARENT. The identifier
/// is the window text of the hit window and its frame is in points of the client area of window. The chain is the hit window and its
/// parent windows up to window, so a document region under the point is in it. The point is on the workbench
/// of a window without a main web view when it hits the window itself, where the framework draws, and of a window with a main web
/// view when that web view holds it (main_web_view_holds). Call it on the UI thread.
pub fn hit(window: Handle, x: f64, y: f64) -> Result<crate::platform::Hit, String> {
    use ::windows::Win32::Graphics::Gdi::ClientToScreen;
    let top = HWND(window as *mut c_void);
    if !unsafe { IsWindow(Some(top)) }.as_bool() {
        return Err(format!("window hit testing: {window:#x} names no window"));
    }
    if !x.is_finite() || !y.is_finite() {
        return Err(format!(
            "window hit testing: the point ({x}, {y}) is not finite"
        ));
    }
    let scale = f64::from(unsafe { GetDpiForWindow(top) }) / 96.0;
    if scale <= 0.0 {
        return Err(format!(
            "window hit testing: the window {window:#x} has no DPI"
        ));
    }
    let mut origin = POINT::default();
    if !unsafe { ClientToScreen(top, &mut origin) }.as_bool() {
        return Err(format!(
            "window hit testing: the client area of {window:#x} has no place on the screen"
        ));
    }
    let point = POINT {
        x: origin.x + (x * scale).floor() as i32,
        y: origin.y + (y * scale).floor() as i32,
    };
    // default: a point that no child window holds hits the window itself, the drawing of the framework.
    let leaf = deepest_window_at(top, point).unwrap_or(top);
    let (left, upper, width, height) = if leaf == top {
        let mut client = RECT::default();
        unsafe { GetClientRect(top, &mut client) }
            .map_err(|e| format!("window hit testing: client area of {window:#x}: {e}"))?;
        (0, 0, client.right - client.left, client.bottom - client.top)
    } else {
        let mut frame = RECT::default();
        unsafe { GetWindowRect(leaf, &mut frame) }
            .map_err(|e| format!("window hit testing: frame of {:#x}: {e}", leaf.0 as Handle))?;
        (
            frame.left - origin.x,
            frame.top - origin.y,
            frame.right - frame.left,
            frame.bottom - frame.top,
        )
    };
    // The chain is the leaf and its parent windows up to the window, so a point in a document window, or in a window of the browser
    // process of WebView2 inside it, names its region (docs/spec/native-surfaces.md#document-regions-on-windows).
    let mut windows = vec![leaf];
    let mut current = leaf;
    while current != top {
        match unsafe { ::windows::Win32::UI::WindowsAndMessaging::GetParent(current) } {
            Ok(parent) if !parent.is_invalid() => {
                windows.push(parent);
                current = parent;
            }
            // default: a window without a parent ends the chain; the leaf of a hit is a descendant of the window.
            _ => break,
        }
    }
    let workbench = match super::webview::view_of(window) {
        Ok(view) => main_web_view_holds(&view.controller, point, &windows),
        Err(_) => leaf == top,
    };
    let chain = windows.iter().map(|window| window.0 as Handle).collect();
    Ok(crate::platform::Hit {
        chain,
        workbench,
        identifier: window_text(leaf),
        view_class: Some(class_name(leaf).map_err(|e| format!("window hit testing: {e}"))?),
        view_frame: Some((
            f64::from(left) / scale,
            f64::from(upper) / scale,
            f64::from(width) / scale,
            f64::from(height) / scale,
        )),
    })
}

/// The deepest shown child window of parent that holds point, in screen coordinates, trying the child windows from the top of their
/// order; None when no child window holds it. A native view holds the point only through one of its child windows.
fn deepest_window_at(parent: HWND, point: POINT) -> Option<HWND> {
    use ::windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT};
    let mut child = unsafe { GetWindow(parent, GW_CHILD) }.ok();
    while let Some(current) = child {
        if window_holds(current, point) {
            if let Some(found) = deepest_window_at(current, point) {
                return Some(found);
            }
            let root = unsafe { GetAncestor(current, GA_ROOT) };
            if super::webview::known_native_view(root) != Some(current) {
                return Some(current);
            }
        }
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    None
}

/// Whether window shows and holds point, in screen coordinates, inside its window rectangle and inside its window region when it has
/// one. A child window of a hidden window keeps WS_VISIBLE, so the style decides, as for the region of a native view.
fn window_holds(window: HWND, point: POINT) -> bool {
    use ::windows::Win32::Graphics::Gdi::{
        CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion, RGN_ERROR,
    };
    use ::windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, WS_VISIBLE};
    if (unsafe { GetWindowLongPtrW(window, GWL_STYLE) }) as u32 & WS_VISIBLE.0 == 0 {
        return false;
    }
    let mut frame = RECT::default();
    if unsafe { GetWindowRect(window, &mut frame) }.is_err()
        || point.x < frame.left
        || point.y < frame.top
        || point.x >= frame.right
        || point.y >= frame.bottom
    {
        return false;
    }
    let region = unsafe { CreateRectRgn(0, 0, 0, 0) };
    if region.is_invalid() {
        // default: a region that cannot be made leaves the window rectangle, which holds the point.
        return true;
    }
    // GetWindowRgn answers ERROR for a window without a window region, whose whole rectangle shows; a region is in the coordinates
    // of the window rectangle.
    let holds = unsafe { GetWindowRgn(window, region) } == RGN_ERROR
        || unsafe { PtInRegion(region, point.x - frame.left, point.y - frame.top) }.as_bool();
    // DeleteObject of the region that this function made frees it, and its result names only whether it was one.
    let _deleted = unsafe { DeleteObject(region.into()) };
    holds
}

/// The window text of window, empty for a window without one.
fn window_text(window: HWND) -> String {
    use ::windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut text = [0u16; 256];
    // default: GetWindowTextW answers 0 for a window without text, which is the empty identifier.
    let length = unsafe { GetWindowTextW(window, &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..length])
}

#[cfg(test)]
#[path = "window_test.rs"]
pub(super) mod tests;
