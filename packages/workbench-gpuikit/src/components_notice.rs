//! The notice components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! panel of the notice center with its head buttons, filter segment, text buttons, rows, entries, unread dot, turning ring, source
//! chip, progress bar and empty state, and the status line of a card for its notice
//! ([notices](../../../docs/spec/notifications.md#notices)). Each component takes its measures from the chrome
//! tokens of `workbench.json` and its colors from the look.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, Axis, BoxShadow, Edges, ElementId, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Pixels, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Transformation,
    base::{Button, Radio, RadioGroup},
    div, percentage, point,
    prelude::FluentBuilder,
    px, relative, rgba, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, Icon, Look, StackFont, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
};

/// edges returns the declared box name, the padding shorthand of CSS, as its four edges.
fn edges(name: &str) -> Edges<Pixels> {
    let [top, right, bottom, left] = declarations().lengths(name);
    Edges {
        top,
        right,
        bottom,
        left,
    }
}

/// padded gives element the padding edges.
fn padded<E: Styled>(element: E, edges: Edges<Pixels>) -> E {
    element
        .pt(edges.top)
        .pr(edges.right)
        .pb(edges.bottom)
        .pl(edges.left)
}

/// shadow returns the declared shadow prefix in black at its alpha, with its offset across when across is true.
fn shadow(prefix: &str, across: bool) -> Vec<BoxShadow> {
    let shadow = declarations().shadow(prefix, across);
    vec![BoxShadow {
        color: mix(rgba(0x000000ff), shadow.alpha, transparent()).into(),
        offset: point(shadow.x, shadow.y),
        blur_radius: shadow.blur,
        spread_radius: px(0.),
        inset: false,
    }]
}

/// notice_icon draws the declared notice icon name of `workbench.json`, size on each side, in color: the icon on the box 24 with the
/// stroke width icon-stroke, as the page workbench draws the icons of the notices.
pub fn notice_icon(name: &str, size: Pixels, color: Rgba) -> Icon {
    Icon::new(SharedString::from(name.to_string()), size, color).drawn("24", "icon-stroke")
}

/// notice_panel draws the panel of the center below the title bar of height top, named `core.notices.panel` with the role `group`,
/// `notice-center-w` wide on the card fill with the radius `notice-radius`: a drawer at the right edge of the full body height with
/// the shadow `notice-drawer-shadow-*`, or a popover at the inset `toast-right` of at most `notice-center-max-h` with the shadow
/// `notice-shadow-*`.
pub fn notice_panel(
    binder: &Rc<Binder>,
    look: &Look,
    drawer: bool,
    top: Pixels,
    body: Pixels,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
    let panel = div()
        .w(declared.length("notice-center-w"))
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(look.palette.card)
        .rounded(declared.length("notice-radius"))
        .map(|panel| {
            if drawer {
                panel.h(body).shadow(shadow("notice-drawer-shadow", true))
            } else {
                panel
                    .h(declared.length("notice-center-max-h").min(body))
                    .shadow(shadow("notice-shadow", false))
            }
        })
        .child(content);
    div()
        .absolute()
        .top(top)
        .map(|place| {
            if drawer {
                place.right_0()
            } else {
                place.right(declared.length("toast-right"))
            }
        })
        .child(Bound::new(binder.clone(), "core.notices.panel", panel).role("group"))
}

/// notice_scroll draws the scroll area of the center, which holds its parts: its head, filters, groups and foot.
pub fn notice_scroll(parts: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    div()
        .id("notices-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .children(parts)
}

/// Section is a section of the center whose bar has the padding of its chrome token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    /// The head, with the padding `notice-head-pad`.
    Head,
    /// The bar under the head, with the padding `notice-bar-pad`.
    Bar,
    /// The label of a group, with the padding `notice-group-pad`.
    Group,
    /// The foot, with the padding `notice-foot-pad`.
    Foot,
}

/// notice_bar draws a row of the items of a section of the center with the padding of that section and the gap `toast-gap`, its
/// items centered on the cross axis.
pub fn notice_bar(
    section: Section,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let pad = edges(match section {
        Section::Head => "notice-head-pad",
        Section::Bar => "notice-bar-pad",
        Section::Group => "notice-group-pad",
        Section::Foot => "notice-foot-pad",
    });
    padded(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(declarations().length("toast-gap")),
        pad,
    )
    .children(items)
}

