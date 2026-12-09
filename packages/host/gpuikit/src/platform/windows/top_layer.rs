//! The top layer of a GPUI window on Windows ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)): a second
//! GPUI window of kind `PopUp`, which GPUI creates as a top-level window whose surface is a DirectComposition target, made a
//! child window of the GPUI window above every surface host, whose window region is the region of the items.

use ::windows::Win32::UI::WindowsAndMessaging::{
    WS_CAPTION, WS_CHILD, WS_CLIPSIBLINGS, WS_POPUP, WS_THICKFRAME,
};

pub(crate) use crate::platform::top_layer_region::region;

/// child_style is the window style of the layer window as a child of the GPUI window, from the style that GPUI gave it.
/// The pop-up, the caption and the sizing frame go, and the window becomes a child that its sibling surface hosts do not draw
/// over; the other bits, the visibility among them, stay.
pub(crate) fn child_style(style: u32) -> u32 {
    (style & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0)) | WS_CHILD.0 | WS_CLIPSIBLINGS.0
}

#[cfg(test)]
#[path = "top_layer_test.rs"]
mod top_layer_test;
