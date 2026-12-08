//! The identity of a web view in the input chain of a window, the appearance and the file drop of the main web view, the keyboard
//! of the workbench and the surface hosts of a window (host_api_webview.h).

use std::ffi::{CStr, c_char, c_void};

use crate::framework::PlatformWebview;

use super::super::{DOMOverlay, Handle, WindowOverlay, visible_window_overlay_rects};

unsafe extern "C" {
    fn windowFileDrop(main: *mut c_void, context: usize) -> bool;
    fn main_sp_window_focus_workbench(window: usize);
    fn main_sp_window_keys_decided(window: usize);
    fn main_sp_window_keys_page_ended(window: usize);
    fn main_sp_window_modal_hold(window: usize);
    fn main_sp_window_modal_hold_end(window: usize);
    fn main_sp_window_keyboard_after_modal(window: *mut c_void, closing: *mut c_void) -> bool;
    fn main_sp_window_focus_webview(view: *mut c_void, error: *mut *mut c_char) -> bool;
    fn main_sp_webview_place(
        view: *mut c_void,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        error: *mut *mut c_char,
    ) -> bool;
    fn main_sp_webview_raise(view: *mut c_void, error: *mut *mut c_char) -> bool;
    fn main_sp_webview_round_corners(
        view: *mut c_void,
        radius: f64,
        error: *mut *mut c_char,
    ) -> bool;
    fn main_sp_webview_ignore_page_focus(view: *mut c_void, error: *mut *mut c_char) -> bool;
    fn main_webviewInputRegister(view: *mut c_void) -> *mut c_char;
    fn main_webviewInputUnregister(view: *mut c_void);
    fn main_sp_webview_render_occluded(
        view: *mut c_void,
        render: bool,
        error: *mut *mut c_char,
    ) -> bool;
    fn main_sp_window_main_webview(window: usize) -> *mut c_void;
    fn nativeWindowConfigureMain(window: usize, dark: bool) -> bool;
    fn main_sp_surface_create(window: usize) -> *mut c_void;
    fn main_sp_surface_close(surface: *mut c_void);
    fn main_sp_surface_set_layer(surface: *mut c_void, layer: i32);
    fn main_sp_surface_raise(surface: *mut c_void);
    fn main_view_retain(view: *mut c_void);
    fn main_view_release(view: *mut c_void);
    fn main_sp_surface_focus(surface: *mut c_void);
    fn main_sp_surface_focus_for_region(surface: *mut c_void);
    fn main_sp_surface_set_window_overlays(window: usize, rects: *const f64, count: usize);
    fn main_webviewSetFrame(view: *mut c_void, x: f64, y: f64, width: f64, height: f64);
    fn main_webviewGetFrame(view: *mut c_void, out: *mut f64);
    fn main_webviewSetSurfaceHidden(view: *mut c_void, hidden: bool);
    fn main_webviewSetSurfaceAlpha(view: *mut c_void, alpha: f64);
    fn main_webviewSetSurfaceOverlays(view: *mut c_void, values: *const f64, count: usize);
    fn main_sp_webview_collect_garbage(view: *mut c_void) -> bool;
    fn main_sp_webview_observe_process_end(
        view: usize,
        ended: extern "C" fn(*mut c_void, *const c_char),
        release: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) -> bool;
}

/// Returns the address of the `WebKitWebView` widget of the web view, the widget to which GTK gives the input of the web view.
/// It is compared with the widget addresses of the input chain to identify the web view.
pub fn id(webview: &PlatformWebview) -> Handle {
    webview.inner() as Handle
}

/// Applies the light or the dark appearance to the main web view through the configuration of its window
/// (nativeWindowConfigureMain). GTK 3 has one theme for the windows of a process, the `GtkSettings` of the screen, from which
/// WebKitGTK derives `prefers-color-scheme` of its pages, so the appearance applies to every window of the process
/// (docs/spec/hosts.md#linux-state).
pub fn set_main_appearance(view: &PlatformWebview, dark: bool) -> Result<(), String> {
    let window = view.ns_window() as usize;
    // SAFETY: window is the address of the GtkWindow of the web view.
    let main = unsafe { main_sp_window_main_webview(window) };
    if main != view.inner() {
        return Err("the web view is not the registered main web view of its window".into());
    }
    // SAFETY: window is the address of the GtkWindow of the web view.
    if !unsafe { nativeWindowConfigureMain(window, dark) } {
        return Err("the window has no registered main web view".into());
    }
    Ok(())
}

