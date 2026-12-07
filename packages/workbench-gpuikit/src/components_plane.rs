//! The plane components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! element of the plane, a stretch of a boundary line, the drop preview, the focus mark and the grab area of a boundary with its grip
//! ([drawing](../../../docs/spec/groups.md#drawing)). The layout model decides each rectangle in plane points, and the caller places
//! the plane at its inset in the stage. Each component takes its measures from the chrome tokens of `workbench.json` and its colors
//! from the look.

use std::rc::Rc;

use gpui_kit::{
    App, Bounds, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Rgba, SharedString, Styled, Window, canvas, div, prelude::FluentBuilder,
};

use crate::{
    binder::{Binder, Press},
    components::{Look, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
    surfaces::{Shape, SurfaceSlots},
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

/// rule draws a stretch of a boundary line at its rectangle in the stage in the rule color of the theme: solid, or, where a card
/// crosses the line, at the share `sp-line-crossing-mix` of that color.
pub fn rule(look: &Look, rect: Bounds<Pixels>, crossing: bool) -> impl IntoElement {
    let color = if crossing {
        mix(
            look.palette.rule,
            declarations().share("sp-line-crossing-mix"),
            transparent(),
        )
    } else {
        look.palette.rule
    };
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .w(rect.size.width)
        .h(rect.size.height)
        .bg(color)
}

/// drop_preview draws the drop preview at its rectangle rect in the stage, the element `core.drop`: the focus color at the share
/// `drop-mix` as its fill, a border of `drop-border` in the focus color and the radius of a card, and at the seam no radius and a
/// border of the theme border width, the shape of the seam. It takes no pointer, so the drag goes on over it
/// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)). The preview stands below the surfaces, so it records
/// itself in each frame into surfaces as the shape `drop` with the bounds and the look that it draws, which the host repeats over
/// the surface hosts ([shapes](../../../docs/spec/hosts.md#platform-interface)).
pub fn drop_preview(
    binder: &Rc<Binder>,
    surfaces: &Rc<SurfaceSlots>,
    look: &Look,
    rect: Bounds<Pixels>,
    seam: bool,
) -> impl IntoElement {
    let declared = declarations();
    let p = look.palette;
    let (border, radius) = match seam {
        true => (p.bw, Pixels::ZERO),
        false => (declared.length("drop-border"), p.r),
    };
    let fill = mix(p.focus, declared.share("drop-mix"), transparent());
    let surfaces = surfaces.clone();
    let line = p.focus;
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .w(rect.size.width)
        .h(rect.size.height)
        .child(Bound::new(
            binder.clone(),
            "core.drop",
            div()
                .w(rect.size.width)
                .h(rect.size.height)
                .bg(fill)
                .border(border)
                .border_color(line)
                .rounded(radius),
        ))
        // The canvas fills the box of the preview, border included, and records it in its prepaint as the native view element
        // records its slot; it paints nothing.
        .child(
            canvas(
                move |bounds, window, _| {
                    surfaces.record_shape(Shape {
                        id: "drop".into(),
                        bounds,
                        scale: window.scale_factor(),
                        radius,
                        line_width: border,
                        fill: srgb(fill),
                        line: srgb(line),
                    });
                },
                |_, (), _, _| {},
            )
            .absolute()
            .left_0()
            .top_0()
            .size_full(),
        )
}

/// srgb returns color as a shape carries it: sRGB `[r, g, b, a]` with the channels from 0 to 255 and the alpha from 0 to 1.
fn srgb(color: Rgba) -> [f64; 4] {
    let channel = |value: f32| f64::from((value * 255.).round());
    [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        f64::from(color.a),
    ]
}

/// focus_mark draws the focus mark around rect in the stage, in the focus color: two arms at each of the four corners, each
/// `focus-mark-len` long and `focus-mark-t` thick along the edges of rect.
pub fn focus_mark(look: &Look, rect: Bounds<Pixels>) -> impl IntoElement {
    let declared = declarations();
    let (length, thick) = (
        declared.length("focus-mark-len"),
        declared.length("focus-mark-t"),
    );
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let arms = [
        (left, top, length, thick),
        (left, top, thick, length),
        (right - length, top, length, thick),
        (right - thick, top, thick, length),
        (left, bottom - thick, length, thick),
        (left, bottom - length, thick, length),
        (right - length, bottom - thick, length, thick),
        (right - thick, bottom - length, thick, length),
    ];
    let color = look.palette.focus;
    div().absolute().top_0().left_0().size_full().children(
        arms.map(|(x, y, width, height)| {
            div().absolute().left(x).top(y).w(width).h(height).bg(color)
        }),
    )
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
