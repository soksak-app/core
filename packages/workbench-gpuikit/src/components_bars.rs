//! The bar components of the gpuikit workbench: the status bar of a window and its items, a text, a button and the space that moves
//! the items after it to the end of the bar.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    binder::{Binder, Press},
    components::FrameLook,
    components_binder::Bound,
    declarations::declarations,
};

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusBar is the status bar of a window: a row of its size in bg2 whose top line has the width top_line, recorded as the element of its
/// name with the role group. Its children are its items.
#[derive(IntoElement)]
pub struct StatusBar {
    binder: Rc<Binder>,
    name: SharedString,
    size: (Pixels, Pixels),
    top_line: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl StatusBar {
    /// new returns the status bar of a window of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        size: (Pixels, Pixels),
        top_line: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            size,
            top_line,
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for StatusBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.name.clone())
            .flex()
            .items_center()
            .flex_none()
            .w(self.size.0)
            .h(self.size.1)
            .px(d.length("statusbar-pad"))
            .gap(d.length("statusbar-gap"))
            .bg(p.bg2)
            .border_t(self.top_line)
            .border_color(p.line)
            .children(self.children);
        Bound::new(self.binder, self.name, row).role("group")
    }
}

// generated:end statusBar

// generated:begin statusText by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusText is one text item of a status bar in one line of the size statusbar-text, showing text in the color color. A named item is the
/// element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct StatusText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    color: Rgba,
    look: FrameLook,
}

impl StatusText {
    pub fn new(text: impl Into<SharedString>, color: Rgba, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
            color,
            look: look.unframed(),
        }
    }

    /// named records the item as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }
}

impl StatusText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .text_color(self.color)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for StatusText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end statusText

// generated:begin statusButton by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusButton is a button item of a status bar: its label in one line of the size statusbar-text, showing label in the color color, which
/// the hover draws in fg and underlines. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct StatusButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    color: Rgba,
    look: FrameLook,
    press: Option<Press>,
}

impl StatusButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        color: Rgba,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            color,
            look: look.unframed(),
            press: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl StatusButton {
    fn drawn(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.label).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let fg = self.look.palette.fg;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .text_color(self.color)
            .hover(move |style| style.text_color(fg).underline())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
            })
            .child(self.label.clone());
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.label)
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for StatusButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end statusButton

// generated:begin statusSpacer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusSpacer is the flexible space that moves the items after it to the end of a status bar.
#[derive(IntoElement)]
pub struct StatusSpacer;

impl RenderOnce for StatusSpacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}

// generated:end statusSpacer

// generated:begin statusDot by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusDot is the round run-state dot of a member or a work item, in the tone of state.
#[derive(IntoElement)]
pub struct StatusDot {
    state: SharedString,
    look: FrameLook,
}

impl StatusDot {
    pub fn new(state: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            state: state.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for StatusDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = match self.state.as_ref() {
            "work" => self.look.palette.rail,
            "wait" => self.look.palette.warn,
            _ => self.look.palette.edge,
        };
        let diameter = self.look.step("u-3");
        div().flex_none().size(diameter).rounded_full().bg(fill)
    }
}

// generated:end statusDot
