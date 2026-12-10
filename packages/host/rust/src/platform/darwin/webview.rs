//! Placement, opacity, resize notification, order and corners of native webviews.
//!
//! A modal is drawn by a separate webview, and a webview is a rectangle. To round the corners, the native library sets the
//! corner radius on the CALayer of the NSView so that the view is clipped (modalViewConfigure of host_api_webview.h). The content
//! behind the modal is visible at the clipped corners. No transparency or private interface is used.

use std::ffi::{CStr, c_char, c_void};

use crate::framework::PlatformWebview;

use super::super::{DOMOverlay, Handle, WindowOverlay, visible_window_overlay_rects};

type FileDropEvent = extern "C" fn(*mut c_void, *const c_char);
type FileDropRelease = extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn sp_window_file_drop(
        main_webview: *mut c_void,
        event: FileDropEvent,
        release: FileDropRelease,
        context: *mut c_void,
    ) -> bool;
    fn sp_webview_set_appearance(view: *mut c_void, dark: bool) -> bool;
    fn sp_webview_collect_garbage(view: *mut c_void) -> bool;
    fn sp_webview_render_occluded(view: *mut c_void, render: bool) -> bool;
    fn sp_window_composition(window: *mut c_void) -> *mut c_void;
    fn sp_surface_create(view: *mut c_void) -> *mut c_void;
    fn sp_surface_close(surface: *mut c_void);
    fn sp_surface_set_layer(surface: *mut c_void, layer: i32);
    fn sp_surface_raise(surface: *mut c_void);
    fn main_view_retain(view: *mut c_void);
    fn main_view_release(view: *mut c_void);
    fn webviewSetFrame(view: *mut c_void, x: f64, y: f64, width: f64, height: f64);
    fn sp_surface_set_window_overlays(window: *mut c_void, rects: *const f64, count: usize);
    fn sp_window_dialog_background(window: *mut c_void, enabled: bool, radius: f64) -> bool;
}

/// Creates a surface in the window composition of the window.
pub fn create_surface(window: Handle) -> Result<Handle, String> {
    let composition = unsafe { sp_window_composition(window as *mut c_void) };
    if composition.is_null() {
        return Err("the window has no registered main webview".into());
    }
    let surface = unsafe { sp_surface_create(composition) } as Handle;
    if surface == 0 {
        Err("cannot create SurfaceHost".into())
    } else {
        Ok(surface)
    }
}

/// Gives the surface host the layer of the seat of its surface, which orders it among the hosts of its container.
pub fn set_surface_layer(surface: Handle, layer: u8) {
    unsafe { sp_surface_set_layer(surface as *mut c_void, i32::from(layer)) }
}

/// Puts the surface host at the top of its layer among the hosts of its container.
pub fn raise_surface(surface: Handle) {
    // SAFETY: surface is a handle of create_surface, and the caller runs on the main thread.
    unsafe { sp_surface_raise(surface as *mut c_void) }
}

/// Keeps view alive until release_view.
pub fn retain_view(view: Handle) {
    // SAFETY: view is a surface host or a web view of the library, which the library retains on the main thread.
    unsafe { main_view_retain(view as *mut c_void) }
}

/// Ends a retain_view of view.
pub fn release_view(view: Handle) {
    // SAFETY: view is a view that retain_view retained.
    unsafe { main_view_release(view as *mut c_void) }
}

pub fn close_surface(surface: Handle) {
    unsafe { sp_surface_close(surface as *mut c_void) }
}

pub fn place_surface(surface: Handle, x: f64, y: f64, w: f64, h: f64) {
    unsafe { webviewSetFrame(surface as *mut c_void, x, y, w, h) }
}

pub fn surface_frame(surface: Handle) -> [f64; 4] {
    unsafe extern "C" {
        fn webviewGetFrame(view: *mut c_void, rect: *mut f64);
    }
    let mut rect = [0.0; 4];
    unsafe { webviewGetFrame(surface as *mut c_void, rect.as_mut_ptr()) };
    rect
}

pub fn set_surface_hidden_handle(surface: Handle, hidden: bool) {
    unsafe extern "C" {
        fn webviewSetSurfaceHidden(view: *mut c_void, hidden: bool);
    }
    unsafe { webviewSetSurfaceHidden(surface as *mut c_void, hidden) }
}

