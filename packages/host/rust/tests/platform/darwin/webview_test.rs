//! The tests of the shapes of the macOS module (src/platform/darwin/shapes.rs) against the native library on a real window.

use std::ffi::{CStr, c_char, c_void};

use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2::{Encode, Encoding};

use soksak_host::platform::Handle;

unsafe extern "C" {
    fn sp_host_test_window_create_titled(
        width: f64,
        height: f64,
        window: *mut *mut c_void,
    ) -> *const c_char;
    fn sp_host_test_window_close(window: *mut c_void) -> *const c_char;
}

fn native_error(text: *const c_char) -> Result<(), String> {
    if text.is_null() {
        Ok(())
    } else {
        // SAFETY: the host test library returns a static message.
        Err(unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned())
    }
}

/// A window with the title bar of a framework window, which closes when the value is dropped.
struct TitledWindow(*mut c_void);

impl TitledWindow {
    fn new() -> Result<TitledWindow, String> {
        let mut window: *mut c_void = std::ptr::null_mut();
        // SAFETY: the test runs on the main thread, and window receives the created window.
        native_error(unsafe { sp_host_test_window_create_titled(400.0, 300.0, &mut window) })?;
        Ok(TitledWindow(window))
    }

    fn handle(&self) -> Handle {
        self.0 as Handle
    }
}

impl Drop for TitledWindow {
    fn drop(&mut self) {
        // SAFETY: the window is open and closed once.
        if let Err(error) = native_error(unsafe { sp_host_test_window_close(self.0) }) {
            eprintln!("close the window: {error}");
        }
    }
}

/// A rectangle in AppKit coordinates, as CGRect lays it out.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[
            Encoding::Struct("CGPoint", &[f64::ENCODING; 2]),
            Encoding::Struct("CGSize", &[f64::ENCODING; 2]),
        ],
    );
}

/// The AppKit frame that the page frame (x, y, w, h) takes in the content view of window: flipped to the lower left origin of the
/// content view and fitted inward to the pixels of the backing store.
fn aligned(window: *mut AnyObject, (x, y, w, h): (f64, f64, f64, f64)) -> Rect {
    // SAFETY: window is an open NSWindow with a content view, and the test runs on the main thread.
    unsafe {
        let content: *mut AnyObject = msg_send![window, contentView];
        let bounds: Rect = msg_send![content, bounds];
        let up = Rect {
            x,
            y: bounds.h - y - h,
            w,
            h,
        };
        // NSAlignAllEdgesInward is MinX|MinY|MaxX|MaxY, the four lower option bits.
        msg_send![window, backingAlignedRect: up, options: 15usize]
    }
}

/// The frame of the shape view.
fn frame_of(shape: Handle) -> Rect {
    // SAFETY: shape is a view that the test has not destroyed.
    unsafe { msg_send![shape as *mut AnyObject, frame] }
}

/// The number of the views of the content view of window.
fn content_views(window: *mut AnyObject) -> usize {
    // SAFETY: as in aligned.
    unsafe {
        let content: *mut AnyObject = msg_send![window, contentView];
        let views: *mut AnyObject = msg_send![content, subviews];
        msg_send![views, count]
    }
}

// The host creates a shape in the content view of the window on the pixels of the backing store, places it there again, raises it
// above the other views, styles its layer and removes it; each step is the operation of the native library that the Go host of macOS
// calls.
pub fn the_host_places_shapes_on_the_pixels_of_the_window() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TitledWindow::new()?;
    let native = window.0 as *mut AnyObject;
    let before = content_views(native);
    let created = (10.3, 20.6, 50.2, 30.4);
    let shape = platform.create_shape(window.handle(), created)?;
    let mut failures = Vec::new();
    if frame_of(shape) != aligned(native, created) {
        failures.push(format!(
            "the created shape took the frame {:?} and not the frame {:?} on the pixels of the window",
            frame_of(shape),
            aligned(native, created)
        ));
    }
    let placed = (30.7, 40.2, 20.5, 20.5);
    platform.place_shape(shape, placed)?;
    if frame_of(shape) != aligned(native, placed) {
        failures.push(format!(
            "the placed shape took the frame {:?} and not the frame {:?} on the pixels of the window",
            frame_of(shape),
            aligned(native, placed)
        ));
    }
    // SAFETY: as in content_views.
    let top: *mut AnyObject = unsafe {
        let content: *mut AnyObject = msg_send![native, contentView];
        let views: *mut AnyObject = msg_send![content, subviews];
        msg_send![views, lastObject]
    };
    if top as Handle != shape {
        failures.push("the placed shape is not the top view of the content view".to_string());
    }
    platform.style_shape(shape, 4.0, 1.5, [1.0, 0.0, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0])?;
    // SAFETY: shape is a layer-backed view that the test has not destroyed.
    let (radius, line_width): (f64, f64) = unsafe {
        let layer: *mut AnyObject = msg_send![shape as *mut AnyObject, layer];
        (
            msg_send![layer, cornerRadius],
            msg_send![layer, borderWidth],
        )
    };
    if (radius, line_width) != (4.0, 1.5) {
        failures.push(format!(
            "the styled shape has the corner radius {radius} and the line width {line_width}, not 4 and 1.5"
        ));
    }
    platform.destroy_shape(shape)?;
    if content_views(native) != before {
        failures.push("the destroyed shape is still a view of the content view".to_string());
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}
