//! The card components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! frame, the header and the status line of a content card, and the body, the header and the frame of a group card
//! ([drawing](../../../docs/spec/groups.md#drawing)). Each component takes its measures from the chrome tokens of `workbench.json` and
//! its colors from the look; the corner radius, the border width and the colors that follow the radius and the gap settings, the seam
//! and the focus come from the caller, which reads those settings.

use std::rc::Rc;

use gpui_kit::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Rgba, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    px,
};

use crate::{
    binder::{Binder, Press},
    components::{Look, hovered, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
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
/// radius of frame, clipped to the card, with the parts of the card inside in a column: its header, its body and its status line.
pub fn card_frame(
    look: &Look,
    frame: Frame,
    width: Pixels,
    height: Pixels,
    parts: impl IntoIterator<Item = impl IntoElement>,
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
        .children(parts)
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

/// stage draws the stage of the shown space, width by height: the box that holds the plane at its inset and every card and rule of
/// the plane at its rectangle in the stage, each of which stands out of the flow of the stage.
pub fn stage(
    width: Pixels,
    height: Pixels,
    parts: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .relative()
        .flex_shrink_0()
        .w(width)
        .h(height)
        .overflow_hidden()
        .children(parts)
}

/// card_place draws a content card at its rectangle rect in the stage, the element `core.card` of the key key with the role `group`,
/// which runs press when a person or the binder presses it; the card, the frame of [card_frame], fills the rectangle.
pub fn card_place(
    binder: &Rc<Binder>,
    key: impl Into<SharedString>,
    rect: Bounds<Pixels>,
    press: Press,
    card: impl IntoElement,
) -> impl IntoElement {
    let key: SharedString = key.into();
    let click = press.clone();
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .w(rect.size.width)
        .h(rect.size.height)
        .child(
            Bound::new(
                binder.clone(),
                "core.card",
                div()
                    .id(ElementId::Name(format!("core.card/{key}").into()))
                    .size_full()
                    .on_click(move |_, window, cx| click(window, cx))
                    .child(card),
            )
            .role("group")
            .on_press(press),
        )
}

/// card_body draws the body of a content card below its header: the room that the header and the status line leave, where the view
/// of its active tab stands.
pub fn card_body() -> impl IntoElement {
    div().relative().w_full().flex_grow(1.).min_h(px(0.))
}

/// card_tabs draws the row of the tabs of a card head, `card-tabs-gap` apart, which takes the room that the head leaves and clips the
/// tabs that do not fit.
pub fn card_tabs(tabs: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .flex_grow(1.)
        .min_w(px(0.))
        .overflow_hidden()
        .gap(declarations().length("card-tabs-gap"))
        .children(tabs)
}

/// The mark of the close control of a card tab.
const TAB_CLOSE_MARK: &str = "✕";

/// CardTab is a tab of a card head, the `.tab` of the design: the whole tab is the button `core.card.tab`, which shows the tab, with
/// its name in the card tab text size inside the padding `tab-pad-y` and `tab-pad-x`, cut at `tab-max-w`, and the close control
/// `core.card.tab-close` after the name. The tab in front takes fg mixed at `chip-sel-mix` as its fill and fg as its text; a tab behind
/// has fg3, and fg while the pointer stands on it. The close mark stands at the opacity `tab-x-opacity`, and the pointer over it fills
/// it with no mixed at `tab-x-hover-mix` ([card tabs](../../../docs/spec/example-model.md#card-tabs)).
#[derive(IntoElement)]
pub struct CardTab {
    binder: Rc<Binder>,
    key: SharedString,
    title: SharedString,
    on: bool,
    look: Look,
    press: Option<Press>,
    close: Option<Press>,
}

impl CardTab {
    /// new returns the tab key of a card with the title title.
    pub fn new(
        binder: &Rc<Binder>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            key: key.into(),
            title: title.into(),
            on: false,
            look,
            press: None,
            close: None,
        }
    }

    /// on marks the active tab of its card.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// on_press sets the handler that a press of the tab runs.
    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// on_close sets the handler that a press of the close control runs.
    pub fn on_close(mut self, close: Press) -> Self {
        self.close = Some(close);
        self
    }
}

impl RenderOnce for CardTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let size = self.look.text("card-tab-at-base");
        let (hover, on_hover) = hovered(
            ElementId::Name(format!("core.card.tab/{}/hover", self.key).into()),
            window,
            cx,
        );
        let color = if self.on || hover { p.fg } else { p.fg3 };
        let radius = px((f32::from(p.r) * d.number("r-xs-ratio")).round());
        let line = px((f32::from(size) * d.number("line-height") + 1e-3).floor());
        let hover_fill = mix(p.no, d.share("tab-x-hover-mix"), transparent());
        let closing = self.close.clone().map(|close| {
            let click = close.clone();
            let mark = div()
                .id(ElementId::Name(
                    format!("core.card.tab-close/{}", self.key).into(),
                ))
                .flex_none()
                .ml(d.length("tab-gap"))
                .px(d.length("tab-x-pad"))
                .rounded(radius)
                .text_size(size)
                .line_height(px(f32::from(size).floor()))
                .text_color(color)
                .opacity(d.number("tab-x-opacity"))
                .hover(move |mark| mark.opacity(1.).bg(hover_fill))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    click(window, cx)
                })
                .child(TAB_CLOSE_MARK);
            Bound::new(self.binder.clone(), "core.card.tab-close", mark)
                .role("button")
                .on_press(close)
        });
        let press = self.press.clone();
        let tab = div()
            .id(ElementId::Name(
                format!("core.card.tab/{}", self.key).into(),
            ))
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .max_w(d.length("tab-max-w"))
            .py(d.length("tab-pad-y"))
            .px(d.length("tab-pad-x"))
            .rounded(radius)
            .when(self.on, |tab| {
                tab.bg(mix(p.fg, d.share("chip-sel-mix"), transparent()))
            })
            .on_hover(on_hover)
            .when_some(press, |tab, press| {
                tab.on_click(move |_, window, cx| press(window, cx))
            })
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(size)
                    .line_height(line)
                    .text_color(color)
                    .child(self.title),
            )
            .children(closing);
        let bound = Bound::new(self.binder, "core.card.tab", tab).role("button");
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}
