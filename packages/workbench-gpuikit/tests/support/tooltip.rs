//! The place of the text of a tooltip, which GPUI shows with its top left corner one point right of and below the pointer
//! ([gpuikit component set](../../../../docs/spec/hosts.md#gpuikit-component-set)) and which TooltipFrame of the spec frames in the
//! border bw and the padding u-4 at the sides and u-2 above (F1987-70.10).

use gpui_kit::{Pixels, Point, point, px};
use soksak_workbench_gpuikit::components::Look;

/// text_at returns the origin of the text of the tooltip that the pointer at shows in the look look: the corner of the tooltip one
/// point right of and below the pointer, then the border and the padding of the frame.
pub fn text_at(at: Point<Pixels>, look: &Look) -> Point<Pixels> {
    let frame = look.unframed();
    let bw = look.palette.bw;
    at + point(px(1.), px(1.)) + point(bw + frame.step("u-4"), bw + frame.step("u-2"))
}
