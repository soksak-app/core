//! The top layer of a GPUI window on Windows ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)): a second
//! GPUI window of kind `PopUp`, which GPUI creates as a top-level window whose surface is a DirectComposition target, made a
//! child window of the GPUI window above every surface host, whose window region is the region of the items.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use ::windows::Win32::Foundation::{HWND, RECT};
use ::windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, HRGN, RGN_OR, SetWindowRgn,
};
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GWL_STYLE, GetAncestor, GetClientRect, GetWindowLongPtrW, HWND_TOP, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SetParent, SetWindowLongPtrW, SetWindowPos, WS_CAPTION,
    WS_CHILD, WS_CLIPSIBLINGS, WS_POPUP, WS_THICKFRAME,
};
use gpui_kit as gpui;
use soksak_host::framework::WindowEvent;
use soksak_host::platform::{Handle, TopLayerPlatform};
use soksak_host::top_layer::TopLayerItem;

pub(crate) use crate::platform::top_layer_region::region;

/// child_style is the window style of the layer window as a child of the GPUI window, from the style that GPUI gave it.
/// The pop-up, the caption and the sizing frame go, and the window becomes a child that its sibling surface hosts do not draw
/// over; the other bits, the visibility among them, stay.
pub(crate) fn child_style(style: u32) -> u32 {
    (style & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0)) | WS_CHILD.0 | WS_CLIPSIBLINGS.0
}

/// The layer of one window: the container of the main web view that the host library names, the HWND of its GPUI window, the
/// HWND of the layer once GPUI opened it, and the items.
struct Layer {
    composition: usize,
    gpui: usize,
    top: Option<usize>,
    items: Vec<TopLayerItem>,
}

/// The layers by their handle, which counts from 1.
static LAYERS: OnceLock<Mutex<(Handle, HashMap<Handle, Layer>)>> = OnceLock::new();

fn layers() -> std::sync::MutexGuard<'static, (Handle, HashMap<Handle, Layer>)> {
    crate::frontend::locked(LAYERS.get_or_init(Default::default), "top layers")
}

/// The top layer of the GPUI windows of the Windows implementation.
pub(crate) struct WindowsTopLayer;

impl TopLayerPlatform for WindowsTopLayer {
    /// Opens the layer of the GPUI window that holds window in a later turn of the main thread, where GPUI opens windows, and
    /// returns its handle at once; the items given before the layer opened are set when it opens.
    fn create_top_layer(&self, window: Handle) -> Result<Handle, String> {
        // SAFETY: GetAncestor accepts any value and answers a null HWND for one that names no window.
        let gpui = unsafe { GetAncestor(HWND(window as *mut c_void), GA_ROOT) };
        if gpui.is_invalid() {
            return Err("the window has no GPUI window".to_string());
        }
        let handle = {
            let mut layers = layers();
            layers.0 += 1;
            let handle = layers.0;
            layers.1.insert(
                handle,
                Layer {
                    composition: window as usize,
                    gpui: gpui.0 as usize,
                    top: None,
                    items: Vec::new(),
                },
            );
            handle
        };
        crate::service::post(Box::new(move |cx: &mut gpui::App| open(handle, cx)))?;
        Ok(handle)
    }

    fn set_top_layer_items(&self, layer: Handle, items: &[TopLayerItem]) -> Result<(), String> {
        let placed = {
            let mut layers = layers();
            let held = layers.1.get_mut(&layer).ok_or("the top layer is closed")?;
            held.items = items.to_vec();
            held.top.map(|top| (held.gpui, top))
        };
        match placed {
            Some((gpui, top)) => place(gpui, top, items),
            None => Ok(()),
        }
    }

    /// The surface of the layer is a DirectComposition target without a redirection bitmap, which the system blends.
    fn top_layer_blended(&self, _layer: Handle) -> bool {
        true
    }

    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String> {
        let Some(top) = layers().1.remove(&layer).and_then(|held| held.top) else {
            return Ok(());
        };
        crate::service::post(Box::new(move |cx: &mut gpui::App| {
            for window in cx.windows() {
                let ours = window
                    .update(cx, |_, window, _| {
                        super::parent_window(window).map(|parent| parent.window() as usize == top)
                    })
                    // silent: a window that closed during the walk is not the parent of the layer.
                    .ok()
                    .and_then(Result::ok)
                    // default: a window that cannot be read is not the parent of the layer, so it keeps its layer.
                    .unwrap_or(false);
                if ours {
                    // default: a layer that already ended needs no removal.
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                }
            }
        }))
    }
}

