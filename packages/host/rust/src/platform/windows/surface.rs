//! The surface hosts of a window on Windows (docs/spec/native-surfaces.md#surface-hosts-on-windows). A surface host is a hidden child
//! window of the class `soksak-surface-host` in the top-level window of a window with a registered main web view, or in the native view
//! of a window without one (webview.rs), whose window region this module keeps as well. Its native content is
//! made of its child windows, which Windows moves, hides, clips and destroys with it. Its window region is the union of its shown child
//! windows without its visible DOM overlays, so the page of the main web view shows and takes the pointer wherever the host shows no content. The host watches each
//! child window of its thread through a subclass procedure and sets the region again when the child is placed, shown, hidden or
//! destroyed. The Rust host has no clip, which only the mygo host of the Go host library uses. Call every function on the UI thread,
//! which owns the windows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::OnceLock;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use ::windows::Win32::Graphics::Gdi::{
    ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, GetWindowRgn, HRGN, MapWindowPoints,
    OffsetRgn, RGN_AND, RGN_DIFF, RGN_ERROR, RGN_OR, ScreenToClient, SetWindowRgn,
};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Threading::GetCurrentThreadId;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GW_CHILD, GW_HWNDNEXT, GWL_STYLE, GetWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindow, RegisterClassExW,
    SW_HIDE, SW_SHOWNA, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOWPOS, WM_CREATE, WM_DESTROY,
    WM_NCDESTROY, WM_PARENTNOTIFY, WM_SHOWWINDOW, WM_WINDOWPOSCHANGED, WNDCLASSEXW, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
};
use ::windows::core::{PCWSTR, w};

use super::ui_thread::error;
use crate::platform::{DOMOverlay, Handle, WindowOverlay};

/// The class of the surface hosts.
const CLASS: PCWSTR = w!("soksak-surface-host");
/// The identifier of the subclass procedure that watches a child window of a surface host.
const CONTENT_SUBCLASS: usize = 0x736f_6b63;
/// The identifier of the subclass procedure that drops the window overlays of a window at its destruction.
const OVERLAYS_SUBCLASS: usize = 0x736f_6b6f;
/// The identifier of the subclass procedure that watches a child window of a native view.
const VIEW_CHILD_SUBCLASS: usize = 0x736f_6b76;

/// The state of a child window that the message which sets the region gives, because the window may not show it yet.
#[derive(Clone, Copy, PartialEq)]
enum Content {
    Unchanged,
    Shown,
    Hidden,
    Gone,
}

/// The state of one surface host.
struct SurfaceHost {
    /// The top-level window of the host, whose workbench takes the keyboard of the host and whose window overlays its region leaves out.
    top: HWND,
    /// The window that holds the hosts of its window: that top-level window when it has a registered main web view, or its native view.
    parent: HWND,
    /// Whether the frame of the host is in the page of the main web view of top; otherwise it is in the client area of the native view.
    in_main_page: bool,
    /// The layer of the seat of its surface, 0 before the host gives one, and the turn in which the host took it: the hosts of a parent
    /// stand in the order of their layers and the hosts of one layer in the order of their turns.
    layer: u8,
    turn: u64,
    /// The shadow host of a host of layer 20, and the size in pixels of the shadow that it draws (surface_shadow.rs).
    shadow: Option<HWND>,
    shadow_size: (i32, i32),
    /// The placed frame in device-independent pixels.
    frame: [f64; 4],
    /// The DOM overlays of the page of the surface, as insets of the frame in device-independent pixels; the region leaves out each
    /// visible one.
    overlays: Vec<DOMOverlay>,
}

thread_local! {
    /// The surface hosts that exist, by their window.
    static HOSTS: RefCell<HashMap<Handle, SurfaceHost>> = RefCell::default();
    /// The window overlays of each window that has them, by that window, in device-independent pixels of the page of its main web view.
    static WINDOW_OVERLAYS: RefCell<HashMap<Handle, Vec<WindowOverlay>>> = RefCell::default();
}

fn hwnd(window: Handle) -> HWND {
    HWND(window as *mut _)
}

/// The window of the surface host surface, or an error that names what for a handle that names no surface host, such as a host that was
/// destroyed.
fn host_of(surface: Handle, what: &str) -> Result<HWND, String> {
    if HOSTS.with(|hosts| hosts.borrow().contains_key(&surface)) {
        return Ok(hwnd(surface));
    }
    Err(format!("{what}: {surface:#x} is no surface host"))
}

/// The window of the surface host surface, which holds its document regions, or an error that names what.
pub(super) fn host_window(surface: Handle, what: &str) -> Result<HWND, String> {
    host_of(surface, what)
}

