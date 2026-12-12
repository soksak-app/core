//! The placement of the top layer of a GPUI window on Linux ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)).

use super::follows;
use soksak_host::framework::WindowEvent;

// A move or a resize of the GPUI window places the layer again; a change of focus does not.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_move_or_a_resize_places_the_layer_again() {
    assert!(follows(&WindowEvent::Moved));
    assert!(follows(&WindowEvent::Resized));
    assert!(!follows(&WindowEvent::Focused(true)));
    assert!(!follows(&WindowEvent::Destroyed));
}