pub fn focus_surface(surface: Handle) {
    unsafe extern "C" {
        fn sp_surface_focus(surface: *mut c_void);
    }
    unsafe { sp_surface_focus(surface as *mut c_void) }
}

pub fn focus_surface_for_region(surface: Handle) {
    unsafe extern "C" {
        fn sp_surface_focus_for_region(surface: *mut c_void);
    }
    unsafe { sp_surface_focus_for_region(surface as *mut c_void) }
}

pub fn focus_workbench(window: Handle) {
    unsafe extern "C" {
        fn sp_window_focus_workbench(window: *mut c_void);
    }
    unsafe { sp_window_focus_workbench(window as *mut c_void) }
}

pub fn keys_decided(window: Handle) {
    unsafe extern "C" {
        fn sp_window_keys_decided(window: *mut c_void);
    }
    unsafe { sp_window_keys_decided(window as *mut c_void) }
}

pub fn keys_page_ended(window: Handle) {
    unsafe extern "C" {
        fn sp_window_keys_page_ended(window: *mut c_void);
    }
    unsafe { sp_window_keys_page_ended(window as *mut c_void) }
}

pub fn keyboard_after_modal(window: Handle) {
    unsafe extern "C" {
        fn sp_window_keyboard_after_modal(window: *mut c_void, closing: *mut c_void) -> bool;
    }
    // The modal left the window before this call, so no closing modal is named.
    unsafe { sp_window_keyboard_after_modal(window as *mut c_void, std::ptr::null_mut()) };
}

pub fn modal_hold(window: Handle) {
    unsafe extern "C" {
        fn sp_window_modal_hold(window: *mut c_void);
    }
    unsafe { sp_window_modal_hold(window as *mut c_void) }
}

pub fn modal_hold_end(window: Handle) {
    unsafe extern "C" {
        fn sp_window_modal_hold_end(window: *mut c_void);
    }
    unsafe { sp_window_modal_hold_end(window as *mut c_void) }
}

pub fn set_surface_alpha_handle(surface: Handle, alpha: f64) {
    unsafe extern "C" {
        fn webviewSetSurfaceAlpha(view: *mut c_void, alpha: f64);
    }
    unsafe { webviewSetSurfaceAlpha(surface as *mut c_void, alpha) }
}

pub fn set_main_appearance(view: &PlatformWebview, dark: bool) -> Result<(), String> {
    let view = view.inner();
    if !unsafe { sp_webview_set_appearance(view, dark) } {
        return Err("requested app appearance is unavailable".into());
    }
    Ok(())
}

/// With render, keeps the document of the webview shown and its rendering running while its window is occluded; without,
/// gives the webview back the occlusion detection of WebKit.
pub fn render_occluded(view: &PlatformWebview, render: bool) -> Result<(), String> {
    if unsafe { sp_webview_render_occluded(view.inner(), render) } {
        Ok(())
    } else {
        Err("this WebKit cannot render a webview while its window is occluded".into())
    }
}

pub fn collect_garbage(view: &PlatformWebview) -> Result<(), String> {
    if unsafe { sp_webview_collect_garbage(view.inner()) } {
        Ok(())
    } else {
        Err("the JavaScript garbage collection request is unavailable".into())
    }
}

/// The function that receives the files dropped on the file drop view of the window. It stays alive while the native
/// view uses it, and it is released when the view returns it with file_drop_release.
struct FileDropReceiver(Box<dyn Fn(String)>);

extern "C" fn file_drop_release(context: *mut c_void) {
    drop(unsafe { Box::from_raw(context as *mut FileDropReceiver) });
}

extern "C" fn file_drop_callback(context: *mut c_void, json: *const c_char) {
    let receiver = unsafe { &*(context as *const FileDropReceiver) };
    let json = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    (receiver.0)(json);
}

