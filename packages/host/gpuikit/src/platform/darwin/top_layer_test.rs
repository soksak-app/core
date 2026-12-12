//! The steps of the GPUI window of the top layer on macOS ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)).

use super::{Step, next_step};

// contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
#[test]
fn empty_items_with_a_view_release_the_layer_window() {
    assert_eq!(next_step(true, false, true), Step::Release);
}

// contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
#[test]
fn items_without_a_view_or_pending_open_open_the_layer_window() {
    assert_eq!(next_step(false, false, false), Step::Open);
}

// contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
#[test]
fn items_during_an_open_keep_the_pending_window() {
    assert_eq!(next_step(false, true, false), Step::Keep);
}

// contract: gpuikit.platform.darwin-top-layer-window-follows-its-items
#[test]
fn empty_items_without_a_view_keep_the_layer_closed() {
    assert_eq!(next_step(false, false, true), Step::Keep);
}
