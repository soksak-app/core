//! The region of the items of a top layer in the pixels of a window system ([top layer](../../../../../docs/spec/native-surfaces.md#top-layer)):
//! the input region and shape of the Linux layer window and the window region of the Windows layer window.

use soksak_host::top_layer::TopLayerItem;

/// A rectangle of the region in the pixels of the window system: x, y, width, height.
pub(crate) type Rows = [i32; 4];

/// region is the region of the items in the pixels of the window system at scale, in a layer whose items lie inset points lower than
/// the top of the layer: each pixel whose centre lies in the shape of an item by the hit rule of the host library ([`soksak_host::top_layer::holds`]), as rectangles of the rows of
/// each item, with equal rows next to each other joined.
pub(crate) fn region(items: &[TopLayerItem], scale: f64, inset: f64) -> Vec<Rows> {
    let mut rects: Vec<Rows> = Vec::new();
    for item in items {
        let mut item = item.clone();
        item.rect.y += inset;
        let item = &item;
        let top = (item.rect.y * scale).floor() as i32;
        let bottom = ((item.rect.y + item.rect.h) * scale).ceil() as i32;
        let left = (item.rect.x * scale).floor() as i32;
        let right = ((item.rect.x + item.rect.w) * scale).ceil() as i32;
        let centre = |pixel: i32| (f64::from(pixel) + 0.5) / scale;
        let mut joined: Option<Rows> = None;
        for py in top..bottom {
            let y = centre(py);
            // The row is convex: its first and last pixel inside bound it.
            let first = (left..right).find(|px| soksak_host::top_layer::holds(item, centre(*px), y));
            let row = first.map(|first| {
                let last = (first..right)
                    .rev()
                    .find(|px| soksak_host::top_layer::holds(item, centre(*px), y))
                    // default: the first pixel inside the row is also its last when no later pixel is inside.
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

#[cfg(test)]
#[path = "top_layer_region_test.rs"]
mod top_layer_region_test;
