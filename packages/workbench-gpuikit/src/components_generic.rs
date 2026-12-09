//! The generic kinds of a spec surface ([spec renderer](../../../docs/spec/spec-renderer.md#generic-kinds)): each component draws
//! one kind from its component spec in docs/spec/components/generic.json.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, StackFont},
    components_binder::Bound,
    declarations::declarations,
};

// generated:begin genericText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericText is one text run of a spec surface: its size, tone, weight and font from its props, ellipsis at its end, showing text in the
/// color fg. A named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct GenericText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    mono: bool,
    textSize: SharedString,
    tone: SharedString,
    textWeight: SharedString,
    look: FrameLook,
}

impl GenericText {
    pub fn new(
        text: impl Into<SharedString>,
        mono: bool,
        textSize: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        textWeight: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            named: None,
            text: text.into(),
            mono,
            textSize: textSize.into(),
            tone: tone.into(),
            textWeight: textWeight.into(),
            look: look.unframed(),
        }
    }

    /// named records the item as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }
}

impl GenericText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mono_stack = FontStack::declared(declarations().token("ui-mono-font"));
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.step("size-small"))
            .text_color(self.look.palette.fg)
            .when(&*self.textSize == "caption", |text| {
                text.text_size(self.look.step("size-caption"))
            })
            .when(&*self.textWeight == "strong", |text| {
                text.font_weight(self.look.weight("weight-strong"))
            })
            .when(self.mono, |text| text.stack_font(&mono_stack))
            .when(&*self.tone == "muted", |text| {
                text.text_color(self.look.palette.fg3)
            })
            .when(&*self.tone == "warn", |text| {
                text.text_color(self.look.palette.warn)
            })
            .when(&*self.tone == "accent", |text| {
                text.text_color(self.look.palette.rail)
            })
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for GenericText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end genericText

// generated:begin genericRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericRow is a horizontal stack of a spec surface: its children centered across it with a small gap: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct GenericRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericRow {
    /// new returns a horizontal stack of a spec surface: its children centered across it with a small gap.
    pub fn new(look: FrameLook) -> Self {
        Self {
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

impl ParentElement for GenericRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-3"))
            .children(self.children)
    }
}

// generated:end genericRow

// generated:begin genericColumn by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericColumn is a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and filling
/// the remaining height by its props: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericColumn {
    fill: bool,
    align: SharedString,
    scroll: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericColumn {
    /// new returns a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and filling the remaining height by its props.
    pub fn new(
        fill: bool,
        align: impl Into<SharedString>,
        scroll: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            fill,
            align: align.into(),
            scroll: scroll.into(),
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

impl ParentElement for GenericColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id("genericColumn")
            .flex()
            .flex_col()
            .when(&*self.align == "start", |row| row.items_start())
            .when(&*self.align == "center", |row| row.items_center())
            .when(&*self.align == "end", |row| row.items_end())
            .when(&*self.scroll == "y", |row| row.overflow_y_scroll())
            .when(self.fill, |row| row.flex_1().min_w_0().min_h_0())
            .gap(self.look.step("u-3"))
            .children(self.children)
    }
}

// generated:end genericColumn

// generated:begin genericButton by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericButton is a push button of a spec surface: its label in an edged box, filled with the accent for the tone accent, showing label
/// in the color fg, which the hover draws the border in rail. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct GenericButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    disabled: bool,
    tone: SharedString,
    look: FrameLook,
    press: Option<Press>,
}

impl GenericButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        disabled: bool,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            disabled,
            tone: tone.into(),
            look: look.unframed(),
            press: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl GenericButton {
    fn drawn(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.label).into());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let hover_border = self.look.palette.rail;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .text_color(self.look.palette.fg)
            .pt(declarations().length("field-pad-y"))
            .pr(self.look.step("u-6"))
            .pb(declarations().length("field-pad-y"))
            .pl(self.look.step("u-6"))
            .rounded(self.look.step("r-2"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .bg(self.look.palette.bg)
            .when(!self.disabled, |button| {
                button.hover(move |style| style.border_color(hover_border))
            })
            .when(&*self.tone == "accent", |button| {
                button
                    .text_color(self.look.palette.acc_fg)
                    .bg(self.look.palette.rail)
                    .border_color(self.look.palette.rail)
            })
            .when(self.disabled, |button| {
                button
                    .opacity(self.look.opacity("alpha-4"))
                    .cursor_not_allowed()
            })
            .focus_visible(move |style| style.shadow(ring))
            .when_some(
                self.press.clone().filter(|_| !self.disabled),
                |button, press| button.on_click(move |_, window, cx| press(window, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-control-at-base"))
                    .line_height(self.look.line(self.look.text("text-control-at-base")))
                    .child(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.label)
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

impl RenderOnce for GenericButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end genericButton
