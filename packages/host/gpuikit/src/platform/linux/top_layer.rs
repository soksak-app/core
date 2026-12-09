//! The top layer of a GPUI window on Linux ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)): a second
//! GPUI window of kind `PopUp`, which GPUI creates override-redirect with the transparent visual of the screen, stacked directly
//! above the GPUI window, whose input region, and without a compositing manager its bounding shape, is the region of the items.
//! The adapter gives it to the host library through `soksak_host::top_layer::provide`, so it takes the place of the Linux
//! platform of the host library for the top layer of every window.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use soksak_host::framework::WindowEvent;
use soksak_host::platform::{Handle, TopLayerPlatform};
use soksak_host::top_layer::TopLayerItem;

/// A rectangle of the region in the pixels of the X server: x, y, width, height.
pub(crate) type Rows = [i32; 4];

/// region is the region of the items in the pixels of the X server at scale, in a layer whose items lie inset points lower than
/// the top of the layer: each pixel whose centre the hit rule of the host library gives to an item, as rectangles of the rows of
/// each item, with equal rows next to each other joined.
pub(crate) fn region(items: &[TopLayerItem], scale: f64, inset: f64) -> Vec<Rows> {
    let mut rects: Vec<Rows> = Vec::new();
    for item in items {
        let mut item = item.clone();
        item.rect.y += inset;
        let item = &item;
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

/// follows tells whether event of the GPUI window places its layer again: a move and a resize do.
pub(crate) fn follows(event: &WindowEvent) -> bool {
    matches!(event, WindowEvent::Moved | WindowEvent::Resized)
}

/// The top inset of the composition of each GPUI window by its X window id, which the composition window reports.
static INSETS: OnceLock<Mutex<HashMap<u32, f64>>> = OnceLock::new();

fn insets() -> std::sync::MutexGuard<'static, HashMap<u32, f64>> {
    crate::frontend::locked(INSETS.get_or_init(Default::default), "top layer insets")
}

/// The top inset of the composition of the GPUI window gpui, 0 before the composition reported one.
fn inset_of(gpui: u32) -> f64 {
    insets().get(&gpui).copied().unwrap_or(0.)
}

/// Takes the top inset that the composition window of the GPUI window gpui reported: each layer of the window gets it as the top
/// inset of its root and is placed again, so its region lies that inset lower.
pub(super) fn set_inset(gpui: u32, inset: f64) {
    insets().insert(gpui, inset);
    let tops: Vec<(Handle, u32)> = layers()
        .1
        .iter()
        .filter(|(_, held)| held.gpui == gpui)
        .filter_map(|(handle, held)| held.top.map(|top| (*handle, top)))
        .collect();
    for (handle, top) in tops {
        replace(handle);
        let posted = crate::service::post(Box::new(move |cx: &mut gpui::App| {
            for window in cx.windows() {
                // default: a window that ended or holds another root is not the layer.
                let _ = window.downcast::<crate::Shell>().map(|shell| {
                    shell.update(cx, |shell, window, cx| {
                        if super::parent_window(window).is_ok_and(|parent| parent.0 == top)
                            && shell.top != inset as f32
                        {
                            shell.top = inset as f32;
                            cx.notify();
                        }
                    })
                });
            }
        }));
        if let Err(error) = posted {
            soksak_host::application_log::log_error("top layer", error);
        }
    }
}

/// Places the layer handle again with its items, once GPUI opened it; a layer that closed meanwhile is left.
fn replace(handle: Handle) {
    let held = layers()
        .1
        .get(&handle)
        .and_then(|held| held.top.map(|top| (held.gpui, top, held.items.clone())));
    if let Some((gpui, top, items)) = held
        && let Err(error) = place(handle, gpui, top, &items)
    {
        soksak_host::application_log::log_error("top layer", error);
    }
}

/// The layer of one window: the composition window of the host library, the X window id of its GPUI window, and the X window id
/// of the layer once GPUI opened it.
struct Layer {
    composition: usize,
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
                    composition: window as usize,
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

    /// The items lie the top inset of the composition lower than the top of the GPUI window, the inset that place gives the
    /// region of the layer, so host.hit reads them from the same origin.
    fn top_layer_origin(&self, layer: Handle) -> (f64, f64) {
        let gpui = layers().1.get(&layer).map(|held| held.gpui);
        gpui.map_or((0.0, 0.0), |gpui| (0.0, inset_of(gpui)))
    }

    fn top_layer_blended(&self, layer: Handle) -> bool {
        layers().1.get(&layer).is_some_and(|held| held.composited)
    }

    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String> {
        let Some(held) = layers().1.remove(&layer) else {
            return Ok(());
        };
        if held.top.is_some() {
            super::foreign_top::set_layer(held.gpui, 0);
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
    let Some((composition, gpui)) = layers()
        .1
        .get(&handle)
        .map(|held| (held.composition, held.gpui))
    else {
        return;
    };
    let inset = inset_of(gpui);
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
                    top: inset as f32,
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
        let (gpui, items) = {
            let mut layers = layers();
            let held = layers
                .1
                .get_mut(&handle)
                .ok_or("the top layer closed as it opened")?;
            held.top = Some(top.0);
            (held.gpui, held.items.clone())
        };
        // The still and the recording of the GPUI window take the layer above it.
        super::foreign_top::set_layer(gpui, top.0);
        // The layer follows each move and resize of the GPUI window; a listener of a layer that closed finds no layer.
        super::foreign_top::observe(
            gpui,
            Box::new(move |event| {
                if follows(event) {
                    replace(handle);
                }
            }),
        )?;
        place(handle, gpui, top.0, &items)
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

/// Places the layer top over the GPUI window gpui, stacks it directly above it, gives it the region of items, and reads whether
/// a compositing manager shows its alpha; without one the region is its bounding shape too.
fn place(handle: Handle, gpui: u32, top: u32, items: &[TopLayerItem]) -> Result<(), String> {
    super::foreign_top::cover(top, gpui)?;
    let composited = super::foreign_top::composited(top)?;
    let scale = super::foreign_top::scale(gpui)?;
    let rects: Vec<super::foreign_top::Rect> = region(items, scale, inset_of(gpui))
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
