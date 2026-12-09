//! The tab strip of a card head glides its active tab to its centre, as the page (`centreTab`) and mygo (`stripState`) do
//! ([card tabs](../../../docs/spec/example-model.md#card-tabs)).

use std::time::Duration;

use gpui_kit::px;
use soksak_workbench_gpuikit::components_cards::{STRIP_GLIDE, strip_centre, strip_glide};

#[test]
fn the_strip_centres_its_tab_in_the_width_that_the_layout_gave_it() {
    // A strip of 400 over tabs that scroll 600: a tab at 300 of 100 centres at 350 - 200.
    assert_eq!(
        strip_centre(px(300.), px(100.), px(400.), px(600.)),
        px(150.)
    );
    // The scroll stops at its range and at its start, and a strip whose tabs fit does not scroll.
    assert_eq!(
        strip_centre(px(900.), px(100.), px(400.), px(600.)),
        px(600.)
    );
    assert_eq!(strip_centre(px(0.), px(100.), px(400.), px(600.)), px(0.));
    assert_eq!(strip_centre(px(300.), px(100.), px(500.), px(0.)), px(0.));
}

#[test]
fn the_strip_glides_to_its_tab_over_the_glide_and_stops_there() {
    // The glide starts where the strip stands, moves toward the target and lands on it once the glide is over.
    assert_eq!(
        strip_glide(px(0.), px(200.), Duration::ZERO),
        (px(0.), true)
    );
    let (half, going) = strip_glide(px(0.), px(200.), STRIP_GLIDE / 2);
    assert!(
        going && half > px(100.) && half < px(200.),
        "an eased glide is past half way at half its time: {half:?}"
    );
    assert_eq!(
        strip_glide(px(0.), px(200.), STRIP_GLIDE),
        (px(200.), false)
    );
}