/// notice_column draws a column of the parts of the center with the gap `toast-gap`: a group, or the text and the rows of an entry.
pub fn notice_column(parts: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(declarations().length("toast-gap"))
        .children(parts)
}

/// notice_spacer draws the empty box that takes the free width of a row.
pub fn notice_spacer() -> impl IntoElement {
    div().flex_1()
}

/// NoticeText is a text piece of the center, each with its own look ([notice center](../../../docs/spec/notifications.md#notice-center)).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeText {
    /// The title of the head.
    Heading,
    /// The label of a group.
    Group,
    /// The title of an entry, which wraps.
    Title,
    /// The text of an entry, which wraps.
    Body,
    /// The time of an entry.
    Time,
    /// The text of the source chip of an entry.
    Source,
    /// The rule of the lifetime of the entries in the foot, which wraps.
    Foot,
    /// The text of the empty state.
    Empty,
    /// The label of the quiet switch.
    Quiet,
}

/// NoticeTextLook is the look of a text piece of the center: its size, or none for the size of the center around it, its weight, or
/// none for the regular weight, its color, whether it draws in the mono font `mono-system` (`--font-mono` of the page), and the fill of
/// the box around it, if it has one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NoticeTextLook {
    pub size: Option<Pixels>,
    pub weight: Option<f32>,
    pub color: Rgba,
    pub mono: bool,
    pub fill: Option<Rgba>,
}

/// notice_text_look returns the look of the text piece part of the center in look, the look of its `.notice-center` rule of the page
/// (`packages/workbench/app.css`): the head title at `notice-title-size` and weight 650, a group label in fg3 at the caption size and
/// weight 650, an entry title at the small size and weight 600, an entry text in fg2 at the small size, the time in the mono font in fg3
/// at `notice-src-size`, the source chip in the mono font in fg2 at `notice-src-size` on bg4, the foot and the empty state muted at the
/// caption size, and the quiet label in fg2 at the caption size.
pub fn notice_text_look(look: &Look, part: NoticeText) -> NoticeTextLook {
    let declared = declarations();
    let p = &look.palette;
    let caption = look.text("text-caption-at-base");
    let small = look.text("text-small-at-base");
    let src = declared.length("notice-src-size");
    let sized = |size, color| NoticeTextLook {
        size: Some(size),
        weight: None,
        color,
        mono: false,
        fill: None,
    };
    match part {
        NoticeText::Heading => NoticeTextLook {
            weight: Some(650.),
            ..sized(declared.length("notice-title-size"), p.fg)
        },
        NoticeText::Group => NoticeTextLook {
            weight: Some(650.),
            ..sized(caption, p.fg3)
        },
        NoticeText::Title => NoticeTextLook {
            weight: Some(600.),
            ..sized(small, p.fg)
        },
        NoticeText::Body => sized(small, p.fg2),
        NoticeText::Time => NoticeTextLook {
            mono: true,
            ..sized(src, p.fg3)
        },
        NoticeText::Source => NoticeTextLook {
            mono: true,
            fill: Some(p.bg4),
            ..sized(src, p.fg2)
        },
        NoticeText::Foot | NoticeText::Empty => sized(caption, p.muted),
        NoticeText::Quiet => sized(caption, p.fg2),
    }
}

/// notice_text draws the text piece part of the center in its look: the title, the text and the foot wrap, the other pieces stay on
/// one line.
pub fn notice_text(
    look: &Look,
    part: NoticeText,
    text: impl Into<SharedString>,
) -> impl IntoElement {
    let drawn = notice_text_look(look, part);
    let wraps = matches!(
        part,
        NoticeText::Title | NoticeText::Body | NoticeText::Foot
    );
    div()
        .when(!wraps, |text| text.whitespace_nowrap())
        .when_some(drawn.size, |text, size| text.text_size(size))
        .when_some(drawn.weight, |text, weight| {
            text.font_weight(FontWeight(weight))
        })
        .when(drawn.mono, |text| {
            text.stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
        })
        .text_color(drawn.color)
        .child(text.into())
}

/// notice_heading draws the title of the center, the text piece Heading.
pub fn notice_heading(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    notice_text(look, NoticeText::Heading, text)
}

/// notice_title_text draws the title of an entry, the text piece Title.
pub fn notice_title_text(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    notice_text(look, NoticeText::Title, text)
}

