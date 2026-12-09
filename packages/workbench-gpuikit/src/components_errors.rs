//! The toast components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the box
//! of a toast with its title, its text, its actions and its close control, the popup that holds the stack, the stack, and the count
//! of the toasts that the stack does not show ([toasts](../../../docs/spec/notifications.md#toasts)). The delay after which a toast
//! closes by itself belongs to the notice model, so the toasts are GPUI elements and not the `ToastManager` of `gpui_base`. Each
//! component takes its measures from the chrome tokens of `workbench.json` and its colors from the look.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Rgba, SharedString, StatefulInteractiveElement, Styled, Window, base::Button, div, px,
    relative,
};

use crate::{
    binder::{Binder, Press},
    components::{FrameLook, Icon, Look, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
};

/// toast_box draws the box of a toast of width, the `.c-toast` of the design: a row with the padding `toast-pad-top`,
/// `toast-pad-right`, `toast-pad-bottom` and `toast-pad-x` and the gap `toast-gap`, on the card fill with the middle radius, the
/// radius setting by `r-sm-ratio` rounded to a point, and the line height `line-height`. It holds parts in its row: the body of the
/// toast, the action of the line form, and its close control.
pub fn toast_box(
    look: &Look,
    radius: Pixels,
    width: Pixels,
    parts: Vec<AnyElement>,
) -> impl IntoElement {
    let declared = declarations();
    div()
        .w(width)
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_start()
        .gap(declared.length("toast-gap"))
        .pt(declared.length("toast-pad-top"))
        .pr(declared.length("toast-pad-right"))
        .pb(declared.length("toast-pad-bottom"))
        .pl(declared.length("toast-pad-x"))
        .bg(look.palette.card)
        .rounded(px(
            (f32::from(radius) * declared.number("r-sm-ratio")).round()
        ))
        .line_height(relative(declared.number("line-height")))
        .children(parts)
}

/// toast_body draws the column of a toast that holds its title, its text and its actions, with the gap `toast-gap`, which takes the
/// width that the close control leaves.
pub fn toast_body(content: impl IntoElement) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(declarations().length("toast-gap"))
        .child(content)
}

/// toast_head draws the head of a toast, the `.toast__head` of the page: the mark of its kind, then its title, which takes the rest of
/// the width and wraps under its own start ([toasts](../../../docs/spec/notifications.md#toasts)).
pub fn toast_head(mark: impl IntoElement, title: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .child(mark)
        .child(div().flex_1().min_w_0().child(title))
}

/// toast_title draws the title of a toast, wrapped, in tone, the color of the kind of its notice: no for an error and warn for a
/// warning, the one text of a toast in that color.
pub fn toast_title(tone: Rgba, text: impl Into<SharedString>) -> impl IntoElement {
    div().text_color(tone).child(text.into())
}

/// toast_text draws the text of a toast, wrapped, in fg, as the `.c-toast` of the design draws its text.
pub fn toast_text(look: &Look, text: impl Into<SharedString>) -> impl IntoElement {
    div().text_color(look.palette.fg).child(text.into())
}

/// toast_action_row draws the row of the actions of a toast, with the gap `toast-gap`.
pub fn toast_action_row(content: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap(declarations().length("toast-gap"))
        .child(content)
}

/// toast_close draws the close control of a toast, the ghost close button of the design: a button named `core.notices.close` with
/// the role `button` and the label label, which runs press when a person or the binder presses it, with the side padding
/// `toast-more-pad-x` around the declared icon `settings-close` of the size `notice-glyph` in fg2, on the fill fg at the share
/// `inset-mix` while the pointer is over it.
pub fn toast_close(
    binder: &Rc<Binder>,
    look: &Look,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    press: Press,
) -> impl IntoElement {
    let declared = declarations();
    let click = press.clone();
    let hover = mix(look.palette.fg, declared.share("inset-mix"), transparent());
    let id: SharedString = id.into();
    Bound::new(
        binder.clone(),
        "core.notices.close",
        Button::new(SharedString::from(format!("core.notices.close:{id}")))
            .accessibility_label(label.into())
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .px(declared.length("toast-more-pad-x"))
            .cursor_pointer()
            .hover(move |button| button.bg(hover))
            .on_click(move |_, window, cx| click(window, cx))
            .child(Icon::new(
                "settings-close",
                declared.length("notice-glyph"),
                look.palette.fg2,
            )),
    )
    .role("button")
    .text("")
    .disabled(false)
    .on_press(press)
}

/// toast_popup draws the box that holds the toast stack at its rectangle in the window.
pub fn toast_popup(rect: Bounds<Pixels>, content: impl IntoElement) -> impl IntoElement {
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .w(rect.size.width)
        .h(rect.size.height)
        .child(content)
}

/// Align is the side to which the stack aligns its toasts: `End` for the card and the deck forms, at the right edge, and `Center` for
/// the line form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    End,
    Center,
}

/// toast_stack draws the stack of the toasts that fits its popup: a column of parts with the gap `toast-gap` at the bottom of the
/// popup, aligned to align, as the toasts of the design rise from the bottom of the window.
pub fn toast_stack(
    align: Align,
    parts: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let stack = div()
        .size_full()
        .flex()
        .flex_col()
        .justify_end()
        .gap(declarations().length("toast-gap"));
    match align {
        Align::End => stack.items_end(),
        Align::Center => stack.items_center(),
    }
    .children(parts)
}

