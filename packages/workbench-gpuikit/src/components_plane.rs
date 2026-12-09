//! The plane components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! element of the plane. The layout model decides each rectangle in plane points, and the caller places the plane at its inset in the
//! stage. The grab area of a boundary is planeDivider of the spec, PlaneDivider ([drawing](../../../docs/spec/groups.md#drawing)).

use std::rc::Rc;

use gpui_kit::{IntoElement, ParentElement, Pixels, Rgba, Styled, div};

use crate::{binder::Binder, components_binder::Bound};

/// plane_element draws the element of the plane at inset in the stage, width by height, named `core.plane` with the role `group`.
/// It draws nothing of its own.
pub fn plane_element(
    binder: &Rc<Binder>,
    inset: Pixels,
    width: Pixels,
    height: Pixels,
) -> impl IntoElement {
    div()
        .absolute()
        .left(inset)
        .top(inset)
        .child(Bound::new(binder.clone(), "core.plane", div().w(width).h(height)).role("group"))
}

/// srgb returns color as a shape carries it, for the shape of a plate (planeDropPreview): sRGB `[r, g, b, a]` with the channels from 0 to 255 and the alpha from 0 to 1.
pub(crate) fn srgb(color: Rgba) -> [f64; 4] {
    let channel = |value: f32| f64::from((value * 255.).round());
    [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        f64::from(color.a),
    ]
}
