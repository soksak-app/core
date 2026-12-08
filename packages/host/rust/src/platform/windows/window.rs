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

#[cfg(feature = "diagnostics")]
use ::windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC};
#[cfg(feature = "diagnostics")]
use ::windows::Win32::UI::ColorSystem::GetICMProfileW;
#[cfg(feature = "diagnostics")]
use ::windows::core::{PWSTR, w};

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

/// The monitors in the order of EnumDisplayMonitors, the order of the display index of the facts of a window.
fn display_monitors() -> Result<Vec<HMONITOR>, String> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        // SAFETY: display_monitors passes its vector, which lives until EnumDisplayMonitors returns.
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
    Ok(monitors)
}

/// The monitors in the order of the display index of the facts of a window, each as {x, y, width, height, scale, visible}: its
/// rectangle and its work area in the physical pixels of the virtual screen, the coordinates of the frame of a window, and its effective
/// DPI over 96 (docs/spec/hosts.md#windows-state). Call it on the main thread.
pub fn screens() -> Result<Value, String> {
    let area = |r: RECT| json!({"x": r.left, "y": r.top, "width": r.right - r.left, "height": r.bottom - r.top});
    let mut screens = Vec::new();
    for monitor in display_monitors()? {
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
        let (mut dpi_x, mut dpi_y) = (0, 0);
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
            .map_err(|e| format!("the DPI of the monitor {:?}: {e}", monitor.0))?;
        let mut screen = area(info.rcMonitor);
        screen["scale"] = json!(f64::from(dpi_x) / 96.0);
        screen["visible"] = area(info.rcWork);
        screens.push(screen);
    }
    Ok(Value::Array(screens))
}

/// The refresh rate of the facts of window: the rate of the current mode of the monitor that holds the most of it, or None on no
/// monitor (refresh_rate). Call it on the main thread.
pub fn window_refresh_rate(window: Handle) -> Result<Option<u64>, String> {
    refresh_rate(HWND(window as *mut c_void)).map(|rate| rate.map(u64::from))
}

/// The index of the monitor that holds the most of window among the monitors in the order of EnumDisplayMonitors, or None when no
/// monitor holds it.
fn display_index(window: HWND) -> Result<Option<usize>, String> {
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Ok(None);
    }
    let monitors = display_monitors()?;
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

/// The refresh rate (Hz) of the current mode of the monitor that holds the most of window, or None when the window is on no monitor or
/// the mode names the default rate of the hardware, which the values 0 and 1 mean.
fn refresh_rate(window: HWND) -> Result<Option<u32>, String> {
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Ok(None);
    }
    monitor_refresh_rate(monitor)
}

