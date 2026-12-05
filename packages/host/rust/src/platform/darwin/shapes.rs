//! The shapes drawn over a surface (host_api_shapes.h).
//!
//! A shape is a layer-backed NSView that the library adds to the content view of the window, and not a web view: the alpha of the
//! fill color and the line color is composited over the surface content, and WebKit draws an opaque background. The frame is in
//! the coordinates of the page of the main web view, from the top left of the content view.

use std::ffi::c_void;

use super::super::{Frame, Handle};

unsafe extern "C" {
    fn shapeCreate(window: usize, x: f64, y: f64, w: f64, h: f64) -> *mut c_void;
    fn shapeSetFrame(shape: *mut c_void, x: f64, y: f64, w: f64, h: f64);
    fn shapeSetStyle(
        shape: *mut c_void,
        radius: f64,
        line_width: f64,
        fr: f64,
        fg: f64,
        fb: f64,
        fa: f64,
        lr: f64,
        lg: f64,
        lb: f64,
        la: f64,
    );
    fn surfaceRaise(shape: *mut c_void);
    fn shapeDestroy(shape: *mut c_void);
}

/// Adds a shape to the content view of window and returns its address.
pub fn create(window: Handle, (x, y, w, h): Frame) -> Result<Handle, String> {
    // SAFETY: window is the NSWindow of the framework; the library refuses a window without a content view.
    let shape = unsafe { shapeCreate(window, x, y, w, h) } as Handle;
    if shape == 0 {
        Err("the window has no content view for a shape".into())
    } else {
        Ok(shape)
    }
}

/// Places the shape and raises it above the other views of its window.
pub fn place(shape: Handle, (x, y, w, h): Frame) {
    // SAFETY: shape is a handle of create that destroy has not removed.
    unsafe {
        shapeSetFrame(shape as *mut c_void, x, y, w, h);
        surfaceRaise(shape as *mut c_void);
    }
}

/// Sets the corner radius, line width, fill color and line color of the shape.
pub fn style(shape: Handle, radius: f64, line_width: f64, fill: [f64; 4], line: [f64; 4]) {
    // SAFETY: as in place.
    unsafe {
        shapeSetStyle(
            shape as *mut c_void,
            radius,
            line_width,
            fill[0],
            fill[1],
            fill[2],
            fill[3],
            line[0],
            line[1],
            line[2],
            line[3],
        )
    }
}

/// Removes the shape.
pub fn destroy(shape: Handle) {
    // SAFETY: as in place.
    unsafe { shapeDestroy(shape as *mut c_void) }
}