/// Receives the files dropped on the window of the main webview with receive. Call it on the main thread.
pub fn file_drop(main: Handle, receive: Box<dyn Fn(String)>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(FileDropReceiver(receive)));
    if unsafe {
        sp_window_file_drop(
            main as *mut c_void,
            file_drop_callback,
            file_drop_release,
            receiver as *mut c_void,
        )
    } {
        Ok(())
    } else {
        drop(unsafe { Box::from_raw(receiver) });
        Err("the main webview has no window composition for file drops".into())
    }
}

/// Blurs the drawing of the framework below the composition of window while its dialog state is open. A window whose composition
/// holds a main web view answers false and stays unchanged, because its page blurs itself.
pub fn set_window_dialog_background(window: Handle, enabled: bool, radius: f64) {
    // SAFETY: window is the NSWindow of an open window, and the caller runs on the main thread.
    unsafe { sp_window_dialog_background(window as *mut c_void, enabled, radius) };
}

/// Gives the visible window overlays to the window composition of window.
pub fn set_window_overlays(window: Handle, overlays: &[WindowOverlay]) {
    let values = visible_window_overlay_rects(overlays);
    unsafe {
        sp_surface_set_window_overlays(window as *mut c_void, values.as_ptr(), values.len() / 5)
    }
}

/// Applies a corner radius of radius logical pixels with modalViewConfigure of the library, which the Go host of macOS calls for a
/// modal.
pub fn corners(webview: &PlatformWebview, radius: f64) {
    unsafe extern "C" {
        fn modalViewConfigure(view: *mut c_void, title: *const c_char, radius: f64);
    }
    // SAFETY: the inner pointer is the WKWebView of the web view; the library gives it no title for a null title.
    unsafe { modalViewConfigure(webview.inner(), std::ptr::null(), radius) }
}

/// Converts window coordinates into the parent coordinates of the native view and places it.
pub fn place(webview: &PlatformWebview, x: f64, y: f64, w: f64, h: f64) {
    unsafe extern "C" {
        fn webviewSetFrame(view: *mut c_void, x: f64, y: f64, w: f64, h: f64);
    }
    unsafe { webviewSetFrame(webview.inner().cast(), x, y, w, h) }
}

/// The values of the native overlay call: five per overlay, the left, top, right and bottom insets and then 1 when visible or 0 when not.
fn overlay_values(overlays: &[DOMOverlay]) -> Vec<f64> {
    let mut values = Vec::with_capacity(overlays.len() * 5);
    for overlay in overlays {
        values.extend_from_slice(&[
            overlay.insets.left,
            overlay.insets.top,
            overlay.insets.right,
            overlay.insets.bottom,
            if overlay.visible { 1.0 } else { 0.0 },
        ]);
    }
    values
}

pub fn overlays(surface: Handle, overlays: &[DOMOverlay]) {
    unsafe extern "C" {
        fn webviewSetSurfaceOverlays(view: *mut c_void, values: *const f64, count: usize);
    }
    let values = overlay_values(overlays);
    unsafe { webviewSetSurfaceOverlays(surface as *mut c_void, values.as_ptr(), overlays.len()) }
}

#[cfg(test)]
#[path = "webview_overlay_test.rs"]
mod overlay_test;

/// Raises the webview above the other views of its parent with surfaceRaise of the library.
pub fn raise(webview: &PlatformWebview) {
    unsafe extern "C" {
        fn surfaceRaise(view: *mut c_void);
    }
    // SAFETY: the inner pointer is the WKWebView of the web view; the library raises it on the main thread.
    unsafe { surfaceRaise(webview.inner()) }
}

/// Raises the webview and makes it the first responder of its window with modalViewFocus of the library, which the Go host of
/// macOS calls for a modal. The library writes a web view outside a window and a window that keeps the keyboard to the application
/// log, as the Linux library writes them.
pub fn focus(webview: &PlatformWebview) {
    unsafe extern "C" {
        fn modalViewFocus(view: *mut c_void, take: std::ffi::c_int);
    }
    // SAFETY: the inner pointer is the WKWebView of the web view; the library moves the keyboard on the main thread.
    unsafe { modalViewFocus(webview.inner(), 1) }
}

/// Returns the address of the view that the webview draws. It is compared with the view addresses of the input chain to
/// identify the webview.
pub fn id(webview: &PlatformWebview) -> Handle {
    webview.inner() as Handle
}