/// toast_scroll draws the scroll area of a stack that is taller than its popup, with the toasts aligned to the right edge.
pub fn toast_scroll(toasts: impl IntoElement) -> impl IntoElement {
    div()
        .id("toasts-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .items_end()
        .gap(declarations().length("toast-gap"))
        .child(toasts)
}

/// toast_more draws the count of the toasts that the stack does not show, `.toast__more` of the page: a button named
/// `core.toasts.more` with the role `button` on the card fill, rounded at `toast-line-h`, with the side padding `toast-more-pad-x` and
/// its text at the caption size in tone, muted for the card form and the error color for the line form, which runs press when a person
/// or the binder presses it.
pub fn toast_more(
    binder: &Rc<Binder>,
    look: &Look,
    text: impl Into<SharedString>,
    tone: Rgba,
    press: Press,
) -> impl IntoElement {
    let declared = declarations();
    let click = press.clone();
    let text: SharedString = text.into();
    Bound::new(
        binder.clone(),
        "core.toasts.more",
        Button::new("core.toasts.more")
            .flex_none()
            .px(declared.length("toast-more-pad-x"))
            .bg(look.palette.card)
            .rounded(declared.length("toast-line-h"))
            .text_size(look.text("text-caption-at-base"))
            .text_color(tone)
            .whitespace_nowrap()
            .cursor_pointer()
            .on_click(move |_, window, cx| click(window, cx))
            .child(text.clone()),
    )
    .role("button")
    .text(text)
    .disabled(false)
    .on_press(press)
}

/// toast_line draws the box of a toast of the line form, `.toast` of the page under `data-style="line"`: as wide as its parts up to
/// `toast-width`, `toast-line-h` high and rounded at that height, with the side padding of a toast and its parts centred on one line.
pub fn toast_line(look: &Look, parts: Vec<AnyElement>) -> impl IntoElement {
    let declared = declarations();
    div()
        .flex_none()
        .max_w(declared.length("toast-width"))
        .h(declared.length("toast-line-h"))
        .flex()
        .flex_row()
        .items_center()
        .gap(declared.length("toast-gap"))
        .pr(declared.length("toast-pad-right"))
        .pl(declared.length("toast-pad-x"))
        .bg(look.palette.card)
        .rounded(declared.length("toast-line-h"))
        .overflow_hidden()
        .whitespace_nowrap()
        .children(parts)
}

/// toast_deck_behind draws a toast of the deck form behind its front toast, which rises by `toast-deck-lift` under the toast below it.
pub fn toast_deck_behind(toast: impl IntoElement) -> impl IntoElement {
    div()
        .flex_none()
        .mb(declarations().length("toast-deck-lift"))
        .child(toast)
}

// generated:begin toastMark by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastMark is the mark of the kind of a toast before its title: the icon of kind of the table of the spec, which turns once in each
/// spinner-turn while kind is progress and the motion is not reduced.
#[derive(IntoElement)]
pub struct ToastMark {
    look: FrameLook,
    kind: SharedString,
    reduce_motion: bool,
    id: SharedString,
}

impl ToastMark {
    pub fn new(
        look: FrameLook,
        kind: impl Into<SharedString>,
        reduce_motion: bool,
        id: impl Into<SharedString>,
    ) -> Self {
        Self {
            look,
            kind: kind.into(),
            reduce_motion,
            id: id.into(),
        }
    }
}

impl RenderOnce for ToastMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = declarations().length("notice-glyph");
        let icon = match &*self.kind {
            "info" => "notice-info",
            "warning" => "notice-warning",
            "error" => "notice-error",
            "progress" => "notice-progress",
            _ => "notice-success",
        };
        let mut color = self.look.palette.rail;
        if &*self.kind == "success" {
            color = self.look.palette.ok;
        }
        if &*self.kind == "warning" {
            color = self.look.palette.warn;
        }
        if &*self.kind == "error" {
            color = self.look.palette.no;
        }
        let icon = crate::components::Icon::new(icon, size, color);
        if &*self.kind == "progress" && !self.reduce_motion {
            use gpui_kit::AnimationExt as _;
            let turn = std::time::Duration::from_secs_f32(declarations().unit("spinner-turn", "s"));
            let path = icon.drawn("icon").path();
            let drawn = gpui_kit::svg()
                .path(path)
                .flex_none()
                .size(size)
                .text_color(color);
            return div()
                .flex_none()
                .size(size)
                .child(drawn.with_animation(
                    gpui_kit::ElementId::Name(format!("toastMark:{}", self.id).into()),
                    gpui_kit::Animation::new(turn).repeat(),
                    |drawn, delta| {
                        drawn.with_transformation(gpui_kit::Transformation::rotate(
                            gpui_kit::percentage(delta),
                        ))
                    },
                ))
                .into_any_element();
        }
        div()
            .flex_none()
            .size(size)
            .child(icon.drawn("icon"))
            .into_any_element()
    }
}

// generated:end toastMark
