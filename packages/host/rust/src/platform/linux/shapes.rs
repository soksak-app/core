//! The shapes drawn over a surface (host_api_shapes.h).
//!
//! A shape is a widget that cairo draws in a layer of the window composition above the surface hosts, and not a web view: the
//! alpha of the fill color and the line color is composited over the surface content, and WebKit draws an opaque background. The
//! frame is in the coordinates of the page of the main web view, from its top left.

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

/// Adds a shape to the window composition of window and returns its address. The library writes the reason of a refusal to the
/// application log.
pub fn create(window: Handle, (x, y, w, h): Frame) -> Result<Handle, String> {
    // SAFETY: window is the GtkWindow of the framework, which the library checks before it uses it.
    let shape = unsafe { shapeCreate(window, x, y, w, h) } as Handle;
    if shape == 0 {
        Err("the window has no registered main web view and no native view for a shape".into())
    } else {
        Ok(shape)
    }
}

/// Places the shape and raises it above the other shapes of its window.
pub fn place(shape: Handle, (x, y, w, h): Frame) {
    // SAFETY: shape is a handle of create, which the library checks against its shapes.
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
