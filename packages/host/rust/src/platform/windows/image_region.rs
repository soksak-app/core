//! The image regions of the surface hosts on Windows (docs/spec/native-surfaces.md#image-regions-on-windows). The view of a region is
//! a layered child window of the class `soksak-image-region` beside its surface host: a child of the parent of the host, directly above
//! the host. A child window of the host would compose over the opaque pixels of the host instead of the page below it, so the view is
//! no child of the host, and the host carries it instead: each region of the host is set again whenever the host sets its own window
//! region, when the host shows or hides, and when the host is raised, and the destruction of the host destroys its views. Call every
//! function on the UI thread, which owns the windows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use ::windows::Win32::Graphics::Gdi::{OffsetRgn, ScreenToClient};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE, GetWindow,
    GetWindowLongPtrW, HWND_TOP, IsWindowVisible, RegisterClassExW, SW_HIDE, SW_SHOWNA,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, WM_NCDESTROY,
    WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_VISIBLE,
};
use ::windows::core::{PCWSTR, w};

use super::super::ui_thread::error;
use super::{HOSTS, Region, cut, host_of, hwnd, report, scale_of, window_rect};
use crate::platform::{Handle, ImageReleased, Insets, Raster};

/// The class of the views of the image regions.
const CLASS: PCWSTR = w!("soksak-image-region");

/// The state of one image region.
struct ImageRegion {
    /// The surface host that carries the view.
    host: HWND,
    /// The receiver of the events of the region, kept for the keyboard of the region.
    _event: Box<dyn Fn(String)>,
    /// The receiver of the frames that a region in the lease mode stops holding, kept for the presentation.
    _released: ImageReleased,
    /// The placed insets of the region in CSS pixels of the page of the surface.
    insets: Insets,
    /// Whether the placement shows the region.
    wanted: bool,
    /// Whether the region was placed.
    placed: bool,
    /// Whether a dialog is open, which darkens the frame of the region.
    background: bool,
    /// The frame of the view in the pixels of its host, from its last placement: left, top, right, bottom.
    edges: [i32; 4],
}

thread_local! {
    /// The image regions that exist, by their view.
    static IMAGES: RefCell<HashMap<Handle, ImageRegion>> = RefCell::default();
}

/// The view of image, or an error that names what for a handle that names no region, such as a closed region.
fn image_of(image: Handle, what: &str) -> Result<HWND, String> {
    if IMAGES.with(|images| images.borrow().contains_key(&image)) {
        return Ok(hwnd(image));
    }
    Err(format!(
        "image region: {what}: {image:#x} is no image region"
    ))
}

/// The views of the regions that host carries.
fn views_of(host: HWND) -> Vec<HWND> {
    IMAGES.with(|images| {
        images
            .borrow()
            .iter()
            .filter(|(_, region)| region.host == host)
            .map(|(view, _)| hwnd(*view))
            .collect()
    })
}