/// HeadButton is an icon button of the head of the center: its element name, its label, its notice icon, whether it is disabled, and
/// the size of a tool of the title bar for an icon that the head draws as the title bar draws it, such as the settings icon.
#[derive(Clone)]
pub struct HeadButton {
    pub name: SharedString,
    pub label: SharedString,
    pub icon: SharedString,
    pub disabled: bool,
    pub tool: Option<Pixels>,
}

/// notice_head_button draws an icon button of the head of the center, named by the button with the role `button`: a square of
/// `notice-icon-box` around its notice icon of the size `notice-glyph` in the muted color, which runs press when a person or the binder
/// presses it. A disabled button takes no press and fades to `button-disabled-opacity` with the not-allowed cursor.
pub fn notice_head_button(
    binder: &Rc<Binder>,
    look: &Look,
    head: HeadButton,
    press: Press,
) -> impl IntoElement {
    let declared = declarations();
    let press = (!head.disabled).then_some(press);
    let button = Button::new(SharedString::from(format!("{}:head", head.name)))
        .accessibility_label(head.label)
        .disabled(head.disabled)
        .size(declared.length("notice-icon-box"))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .map(|button| {
            if head.disabled {
                button
                    .opacity(declared.number("button-disabled-opacity"))
                    .cursor_not_allowed()
            } else {
                button.cursor_pointer()
            }
        })
        .when_some(press.clone(), |button, press| {
            button.on_click(move |_, window, cx| press(window, cx))
        })
        .child(match head.tool {
            // A tool of the title bar draws its icon with the stroke act-stroke.
            Some(size) => {
                Icon::new(head.icon.clone(), size, look.palette.muted).drawn("24", "act-stroke")
            }
            None => notice_icon(
                &head.icon,
                declared.length("notice-glyph"),
                look.palette.muted,
            ),
        });
    let bound = Bound::new(binder.clone(), head.name, button)
        .role("button")
        .text("")
        .disabled(head.disabled);
    match press {
        Some(press) => bound.on_press(press),
        None => bound,
    }
}

/// notice_empty draws the empty state of the list: the bell above the text of the filter in the muted color, centered with the
/// padding `notice-empty-pad` and the gap `toast-gap`.
pub fn notice_empty(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    let declared = declarations();
    padded(
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(declared.length("toast-gap")),
        edges("notice-empty-pad"),
    )
    .child(notice_icon(
        "bell",
        declared.length("notice-glyph"),
        look.palette.muted,
    ))
    .child(notice_text(look, NoticeText::Empty, text))
}

/// notice_entry draws the press target of an entry, a button named `core.notices.entry` with the role `button`, which runs press
/// when a person or the binder presses it: a row with the padding `notice-item-pad` and the gap `toast-gap`, on the bg color while
/// the entry is shown. While the entry is unread, dot is the color of its unread dot of `notice-entry-dot-size` at
/// `notice-dot-left` and `notice-dot-top`.
pub fn notice_entry(
    binder: &Rc<Binder>,
    look: &Look,
    id: impl Into<SharedString>,
    shown: bool,
    dot: Option<Rgba>,
    press: Press,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
    let size = declared.length("notice-entry-dot-size");
    let click = press.clone();
    let id: SharedString = id.into();
    let entry = padded(
        Button::new(SharedString::from(format!("core.notices.entry:{id}")))
            .relative()
            .w_full()
            .flex()
            .flex_row()
            .items_start()
            .gap(declared.length("toast-gap")),
        edges("notice-item-pad"),
    )
    .when(shown, |entry| entry.bg(look.palette.bg))
    .on_click(move |_, window, cx| click(window, cx))
    .when_some(dot, |entry, color| {
        entry.child(
            div()
                .absolute()
                .left(declared.length("notice-dot-left"))
                .top(declared.length("notice-dot-top"))
                .size(size)
                .rounded(size / 2.)
                .bg(color),
        )
    })
    .child(content);
    Bound::new(binder.clone(), "core.notices.entry", entry)
        .role("button")
        .disabled(false)
        .on_press(press)
}

/// notice_progress draws the bar of a progress entry, `notice-prog-h` high with the radius `notice-prog-radius`: the track in the
/// edge color with the done part of fraction, between 0 and 1, in the focus color.
pub fn notice_progress(look: &Look, fraction: f32) -> impl IntoElement {
    let declared = declarations();
    let (height, radius) = (
        declared.length("notice-prog-h"),
        declared.length("notice-prog-radius"),
    );
    div()
        .w_full()
        .h(height)
        .flex()
        .flex_row()
        .bg(look.palette.edge)
        .rounded(radius)
        .child(
            div()
                .w(relative(fraction.clamp(0., 1.)))
                .h_full()
                .bg(look.palette.focus)
                .rounded(radius),
        )
}

