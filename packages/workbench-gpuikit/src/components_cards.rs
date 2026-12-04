//! The card components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! frame, the header and the status line of a content card, and the body, the header and the frame of a group card
//! ([drawing](../../../docs/spec/groups.md#drawing)). Each component takes its measures from the chrome tokens of `workbench.json` and
//! its colors from the look; the corner radius, the border width and the colors that follow the radius and the gap settings, the seam
//! and the focus come from the caller, which reads those settings.

use std::rc::Rc;

use gpui_kit::{
    IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled, div, prelude::FluentBuilder,
};

use crate::{
    binder::Binder, components::Look, components_binder::Bound, declarations::declarations,
};

/// Frame is the frame of a card as the settings of the window give it: the width of its border and its corner radius, both 0 at the
/// seam (`cardBorder` and `cardRadius` of `settings.js`), and the color of its border, edge or the mark of the focus.
#[derive(Clone, Copy)]
pub struct Frame {
    pub border: Pixels,
    pub radius: Pixels,
    pub color: Rgba,
}

/// card_frame draws the frame of a content card of width by height, the `.card` of the design: the card fill, the border and the
/// radius of frame, clipped to the card, with the content of the card inside.
pub fn card_frame(
    look: &Look,
    frame: Frame,
    width: Pixels,
    height: Pixels,
    content: impl IntoElement,
) -> impl IntoElement {
    div()
        .w(width)
        .h(height)
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(look.palette.card)
        .border(frame.border)
        .border_color(frame.color)
        .rounded(frame.radius)
        .child(content)
}

/// card_header draws the header row of a content card, the `.card-h` of the design: a band of width and height named
/// `core.card.header` with the role `group`, with the side padding `card-head-pad` and the gap `card-head-gap`, the line of the
/// theme border width in line under it (edge, and rule at the seam), and the accent dot of `card-head-dot` in the rail color first,
/// before the head buttons and the tabs of content ([headers](../../../docs/spec/groups.md#headers)).
pub fn card_header(
    binder: &Rc<Binder>,
    look: &Look,
    line: Rgba,
    width: Pixels,
    height: Pixels,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
    let dot = declared.length("card-head-dot");
    Bound::new(
        binder.clone(),
        "core.card.header",
        div()
            .w(width)
            .h(height)
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .px(declared.length("card-head-pad"))
            .gap(declared.length("card-head-gap"))
            .overflow_hidden()
            .border_b(look.palette.bw)
            .border_color(line)
            .child(
                div()
                    .size(dot)
                    .flex_shrink_0()
                    .rounded(dot / 2.)
                    .bg(look.palette.rail),
            )
            .child(content),
    )
    .role("group")
}

/// card_status_row draws the status line of a content card of height, named `core.card.status` with the role `status`: a row with
/// the side padding `space-2` and the line of the theme border width in line above it, which holds the state and the text of its
/// active tab.
pub fn card_status_row(
    binder: &Rc<Binder>,
    look: &Look,
    line: Rgba,
    height: Pixels,
    content: impl IntoElement,
) -> impl IntoElement {
    Bound::new(
        binder.clone(),
        "core.card.status",
        div()
            .w_full()
            .h(height)
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .px(declarations().length("space-2"))
            .overflow_hidden()
            .border_t(look.palette.bw)
            .border_color(line)
            .child(content),
    )
    .role("status")
}

/// status_note draws a text of a card status line in color, in the caption size on one line, cut with an ellipsis at the end of its
/// room.
pub fn status_note(look: &Look, text: impl Into<SharedString>, color: Rgba) -> impl IntoElement {
    div()
        .min_w_0()
        .flex_shrink(1.)
        .truncate()
        .text_size(look.text("text-caption-at-base"))
        .text_color(color)
        .child(text.into())
}

/// GroupColors are the colors of a group card at its level (`groupLook` of `group-look.js`): its header, the line under its header
/// and its body.
#[derive(Clone, Copy)]
pub struct GroupColors {
    pub head: Rgba,
    pub line: Rgba,
    pub body: Rgba,
}

/// group_body draws the body of a group card of width by height, the area inside its frame around its members, in the body color and
/// the radius of frame, with the members inside.
pub fn group_body(
    colors: GroupColors,
    frame: Frame,
    width: Pixels,
    height: Pixels,
    members: impl IntoElement,
) -> impl IntoElement {
    div()
        .relative()
        .w(width)
        .h(height)
        .bg(colors.body)
        .rounded(frame.radius)
        .child(members)
}

/// group_header draws the header row of a group card, a band of width and height named `core.group.header` with the role `group`,
/// with the side padding pad and the gap `card-head-gap`, in the head color with the line of the theme border width under it.
pub fn group_header(
    binder: &Rc<Binder>,
    look: &Look,
    colors: GroupColors,
    width: Pixels,
    height: Pixels,
    pad: Pixels,
    content: impl IntoElement,
) -> impl IntoElement {
    Bound::new(
        binder.clone(),
        "core.group.header",
        div()
            .w(width)
            .h(height)
            .flex()
            .flex_row()
            .items_center()
            .px(pad)
            .gap(declarations().length("card-head-gap"))
            .overflow_hidden()
            .bg(colors.head)
            .border_b(look.palette.bw)
            .border_color(colors.line)
            .child(content),
    )
    .role("group")
}

/// group_frame draws the frame of a group card at left and top in its parent, width by height, over the header, so the line runs
/// around the whole card. With a border, frame draws the border and the radius of a card; at the seam the card has no border of its
/// own, and the frame draws the line of the theme border width one line outside the rectangle, square, so the mark of the focus
/// colors that line.
pub fn group_frame(
    look: &Look,
    frame: Frame,
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
) -> impl IntoElement {
    let line = look.palette.bw;
    let seam = frame.border == Pixels::ZERO;
    div()
        .absolute()
        .when(seam, |outline| {
            outline
                .left(left - line)
                .top(top - line)
                .w(width + line * 2.)
                .h(height + line * 2.)
                .border(line)
        })
        .when(!seam, |outline| {
            outline
                .left(left)
                .top(top)
                .w(width)
                .h(height)
                .border(frame.border)
                .rounded(frame.radius)
        })
        .border_color(frame.color)
}