/// Sends the JavaScript garbage collection request to the web process of the web view, which runs a full collection before it
/// handles a later message of the web view. The library writes the reason of a refusal, and a failure of the request in the web
/// process, to the application log.
pub fn collect_garbage(view: &PlatformWebview) -> Result<(), String> {
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    if unsafe { main_sp_webview_collect_garbage(view.inner()) } {
        Ok(())
    } else {
        Err("the JavaScript garbage collection request is refused: the application log states the reason".into())
    }
}

/// The function that receives the files dropped on the main web view. It stays alive while the library uses it, and the library
/// returns it through the host callback file_drop_released.
struct FileDropReceiver(Box<dyn Fn(String)>);

/// Gives the JSON of the files dropped on the main web view to receive; the library delivers them through the host callback
/// file_dropped and releases receive through file_drop_released.
pub fn file_drop(main: Handle, receive: Box<dyn Fn(String)>) -> Result<(), String> {
    let receiver = Box::into_raw(Box::new(FileDropReceiver(receive)));
    // SAFETY: main is the address of the main web view, and the library holds the context until it releases it.
    if unsafe { windowFileDrop(main as *mut c_void, receiver as usize) } {
        Ok(())
    } else {
        // SAFETY: the library refused the context, so it holds no reference to it.
        drop(unsafe { Box::from_raw(receiver) });
        Err("the main web view has no window for file drops".into())
    }
}

/// The callback file_dropped: gives the JSON of the dropped files to the receiver of the context.
pub extern "C" fn dropped(context: usize, json: *mut c_char) {
    // SAFETY: the context is a receiver of file_drop that the library has not released.
    let receiver = unsafe { &*(context as *const FileDropReceiver) };
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    let json = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    (receiver.0)(json);
}

/// The callback file_drop_released: releases the receiver of the context.
pub extern "C" fn released(context: usize) {
    // SAFETY: the library releases each context of file_drop once.
    drop(unsafe { Box::from_raw(context as *mut FileDropReceiver) });
}

/// Gives the keyboard of window to the workbench, or records the move while a modal holds the keyboard.
pub fn focus_workbench(window: Handle) {
    // SAFETY: window is the GtkWindow of the framework, which the library checks before it uses it.
    unsafe { main_sp_window_focus_workbench(window) }
}

/// Gives the keys of window that waited for the decision of its workbench.
pub fn keys_decided(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_keys_decided(window) }
}

/// Gives the keys of window that waited for the decision of its workbench, which ended with its page.
pub fn keys_page_ended(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_keys_page_ended(window) }
}

/// Returns the keyboard of window to the last move after its modal closed. The host calls it on the main thread, as the macOS
/// module calls the function of the same name; the main_ entry point runs the library function at once on that thread.
pub fn keyboard_after_modal(window: Handle) {
    // The answer false tells that another modal holds the keyboard, which then keeps it; that is the state the call asks about,
    // not a failure. The modal left the window before this call, so no closing modal is named.
    // SAFETY: as in focus_workbench; the library checks the window on the main thread.
    unsafe { main_sp_window_keyboard_after_modal(window as *mut c_void, std::ptr::null_mut()) };
}

/// Gives the keyboard of the window of the web view to the web view, as the host does for a modal web view that takes it. Call it
/// on the main thread, as the macOS module calls the function of the same name; the main_ entry point runs the library function
/// at once on that thread.
pub fn focus(webview: &PlatformWebview) -> Result<(), String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let focused = unsafe { main_sp_window_focus_webview(webview.inner(), &mut error) };
    answer(focused, error, "sp_window_focus_webview")
}

/// The answer of a library function that returns false with a reason that malloc allocated, which this call frees.
fn answer(done: bool, error: *mut c_char, function: &str) -> Result<(), String> {
    if done {
        return Ok(());
    }
    if error.is_null() {
        return Err(format!(
            "{function} refused the web view without its reason"
        ));
    }
    // SAFETY: the library returns a NUL-terminated text that malloc allocated, which the caller frees.
    let text = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: error came from malloc in the library and is freed once.
    unsafe { libc::free(error.cast()) };
    Err(text)
}

