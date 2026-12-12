//! The top layer of a GPUI window on macOS ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)): the content
//! view of a second GPUI window of kind `PopUp` with a transparent background, opened unshown, which the native library moves into
//! the window above its composition (`sp_top_view_adopt` of `top_view.h`). The view keeps its GPUI window, which draws it and
//! takes its input; its hit test takes only the points of its items, so a press outside them goes to the composition or to the
//! view of GPUI below. The view follows the size of the content view, so the layer needs no observation of the window, and Core
//! Animation blends it over the composition. GPUI draws a view only while its NSWindow states the occlusion Visible and measures it
//! in that NSWindow (gpui-pre-macos 0.3.15 window.rs), which a window opened unshown never does, and a window shown and then ordered
//! out stops its display link at once; so the adoption makes the unshown window state the view and the occlusion, screen, scale and
//! pointer of the window that holds it, and asks the view for display, whose frame starts the display link. The adapter gives the
//! layer to the host library through `soksak_host::top_layer::provide`.

use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::sync::{Mutex, OnceLock};

use gpui_kit as gpui;
use gpui::AppContext as _;
use soksak_host::platform::{Handle, TopLayerPlatform};
use soksak_host::top_layer::TopLayerItem;

unsafe extern "C" {
    fn sp_top_view_adopt(window: *mut c_void, view: *mut c_void, error: *mut *mut c_char) -> i32;
    fn sp_top_view_set_items(view: *mut c_void, items: *const f64, count: usize);
    fn sp_top_view_remove(view: *mut c_void);
    fn free(pointer: *mut c_void);
}

/// numbers returns the five numbers of each item that takes input, which `sp_top_view_set_items` takes for the hit test of the view:
/// x, y, width, height and the corner radius, in points from the top left of the content view, which is the top left of the window
/// content on macOS (top inset 0). GPUI draws every item in the view.
fn numbers(items: &[TopLayerItem]) -> Vec<f64> {
    soksak_host::top_layer::input_area(items)
        .iter()
        .flat_map(|item| {
            [
                item.rect.x,
                item.rect.y,
                item.rect.w,
                item.rect.h,
                item.radius,
            ]
        })
        .collect()
}

/// The layer of one window: the NSWindow of the window, its items, and, once GPUI opened it, the view of the layer and its GPUI
/// window.
struct Layer {
    window: usize,
    items: Vec<TopLayerItem>,
    view: Option<usize>,
    gpui: Option<gpui::AnyWindowHandle>,
    opening: bool,
}

/// The layers by their handle, which counts from 1.
static LAYERS: OnceLock<Mutex<(Handle, HashMap<Handle, Layer>)>> = OnceLock::new();

fn layers() -> std::sync::MutexGuard<'static, (Handle, HashMap<Handle, Layer>)> {
    crate::frontend::locked(LAYERS.get_or_init(Default::default), "top layers")
}

/// The top layer of the GPUI windows of the macOS implementation.
pub(crate) struct DarwinTopLayer;

impl TopLayerPlatform for DarwinTopLayer {
    /// Opens the layer of the window, whose NSWindow is window, in a later turn of the main thread, where GPUI opens windows, and
    /// returns its handle at once; the items given before the layer opened are set when it opens.
    fn create_top_layer(&self, window: Handle) -> Result<Handle, String> {
        let handle = {
            let mut layers = layers();
            layers.0 += 1;
            let handle = layers.0;
            layers.1.insert(
                handle,
                Layer {
                    window: window as usize,
                    items: Vec::new(),
                    view: None,
                    gpui: None,
                    opening: true,
                },
            );
            handle
        };
        if let Err(error) =
            crate::service::post(Box::new(move |cx: &mut gpui::App| open(handle, cx)))
        {
            layers().1.remove(&handle);
            return Err(error);
        }
        Ok(handle)
    }

    /// Gives the view of the layer the items, on the main thread, where AppKit asks its hit test.
    fn set_top_layer_items(&self, layer: Handle, items: &[TopLayerItem]) -> Result<(), String> {
        let (step, view, gpui) = {
            let mut layers = layers();
            let held = layers.1.get_mut(&layer).ok_or("the top layer is closed")?;
            held.items = items.to_vec();
            let step = next_step(held.view.is_some(), held.opening, held.items.is_empty());
            if step == Step::Open {
                held.opening = true;
            }
            (step, held.view, held.gpui)
        };
        match step {
            Step::Release => {
                let (Some(view), Some(gpui)) = (view, gpui) else {
                    return Err("the top layer view has no GPUI window".to_string());
                };
                remove_view(view, gpui)?;
                let mut layers = layers();
                if let Some(held) = layers.1.get_mut(&layer) {
                    held.view = None;
                    held.gpui = None;
                }
            }
            Step::Open => {
                if let Err(error) =
                    crate::service::post(Box::new(move |cx: &mut gpui::App| open(layer, cx)))
                {
                    if let Some(held) = layers().1.get_mut(&layer) {
                        held.opening = false;
                    }
                    return Err(error);
                }
            }
            Step::Keep => {
                if let Some(view) = view {
                    let numbers = numbers(items);
                    crate::service::post(Box::new(move |_: &mut gpui::App| {
                        // SAFETY: the view lives in its window until the destruction, which runs on this thread after this task.
                        unsafe {
                            sp_top_view_set_items(view as *mut c_void, numbers.as_ptr(), numbers.len() / 5)
                        }
                    }))?;
                }
            }
        }
        Ok(())
    }