/// notice_action draws an action of a notice, a text button named `core.notices.action` with the role `button` in the caption size
/// and the accent color rail, which runs press when a person or the binder presses it. id is the id of the notice and label the text
/// of the action.
pub fn notice_action(
    binder: &Rc<Binder>,
    look: &Look,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    press: Press,
) -> impl IntoElement {
    let (id, label): (SharedString, SharedString) = (id.into(), label.into());
    let click = press.clone();
    let button = Button::new(SharedString::from(format!(
        "core.notices.action:{id}:{label}"
    )))
    .flex_none()
    .whitespace_nowrap()
    .cursor_pointer()
    .text_size(look.text("text-caption-at-base"))
    .text_color(look.palette.rail)
    .on_click(move |_, window, cx| click(window, cx))
    .child(label);
    Bound::new(binder.clone(), "core.notices.action", button)
        .role("button")
        .on_press(press)
}

/// notice_card_line draws the status line of a card for its notice, named `core.card.notice` with the role `status`:
/// `notice-line-h` high with the gap and the side padding `notice-line-gap`, with the title of the notice in the caption size and fg,
/// cut with an ellipsis, between the lead of the line, the icon of its kind, and its tail, its text, its action and its close control.
/// A warning or an error line takes tone, the color of its kind, at the share `notice-tone-mix` over the card; the other lines have
/// no fill.
pub fn notice_card_line(
    binder: &Rc<Binder>,
    look: &Look,
    tone: Option<Rgba>,
    title: impl Into<SharedString>,
    content: impl IntoElement,
    tail: Vec<AnyElement>,
) -> impl IntoElement {
    let declared = declarations();
    let gap = declared.length("notice-line-gap");
    let share = declared.share("notice-tone-mix");
    let title: SharedString = title.into();
    let line = div()
        .w_full()
        .h(declared.length("notice-line-h"))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(gap)
        .px(gap)
        .when_some(tone, |line, tone| line.bg(mix(tone, share, transparent())))
        .child(content)
        .child(
            div()
                .min_w_0()
                .flex_shrink(1.)
                .truncate()
                .text_size(look.text("text-caption-at-base"))
                .text_color(look.palette.fg)
                .child(title.clone()),
        )
        .children(tail);
    Bound::new(binder.clone(), "core.card.notice", line)
        .role("status")
        .text(title)
}

/// FilterChoice is a button of the filter segment of the center: its filter, its text with the count of its entries, and the handler
/// that its press runs.
#[derive(Clone)]
pub struct FilterChoice {
    pub filter: SharedString,
    pub text: SharedString,
    pub press: Press,
}

/// notice_filters draws the filter segment of the center, a radio group `notice-seg-h` high on the bg fill with the radius
/// `notice-radius-sm` and an inset of the border width: each choice is a radio named `core.notices.filter` with the parameter
/// `filter`, the side padding `notice-filter-pad` and the radius `notice-radius-xs` in the caption size, the checked one in fg on the
/// card fill and the others in muted, which runs its press when a person or the binder presses it.
pub fn notice_filters(
    binder: &Rc<Binder>,
    look: &Look,
    choices: Vec<FilterChoice>,
    now: &str,
) -> impl IntoElement {
    let declared = declarations();
    let count = choices.len();
    let pad = edges("notice-filter-pad");
    let mut group = RadioGroup::new("notice-filters")
        .axis(Axis::Horizontal)
        .flex()
        .flex_none()
        .items_center()
        .h(declared.length("notice-seg-h"))
        .p(look.palette.bw)
        .rounded(declared.length("notice-radius-sm"))
        .bg(look.palette.bg)
        .aria_label(SharedString::from("알림 필터"));
    for (index, choice) in choices.into_iter().enumerate() {
        let on = choice.filter.as_ref() == now;
        let click = choice.press.clone();
        let segment = Radio::new(ElementId::Name(
            format!("core.notices.filter/{index}").into(),
        ))
        .checked(on)
        .set_position(index + 1, count)
        .accessibility_label(choice.text.clone())
        .h_full()
        .flex()
        .items_center()
        .pl(pad.left)
        .pr(pad.right)
        .rounded(declared.length("notice-radius-xs"))
        .whitespace_nowrap()
        .cursor_pointer()
        .text_size(look.text("text-caption-at-base"))
        .text_color(if on {
            look.palette.fg
        } else {
            look.palette.muted
        })
        .when(on, |segment| segment.bg(look.palette.card))
        .on_change(move |_, _, window, cx| click(window, cx))
        .child(choice.text.clone());
        group = group.child(
            Bound::new(binder.clone(), "core.notices.filter", segment)
                .role("radio")
                .text(choice.text.to_string())
                .params(serde_json::json!({"filter": choice.filter.to_string()}))
                .on_press(choice.press),
        );
    }
    group
}

