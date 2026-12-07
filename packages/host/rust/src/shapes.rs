//! The shapes drawn over the surface hosts ([shapes](../../../../docs/spec/hosts.md#platform-interface)).
//!
//! A shape is a layer-backed view and not a webview, so the alpha of the fill color and the line color is composed over
//! the surface content. The layout request carries every shape of the window as its member `shapes`, and the preparation
//! applies them in the layout transaction of the request, with its placements.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use serde::Deserialize;

use crate::platform::{Frame, Handle, Platform};
use crate::surfaces::Rect;

/// A shape of the layout request: a rounded rectangle with a fill and a line inside its edge, in the coordinates of the
/// surface rectangles, with the colors as sRGB channels from 0 to 255 and the alpha from 0 to 1.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeRequest {
    id: String,
    rect: Rect,
    radius: f64,
    line_width: f64,
    fill: [f64; 4],
    line: [f64; 4],
}

/// The style of a shape view: the corner radius, the line width and the fill and line colors in the range 0-1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Style {
    radius: f64,
    line_width: f64,
    fill: [f64; 4],
    line: [f64; 4],
}

/// A shape view on the screen and the style that it shows.
#[derive(Debug)]
pub(crate) struct Held {
    pub view: Handle,
    style: Style,
}

/// The shape views of a window, by id.
#[derive(Default)]
pub(crate) struct Shapes(pub Mutex<HashMap<String, Held>>);

/// Converts the 0-255 color channels of the request into the 0-1 range of the platform. The alpha is already in the 0-1
/// range.
fn srgba(c: [f64; 4]) -> [f64; 4] {
    [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, c[3]]
}

/// check refuses the shapes of a layout request before its transaction begins: a repeated id, a rectangle that is not finite
/// or is empty, a radius or a line width that is negative or not finite, and a color channel outside its range. An empty
/// rectangle is refused, not drawn as one pixel.
pub(crate) fn check(shapes: &[ShapeRequest]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for shape in shapes {
        let id = &shape.id;
        if id.is_empty() || !seen.insert(id.as_str()) {
            return Err(format!("shape \"{id}\" is empty or repeated"));
        }
        let Rect { x, y, w, h } = shape.rect;
        if ![x, y, w, h].iter().all(|value| value.is_finite()) {
            return Err(format!(
                "shape \"{id}\" geometry must contain finite numbers"
            ));
        }
        if w <= 0. || h <= 0. {
            return Err(format!("shape \"{id}\" rectangle is empty"));
        }
        for (name, value) in [("radius", shape.radius), ("line width", shape.line_width)] {
            if !(value.is_finite() && value >= 0.) {
                return Err(format!(
                    "shape \"{id}\" {name} {value} is not a finite number from 0"
                ));
            }
        }
        for (name, color) in [("fill", shape.fill), ("line", shape.line)] {
            let channels = color[..3].iter().all(|c| (0.0..=255.0).contains(c));
            if !(channels && (0.0..=1.0).contains(&color[3])) {
                // The channels are printed as the Go host prints them: shortest numbers between brackets, apart by spaces.
                let channels: Vec<String> = color.iter().map(f64::to_string).collect();
                return Err(format!(
                    "shape \"{id}\" {name} [{}] is not an sRGB color",
                    channels.join(" ")
                ));
            }
        }
    }
    Ok(())
}

/// apply makes the shape views of window owner the shapes of the request on the main thread, inside the layout transaction: it
/// removes each view that the request no longer holds, creates each shape that it adds, places every shape and changes the
/// style of a shape only when its style changes.
pub(crate) fn apply(
    held: &Shapes,
    platform: &dyn Platform,
    owner: Handle,
    shapes: &[ShapeRequest],
) -> Result<(), String> {
    // default: a lock that a panicking thread poisoned still holds the shapes of the window, which the placement amends; the
    // panic hook records the panic.
    let mut views = held.0.lock().unwrap_or_else(PoisonError::into_inner);
    let kept: HashSet<&str> = shapes.iter().map(|shape| shape.id.as_str()).collect();
    let gone: Vec<String> = views
        .keys()
        .filter(|id| !kept.contains(id.as_str()))
        .cloned()
        .collect();
    for id in gone {
        if let Some(shape) = views.remove(&id) {
            platform.destroy_shape(shape.view)?;
        }
    }
    for shape in shapes {
        let Rect { x, y, w, h } = shape.rect;
        let frame: Frame = (x, y, w, h);
        let style = Style {
            radius: shape.radius,
            line_width: shape.line_width,
            fill: srgba(shape.fill),
            line: srgba(shape.line),
        };
        let restyle = match views.get_mut(&shape.id) {
            Some(view) => {
                platform.place_shape(view.view, frame)?;
                let changed = view.style != style;
                view.style = style;
                changed.then_some(view.view)
            }
            None => {
                let view = platform.create_shape(owner, frame)?;
                platform.place_shape(view, frame)?;
                views.insert(shape.id.clone(), Held { view, style });
                Some(view)
            }
        };
        if let Some(view) = restyle {
            platform.style_shape(view, style.radius, style.line_width, style.fill, style.line)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "shapes_test.rs"]
mod tests;
