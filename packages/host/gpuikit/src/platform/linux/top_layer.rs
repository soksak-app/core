//! The top layer of a GPUI window on Linux ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)): a second
//! GPUI window of kind `PopUp`, which GPUI creates override-redirect with the transparent visual of the screen, stacked directly
//! above the GPUI window, whose input region, and without a compositing manager its bounding shape, is the region of the items.
//! The adapter gives it to the host library through `soksak_host::top_layer::provide`, so it takes the place of the Linux
//! platform of the host library for the top layer of every window.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use soksak_host::platform::{Handle, TopLayerPlatform};
use soksak_host::top_layer::TopLayerItem;

/// A rectangle of the region in the pixels of the X server: x, y, width, height.
pub(crate) type Rows = [i32; 4];

/// region is the region of the items in the pixels of the X server at scale: each pixel whose centre the hit rule of the host
/// library gives to an item, as rectangles of the rows of each item, with equal rows next to each other joined.
pub(crate) fn region(items: &[TopLayerItem], scale: f64) -> Vec<Rows> {
    let mut rects: Vec<Rows> = Vec::new();
    for item in items {
        let one = std::slice::from_ref(item);
        let top = (item.rect.y * scale).floor() as i32;
        let bottom = ((item.rect.y + item.rect.h) * scale).ceil() as i32;
        let left = (item.rect.x * scale).floor() as i32;
        let right = ((item.rect.x + item.rect.w) * scale).ceil() as i32;
        let centre = |pixel: i32| (f64::from(pixel) + 0.5) / scale;
        let mut joined: Option<Rows> = None;
        for py in top..bottom {
            let y = centre(py);
            // The row is convex: its first and last pixel inside bound it.
            let first = (left..right).find(|px| soksak_host::top_layer::hit(one, centre(*px), y));
            let row = first.map(|first| {
                let last = (first..right)
                    .rev()
                    .find(|px| soksak_host::top_layer::hit(one, centre(*px), y))
                    .unwrap_or(first);
                [first, py, last - first + 1, 1]
            });
            joined = match (joined, row) {
                (Some(mut open), Some(row)) if open[0] == row[0] && open[2] == row[2] => {
                    open[3] += 1;
                    Some(open)
                }
                (open, row) => {
                    rects.extend(open);
                    row
                }
            };
        }
        rects.extend(joined);
    }
    rects
}

/// The layer of one window: the X window id of its GPUI window, and the X window id of the layer once GPUI opened it.
struct Layer {
    gpui: u32,
    top: Option<u32>,
    items: Vec<TopLayerItem>,
    composited: bool,
}

/// The layers by their handle, which counts from 1.
static LAYERS: OnceLock<Mutex<(Handle, HashMap<Handle, Layer>)>> = OnceLock::new();

fn layers() -> std::sync::MutexGuard<'static, (Handle, HashMap<Handle, Layer>)> {
    crate::frontend::locked(LAYERS.get_or_init(Default::default), "top layers")
}

/// The top layer of the GPUI windows of the Linux implementation.
pub(crate) struct LinuxTopLayer;

impl TopLayerPlatform for LinuxTopLayer {
    /// Opens the layer of the GPUI window whose composition window is window in a later turn of the main thread, where GPUI
    /// opens windows, and returns its handle at once; the items given before the layer opened are set when it opens.
    fn create_top_layer(&self, window: Handle) -> Result<Handle, String> {
        let gpui = super::gpui_of_composition(window as *mut c_void)
            .ok_or("the window has no GPUI window of a composition")?;
        let handle = {
            let mut layers = layers();
            layers.0 += 1;
            let handle = layers.0;
            layers.1.insert(
                handle,
                Layer {
                    gpui,
                    top: None,
                    items: Vec::new(),
                    composited: false,
                },
            );
            handle
        };
        crate::service::post(Box::new(move |cx: &mut gpui::App| open(handle, cx)))?;
        Ok(handle)
    }

    fn set_top_layer_items(&self, layer: Handle, items: &[TopLayerItem]) -> Result<(), String> {
        let (gpui, top) = {
            let mut layers = layers();
            let held = layers.1.get_mut(&layer).ok_or("the top layer is closed")?;
            held.items = items.to_vec();
            (held.gpui, held.top)
        };
        match top {
            Some(top) => place(layer, gpui, top, items),
            None => Ok(()),
        }
    }

    fn top_layer_blended(&self, layer: Handle) -> bool {
        layers().1.get(&layer).is_some_and(|held| held.composited)
    }

    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String> {
        let Some(held) = layers().1.remove(&layer) else {
            return Ok(());
        };
        if held.top.is_some() {
            crate::service::post(Box::new(move |cx: &mut gpui::App| {
                for window in cx.windows() {
                    let ours = window
                        .update(cx, |_, window, _| {
                            super::parent_window(window).map(|parent| Some(parent.0) == held.top)
                        })
                        .ok()
                        .and_then(Result::ok)
                        .unwrap_or(false);
                    if ours {
                        // default: a layer that already ended needs no removal.
                        let _ = window.update(cx, |_, window, _| window.remove_window());
                    }
                }
            }))?;
        }
        Ok(())
    }
}

/// Opens the GPUI window of the layer handle, unless the layer closed meanwhile, and places it with the items given so far.
fn open(handle: Handle, cx: &mut gpui::App) {
    if !layers().1.contains_key(&handle) {
        return;
    }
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
            |_, cx| cx.new(|_| crate::Shell::default()),
        )
        .map_err(|error| format!("open the top layer: {error}"))
        .and_then(|window| {
            window
                .update(cx, |_, window, _| super::parent_window(window))
                .map_err(|_| "the top layer ended before it opened".to_string())?
        });
    let placed = opened.and_then(|top| {
        let (gpui, items) = {
            let mut layers = layers();
            let held = layers
                .1
                .get_mut(&handle)
                .ok_or("the top layer closed as it opened")?;
            held.top = Some(top.0);
            (held.gpui, held.items.clone())
        };
        place(handle, gpui, top.0, &items)
    });
    if let Err(error) = placed {
        soksak_host::application_log::log_error("top layer", error);
    }
}

/// Places the layer top over the GPUI window gpui, stacks it directly above it, gives it the region of items, and reads whether
/// a compositing manager shows its alpha; without one the region is its bounding shape too.
fn place(handle: Handle, gpui: u32, top: u32, items: &[TopLayerItem]) -> Result<(), String> {
    super::foreign_top::cover(top, gpui)?;
    let composited = super::foreign_top::composited(top)?;
    let scale = super::foreign_top::scale(gpui)?;
    let rects: Vec<super::foreign_top::Rect> = region(items, scale)
        .into_iter()
        .map(|[x, y, width, height]| super::foreign_top::Rect {
            x: x.clamp(i16::MIN.into(), i16::MAX.into()) as i16,
            y: y.clamp(i16::MIN.into(), i16::MAX.into()) as i16,
            width: width.clamp(0, u16::MAX.into()) as u16,
            height: height.clamp(0, u16::MAX.into()) as u16,
        })
        .collect();
    super::foreign_top::shape(top, &rects, !composited)?;
    if let Some(held) = layers().1.get_mut(&handle) {
        held.composited = composited;
    }
    Ok(())
}

#[cfg(test)]
#[path = "top_layer_test.rs"]
mod top_layer_test;