/// Opens the GPUI window of the layer handle, unless the layer closed meanwhile, makes it a child of its GPUI window and places
/// it with the items given so far.
fn open(handle: Handle, cx: &mut gpui::App) {
    let Some((composition, gpui)) = layers()
        .1
        .get(&handle)
        .map(|held| (held.composition, held.gpui))
    else {
        return;
    };
    let opened = cx
        .open_window(
            gpui::WindowOptions {
                kind: gpui::WindowKind::PopUp,
                focus: false,
                show: true,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: gpui::WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            |window, cx| {
                let content = match content_of(composition, window, cx) {
                    Ok(content) => Some(content),
                    Err(error) => {
                        soksak_host::application_log::log_error("top layer", error);
                        None
                    }
                };
                cx.new(|_| crate::Shell {
                    content,
                    ..Default::default()
                })
            },
        )
        .map_err(|error| format!("open the top layer: {error}"))
        .and_then(|window| {
            window
                .update(cx, |_, window, _| super::parent_window(window))
                .map_err(|_| "the top layer ended before it opened".to_string())?
        });
    let placed = opened.and_then(|top| {
        let top = top.window() as usize;
        adopt(gpui, top)?;
        let items = {
            let mut layers = layers();
            let held = layers
                .1
                .get_mut(&handle)
                .ok_or("the top layer closed as it opened")?;
            held.top = Some(top);
            held.items.clone()
        };
        // The layer follows each resize of the GPUI window; a listener of a layer that closed finds no layer.
        super::window::observe(
            gpui as *mut c_void,
            Box::new(move |event| {
                if *event == WindowEvent::Resized {
                    replace(handle);
                }
            }),
        )?;
        place(gpui, top, &items)
    });
    if let Err(error) = placed {
        soksak_host::application_log::log_error("top layer", error);
    }
}

/// The view of the top layer that the workbench of the window whose host window is composition builds, for the root of the layer.
fn content_of(
    composition: usize,
    gpui_window: &mut gpui::Window,
    cx: &mut gpui::App,
) -> Result<gpui::AnyView, String> {
    let record = crate::frontend::windows_of_host(composition)
        .ok_or("the top layer belongs to no window of the host")?;
    let workbench = crate::workbench::current()?;
    let window =
        crate::app().window_of(std::sync::Arc::new(crate::frontend::Frontend::new(record)));
    workbench.top_layer(&window, gpui_window, cx)
}

/// Makes the top-level window top that GPUI opened a child window of the GPUI window gpui.
fn adopt(gpui: usize, top: usize) -> Result<(), String> {
    let (gpui, top) = (HWND(gpui as *mut c_void), HWND(top as *mut c_void));
    // SAFETY: both handles name windows of this thread, the main thread of GPUI.
    unsafe {
        let style = GetWindowLongPtrW(top, GWL_STYLE) as u32;
        SetWindowLongPtrW(top, GWL_STYLE, child_style(style) as isize);
        SetParent(top, Some(gpui)).map_err(|error| format!("parent of the top layer: {error}"))?;
    }
    Ok(())
}

/// Places the layer handle again with its items, once GPUI opened it; a layer that closed meanwhile is left.
fn replace(handle: Handle) {
    let held = layers()
        .1
        .get(&handle)
        .and_then(|held| held.top.map(|top| (held.gpui, top, held.items.clone())));
    if let Some((gpui, top, items)) = held
        && let Err(error) = place(gpui, top, &items)
    {
        soksak_host::application_log::log_error("top layer", error);
    }
}

/// Places the layer top over the client area of the GPUI window gpui above every other child window, and gives it the window
/// region of items at the DPI of gpui.
fn place(gpui: usize, top: usize, items: &[TopLayerItem]) -> Result<(), String> {
    let (gpui, top) = (HWND(gpui as *mut c_void), HWND(top as *mut c_void));
    let mut client = RECT::default();
    // SAFETY: both handles name windows of this thread; the system owns a region that SetWindowRgn took.
    unsafe {
        GetClientRect(gpui, &mut client).map_err(|error| format!("client rect: {error}"))?;
        SetWindowPos(
            top,
            Some(HWND_TOP),
            0,
            0,
            client.right - client.left,
            client.bottom - client.top,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        )
        .map_err(|error| format!("place the top layer: {error}"))?;
        let scale = f64::from(GetDpiForWindow(gpui)) / 96.0;
        let whole: HRGN = CreateRectRgn(0, 0, 0, 0);
        for [x, y, width, height] in region(items, scale, 0.) {
            let part = CreateRectRgn(x, y, x + width, y + height);
            let _kind = CombineRgn(Some(whole), Some(whole), Some(part), RGN_OR);
            let _deleted = DeleteObject(part.into());
        }
        if SetWindowRgn(top, Some(whole), true) == 0 {
            let _deleted = DeleteObject(whole.into());
            return Err("Windows did not take the region of the top layer".to_string());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "top_layer_test.rs"]
mod top_layer_test;
