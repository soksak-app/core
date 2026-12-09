//! The top layer of a GPUI window on Windows ([top layer](../../../../../../docs/spec/native-surfaces.md#top-layer)): a second
//! GPUI window of kind `PopUp`, which GPUI creates as a top-level window whose surface is a DirectComposition target, made a
//! child window of the GPUI window above every surface host, whose window region is the region of the items.

pub(crate) use crate::platform::top_layer_region::region;

/// child_style is the window style of the layer window as a child of the GPUI window, from the style that GPUI gave it.
pub(crate) fn child_style(style: u32) -> u32 {
    style
}

#[cfg(test)]
#[path = "top_layer_test.rs"]
mod top_layer_test;
