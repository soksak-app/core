//! The notice components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! panel of the notice center with its head buttons, rows, entries, unread dot, progress bar and empty state, and the status line of a
//! card for its notice ([notices](../../../docs/spec/notifications.md#notices)). Each component takes its measures from the chrome
//! tokens of `workbench.json` and its colors from the look.

use std::rc::Rc;

use gpui_kit::{
    BoxShadow, Edges, InteractiveElement, IntoElement, ParentElement, Pixels, Rgba, SharedString,
    StatefulInteractiveElement, Styled, base::Button, div, point, prelude::FluentBuilder, px,
    relative, rgba,
};

use crate::{
    binder::{Binder, Press},
    components::{Look, declared, mix, transparent},
    components_binder::Bound,
};

/// edges returns the chrome token name, the padding shorthand of CSS with one to four lengths in px, as its four edges.
fn edges(name: &str) -> Edges<Pixels> {
    let text = declared().token(name);
    let lengths: Vec<Pixels> = text
        .split_whitespace()
        .map(|length| {
            length
                .strip_suffix("px")
                .and_then(|number| number.parse::<f32>().ok())
                .map(px)
                .unwrap_or_else(|| {
                    panic!("workbench.json: chrome token {name} is {text:?}, not lengths in px")
                })
        })
        .collect();
    let (top, right, bottom, left) = match lengths[..] {
        [all] => (all, all, all, all),
        [y, x] => (y, x, y, x),
        [top, x, bottom] => (top, x, bottom, x),
        [top, right, bottom, left] => (top, right, bottom, left),
        _ => panic!("workbench.json: chrome token {name} is {text:?}, not one to four lengths"),
    };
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

/// shadow returns the shadow of the chrome tokens `<prefix>-x`, `<prefix>-y`, `<prefix>-blur` and `<prefix>-alpha`, black at that
/// alpha; a shadow without an x token has the offset 0 across.
fn shadow(prefix: &str, x: bool) -> Vec<BoxShadow> {
    let declared = declared();
    let offset_x = if x {
        declared.length(&format!("{prefix}-x"))
    } else {
        px(0.)
    };
    vec![BoxShadow {
        color: mix(
            rgba(0x000000ff),
            declared.number(&format!("{prefix}-alpha")),
            transparent(),
        )
        .into(),
        offset: point(offset_x, declared.length(&format!("{prefix}-y"))),
        blur_radius: declared.length(&format!("{prefix}-blur")),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// notice_icon keeps the room of the notice icon name, size on each side. The notice icons stand on the 24 box of the declared icons
/// with the stroke width 2, and the asset source of the shared components serves only the 16 box of the design icons, so this
/// placeholder draws nothing until that source serves the notice form.
fn notice_icon(_name: &str, size: Pixels, _color: Rgba) -> impl IntoElement {
    div().size(size).flex_shrink_0()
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
    let declared = declared();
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

/// notice_scroll draws the scroll area of the center, which holds its head, filters, groups and foot.
pub fn notice_scroll(content: impl IntoElement) -> impl IntoElement {
    div()
        .id("core.notices.scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(content)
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

/// notice_bar draws a row of a section of the center with the padding of that section and the gap `toast-gap`, its items centered
/// on the cross axis.
pub fn notice_bar(section: Section, content: impl IntoElement) -> impl IntoElement {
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
            .gap(declared().length("toast-gap")),
        pad,
    )
    .child(content)
}

/// notice_column draws a column of the center with the gap `toast-gap`: a group, or the text and the rows of an entry.
pub fn notice_column(content: impl IntoElement) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(declared().length("toast-gap"))
        .child(content)
}

/// notice_spacer draws the empty box that takes the free width of a row.
pub fn notice_spacer() -> impl IntoElement {
    div().flex_1()
}

/// notice_heading draws the title of the center in fg on one line, in the size `notice-title-size`.
pub fn notice_heading(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .whitespace_nowrap()
        .text_size(declared().length("notice-title-size"))
        .text_color(look.palette.fg)
        .child(text.into())
}

/// notice_muted_line draws one line of muted text, such as a group label, a source or a time.
pub fn notice_muted_line(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .whitespace_nowrap()
        .text_color(look.palette.muted)
        .child(text.into())
}

/// notice_body_text draws a wrapped muted text, the text of an entry or the rule of the lifetime of the entries.
pub fn notice_body_text(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    div().text_color(look.palette.muted).child(text.into())
}

/// notice_title_text draws the title of an entry, wrapped, in fg.
pub fn notice_title_text(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    div().text_color(look.palette.fg).child(text.into())
}

/// HeadButton is an icon button of the head of the center: its element name, its label, its notice icon and whether it is disabled.
#[derive(Clone)]
pub struct HeadButton {
    pub name: SharedString,
    pub label: SharedString,
    pub icon: SharedString,
    pub disabled: bool,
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
    let declared = declared();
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
        .child(notice_icon(
            &head.icon,
            declared.length("notice-glyph"),
            look.palette.muted,
        ));
    let bound = Bound::new(binder.clone(), head.name, button).role("button");
    match press {
        Some(press) => bound.on_press(press),
        None => bound,
    }
}

/// notice_empty draws the empty state of the list: the bell above the text of the filter in the muted color, centered with the
/// padding `notice-empty-pad` and the gap `toast-gap`.
pub fn notice_empty(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    let declared = declared();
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
    .child(notice_muted_line(look, text))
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
    let declared = declared();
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
        .on_press(press)
}

/// notice_progress draws the bar of a progress entry, `notice-prog-h` high with the radius `notice-prog-radius`: the track in the
/// edge color with the done part of fraction, between 0 and 1, in the focus color.
pub fn notice_progress(look: &Look, fraction: f32) -> impl IntoElement {
    let declared = declared();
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

/// notice_card_line draws the status line of a card for its notice, named `core.card.notice` with the role `status`:
/// `notice-line-h` high with the gap and the side padding `notice-line-gap`, with the title of the notice in the caption size and fg,
/// cut with an ellipsis, after the content of the line. A warning or an error line takes tone, the color of its kind, at the share
/// `notice-tone-mix` over the card; the other lines have no fill.
pub fn notice_card_line(
    binder: &Rc<Binder>,
    look: &Look,
    tone: Option<Rgba>,
    title: impl Into<SharedString>,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declared();
    let gap = declared.length("notice-line-gap");
    let share = declared.share("notice-tone-mix");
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
                .child(title.into()),
        );
    Bound::new(binder.clone(), "core.card.notice", line).role("status")
}
