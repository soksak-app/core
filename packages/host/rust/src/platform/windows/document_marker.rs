//! The diagnostic viewport marker of the document regions (docs/spec/native-surfaces.md#document-regions-on-windows): a layered child
//! window of the document window, transparent to the pointer, above every other child of it and over its client area, which paints a
//! cyan border of 2 points inside that area and leaves its inside to its color key. Call these functions on the UI thread.

use std::sync::OnceLock;

use ::windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use ::windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, PAINTSTRUCT,
};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, GetClientRect, HTTRANSPARENT,
    HWND_TOP, LWA_COLORKEY, RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SetLayeredWindowAttributes, SetWindowPos, WM_ERASEBKGND, WM_NCHITTEST, WM_PAINT, WNDCLASSEXW,
    WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};
use ::windows::core::{PCWSTR, w};

use super::super::{DocumentViewportMarker, Handle};
use super::ui_thread::error;
use super::{REGIONS, hwnd};

/// The class of the marker windows.
const CLASS: PCWSTR = w!("soksak-document-marker");
/// The color of the border.
const COLOR: [u8; 3] = [0, 255, 255];
/// The width of the border in points.
const WIDTH: f64 = 2.0;
/// The color key of the inside, which the window does not draw (magenta, a COLORREF of 0x00BBGGRR).
const KEY: COLORREF = COLORREF(0x00FF_00FF);

/// Registers the class of the marker windows once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("document marker module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(marker_procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "document marker class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// Fills rectangle of context with color.
fn fill(context: ::windows::Win32::Graphics::Gdi::HDC, area: &RECT, color: COLORREF) {
    let brush = unsafe { CreateSolidBrush(color) };
    // default: FillRect answers 0 for a failure, which leaves the area unpainted; a window procedure has no caller to tell.
    let _filled = unsafe { FillRect(context, area, brush) };
    let _deleted = unsafe { DeleteObject(brush.into()) };
}

/// The window procedure of a marker window: it passes the pointer on, and paints its inside with the color key and its border cyan.
unsafe extern "system" fn marker_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let context = unsafe { BeginPaint(window, &mut paint) };
            let mut client = RECT::default();
            if !context.is_invalid() && unsafe { GetClientRect(window, &mut client) }.is_ok() {
                let width = (WIDTH * f64::from(unsafe { GetDpiForWindow(window) }) / 96.0)
                    .round()
                    .max(1.0) as i32;
                let [red, green, blue] = COLOR.map(u32::from);
                let cyan = COLORREF(red | green << 8 | blue << 16);
                fill(context, &client, cyan);
                let inside = RECT {
                    left: client.left + width,
                    top: client.top + width,
                    right: client.right - width,
                    bottom: client.bottom - width,
                };
                if inside.right > inside.left && inside.bottom > inside.top {
                    fill(context, &inside, KEY);
                }
            }
            let _ended = unsafe { EndPaint(window, &paint) };
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The marker window of the document window document, none when it has none.
fn marker_window(document: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(document), None, CLASS, PCWSTR::null()) }.ok()
}

/// Places the marker of the document window document, when it has one, above every other child of it over its client area, shown,
/// and paints it again.
pub(super) fn raise(document: HWND) -> Result<(), String> {
    let Some(marker) = marker_window(document) else {
        return Ok(());
    };
    let mut client = RECT::default();
    unsafe { GetClientRect(document, &mut client) }
        .map_err(|e| error("document marker area", e))?;
    unsafe {
        SetWindowPos(
            marker,
            Some(HWND_TOP),
            0,
            0,
            client.right,
            client.bottom,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
    }
    .map_err(|e| error("document marker placement", e))?;
    // default: InvalidateRect of a window of this thread fails only for a destroyed window, which SetWindowPos above refused.
    let _invalidated = unsafe { InvalidateRect(Some(marker), None, false) };
    Ok(())
}

/// Starts or stops the marker of document; a stop without a region does nothing, and a start without a region and a closed region
/// are refused with the texts of Linux.
fn mark(document: Option<Handle>, enabled: bool) -> Result<(), &'static str> {
    let Some(document) = document else {
        return if enabled {
            Err("the document view is required to enable the viewport marker")
        } else {
            Ok(())
        };
    };
    if !REGIONS.with(|regions| regions.borrow().contains_key(&document)) {
        return Err("the document view is closed");
    }
    let window = hwnd(document);
    let existing = marker_window(window);
    if !enabled {
        if let Some(marker) = existing {
            unsafe { DestroyWindow(marker) }.map_err(|_| "the marker window was not destroyed")?;
        }
        return Ok(());
    }
    if existing.is_none() {
        register_class().map_err(|_| "the marker class was not registered")?;
        let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
            .map_err(|_| "the module of the marker has no handle")?;
        let marker = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                CLASS,
                PCWSTR::null(),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(window),
                None,
                Some(instance.into()),
                None,
            )
        }
        .map_err(|_| "the marker window was not created")?;
        if unsafe { SetLayeredWindowAttributes(marker, KEY, 255, LWA_COLORKEY) }.is_err() {
            let _destroyed = unsafe { DestroyWindow(marker) };
            return Err(
                "the marker takes no color key: a layered child window needs the declaration of Windows 8 or later in the manifest",
            );
        }
    }
    raise(window).map_err(|_| "the marker window was not placed")
}

/// Starts or stops the viewport marker of document and answers its color and width
/// (docs/spec/native-surfaces.md#document-regions-on-windows).
pub fn document_viewport_marker(
    document: Option<Handle>,
    enabled: bool,
) -> Result<DocumentViewportMarker, String> {
    mark(document, enabled)
        .map_err(|failure| format!("document viewport marker failed: {failure}"))?;
    Ok(DocumentViewportMarker {
        enabled,
        color: COLOR,
        border_width_pt: WIDTH,
    })
}
