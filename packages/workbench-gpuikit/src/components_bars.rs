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

/// StatusBar is the status bar of a window: a row of the width width and the height height in bg2 whose top line has the width
/// top_line, recorded as the element of its name with the role group. Its children are its items.
#[derive(IntoElement)]
pub struct StatusBar {
    named: Option<(Rc<Binder>, SharedString)>,
    size: (Pixels, Pixels),
    top_line: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl StatusBar {
    /// new returns the status bar of the element name name with the size (width, height) and the top line top_line.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        size: (Pixels, Pixels),
        top_line: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            named: Some((binder.clone(), name.into())),
            size,
            top_line,
            look,
            children: Vec::new(),
        }
    }

    /// unnamed returns the status bar with the size (width, height) and the top line top_line that is no element: the declaration
    /// names the items of the status bar and not the bar.
    pub fn unnamed(size: (Pixels, Pixels), top_line: Pixels, look: FrameLook) -> Self {
        Self {
            named: None,
            size,
            top_line,
            look,
            children: Vec::new(),
        }
    }

    /// part adds part, an item of the bar, as its next child: a page composes the bar through it, because a page names no trait that
    /// adds a child to an element.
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
        let bar = div()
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
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, bar)
                .role("group")
                .into_any_element(),
            None => bar.into_any_element(),
        }
    }
}

/// status_line returns the line of a status bar text: the line box of statusbar-text at the line height.
fn status_line(look: &FrameLook) -> Pixels {
    look.line(declarations().length("statusbar-text"))
}

/// StatusText is one text item of a status bar in one line of the size statusbar-text and the color color. A named item is the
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
            look,
        }
    }

    /// named records the item as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }
}

impl RenderOnce for StatusText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .line_height(status_line(&self.look))
            .text_color(self.color)
            .child(self.text);
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text).into_any_element(),
            None => text.into_any_element(),
        }
    }
}

/// StatusButton is a button item of a status bar: its label in the color color, which the hover draws in fg and underlines, as the
/// button of the bar of the design does. It is the element of its name with the role button.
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
            look,
            press: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for StatusButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fg = self.look.palette.fg;
        let button = div()
            .id(ElementId::Name(
                format!("{}/{}", self.name, self.label).into(),
            ))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .line_height(status_line(&self.look))
            .text_color(self.color)
            .hover(move |style| style.text_color(fg).underline())
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
            })
            .child(self.label);
        let bound = Bound::new(self.binder, self.name, button).role("button");
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

/// StatusSpacer is the flexible space that moves the items after it to the end of a status bar.
#[derive(IntoElement)]
pub struct StatusSpacer;

impl RenderOnce for StatusSpacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}
