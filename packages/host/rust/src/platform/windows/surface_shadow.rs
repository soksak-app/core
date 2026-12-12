//! The frame of the host of a layer on Windows (docs/spec/native-surfaces.md#surface-host-container): the host of layer 20 cuts its
//! window region to a rounded rectangle, and its shadow host, a layered child window of the class `soksak-surface-shadow` that takes no
//! input, stands directly below it and draws the shadow of the frame of a layer of canvas 9 of Main.dc.html,
//! 0 14px 40px rgba(20, 24, 40, 0.28), with an alpha for each pixel. Call every function on the UI thread, which owns the windows.

use std::sync::OnceLock;

use ::windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use ::windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, CombineRgn, CreateRoundRectRgn, RGN_AND,
    ScreenToClient,
};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_STYLE, GetWindowLongPtrW, HTTRANSPARENT,
    RegisterClassExW, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ULW_ALPHA,
    UpdateLayeredWindow, WM_NCHITTEST, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED,
    WS_EX_TRANSPARENT, WS_VISIBLE,
};
use ::windows::core::{PCWSTR, w};

use super::super::ui_thread::error;
use super::super::window_buttons::Section;
use super::{Content, HOSTS, Region, scale_of, set_region, window_rect};
use crate::platform::Handle;
use crate::platform::layer_shadow::{BOTTOM, CORNER, SIDE, TOP, shadow_pixels};

/// The class of the shadow hosts.
const CLASS: PCWSTR = w!("soksak-surface-shadow");
/// The layer of a layer seat, whose host draws the frame of a layer.
const LAYER_SEAT: u8 = 20;
/// Registers the class of the shadow hosts once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("shadow host module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(shadow_procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "shadow host class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of a shadow host: its hit test passes the pointer through, as WS_EX_TRANSPARENT does.
unsafe extern "system" fn shadow_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Gives the host window of layer 20 its shadow host and takes it from a host of another layer, then sets the region of the host again,
/// which round cuts to its rounded rectangle.
pub(super) fn frame_layer(window: HWND) -> Result<(), String> {
    let handle = window.0 as Handle;
    let Some((framed, shadow, parent)) = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .get(&handle)
            .map(|host| (host.layer == LAYER_SEAT, host.shadow, host.parent))
    }) else {
        return Err(format!(
            "the frame of a layer: {handle:#x} is no surface host"
        ));
    };
    if !framed {
        if let Some(shadow) = shadow {
            HOSTS.with(|hosts| {
                if let Some(host) = hosts.borrow_mut().get_mut(&handle) {
                    host.shadow = None;
                    host.shadow_size = (0, 0);
                }
            });
            unsafe { DestroyWindow(shadow) }
                .map_err(|e| error(&format!("the shadow host of {handle:#x}"), e))?;
        }
    } else if shadow.is_none() {
        register_class()?;
        let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
            .map_err(|e| error("shadow host module", e))?;
        let created = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT,
                CLASS,
                PCWSTR::null(),
                WS_CHILD | WS_CLIPSIBLINGS,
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
        .map_err(|e| error("shadow host creation", e))?;
        HOSTS.with(|hosts| {
            if let Some(host) = hosts.borrow_mut().get_mut(&handle) {
                host.shadow = Some(created);
            }
        });
    }
    set_region(window, HWND::default(), Content::Unchanged)
}

/// Cuts region, in the pixels of the host window of size (width, height), to the rounded rectangle of a host of layer 20; the region of
/// a host of another layer stays as it is.
pub(super) fn round(
    window: HWND,
    region: &Region,
    (width, height): (i32, i32),
) -> Result<(), String> {
    let Some(parent) = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .get(&(window.0 as Handle))
            .filter(|host| host.layer == LAYER_SEAT)
            .map(|host| host.parent)
    }) else {
        return Ok(());
    };
    let scale = scale_of(parent)?;
    // CreateRoundRectRgn leaves out the right and the bottom edge of its rectangle, so the rectangle reaches one pixel further, and it
    // takes the width and the height of the ellipse of a corner.
    let diameter = (2.0 * CORNER * scale).round() as i32;
    let rounded = unsafe { CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter) };
    if rounded.is_invalid() {
        return Err(error(
            &format!("rounded region of the host {:#x}", window.0 as Handle),
            ::windows::core::Error::from_thread(),
        ));
    }
    let rounded = Region(rounded);
    // CombineRgn answers the kind of the region, ERROR only for an invalid region, which the regions here are not.
    let _kind = unsafe { CombineRgn(Some(region.0), Some(region.0), Some(rounded.0), RGN_AND) };
    Ok(())
}

/// Places the shadow host of the host window directly below it at its frame widened by the reach of the shadow, shows it while the host
/// shows, and draws the shadow again when its size changed. A host without a shadow host needs nothing.
pub(super) fn carry(window: HWND) -> Result<(), String> {
    let handle = window.0 as Handle;
    let Some((parent, shadow, drawn)) = HOSTS.with(|hosts| {
        hosts.borrow().get(&handle).and_then(|host| {
            host.shadow
                .map(|shadow| (host.parent, shadow, host.shadow_size))
        })
    }) else {
        return Ok(());
    };
    let scale = scale_of(parent)?;
    let frame = window_rect(window)?;
    let mut at = POINT {
        x: frame.left,
        y: frame.top,
    };
    if !unsafe { ScreenToClient(parent, &mut at) }.as_bool() {
        return Err(error(
            &format!("the place of the host {handle:#x}"),
            ::windows::core::Error::from_thread(),
        ));
    }
    let pixels = |points: f64| (points * scale).round() as i32;
    let (side, top, bottom) = (pixels(SIDE), pixels(TOP), pixels(BOTTOM));
    let width = frame.right - frame.left + 2 * side;
    let height = frame.bottom - frame.top + top + bottom;
    let shown = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
    let show = if shown {
        SWP_SHOWWINDOW
    } else {
        SWP_HIDEWINDOW
    };
    unsafe {
        SetWindowPos(
            shadow,
            Some(window),
            at.x - side,
            at.y - top,
            width,
            height,
            SWP_NOACTIVATE | show,
        )
    }
    .map_err(|e| error(&format!("the shadow host of {handle:#x}"), e))?;
    if drawn == (width, height) || width <= 0 || height <= 0 {
        return Ok(());
    }
    paint(shadow, width, height, scale)
        .map_err(|failure| format!("the shadow host of {handle:#x}: {failure}"))?;
    HOSTS.with(|hosts| {
        if let Some(host) = hosts.borrow_mut().get_mut(&handle) {
            host.shadow_size = (width, height);
        }
    });
    Ok(())
}

/// Gives the shadow host its pixels through UpdateLayeredWindow.
fn paint(shadow: HWND, width: i32, height: i32, scale: f64) -> Result<(), String> {
    let mut section = Section::new(width, height)?;
    section
        .pixels()
        .copy_from_slice(&shadow_pixels(width, height, scale));
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let origin = POINT::default();
    // AC_SRC_OVER with the constant alpha 255 and AC_SRC_ALPHA, the per-pixel alpha of premultiplied pixels.
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        UpdateLayeredWindow(
            shadow,
            None,
            None,
            Some(&raw const size),
            Some(section.context),
            Some(&raw const origin),
            COLORREF(0),
            Some(&raw const blend),
            ULW_ALPHA,
        )
    }
    .map_err(|e| format!("UpdateLayeredWindow: {e}"))
}

#[cfg(test)]
#[path = "surface_shadow_test.rs"]
mod tests;
