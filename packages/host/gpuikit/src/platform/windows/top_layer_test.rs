//! The window of the top layer of a GPUI window on Windows ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)).

use super::{child_style, region};
use soksak_host::surfaces::Rect;
use soksak_host::top_layer::TopLayerItem;
use windows::Win32::UI::WindowsAndMessaging::{
    WS_CAPTION, WS_CHILD, WS_CLIPSIBLINGS, WS_POPUP, WS_VISIBLE,
};

// The layer window is a child of the GPUI window: no pop-up and no caption, a child that the other children do not draw over,
// and its visibility kept.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_layer_window_is_a_child_window() {
    let popup = WS_POPUP.0 | WS_CAPTION.0 | WS_VISIBLE.0;
    let style = child_style(popup);
    assert_eq!(style & (WS_POPUP.0 | WS_CAPTION.0), 0);
    assert_eq!(style & WS_CHILD.0, WS_CHILD.0);
    assert_eq!(style & WS_CLIPSIBLINGS.0, WS_CLIPSIBLINGS.0);
    assert_eq!(style & WS_VISIBLE.0, WS_VISIBLE.0);
}

// The window region of the layer is the region of its items in device pixels at the scale of the window, from the top of the
// client area.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_window_region_is_the_region_of_the_items() {
    let item = TopLayerItem {
        id: "toast 0".into(),
        rect: Rect {
            x: 10.,
            y: 20.,
            w: 30.,
            h: 6.,
        },
        radius: 0.,
        input: None,
    };
    assert_eq!(region(&[item], 1.5, 0.), vec![[15, 30, 45, 9]]);
}