/// Registers the class of the views once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("image region module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(view_procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "image region class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of a view: it forgets its region at its destruction.
unsafe extern "system" fn view_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCDESTROY {
        IMAGES.with(|images| images.borrow_mut().remove(&(window.0 as Handle)));
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The window after which SetWindowPos places a window directly above host: the window above host, or HWND_TOP when host is the top
/// window.
fn insert_above(host: HWND) -> HWND {
    // default: GetWindow fails for the top window, above which nothing lies.
    unsafe { GetWindow(host, GW_HWNDPREV) }.unwrap_or(HWND_TOP)
}

/// Creates the hidden view of an image region named name beside the surface host surface, directly above the host. event receives the
/// events of the region, and released, when it is given, the frames that a region in the lease mode stops holding.
pub fn create_image(
    surface: Handle,
    name: &str,
    event: Box<dyn Fn(String)>,
    released: ImageReleased,
) -> Result<Handle, String> {
    let host = host_of(surface, "image region: the surface")?;
    if name.is_empty() || name.contains('\0') {
        return Err(
            "image region: an image region needs a name without NUL and an event receiver".into(),
        );
    }
    register_class()?;
    let parent = HOSTS.with(|hosts| hosts.borrow()[&surface].parent);
    let instance =
        unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(|e| error("image region module", e))?;
    let refusal = |failure: String| {
        format!(
            "image region: the layered view beside the host {surface:#x}: {failure}; a layered child window needs the declaration of Windows 8 or later in the manifest of the application"
        )
    };
    let created = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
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
    .map_err(|e| refusal(e.to_string()))?;
    let fail = |failure: String| -> Result<Handle, String> {
        // The view that this function created is destroyed, and its window procedure forgets it.
        let _destroyed = unsafe { DestroyWindow(created) };
        Err(failure)
    };
    if unsafe { GetWindowLongPtrW(created, GWL_EXSTYLE) } & WS_EX_LAYERED.0 as isize == 0 {
        return fail(refusal("the system dropped WS_EX_LAYERED".into()));
    }
    let handle = created.0 as Handle;
    IMAGES.with(|images| {
        images.borrow_mut().insert(
            handle,
            ImageRegion {
                host,
                _event: event,
                _released: released,
                insets: Insets::default(),
                wanted: false,
                placed: false,
                background: false,
                edges: [0; 4],
            },
        )
    });
    if let Err(e) = unsafe {
        SetWindowPos(
            created,
            Some(insert_above(host)),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    } {
        return fail(error("image region order", e));
    }
    Ok(handle)
}

/// Places image at insets of its surface in CSS pixels, and shows it when visible is true and it has a pixel on each side while its
/// host shows.
pub fn place_image(image: Handle, insets: Insets, visible: bool) -> Result<(), String> {
    let view = image_of(image, "the place")?;
    if ![insets.left, insets.top, insets.right, insets.bottom]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err("image region: the insets of an image region are not finite".into());
    }
    let host = IMAGES.with(|images| {
        images.borrow_mut().get_mut(&image).map(|region| {
            region.insets = insets;
            region.wanted = visible;
            region.placed = true;
            region.host
        })
    });
    match host {
        Some(host) => carry(host, view),
        None => image_of(image, "the place").map(|_| ()),
    }
}

/// Sets each image region of host again from the place, the show and the cut of host.
pub(super) fn carry_all(host: HWND) -> Result<(), String> {
    let failures: Vec<String> = views_of(host)
        .into_iter()
        .filter_map(|view| carry(host, view).err())
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

/// Places each image view of host directly above it, after a raise of host.
pub(super) fn raise_all(host: HWND) -> Result<(), String> {
    for view in views_of(host) {
        unsafe {
            SetWindowPos(
                view,
                Some(insert_above(host)),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        }
        .map_err(|e| error("image region order", e))?;
    }
    Ok(())
}

/// Destroys the views of the regions that host carries, at the destruction of host.
pub(super) fn close_all(host: HWND) {
    for view in views_of(host) {
        if let Err(e) = unsafe { DestroyWindow(view) } {
            report(error(
                &format!(
                    "image region: the close of {:#x} with its host",
                    view.0 as Handle
                ),
                e,
            ));
        }
    }
}

/// Places view at the insets of its region in the frame of host, gives it the cut of host as its window region, and shows it when the
/// region is wanted, has a pixel on each side and host shows.
fn carry(host: HWND, view: HWND) -> Result<(), String> {
    let Some((insets, wanted, placed)) = IMAGES.with(|images| {
        images
            .borrow()
            .get(&(view.0 as Handle))
            .map(|region| (region.insets, region.wanted, region.placed))
    }) else {
        return Ok(());
    };
    if !placed {
        return Ok(());
    }
    let parent = HOSTS.with(|hosts| hosts.borrow().get(&(host.0 as Handle)).map(|h| h.parent));
    let Some(parent) = parent else {
        return Err(format!(
            "image region: {:#x} is no surface host",
            host.0 as Handle
        ));
    };
    let frame = window_rect(host)?;
    let scale = scale_of(parent)?;
    let size = (frame.right - frame.left, frame.bottom - frame.top);
    let inset = |value: f64| (value * scale).round() as i32;
    let left = inset(insets.left);
    let top = inset(insets.top);
    let right = (size.0 - inset(insets.right)).max(left);
    let bottom = (size.1 - inset(insets.bottom)).max(top);
    let mut at = POINT {
        x: frame.left,
        y: frame.top,
    };
    if !unsafe { ScreenToClient(parent, &mut at) }.as_bool() {
        return Err(error(
            &format!(
                "image region: the place of the host {:#x}",
                host.0 as Handle
            ),
            ::windows::core::Error::from_thread(),
        ));
    }
    unsafe {
        SetWindowPos(
            view,
            None,
            at.x + left,
            at.y + top,
            right - left,
            bottom - top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| {
        error(
            &format!("image region: the frame of {:#x}", view.0 as Handle),
            e,
        )
    })?;
    IMAGES.with(|images| {
        if let Some(region) = images.borrow_mut().get_mut(&(view.0 as Handle)) {
            region.edges = [left, top, right, bottom];
        }
    });
    // The cut starts as the frame of the view in the pixels of the host, so the window region of the view lies within the view.
    let region = Region::new(left, top, right, bottom)?;
    cut(host, &region, size)?;
    // OffsetRgn answers the kind of the region, ERROR only for an invalid region, which this one is not.
    let _kind = unsafe { OffsetRgn(region.0, -left, -top) };
    region.give(view)?;
    let host_shown = unsafe { GetWindowLongPtrW(host, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
    let shows = wanted && right - left >= 1 && bottom - top >= 1 && host_shown;
    let shown = unsafe { GetWindowLongPtrW(view, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
    if shows != shown {
        // ShowWindow answers whether the window was visible before, not a failure.
        let _was_shown = unsafe { ShowWindow(view, if shows { SW_SHOWNA } else { SW_HIDE }) };
    }
    Ok(())
}

/// The size of the view of a placed region in pixels and the scale of its window, or None for a region that is not placed or has no
/// pixel on a side.
pub fn image_raster(image: Handle) -> Result<Option<Raster>, String> {
    image_of(image, "the raster")?;
    let (host, placed, [left, top, right, bottom]) = IMAGES.with(|images| {
        let images = images.borrow();
        let region = &images[&image];
        (region.host, region.placed, region.edges)
    });
    let parent = HOSTS.with(|hosts| hosts.borrow().get(&(host.0 as Handle)).map(|h| h.parent));
    let Some(parent) = parent else {
        return Err(format!(
            "image region: {:#x} is no surface host",
            host.0 as Handle
        ));
    };
    let scale = scale_of(parent)?;
    if !placed || right - left < 1 || bottom - top < 1 {
        return Ok(None);
    }
    Ok(Some(Raster {
        width: (right - left) as u32,
        height: (bottom - top) as u32,
        scale,
    }))
}

/// Whether the surface host of image has a pixel on each side.
pub fn image_surface_placed(image: Handle) -> Result<bool, String> {
    image_of(image, "the surface place")?;
    let host = IMAGES.with(|images| images.borrow()[&image].host);
    let frame = window_rect(host)?;
    Ok(frame.right - frame.left >= 1 && frame.bottom - frame.top >= 1)
}

/// Sets the background state of image, which darkens its frame while a dialog is open.
pub fn set_image_background(image: Handle, enabled: bool) -> Result<(), String> {
    image_of(image, "the background")?;
    IMAGES.with(|images| {
        if let Some(region) = images.borrow_mut().get_mut(&image) {
            region.background = enabled;
        }
    });
    Ok(())
}

/// The facts of image as the JSON of the other systems: its frame in the page of its surface, its show, placement, scale, focus and
/// background state, and the bounds and scale of its layer.
pub fn image_facts(image: Handle) -> Result<String, String> {
    let view = image_of(image, "the facts")?;
    let (host, placed, background, [left, top, right, bottom]) = IMAGES.with(|images| {
        let images = images.borrow();
        let region = &images[&image];
        (region.host, region.placed, region.background, region.edges)
    });
    let Some((parent, frame)) = HOSTS.with(|hosts| {
        hosts
            .borrow()
            .get(&(host.0 as Handle))
            .map(|h| (h.parent, h.frame))
    }) else {
        return Err(format!(
            "image region: {:#x} is no surface host",
            host.0 as Handle
        ));
    };
    let scale = scale_of(parent)?;
    let visible = unsafe { IsWindowVisible(view) }.as_bool();
    let focused = unsafe { GetFocus() } == view;
    let width = f64::from(right - left) / scale;
    let height = f64::from(bottom - top) / scale;
    Ok(format!(
        r#"{{"frame":{{"x":{:.1},"y":{:.1},"width":{width:.1},"height":{height:.1}}},"visible":{visible},"placed":{placed},"surfaceScale":{scale:.2},"focused":{focused},"blurred":{background},"layer":{{"bounds":{{"x":0,"y":0,"width":{width:.1},"height":{height:.1}}},"contentsScale":{scale:.2}}},"error":null}}"#,
        frame[0] + f64::from(left) / scale,
        frame[1] + f64::from(top) / scale,
    ))
}

/// Destroys the view of image.
pub fn close_image(image: Handle) -> Result<(), String> {
    let view = image_of(image, "the close")?;
    unsafe { DestroyWindow(view) }
        .map_err(|e| error(&format!("image region: the close of {image:#x}"), e))
}

#[cfg(test)]
#[path = "image_region_test.rs"]
mod tests;