/// Places a web view of the framework at the frame in the coordinates of the main page of its window (sp_webview_place). Call it
/// on the main thread.
pub fn place(webview: &PlatformWebview, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let placed = unsafe { main_sp_webview_place(webview.inner(), x, y, w, h, &mut error) };
    answer(placed, error, "sp_webview_place")
}

/// Puts a web view of the framework on top of the web views beside it (sp_webview_raise). Call it on the main thread.
pub fn raise(webview: &PlatformWebview) -> Result<(), String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let raised = unsafe { main_sp_webview_raise(webview.inner(), &mut error) };
    answer(raised, error, "sp_webview_raise")
}

/// Makes a web view draw inside its frame with corners of radius, in logical pixels (sp_webview_round_corners). Call it on the main
/// thread.
pub fn round_corners(webview: &PlatformWebview, radius: f64) -> Result<(), String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let rounded = unsafe { main_sp_webview_round_corners(webview.inner(), radius, &mut error) };
    answer(rounded, error, "sp_webview_round_corners")
}

/// With render, keeps a web view rendering while other windows cover its window; without, ends that request
/// (sp_webview_render_occluded). Call it on the main thread.
pub fn render_occluded(webview: &PlatformWebview, render: bool) -> Result<(), String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let taken = unsafe { main_sp_webview_render_occluded(webview.inner(), render, &mut error) };
    answer(taken, error, "sp_webview_render_occluded")
}

/// Keeps the page of a web view from giving the web view the keyboard of its window (sp_webview_ignore_page_focus), and returns
/// true, as the macOS module does when WebKit takes the request. Call it on the main thread.
pub fn ignore_page_focus(webview: &PlatformWebview) -> Result<bool, String> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let ignored = unsafe { main_sp_webview_ignore_page_focus(webview.inner(), &mut error) };
    answer(ignored, error, "sp_webview_ignore_page_focus").map(|()| true)
}

/// Registers the input of a web view (webviewInputRegister): the library then answers a press or a release into its page after the
/// document received it and routes its file choosers and downloads through the dialogs of its window. A registered web view keeps
/// its registration, and the call returns true, as the macOS module does when WebKit takes the registration. Call it on the main
/// thread.
pub fn register_input(webview: &PlatformWebview) -> Result<bool, String> {
    // SAFETY: the inner pointer is the WebKitWebView of the web view, which the library checks on the main thread.
    let refused = unsafe { main_webviewInputRegister(webview.inner()) };
    if refused.is_null() {
        return Ok(true);
    }
    // SAFETY: the library returns a NUL-terminated text, which the caller frees with free.
    let text = unsafe { CStr::from_ptr(refused) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: refused came from malloc in the library (webview_input.h) and is freed once.
    unsafe { libc::free(refused.cast()) };
    Err(text)
}

/// Ends the input registration of a web view before the web view closes (webviewInputUnregister); a web view without a
/// registration keeps none, as on macOS. Call it on the main thread.
pub fn unregister_input(webview: &PlatformWebview) {
    // SAFETY: the inner pointer is the WebKitWebView of the web view, and the library reads its registration on the main thread.
    unsafe { main_webviewInputUnregister(webview.inner()) };
}

/// Creates a surface host in the window composition of window (docs/spec/native-surfaces.md#surface-host-container). The library
/// writes the reason of a refusal to the application log.
pub fn create_surface(window: Handle) -> Result<Handle, String> {
    // SAFETY: window is the GtkWindow of the framework, which the library checks before it uses it.
    let surface = unsafe { main_sp_surface_create(window) } as Handle;
    if surface == 0 {
        Err("the window has no registered main web view and no native view in it".into())
    } else {
        Ok(surface)
    }
}

/// Marks the surface host of a dialog surface, so the surface hosts created after it stand below it.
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

pub fn set_surface_layer(surface: Handle, layer: u8) {
    // SAFETY: surface is a handle of create_surface, which the library checks against its surface hosts.
    unsafe { main_sp_surface_set_layer(surface as *mut c_void, i32::from(layer)) }
}

/// Puts the surface host at the top of its layer.
pub fn raise_surface(surface: Handle) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_sp_surface_raise(surface as *mut c_void) }
}

