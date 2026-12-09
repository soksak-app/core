//! The plane components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! element of the plane and the grab area of a boundary with its grip
//! ([drawing](../../../docs/spec/groups.md#drawing)). The layout model decides each rectangle in plane points, and the caller places
//! the plane at its inset in the stage. Each component takes its measures from the chrome tokens of `workbench.json` and its colors
//! from the look.

use std::rc::Rc;

use gpui_kit::{
    App, Bounds, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Rgba, SharedString, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    binder::{Binder, Press},
    components::{Look, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
};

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

/// Axis is the axis of a boundary: `X` for a boundary between two columns, which moves along x, and `Y` for one between two rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    X,
    Y,
}

/// Boundary is a boundary of the plane as its grab area draws it: its identifier among the boundaries of the plane, its axis, the
/// rectangle of its grab area in the stage, and whether the pointer holds it.
#[derive(Clone)]
pub struct Boundary {
    pub id: SharedString,
    pub axis: Axis,
    pub rect: Bounds<Pixels>,
    pub held: bool,
}

/// divider draws the grab area of a boundary at its rectangle in the stage, named `core.divider` with the role `separator`, which
/// runs press when the binder presses it and on_down when the pointer goes down on it. The area covers the edges of the cards beside
/// it and takes the pointer over its whole rectangle, with the resize cursor of its axis. Its grip, `sp-grip-thickness` across the
/// boundary and `sp-grip-length` along it, lies at its center in the muted color at the share `sp-grip-mix`, and in the focus color
/// while the pointer is over the area or holds it; a boundary shorter than the grip has no grip
/// ([drawing](../../../docs/spec/groups.md#drawing)).
pub fn divider(
    binder: &Rc<Binder>,
    look: &Look,
    boundary: Boundary,
    press: Press,
    on_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let declared = declarations();
    let (thickness, length) = (
        declared.length("sp-grip-thickness"),
        declared.length("sp-grip-length"),
    );
    let rest = mix(
        look.palette.muted,
        declared.share("sp-grip-mix"),
        transparent(),
    );
    let active = look.palette.focus;
    let Boundary {
        id,
        axis,
        rect,
        held,
    } = boundary;
    let group = SharedString::from(format!("core.divider:{id}"));
    let (across, along, room) = match axis {
        Axis::X => (thickness, length, rect.size.height),
        Axis::Y => (length, thickness, rect.size.width),
    };
    let area = div()
        .id(group.clone())
        .group(group.clone())
        .w(rect.size.width)
        .h(rect.size.height)
        .map(|area| match axis {
            Axis::X => area.cursor_col_resize(),
            Axis::Y => area.cursor_row_resize(),
        })
        .on_mouse_down(MouseButton::Left, on_down)
        .when(room >= length, |area| {
            area.child(
                div()
                    .absolute()
                    .left((rect.size.width - across) / 2.)
                    .top((rect.size.height - along) / 2.)
                    .w(across)
                    .h(along)
                    .rounded(across.min(along) / 2.)
                    .bg(if held { active } else { rest })
                    .group_hover(group, |grip| grip.bg(active)),
            )
        });
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .child(
            Bound::new(binder.clone(), "core.divider", area)
                .role("separator")
                .on_press(press),
        )
}