/// The refresh rate (Hz) of the current mode of monitor, or None when the mode names the default rate of the hardware, which the
/// values 0 and 1 mean.
pub(super) fn monitor_refresh_rate(monitor: HMONITOR) -> Result<Option<u32>, String> {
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
    // A Windows window holds no native surface host, so no surface holds its focus.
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
        "nativeSurfaces": [],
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

/// The ICC profile of the monitor that holds the most of window, which names the colour space of the pixels that the desktop window
/// manager sends to it: GetICMProfileW of a device context of that monitor names the file of the profile.
#[cfg(feature = "diagnostics")]
pub(super) fn display_profile(window: Handle) -> Result<Vec<u8>, String> {
    let monitor =
        unsafe { MonitorFromWindow(HWND(window as *mut c_void), MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.as_bool() {
        return Err(format!(
            "the colour profile of the display of window {window}: GetMonitorInfoW: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let device = String::from_utf16_lossy(
        &info.szDevice[..info
            .szDevice
            .iter()
            .position(|&unit| unit == 0)
            // default: a device name of 32 characters has no terminating 0 and ends at the end of the field.
            .unwrap_or(info.szDevice.len())],
    );
    let context = unsafe {
        CreateDCW(
            w!("DISPLAY"),
            PCWSTR(info.szDevice.as_ptr()),
            PCWSTR::null(),
            None,
        )
    };
    if context.is_invalid() {
        return Err(format!(
            "the colour profile of the display {device}: CreateDCW: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let profile = profile_of(context, &device);
    if !unsafe { DeleteDC(context) }.as_bool() {
        let deleted = format!("the device context of the display {device} was not deleted");
        return Err(match profile {
            Ok(_) => deleted,
            Err(failure) => format!("{failure}; {deleted}"),
        });
    }
    profile
}

/// The ICC profile that GetICMProfileW names for the device context of the display device.
#[cfg(feature = "diagnostics")]
fn profile_of(context: HDC, device: &str) -> Result<Vec<u8>, String> {
    let mut size = 260u32;
    loop {
        let mut name = vec![0u16; size as usize];
        let got = unsafe { GetICMProfileW(context, &mut size, Some(PWSTR(name.as_mut_ptr()))) };
        if !got.as_bool() && size as usize > name.len() {
            continue;
        }
        if !got.as_bool() {
            return Err(format!(
                "the colour profile of the display {device}: GetICMProfileW: {}",
                ::windows::core::Error::from_thread()
            ));
        }
        let end = name
            .iter()
            .position(|&unit| unit == 0)
            // default: a name that fills the buffer has no terminating 0 and ends at the end of the buffer.
            .unwrap_or(name.len());
        let path = String::from_utf16(&name[..end])
            .map_err(|e| format!("the colour profile of the display {device}: {e}"))?;
        return std::fs::read(&path)
            .map_err(|e| format!("the colour profile of the display {device}: {path}: {e}"));
    }
}

/// The color space of window as {name, iccSHA256}: the description of the ICC profile of the monitor that holds the most of it, or the
/// monitor nearest to it (display_profile), and the lowercase SHA-256 of the profile (docs/spec/hosts.md#windows-state). A destroyed
/// window is an error. Call it on the UI thread.
#[cfg(feature = "diagnostics")]
pub fn window_color_space(window: Handle) -> Result<Value, String> {
    use sha2::{Digest, Sha256};
    if !unsafe { IsWindow(Some(HWND(window as *mut c_void))) }.as_bool() {
        return Err(format!(
            "window color space: the window {window:#x} is gone"
        ));
    }
    let profile = display_profile(window).map_err(|e| format!("window color space: {e}"))?;
    let name = profile_description(&profile).map_err(|e| format!("window color space: {e}"))?;
    let digest: String = Sha256::digest(&profile)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(json!({"name": name, "iccSHA256": digest}))
}

/// Reads the big-endian 32-bit number at offset of bytes, which the caller has checked to hold it.
#[cfg(feature = "diagnostics")]
fn big_u32(bytes: &[u8], offset: usize) -> usize {
    u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]) as usize
}

/// The description of an ICC profile: the text of its desc tag, of the type desc of ICC version 2, or of the English record, or else
/// the first record, of the type mluc of ICC version 4.
#[cfg(feature = "diagnostics")]
pub(super) fn profile_description(profile: &[u8]) -> Result<String, String> {
    if profile.len() < 132 {
        return Err("the ICC profile has no tag table".to_string());
    }
    for index in 0..big_u32(profile, 128) {
        let entry = 132 + 12 * index;
        if entry + 12 > profile.len() {
            return Err("the tag table of the ICC profile ends before its last tag".to_string());
        }
        if &profile[entry..entry + 4] != b"desc" {
            continue;
        }
        let (start, size) = (big_u32(profile, entry + 4), big_u32(profile, entry + 8));
        if size < 12 || start + size > profile.len() {
            return Err("the desc tag of the ICC profile lies outside the profile".to_string());
        }
        return tag_text(&profile[start..start + size]);
    }
    Err("the ICC profile has no desc tag".to_string())
}

/// The text of the desc tag tag of an ICC profile, of the type desc or mluc.
#[cfg(feature = "diagnostics")]
fn tag_text(tag: &[u8]) -> Result<String, String> {
    let text = match &tag[..4] {
        b"desc" => {
            let length = big_u32(tag, 8);
            if 12 + length > tag.len() {
                return Err(
                    "the text of the desc tag of the ICC profile lies outside the tag".to_string(),
                );
            }
            String::from_utf8_lossy(&tag[12..12 + length]).into_owned()
        }
        b"mluc" => {
            if tag.len() < 16 {
                return Err("the mluc tag of the ICC profile has no records".to_string());
            }
            let (records, record_size) = (big_u32(tag, 8), big_u32(tag, 12));
            if records == 0 || record_size < 12 || 16 + records * record_size > tag.len() {
                return Err(
                    "the records of the mluc tag of the ICC profile lie outside the tag"
                        .to_string(),
                );
            }
            let chosen = (0..records)
                .find(|index| &tag[16 + index * record_size..][..2] == b"en")
                // default: a profile without an English record is named by its first record.
                .unwrap_or(0);
            let record = 16 + chosen * record_size;
            let (length, offset) = (big_u32(tag, record + 4), big_u32(tag, record + 8));
            if length % 2 != 0 || offset + length > tag.len() {
                return Err(
                    "the text of the mluc tag of the ICC profile lies outside the tag".to_string(),
                );
            }
            let units: Vec<u16> = tag[offset..offset + length]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            String::from_utf16(&units)
                .map_err(|e| format!("the mluc tag of the ICC profile: {e}"))?
        }
        kind => {
            return Err(format!(
                "the desc tag of the ICC profile has the type {:?}, not desc or mluc",
                String::from_utf8_lossy(kind)
            ));
        }
    };
    let text = text.trim_end_matches('\0');
    if text.is_empty() {
        return Err("the desc tag of the ICC profile has no text".to_string());
    }
    Ok(text.to_string())
}

#[cfg(test)]
#[path = "window_test.rs"]
pub(super) mod tests;