/// notice_text_button draws a text button of the center, named name with the role `button` and the params params, in the caption size
/// and the muted color, fg while the pointer is over it, which runs press when a person or the binder presses it: the button
/// Clear of a group and the button Clear all of the foot.
pub fn notice_text_button(
    binder: &Rc<Binder>,
    look: &Look,
    name: &str,
    params: serde_json::Value,
    label: impl Into<SharedString>,
    press: Press,
) -> impl IntoElement {
    let label: SharedString = label.into();
    let click = press.clone();
    let fg = look.palette.fg;
    let button = Button::new(SharedString::from(format!("{name}:{params}")))
        .flex_none()
        .whitespace_nowrap()
        .cursor_pointer()
        .text_size(look.text("text-caption-at-base"))
        .text_color(look.palette.muted)
        .hover(move |button| button.text_color(fg))
        .on_click(move |_, window, cx| click(window, cx))
        .child(label.clone());
    Bound::new(binder.clone(), SharedString::from(name.to_string()), button)
        .role("button")
        .text(label.to_string())
        .params(params)
        .on_press(press)
}

/// notice_ring draws the mark of a progress entry, the element `core.notices.ring`: the declared icon `notice-progress` of the size
/// `notice-glyph` in the focus color, which turns once in each `spinner-turn` while the entry runs. It runs no command.
pub fn notice_ring(binder: &Rc<Binder>, look: &Look, id: &str) -> impl IntoElement {
    let declared = declarations();
    let size = declared.length("notice-glyph");
    let turn = Duration::from_secs_f32(declared.unit("spinner-turn", "s"));
    let path = notice_icon("notice-progress", size, look.palette.focus).path();
    let ring = svg()
        .path(path)
        .flex_none()
        .size(size)
        .text_color(look.palette.focus)
        .with_animation(
            ElementId::Name(format!("core.notices.ring:{id}").into()),
            Animation::new(turn).repeat(),
            |ring, delta| ring.with_transformation(Transformation::rotate(percentage(delta))),
        );
    Bound::new(
        binder.clone(),
        "core.notices.ring",
        div().flex_none().child(ring),
    )
    .role("img")
}

/// notice_chip draws the source chip of an entry: the text piece Source on its fill, with the padding `notice-chip-pad` and the radius
/// `notice-radius-xs`.
pub fn notice_chip(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    let drawn = notice_text_look(look, NoticeText::Source);
    padded(div(), edges("notice-chip-pad"))
        .flex_none()
        .rounded(declarations().length("notice-radius-xs"))
        .when_some(drawn.fill, |chip, fill| chip.bg(fill))
        .child(notice_text(look, NoticeText::Source, text))
}

/// notice_meta_row draws a row of the parts of an entry under its text, its source chip and its actions, with the gap
/// `notice-act-gap` and the top margin `notice-act-top`.
pub fn notice_meta_row(parts: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    let declared = declarations();
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(declared.length("notice-act-gap"))
        .mt(declared.length("notice-act-top"))
        .children(parts)
}

/// notice_entry_parts draws the parts of an entry in its row: the mark of its kind in a column `notice-item-grid` wide, its body,
/// which takes the free width, and its side column with the time and the close control, which keeps the gap `notice-meta-gap` and
/// the top margin `notice-meta-top`.
pub fn notice_entry_parts(
    mark: impl IntoElement,
    body: impl IntoElement,
    side: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let declared = declarations();
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_start()
        .child(
            div()
                .flex_none()
                .w(declared.length("notice-item-grid"))
                .child(mark),
        )
        .child(div().flex_1().min_w_0().child(body))
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap(declared.length("notice-meta-gap"))
                .mt(declared.length("notice-meta-top"))
                .children(side),
        )
}