pub fn close_surface(surface: Handle) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_sp_surface_close(surface as *mut c_void) }
}

pub fn place_surface(surface: Handle, x: f64, y: f64, w: f64, h: f64) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_webviewSetFrame(surface as *mut c_void, x, y, w, h) }
}

/// The frame that the surface host took: the library rounds the declared frame to the logical pixels of GTK.
pub fn surface_frame(surface: Handle) -> [f64; 4] {
    let mut rect = [0.0; 4];
    // SAFETY: as in set_surface_layer; the library writes four values.
    unsafe { main_webviewGetFrame(surface as *mut c_void, rect.as_mut_ptr()) };
    rect
}

pub fn set_surface_hidden_handle(surface: Handle, hidden: bool) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_webviewSetSurfaceHidden(surface as *mut c_void, hidden) }
}

pub fn focus_surface(surface: Handle) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_sp_surface_focus(surface as *mut c_void) }
}

pub fn focus_surface_for_region(surface: Handle) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_sp_surface_focus_for_region(surface as *mut c_void) }
}

pub fn set_surface_alpha_handle(surface: Handle, alpha: f64) {
    // SAFETY: as in set_surface_layer.
    unsafe { main_webviewSetSurfaceAlpha(surface as *mut c_void, alpha) }
}

/// Gives the visible window overlays to the window composition of window; the handle 0 names no window and is refused before the
/// library.
pub fn set_window_overlays(window: Handle, overlays: &[WindowOverlay]) -> Result<(), String> {
    if window == 0 {
        return Err("cannot set window overlays without a window".into());
    }
    let values = visible_window_overlay_rects(overlays);
    // SAFETY: the library checks that window is a window; values holds five values per overlay.
    unsafe { main_sp_surface_set_window_overlays(window, values.as_ptr(), values.len() / 5) }
    Ok(())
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
    let values = overlay_values(overlays);
    // SAFETY: as in set_surface_layer; values holds five values per overlay.
    unsafe {
        main_webviewSetSurfaceOverlays(surface as *mut c_void, values.as_ptr(), overlays.len())
    }
}

/// Lets the keys of window wait for its modal.
pub fn modal_hold(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_modal_hold(window) }
}

/// Ends the wait of the keys of window for its modal.
pub fn modal_hold_end(window: Handle) {
    // SAFETY: as in focus_workbench.
    unsafe { main_sp_window_modal_hold_end(window) }
}

/// The function of a process end observation, which the library calls with the reason of each end.
struct ProcessEnded(Box<dyn Fn(&str)>);

extern "C" fn process_ended(context: *mut c_void, reason: *const c_char) {
    // SAFETY: the context is the function of an observation that the library has not released, and the reason is a static
    // NUL-terminated text of the library.
    let (ended, reason) = unsafe { (&*(context as *const ProcessEnded), CStr::from_ptr(reason)) };
    (ended.0)(&reason.to_string_lossy());
}

extern "C" fn process_end_released(context: *mut c_void) {
    // SAFETY: the library releases the context once, after which it calls no end.
    drop(unsafe { Box::from_raw(context as *mut ProcessEnded) });
}

/// Calls ended on the main thread with the reason each time the web process of the `WebKitWebView` at webview ends
/// (webview_process_end.h). The observation ends with the web view, and the library then releases ended.
pub fn observe_web_process_end(webview: Handle, ended: Box<dyn Fn(&str)>) -> Result<(), String> {
    super::native::start()?;
    let context = Box::into_raw(Box::new(ProcessEnded(ended))) as *mut c_void;
    // SAFETY: webview is the address of a WebKitWebView, and the library keeps the context until it calls process_end_released.
    if unsafe {
        main_sp_webview_observe_process_end(webview, process_ended, process_end_released, context)
    } {
        return Ok(());
    }
    // SAFETY: the library refused the observation, so it holds no reference to the context.
    drop(unsafe { Box::from_raw(context as *mut ProcessEnded) });
    Err("the end of the web process cannot be observed: the view is no web view".into())
}

#[cfg(test)]
#[path = "webview_overlay_test.rs"]
mod overlay_test;
