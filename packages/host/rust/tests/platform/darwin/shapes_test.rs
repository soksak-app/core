//! The tests of the shapes of the macOS module (src/platform/darwin/shapes.rs) against the native library on a real window.

use std::ffi::{CStr, c_char, c_void};

use soksak_host::platform::Handle;

use super::titled_window::TitledWindow;

unsafe extern "C" {
    fn sp_host_test_window_aligned_frame(
        window: *mut c_void,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        frame: *mut f64,
    ) -> *const c_char;
    fn sp_host_test_view_frame(view: *mut c_void, frame: *mut f64) -> *const c_char;
    fn sp_host_test_window_content_views(
        window: *mut c_void,
        count: *mut u64,
        top: *mut *mut c_void,
    ) -> *const c_char;
    fn sp_host_test_view_layer_border(
        view: *mut c_void,
        radius: *mut f64,
        width: *mut f64,
    ) -> *const c_char;
}

/// A rectangle in AppKit coordinates: x, y, width and height, with the origin at the lower left of the content view.
type Rect = [f64; 4];

/// The answer of a read of the native test library: no error text, or the error text of the read.
fn answered(what: &str, error: *const c_char) -> Result<(), String> {
    if error.is_null() {
        return Ok(());
    }
    // SAFETY: the library answers a static NUL-terminated text.
    let text = unsafe { CStr::from_ptr(error) }.to_string_lossy();
    Err(format!("{what}: {text}"))
}

/// The AppKit frame that the page frame (x, y, w, h) takes in the content view of window: flipped to the lower left origin of the
/// content view and fitted inward to the pixels of the backing store.
fn aligned(window: *mut c_void, (x, y, w, h): (f64, f64, f64, f64)) -> Result<Rect, String> {
    let mut frame = [0.0; 4];
    // SAFETY: window is an open NSWindow, the frame holds four values, and the test runs on the main thread.
    answered("aligned frame", unsafe {
        sp_host_test_window_aligned_frame(window, x, y, w, h, frame.as_mut_ptr())
    })?;
    Ok(frame)
}

/// The frame of the shape view.
fn frame_of(shape: Handle) -> Result<Rect, String> {
    let mut frame = [0.0; 4];
    // SAFETY: shape is a view that the test has not destroyed, and the frame holds four values.
    answered("shape frame", unsafe {
        sp_host_test_view_frame(shape as *mut c_void, frame.as_mut_ptr())
    })?;
    Ok(frame)
}

/// The number of the views of the content view of window and the top view.
fn content_views(window: *mut c_void) -> Result<(u64, Handle), String> {
    let (mut count, mut top) = (0u64, std::ptr::null_mut());
    // SAFETY: as in aligned.
    answered("content views", unsafe {
        sp_host_test_window_content_views(window, &mut count, &mut top)
    })?;
    Ok((count, top as Handle))
}

// The host creates a shape in the content view of the window on the pixels of the backing store, places it there again, raises it
// above the other views, styles its layer and removes it; each step is the operation of the native library that the Go host of macOS
// calls.
// contract: platform.darwin.shape-operations-reach-the-shape-view
pub fn the_host_places_shapes_on_the_pixels_of_the_window() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TitledWindow::new()?;
    let native = window.0;
    let (before, _) = content_views(native)?;
    let created = (10.3, 20.6, 50.2, 30.4);
    let shape = platform.create_shape(window.handle(), created)?;
    let mut failures = Vec::new();
    if frame_of(shape)? != aligned(native, created)? {
        failures.push(format!(
            "the created shape took the frame {:?} and not the frame {:?} on the pixels of the window",
            frame_of(shape)?,
            aligned(native, created)?
        ));
    }
    let placed = (30.7, 40.2, 20.5, 20.5);
    platform.place_shape(shape, placed)?;
    if frame_of(shape)? != aligned(native, placed)? {
        failures.push(format!(
            "the placed shape took the frame {:?} and not the frame {:?} on the pixels of the window",
            frame_of(shape)?,
            aligned(native, placed)?
        ));
    }
    let (_, top) = content_views(native)?;
    if top != shape {
        failures.push("the placed shape is not the top view of the content view".to_string());
    }
    platform.style_shape(shape, 4.0, 1.5, [1.0, 0.0, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0])?;
    let (mut radius, mut line_width) = (0.0, 0.0);
    // SAFETY: shape is a layer-backed view that the test has not destroyed.
    answered("shape layer", unsafe {
        sp_host_test_view_layer_border(shape as *mut c_void, &mut radius, &mut line_width)
    })?;
    if (radius, line_width) != (4.0, 1.5) {
        failures.push(format!(
            "the styled shape has the corner radius {radius} and the line width {line_width}, not 4 and 1.5"
        ));
    }
    platform.destroy_shape(shape)?;
    if content_views(native)?.0 != before {
        failures.push("the destroyed shape is still a view of the content view".to_string());
    }
    // A missing window has no content view, for which the library creates no view.
    match platform.create_shape(0, created) {
        Err(error) if error == "the window has no content view for a shape" => {}
        answer => failures.push(format!(
            "a window without a content view answered {answer:?}"
        )),
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}