/// The top-level window of surface, whose workbench takes the keyboard of the surface.
pub(super) fn window_of_surface(surface: Handle, what: &str) -> Result<Handle, String> {
    host_of(surface, what)?;
    Ok(HOSTS.with(|hosts| hosts.borrow()[&surface].top.0 as Handle))
}

/// Registers the class of the surface hosts once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("surface host module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(host_procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "surface host class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of a surface host: it watches each child window of its thread from its creation, sets the region again when a
/// child window is created or destroyed and when the host shows, and forgets the host at its destruction. A show of a child window while
/// the host is hidden only sets the style of the child, without WM_WINDOWPOSCHANGED, so the show of the host reads the shown child
/// windows again.
unsafe extern "system" fn host_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PARENTNOTIFY => {
            let child = HWND(lparam.0 as *mut _);
            match (wparam.0 & 0xffff) as u32 {
                WM_CREATE => {
                    watch_content(window, child);
                    set_region_reported(window, child, Content::Unchanged);
                }
                WM_DESTROY => set_region_reported(window, child, Content::Gone),
                _ => {}
            }
        }
        WM_SHOWWINDOW if wparam.0 != 0 => {
            set_region_reported(window, HWND::default(), Content::Unchanged);
        }
        WM_NCDESTROY => {
            let host = HOSTS.with(|hosts| hosts.borrow_mut().remove(&(window.0 as Handle)));
            // The shadow host is a sibling of the host, so the destruction of the host does not destroy it.
            if let Some(shadow) = host.and_then(|host| host.shadow) {
                // DestroyWindow of a shadow host that the destruction of its parent destroyed already fails, and it needs nothing more.
                let _destroyed = unsafe { DestroyWindow(shadow) };
            }
            image_region::close_all(window);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Subclasses child, a new child window of host, when it belongs to the thread of the host, so its placement, show and hide set the
/// region of host again. A child window of another thread cannot be subclassed; its creation and destruction still set the region.
fn watch_content(host: HWND, child: HWND) {
    if unsafe { GetWindowThreadProcessId(child, None) } != unsafe { GetCurrentThreadId() } {
        return;
    }
    if !unsafe {
        SetWindowSubclass(
            child,
            Some(content_procedure),
            CONTENT_SUBCLASS,
            host.0 as usize,
        )
    }
    .as_bool()
    {
        report(format!(
            "the child window {:#x} of the host {:#x} was not subclassed, so its placement keeps the region",
            child.0 as Handle, host.0 as Handle
        ));
    }
}

/// The subclass procedure of a child window of a surface host, whose reference data is the host.
unsafe extern "system" fn content_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    host: usize,
) -> LRESULT {
    match message {
        // ShowWindow sends WM_SHOWWINDOW with lParam 0 before it changes the style, also while the host is hidden, when no
        // WM_WINDOWPOSCHANGED follows; a show or hide of the parent of the child sends another lParam and changes no style.
        WM_SHOWWINDOW if lparam.0 == 0 => {
            let state = if wparam.0 != 0 {
                Content::Shown
            } else {
                Content::Hidden
            };
            set_region_reported(hwnd(host), window, state);
        }
        WM_WINDOWPOSCHANGED => {
            // SAFETY: the system passes a WINDOWPOS with WM_WINDOWPOSCHANGED, valid while the message is handled.
            let flags = unsafe { (*(lparam.0 as *const WINDOWPOS)).flags };
            let host = hwnd(host);
            if flags.contains(SWP_SHOWWINDOW) {
                set_region_reported(host, window, Content::Shown);
            } else if flags.contains(SWP_HIDEWINDOW) {
                set_region_reported(host, window, Content::Hidden);
            } else if !flags.contains(SWP_NOMOVE | SWP_NOSIZE) {
                set_region_reported(host, window, Content::Unchanged);
            }
        }
        WM_NCDESTROY => {
            // The removal of a subclass that the system already removed fails, and the window leaves either way.
            let _removed =
                unsafe { RemoveWindowSubclass(window, Some(content_procedure), CONTENT_SUBCLASS) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Writes the failure of a surface operation that the system calls to standard error.
fn report(failure: String) {
    eprintln!("surface host: {failure}");
}

/// Sets the region of the surface host window, when it is one, and writes a failure to standard error.
fn set_region_reported(window: HWND, changed: HWND, state: Content) {
    if HOSTS.with(|hosts| hosts.borrow().contains_key(&(window.0 as Handle)))
        && let Err(failure) = set_region(window, changed, state)
    {
        report(failure);
    }
}

/// The surface hosts of the top-level window window for its facts, from the bottom to the top of the child windows of their parent:
/// `{view, x, y, width, height, hidden}`, with the window of the host as view and its window rectangle in device-independent pixels of
/// the client area of window, which scale gives.
pub(super) fn surface_facts(window: HWND, scale: f64) -> Result<Vec<serde_json::Value>, String> {
    let of_window = |host: HWND| {
        HOSTS.with(|hosts| {
            hosts
                .borrow()
                .get(&(host.0 as Handle))
                .is_some_and(|known| known.top == window)
        })
    };
    // Every host of a window has the same parent: its top-level window or its native view.
    let Some(parent) = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .values()
            .find(|known| known.top == window)
            .map(|known| known.parent)
    }) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    // GW_CHILD gives the top child window and GW_HWNDNEXT the one below it.
    let mut child = unsafe { GetWindow(parent, GW_CHILD) }.ok();
    while let Some(current) = child {
        if of_window(current) {
            found.push(current);
        }
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    found.reverse();
    found
        .into_iter()
        .map(|host| {
            let frame = window_rect(host)?;
            let mut corners = [
                POINT {
                    x: frame.left,
                    y: frame.top,
                },
                POINT {
                    x: frame.right,
                    y: frame.bottom,
                },
            ];
            // MapWindowPoints answers the offset of the mapping, not a failure.
            let _offset = unsafe { MapWindowPoints(None, Some(window), &mut corners) };
            let shown = unsafe { GetWindowLongPtrW(host, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
            Ok(serde_json::json!({
                "view": host.0 as Handle as u64,
                "x": f64::from(corners[0].x) / scale,
                "y": f64::from(corners[0].y) / scale,
                "width": f64::from(corners[1].x - corners[0].x) / scale,
                "height": f64::from(corners[1].y - corners[0].y) / scale,
                "hidden": !shown,
            }))
        })
        .collect()
}

/// The frame of window in screen coordinates.
fn window_rect(window: HWND) -> Result<RECT, String> {
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }
        .map_err(|e| error(&format!("window {:#x} frame", window.0 as Handle), e))?;
    Ok(frame)
}

/// A region that deletes itself unless it was given to the system.
struct Region(HRGN);

impl Region {
    fn new(left: i32, top: i32, right: i32, bottom: i32) -> Result<Self, String> {
        let region = unsafe { CreateRectRgn(left, top, right, bottom) };
        if region.is_invalid() {
            return Err(error("region", ::windows::core::Error::from_thread()));
        }
        Ok(Self(region))
    }

    /// Gives the region to the system, which owns it after SetWindowRgn succeeded.
    fn give(self, window: HWND) -> Result<(), String> {
        if unsafe { SetWindowRgn(window, Some(self.0), true) } == 0 {
            return Err(error(
                &format!("region of the host {:#x}", window.0 as Handle),
                ::windows::core::Error::from_thread(),
            ));
        }
        std::mem::forget(self);
        Ok(())
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        // DeleteObject of a region that this module made frees it, and its result names only whether it was one.
        let _deleted = unsafe { DeleteObject(self.0.into()) };
    }
}

/// Sets the window region of the surface host window: the union of its shown child windows without its visible DOM overlays. changed is a child window whose state the
/// message that calls this function gives, because the window may not show it yet.
fn set_region(window: HWND, changed: HWND, state: Content) -> Result<(), String> {
    let origin = window_rect(window)?;
    let region = Region::new(0, 0, 0, 0)?;
    // default: GetWindow fails for a window without a child and at the end of the list, which ends the walk.
    let mut child = unsafe { GetWindow(window, GW_CHILD) }.ok();
    while let Some(current) = child {
        let mut shown = unsafe { GetWindowLongPtrW(current, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
        if current == changed {
            match state {
                Content::Shown => shown = true,
                Content::Hidden | Content::Gone => shown = false,
                Content::Unchanged => {}
            }
        }
        if shown {
            let frame = window_rect(current)?;
            let part = Region::new(
                frame.left - origin.left,
                frame.top - origin.top,
                frame.right - origin.left,
                frame.bottom - origin.top,
            )?;
            // CombineRgn answers the kind of the region, ERROR only for an invalid region, which the regions above are not.
            let _kind = unsafe { CombineRgn(Some(region.0), Some(region.0), Some(part.0), RGN_OR) };
        }
        // default: GetWindow fails after the last child window, which ends the walk.
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    let size = (origin.right - origin.left, origin.bottom - origin.top);
    cut(window, &region, size)?;
    surface_shadow::round(window, &region, size)?;
    region.give(window)?;
    let carried = carry_beside(window);
    // The region of a native view holds the shown part of each host in it, so it follows the region of the host.
    let view = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .get(&(window.0 as Handle))
            .filter(|host| !host.in_main_page)
            .map(|host| host.parent)
    });
    match (carried, view.map(set_view_region)) {
        (Ok(()), None | Some(Ok(()))) => Ok(()),
        (Err(failure), None | Some(Ok(()))) | (Ok(()), Some(Err(failure))) => Err(failure),
        (Err(carried), Some(Err(view))) => Err(format!("{carried}; {view}")),
    }
}

/// Sets the window region of the native view view: the union of the shown parts of its child windows, each child rectangle cut to the
/// window region of that child, so the view draws and takes the pointer only where a child window of it shows
/// (docs/spec/hosts.md#windows-state).
pub(super) fn set_view_region(view: HWND) -> Result<(), String> {
    set_view_region_with(view, HWND::default(), Content::Unchanged)
}

/// Sets the window region of the native view view, as set_view_region does, with changed in the state that the message which sets the
/// region gives, because the view may not show it yet.
fn set_view_region_with(view: HWND, changed: HWND, state: Content) -> Result<(), String> {
    let origin = window_rect(view)?;
    let region = Region::new(0, 0, 0, 0)?;
    // default: GetWindow fails for a window without a child and at the end of the list, which ends the walk.
    let mut child = unsafe { GetWindow(view, GW_CHILD) }.ok();
    while let Some(current) = child {
        let mut shown = unsafe { GetWindowLongPtrW(current, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
        if current == changed {
            match state {
                Content::Shown => shown = true,
                Content::Hidden | Content::Gone => shown = false,
                Content::Unchanged => {}
            }
        }
        if shown {
            let frame = window_rect(current)?;
            let (x, y) = (frame.left - origin.left, frame.top - origin.top);
            let part = Region::new(x, y, frame.right - origin.left, frame.bottom - origin.top)?;
            let own = Region::new(0, 0, 0, 0)?;
            // GetWindowRgn answers ERROR for a window without a window region, whose whole rectangle shows.
            if unsafe { GetWindowRgn(current, own.0) } != RGN_ERROR {
                // OffsetRgn and CombineRgn answer the kind of the region, ERROR only for an invalid region, which these are not.
                let _kind = unsafe { OffsetRgn(own.0, x, y) };
                let _kind = unsafe { CombineRgn(Some(part.0), Some(part.0), Some(own.0), RGN_AND) };
            }
            let _kind = unsafe { CombineRgn(Some(region.0), Some(region.0), Some(part.0), RGN_OR) };
        }
        // default: GetWindow fails after the last child window, which ends the walk.
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    region.give(view)
}

/// Sets the region of the native view view and writes a failure to standard error, for the messages that the system sends.
fn set_view_region_reported(view: HWND, changed: HWND, state: Content) {
    if let Err(failure) = set_view_region_with(view, changed, state) {
        eprintln!("native view: {failure}");
    }
}

/// Watches child, a new child window of the native view view, when it belongs to the thread of the view, so its placement, show, hide
/// and region set the region of view again, and sets that region. A child window of another thread cannot be subclassed; its creation
/// and destruction still set the region.
pub(super) fn view_child_created(view: HWND, child: HWND) {
    if unsafe { GetWindowThreadProcessId(child, None) } == unsafe { GetCurrentThreadId() }
        && !unsafe {
            SetWindowSubclass(
                child,
                Some(view_child_procedure),
                VIEW_CHILD_SUBCLASS,
                view.0 as usize,
            )
        }
        .as_bool()
    {
        eprintln!(
            "native view: the child window {:#x} of the view {:#x} was not subclassed, so its placement keeps the region",
            child.0 as Handle, view.0 as Handle
        );
    }
    set_view_region_reported(view, child, Content::Unchanged);
}

/// Sets the region of the native view view without child, a child window that the system destroys.
pub(super) fn view_child_destroyed(view: HWND, child: HWND) {
    set_view_region_reported(view, child, Content::Gone);
}

/// The subclass procedure of a child window of a native view, whose reference data is the view. Every placement, show, hide and region
/// change of the child sends WM_WINDOWPOSCHANGED, and a ShowWindow while the view is hidden sends only WM_SHOWWINDOW.
unsafe extern "system" fn view_child_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    view: usize,
) -> LRESULT {
    match message {
        WM_SHOWWINDOW if lparam.0 == 0 => {
            let state = if wparam.0 != 0 {
                Content::Shown
            } else {
                Content::Hidden
            };
            set_view_region_reported(hwnd(view), window, state);
        }
        WM_WINDOWPOSCHANGED => {
            // SAFETY: the system passes a WINDOWPOS with WM_WINDOWPOSCHANGED, valid while the message is handled.
            let flags = unsafe { (*(lparam.0 as *const WINDOWPOS)).flags };
            let state = if flags.contains(SWP_SHOWWINDOW) {
                Content::Shown
            } else if flags.contains(SWP_HIDEWINDOW) {
                Content::Hidden
            } else {
                Content::Unchanged
            };
            set_view_region_reported(hwnd(view), window, state);
        }
        WM_NCDESTROY => {
            // The removal of a subclass that the system already removed fails, and the window leaves either way.
            let _removed = unsafe {
                RemoveWindowSubclass(window, Some(view_child_procedure), VIEW_CHILD_SUBCLASS)
            };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Places the image views and the shadow host of the host window, which lie beside it, at its place, its show and its cut
/// (image_region.rs, surface_shadow.rs).
fn carry_beside(window: HWND) -> Result<(), String> {
    let images = image_region::carry_all(window);
    let shadow = surface_shadow::carry(window);
    match (images, shadow) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(failure), Ok(())) | (Ok(()), Err(failure)) => Err(failure),
        (Err(images), Err(shadow)) => Err(format!("{images}; {shadow}")),
    }
}

/// Leaves out the visible DOM overlays of the host window and the visible window overlays of its parent from region, in the pixels of
/// the host of size (width, height).
fn cut(window: HWND, region: &Region, size: (i32, i32)) -> Result<(), String> {
    let (parent, frame, overlays) = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .get(&(window.0 as Handle))
            .map(|host| (host.top, host.frame, host.overlays.clone()))
            // default: a window that is no longer a host, during its destruction, has no overlays to leave out.
            .unwrap_or_default()
    });
    let window_overlays = WINDOW_OVERLAYS
        .with(|all| all.borrow().get(&(parent.0 as Handle)).cloned())
        // default: a window without window overlays leaves nothing out.
        .unwrap_or_default();
    if !overlays.iter().any(|overlay| overlay.visible)
        && !window_overlays.iter().any(|overlay| overlay.visible)
    {
        return Ok(());
    }
    let scale = scale_of(parent)?;
    let holes = overlays
        .iter()
        .filter(|overlay| overlay.visible)
        .map(|overlay| overlay_edges(overlay, size, scale))
        .chain(
            window_overlays
                .iter()
                .filter(|overlay| overlay.visible)
                .map(|overlay| window_overlay_edges(overlay, frame, scale)),
        );
    for [left, top, right, bottom] in holes {
        if right <= left || bottom <= top {
            continue;
        }
        let part = Region::new(left, top, right, bottom)?;
        // CombineRgn answers the kind of the region, ERROR only for an invalid region, which the regions here are not.
        let _kind = unsafe { CombineRgn(Some(region.0), Some(region.0), Some(part.0), RGN_DIFF) };
    }
    Ok(())
}

/// The rectangle of the window overlay overlay in the pixels of a host whose placed frame is frame, at scale: the edges of the overlay
/// rounded to the nearest pixels of the page, as the edges of the frame are, less the origin of the frame.
fn window_overlay_edges(overlay: &WindowOverlay, frame: [f64; 4], scale: f64) -> [i32; 4] {
    let [left, top, right, bottom] = pixel_edges(overlay.x, overlay.y, overlay.w, overlay.h, scale);
    let x = (frame[0] * scale).round() as i32;
    let y = (frame[1] * scale).round() as i32;
    [left - x, top - y, right - x, bottom - y]
}

/// Sets the window overlays of window, the top-level window of a registered main web view
/// (docs/spec/native-surfaces.md#surface-hosts-on-windows): the window region of each surface host of the window leaves out each visible
/// overlay, so the page of the main web view below the hosts draws and takes the pointer there. A region decides the drawing and the
/// pointer of a window together, so an overlay without cut leaves its rectangle out as well. The overlays replace those of the last call
/// and stay until the destruction of the window, so a host that is created later leaves them out too. The handle 0, a window that is
/// gone and an overlay that is no rectangle are refused, and a refused set leaves the regions unchanged.
pub fn set_window_overlays(window: Handle, overlays: &[WindowOverlay]) -> Result<(), String> {
    if window == 0 {
        return Err("cannot set window overlays without a window".into());
    }
    let top = hwnd(window);
    if !unsafe { IsWindow(Some(top)) }.as_bool() {
        return Err(format!("window overlays: the window {window:#x} is gone"));
    }
    if let Some(index) = overlays.iter().position(|overlay| {
        ![overlay.x, overlay.y, overlay.w, overlay.h]
            .iter()
            .all(|value| value.is_finite())
            || overlay.w < 0.0
            || overlay.h < 0.0
    }) {
        return Err(format!(
            "the window overlay {index} of the window {window:#x} is no rectangle"
        ));
    }
    let known = WINDOW_OVERLAYS.with(|all| all.borrow().contains_key(&window));
    if !known
        && !unsafe { SetWindowSubclass(top, Some(overlays_destroyed), OVERLAYS_SUBCLASS, 0) }
            .as_bool()
    {
        return Err(format!(
            "the window {window:#x} was not subclassed for its window overlays"
        ));
    }
    WINDOW_OVERLAYS.with(|all| all.borrow_mut().insert(window, overlays.to_vec()));
    let hosts: Vec<Handle> = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .iter()
            .filter(|(_, host)| host.top == top)
            .map(|(host, _)| *host)
            .collect()
    });
    let failures: Vec<String> = hosts
        .into_iter()
        .filter_map(|host| set_region(hwnd(host), HWND::default(), Content::Unchanged).err())
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

/// The subclass procedure of a window with window overlays: the destruction of the window drops them.
unsafe extern "system" fn overlays_destroyed(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_DESTROY {
        WINDOW_OVERLAYS.with(|all| all.borrow_mut().remove(&(window.0 as Handle)));
        // The removal of a subclass that the system already removed fails, and the window leaves either way.
        let _removed =
            unsafe { RemoveWindowSubclass(window, Some(overlays_destroyed), OVERLAYS_SUBCLASS) };
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// The rectangle of overlay in the pixels of a host of size (width, height) in pixels at scale: each inset is rounded to the nearest
/// pixel, as the edges of the frame are.
fn overlay_edges(overlay: &DOMOverlay, size: (i32, i32), scale: f64) -> [i32; 4] {
    let inset = |value: f64| (value * scale).round() as i32;
    [
        inset(overlay.insets.left),
        inset(overlay.insets.top),
        size.0 - inset(overlay.insets.right),
        size.1 - inset(overlay.insets.bottom),
    ]
}

/// Sets the DOM overlays of surface: the window region of the host leaves out each visible overlay, so the page of the main web view
/// below the host draws and takes the pointer there. An overlay whose insets are not finite refuses the whole set and leaves the
/// region unchanged.
pub fn set_surface_overlays(surface: Handle, overlays: &[DOMOverlay]) -> Result<(), String> {
    let window = host_of(surface, "the DOM overlays")?;
    if let Some(index) = overlays.iter().position(|overlay| {
        let insets = overlay.insets;
        ![insets.left, insets.top, insets.right, insets.bottom]
            .iter()
            .all(|value| value.is_finite())
    }) {
        return Err(format!(
            "the DOM overlay {index} of the host {surface:#x} has no finite insets"
        ));
    }
    HOSTS.with(|hosts| {
        if let Some(host) = hosts.borrow_mut().get_mut(&surface) {
            host.overlays = overlays.to_vec();
        }
    });
    set_region(window, HWND::default(), Content::Unchanged)
}

/// Creates a hidden surface host in the window that holds the surface hosts of window: window itself when it is the top-level window of
/// a registered main web view, or its native view (webview.rs). The host lies above every child window of that window but its window
/// buttons until it takes its layer (set_surface_layer).
pub fn create_surface(window: Handle) -> Result<Handle, String> {
    let top = hwnd(window);
    if !unsafe { IsWindow(Some(top)) }.as_bool() {
        return Err(format!("surface host: {window:#x} names no window"));
    }
    let (parent, in_main_page) = if super::webview::view_of(window).is_ok() {
        (top, true)
    } else if let Some(view) = super::webview::known_native_view(top) {
        (view, false)
    } else {
        return Err(format!(
            "surface host: the window {window:#x} has no main web view and no native view"
        ));
    };
    register_class()?;
    let instance =
        unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(|e| error("surface host module", e))?;
    let created = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            PCWSTR::null(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|e| error("surface host creation", e))?;
    let handle = created.0 as Handle;
    HOSTS.with(|hosts| {
        hosts.borrow_mut().insert(
            handle,
            SurfaceHost {
                top,
                parent,
                in_main_page,
                layer: 0,
                turn: 0,
                shadow: None,
                shadow_size: (0, 0),
                frame: [0.0; 4],
                overlays: Vec::new(),
            },
        );
    });
    let above = super::window_buttons::top_place(parent);
    let placed = unsafe {
        SetWindowPos(
            created,
            Some(above),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| error("surface host order", e))
    .and_then(|()| set_region(created, HWND::default(), Content::Unchanged));
    if let Err(failure) = placed {
        // The host that this function created is destroyed, and the window procedure forgets it.
        let _destroyed = unsafe { DestroyWindow(created) };
        return Err(failure);
    }
    Ok(handle)
}

thread_local! {
    /// The number of layers that the surface hosts took, which orders the hosts of one layer.
    static LAYER_TURNS: Cell<u64> = const { Cell::new(0) };
}

/// Gives surface the layer of the seat of its surface and places it at the top of that layer: directly below the lowest host of a
/// higher layer of its parent and below its shadow host, or below the window buttons when no host has a higher layer, with its image
/// views directly above it and its shadow host directly below it. A host of layer 20 has a shadow host and a rounded region, and a host
/// of another layer has neither. The layer that the host holds moves nothing (docs/spec/native-surfaces.md#surface-host-container).
pub fn set_surface_layer(surface: Handle, layer: u8) -> Result<(), String> {
    let window = host_of(surface, "the layer")?;
    if HOSTS.with(|hosts| hosts.borrow()[&surface].layer) == layer {
        return Ok(());
    }
    stand_at_top_of(surface, window, layer)?;
    surface_shadow::frame_layer(window)?;
    image_region::raise_all(window)?;
    surface_shadow::carry(window)
}

/// Places surface at the top of its layer, as a new layer does, with its image views and its shadow host
/// (docs/spec/native-surfaces.md#surface-host-container).
pub fn raise_surface(surface: Handle) -> Result<(), String> {
    let window = host_of(surface, "the raise")?;
    let layer = HOSTS.with(|hosts| hosts.borrow()[&surface].layer);
    stand_at_top_of(surface, window, layer)?;
    image_region::raise_all(window)?;
    surface_shadow::carry(window)
}

/// Places the host window of surface at the top of layer among the hosts of its parent and gives it the next turn: directly below the
/// lowest host of a higher layer, or below the shadow host of that host when it has one, or below the window buttons when no host has a
/// higher layer.
fn stand_at_top_of(surface: Handle, window: HWND, layer: u8) -> Result<(), String> {
    let (parent, lowest) = HOSTS.with(|hosts| {
        let hosts = hosts.borrow();
        let host = &hosts[&surface];
        // The hosts of a higher layer stand in the order of their layers and turns, so the lowest of them is the first by that order.
        let lowest = hosts
            .iter()
            .filter(|(other, entry)| {
                **other != surface && entry.parent == host.parent && entry.layer > layer
            })
            .min_by_key(|(_, entry)| (entry.layer, entry.turn))
            .map(|(other, entry)| entry.shadow.unwrap_or(hwnd(*other)));
        (host.parent, lowest)
    });
    // default: without a host of a higher layer the host stands at the top, below the window buttons of the parent.
    let after = lowest.unwrap_or_else(|| super::window_buttons::top_place(parent));
    unsafe {
        SetWindowPos(
            window,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| error("surface host order", e))?;
    let turn = LAYER_TURNS.with(|turns| {
        turns.set(turns.get() + 1);
        turns.get()
    });
    HOSTS.with(|hosts| {
        if let Some(host) = hosts.borrow_mut().get_mut(&surface) {
            host.layer = layer;
            host.turn = turn;
        }
    });
    Ok(())
}

/// Destroys surface and with it its content.
pub fn close_surface(surface: Handle) -> Result<(), String> {
    let window = host_of(surface, "the close")?;
    unsafe { DestroyWindow(window) }.map_err(|e| error(&format!("the close of {surface:#x}"), e))
}

/// The scale of the window that holds the hosts, its DPI over 96.
fn scale_of(parent: HWND) -> Result<f64, String> {
    let dpi = unsafe { GetDpiForWindow(parent) };
    if dpi == 0 {
        return Err(format!("the window {:#x} has no DPI", parent.0 as Handle));
    }
    Ok(f64::from(dpi) / 96.0)
}

/// The origin of the page of the main web view of parent in the client area of parent, in pixels: the bounds of its controller in the
/// parent window of the controller.
fn page_origin(parent: HWND) -> Result<POINT, String> {
    let view = super::webview::view_of(parent.0 as Handle)?;
    let mut bounds = RECT::default();
    unsafe { view.controller.Bounds(&mut bounds) }.map_err(|e| error("web view bounds", e))?;
    let mut holder = HWND::default();
    unsafe { view.controller.ParentWindow(&mut holder) }
        .map_err(|e| error("web view window", e))?;
    let mut at = POINT {
        x: bounds.left,
        y: bounds.top,
    };
    if !unsafe { ClientToScreen(holder, &mut at) }.as_bool()
        || !unsafe { ScreenToClient(parent, &mut at) }.as_bool()
    {
        return Err(error(
            "the place of the main web view",
            ::windows::core::Error::from_thread(),
        ));
    }
    Ok(at)
}

/// The edges of the rectangle x, y, width, height rounded to the nearest pixels at scale.
fn pixel_edges(x: f64, y: f64, w: f64, h: f64, scale: f64) -> [i32; 4] {
    [
        (x * scale).round() as i32,
        (y * scale).round() as i32,
        ((x + w) * scale).round() as i32,
        ((y + h) * scale).round() as i32,
    ]
}

/// Places surface at the frame x, y, w, h in device-independent pixels of the page of the main web view, with each edge rounded to the
/// nearest pixel.
pub fn place_surface(surface: Handle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let window = host_of(surface, "the frame")?;
    if ![x, y, w, h].iter().all(|value| value.is_finite()) || w < 0.0 || h < 0.0 {
        return Err("the frame of a surface host is no rectangle".into());
    }
    let (parent, in_main_page) = HOSTS.with(|hosts| {
        let host = &hosts.borrow()[&surface];
        (host.parent, host.in_main_page)
    });
    let scale = scale_of(parent)?;
    // default: the frame of a host in a native view counts from the client area of the view.
    let origin = if in_main_page {
        page_origin(parent)?
    } else {
        POINT::default()
    };
    let [left, top, right, bottom] = pixel_edges(x, y, w, h, scale);
    unsafe {
        SetWindowPos(
            window,
            None,
            left + origin.x,
            top + origin.y,
            right - left,
            bottom - top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| error(&format!("the frame of {surface:#x}"), e))?;
    HOSTS.with(|hosts| {
        if let Some(host) = hosts.borrow_mut().get_mut(&surface) {
            host.frame = [
                f64::from(left) / scale,
                f64::from(top) / scale,
                f64::from(right - left) / scale,
                f64::from(bottom - top) / scale,
            ];
        }
    });
    // The right and bottom insets of the DOM overlays count from the edges of the frame, so a new size moves their rectangles.
    set_region(window, HWND::default(), Content::Unchanged)
}

/// The placed frame of surface in device-independent pixels, the declared frame rounded to pixels.
pub fn surface_frame(surface: Handle) -> Result<[f64; 4], String> {
    host_of(surface, "the frame read")?;
    Ok(HOSTS.with(|hosts| hosts.borrow()[&surface].frame))
}

/// Hides surface, or shows it without activating a window or moving the keyboard focus.
pub fn set_surface_hidden_handle(surface: Handle, hidden: bool) -> Result<(), String> {
    let window = host_of(surface, "the visibility")?;
    // ShowWindow answers whether the window was visible before, not a failure.
    let _was_shown = unsafe { ShowWindow(window, if hidden { SW_HIDE } else { SW_SHOWNA }) };
    // A hidden host sets no region, so its image views and its shadow host take its hide here.
    carry_beside(window)
}

#[cfg(test)]
#[path = "surface_test.rs"]
pub(super) mod tests;

#[path = "image_region.rs"]
pub(super) mod image_region;

#[path = "surface_shadow.rs"]
mod surface_shadow;

/// Sets the opacity of surface, from 0 to 1: a host below 1 is a layered child window whose constant alpha is the opacity rounded to 255
/// steps, and a host at 1 is no layered window, so the system composes it without the cost of a layered window
/// (docs/spec/native-surfaces.md#surface-hosts-on-windows).
pub fn set_surface_alpha_handle(surface: Handle, alpha: f64) -> Result<(), String> {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED,
    };
    let window = host_of(surface, "the opacity")?;
    if !(0.0..=1.0).contains(&alpha) {
        return Err(format!(
            "the opacity {alpha} of the surface host {surface:#x} is outside 0 to 1"
        ));
    }
    let layered = WS_EX_LAYERED.0 as isize;
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    if alpha == 1.0 {
        if style & layered != 0 {
            // SetWindowLongPtrW answers the earlier style, which the read below checks instead.
            let _earlier = unsafe { SetWindowLongPtrW(window, GWL_EXSTYLE, style & !layered) };
        }
        if unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } & layered != 0 {
            return Err(format!(
                "the surface host {surface:#x} stays a layered window at the opacity 1"
            ));
        }
        return Ok(());
    }
    if style & layered == 0 {
        // SetWindowLongPtrW answers the earlier style; SetLayeredWindowAttributes below fails for a window without the style.
        let _earlier = unsafe { SetWindowLongPtrW(window, GWL_EXSTYLE, style | layered) };
    }
    unsafe {
        SetLayeredWindowAttributes(
            window,
            Default::default(),
            (alpha * 255.0).round() as u8,
            LWA_ALPHA,
        )
    }
    .map_err(|e| {
        format!(
            "the opacity of the surface host {surface:#x}: {e}; a layered child window needs the declaration of Windows 8 or later in the manifest of the application"
        )
    })
}
