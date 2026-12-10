//! The region of the top layer of a GPUI window on Linux ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)).

use super::{follows, region};
use soksak_host::framework::WindowEvent;
use soksak_host::surfaces::Rect;
use soksak_host::top_layer::{TopLayerItem, hit};

fn item(x: f64, y: f64, w: f64, h: f64, radius: f64) -> TopLayerItem {
    TopLayerItem {
        id: "item".into(),
        rect: Rect { x, y, w, h },
        radius,
        input: None,
    }
}

// An item without a radius is its rectangle times the scale factor, one rectangle of the X server.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_square_item_is_one_rectangle() {
    assert_eq!(
        region(&[item(2., 3., 10., 4., 0.)], 2., 0.),
        vec![[4, 6, 20, 8]]
    );
}

// The corners of a round item take, row by row, the width at which the circle crosses the centre of the row, and equal rows
// next to each other join.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_round_item_is_its_rows() {
    assert_eq!(
        region(&[item(0., 0., 8., 8., 4.)], 1., 0.),
        vec![
            [2, 0, 4, 1],
            [1, 1, 6, 1],
            [0, 2, 8, 4],
            [1, 6, 6, 1],
            [2, 7, 4, 1]
        ]
    );
}

// Every pixel whose centre the hit rule gives to the top layer lies in the region, and no other pixel does.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_region_holds_the_points_of_the_hit() {
    for (items, scale) in [
        (vec![item(1., 2., 13., 9., 5.)], 1.),
        (vec![item(0.5, 0.5, 20., 6., 40.)], 2.),
        (
            vec![item(0., 0., 6., 6., 2.), item(3., 3., 6., 6., 0.)],
            1.5,
        ),
    ] {
        let rects = region(&items, scale, 0.);
        for py in 0..40 {
            for px in 0..60 {
                let (x, y) = ((px as f64 + 0.5) / scale, (py as f64 + 0.5) / scale);
                let inside = rects.iter().any(|[rx, ry, rw, rh]| {
                    px >= *rx && px < rx + *rw as i32 && py >= *ry && py < ry + *rh as i32
                });
                assert_eq!(
                    inside,
                    hit(&items, x, y),
                    "pixel {px},{py} at scale {scale}"
                );
            }
        }
    }
}

// The layer covers the whole GPUI window, menu bar included, so the region of an item lies the top inset of the composition lower.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_region_lies_below_the_inset() {
    assert_eq!(
        region(&[item(2., 3., 10., 4., 0.)], 2., 30.),
        vec![[4, 66, 20, 8]]
    );
}

// A move or a resize of the GPUI window places the layer again; a change of focus does not.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_move_or_a_resize_places_the_layer_again() {
    assert!(follows(&WindowEvent::Moved));
    assert!(follows(&WindowEvent::Resized));
    assert!(!follows(&WindowEvent::Focused(true)));
    assert!(!follows(&WindowEvent::Destroyed));
}