    /// Core Animation blends the view of the layer over the composition.
    fn top_layer_blended(&self, _layer: Handle) -> bool {
        true
    }

    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String> {
        let Some(held) = layers().1.remove(&layer) else {
            return Ok(());
        };
        if let (Some(view), Some(gpui)) = (held.view, held.gpui) {
            remove_view(view, gpui)?;
        }
        Ok(())
    }
}

/// Removes the adopted view and its GPUI window on the main thread.
fn remove_view(view: usize, gpui: gpui::AnyWindowHandle) -> Result<(), String> {
    crate::service::post(Box::new(move |cx: &mut gpui::App| {
        // SAFETY: the view is alive in the GPUI window that holds it until the removal below.
        unsafe { sp_top_view_remove(view as *mut c_void) };
        // default: a layer that already ended needs no removal.
        let _ = gpui.update(cx, |_, window, _| window.remove_window());
    }))
}

/// The resource operation for a layer after an item update or an open completes.
#[derive(Debug, Eq, PartialEq)]
enum Step {
    Open,
    Release,
    Keep,
}

/// Decides whether the platform resources need to open, release, or remain for the current layer state.
fn next_step(view_present: bool, opening: bool, items_empty: bool) -> Step {
    match (view_present, opening, items_empty) {
        (true, _, true) => Step::Release,
        (false, false, false) => Step::Open,
        _ => Step::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, next_step};

    // contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
    #[test]
    fn empty_items_with_a_view_release_the_layer_window() {
        assert_eq!(next_step(true, false, true), Step::Release);
    }

    // contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
    #[test]
    fn items_without_a_view_or_pending_open_open_the_layer_window() {
        assert_eq!(next_step(false, false, false), Step::Open);
    }

    // contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
    #[test]
    fn items_during_an_open_keep_the_pending_window() {
        assert_eq!(next_step(false, true, false), Step::Keep);
    }

    // contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
    #[test]
    fn empty_items_without_a_view_keep_the_layer_closed() {
        assert_eq!(next_step(false, false, true), Step::Keep);
    }
}

/// Opens the unshown GPUI window of the layer handle, unless the layer closed meanwhile, moves its view into the window of the
/// layer and gives it the items given so far.
fn open(handle: Handle, cx: &mut gpui::App) {
    let Some(window) = layers().1.get(&handle).map(|held| held.window) else {
        return;
    };
    let opened = cx
        .open_window(
            gpui::WindowOptions {
                kind: gpui::WindowKind::PopUp,
                focus: false,
                show: false,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: gpui::WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            |gpui_window, cx| {
                let content = match content_of(window, gpui_window, cx) {
                    Ok(content) => Some(content),
                    Err(error) => {
                        soksak_host::application_log::log_error("top layer", error);
                        None
                    }
                };
                cx.new(|_| crate::Shell {
                    content,
                    top: 0.,
                    ..Default::default()
                })
            },
        )
        .map_err(|error| format!("open the top layer: {error}"))
        .and_then(|gpui_window| {
            let view = gpui_window
                .update(cx, |_, gpui_window, _| super::ns_view_of(gpui_window))
                .map_err(|_| "the top layer ended before it opened".to_string())??;
            Ok((gpui::AnyWindowHandle::from(gpui_window), view))
        });
    let placed = opened.and_then(|(gpui_window, view)| {
        adopt(window, view)?;
        let items = {
            let mut layers = layers();
            let held = layers
                .1
                .get_mut(&handle)
                .ok_or("the top layer closed as it opened")?;
            held.view = Some(view as usize);
            held.gpui = Some(gpui_window);
            held.opening = false;
            let step = next_step(true, held.opening, held.items.is_empty());
            (step, held.items.clone())
        };
        let numbers = numbers(&items.1);
        // SAFETY: the view lies in the window, on the main thread, which runs this task.
        unsafe { sp_top_view_set_items(view, numbers.as_ptr(), numbers.len() / 5) };
        if items.0 == Step::Release {
            let gpui_window = {
                let mut layers = layers();
                let held = layers.1.get_mut(&handle).expect("the top layer was just set");
                held.view = None;
                held.gpui.take().expect("the GPUI window was just set")
            };
            remove_view(view as usize, gpui_window)?;
        }
        Ok(())
    });
    if let Err(error) = placed {
        if let Some(held) = layers().1.get_mut(&handle) {
            held.opening = false;
        }
        soksak_host::application_log::log_error("top layer", error);
    }
}

/// Moves view into the NSWindow window above its composition (`sp_top_view_adopt`).
fn adopt(window: usize, view: *mut c_void) -> Result<(), String> {
    let mut error = std::ptr::null_mut();
    // SAFETY: window is the live NSWindow of the layer and view the content view of the GPUI window of the layer, on the main
    // thread; the library writes the error when it returns 0.
    if unsafe { sp_top_view_adopt(window as *mut c_void, view, &mut error) } == 1 {
        return Ok(());
    }
    if error.is_null() {
        return Err("top layer: the native library gave no error text".to_string());
    }
    // SAFETY: the library gives a NUL-terminated text that it allocated with malloc, which is freed once here.
    let text = unsafe { std::ffi::CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    Err(format!("top layer: {text}"))
}

/// The view of the top layer that the workbench of the window whose host window is window builds, for the root of the layer.
fn content_of(
    window: usize,
    gpui_window: &mut gpui::Window,
    cx: &mut gpui::App,
) -> Result<gpui::AnyView, String> {
    let record = crate::frontend::windows_of_host(window)
        .ok_or("the top layer belongs to no window of the host")?;
    let workbench = crate::workbench::current()?;
    let window =
        crate::app().window_of(std::sync::Arc::new(crate::frontend::Frontend::new(record)));
    workbench.top_layer(&window, gpui_window, cx)
}
