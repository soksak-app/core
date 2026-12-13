//! The toast components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the box
//! of a toast with its title, its text, its actions and its close control, the popup that holds the stack, the stack, and the count
//! of the toasts that the stack does not show ([toasts](../../../docs/spec/notifications.md#toasts)). The delay after which a toast
//! closes by itself belongs to the notice model, so the toasts are GPUI elements and not the `ToastManager` of `gpui_base`. Each
//! component takes its measures from the chrome tokens of `workbench.json` and its colors from the look.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, ElementId, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Rgba, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Transformation, Window, div, percentage,
    prelude::FluentBuilder, relative, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FrameLook, Tipped},
    components_binder::Bound,
    declarations::declarations,
};

// The box, the line, the body and the action row of a toast are components of docs/spec/components/toast.json.

// generated:begin toastBox by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastBox is the box of a toast in the card and the deck forms: its body, its close control and its bar: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct ToastBox {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    top: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,
    hold: Option<crate::components::Hold>,
}

impl ToastBox {
    /// new returns the box of a toast in the card and the deck forms: its body, its close control and its bar.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
            top: None,
            hold: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for ToastBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl ToastBox {
    fn object(self, _: &mut Window, _: &mut App) -> gpui_kit::Div {
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .items_start()
            .relative()
            .overflow_hidden()
            .gap(self.look.length("toast-gap"))
            .pt(self.look.length("toast-pad-top"))
            .pr(self.look.length("toast-pad-right"))
            .pb(self.look.length("toast-pad-bottom"))
            .pl(self.look.length("toast-pad-x"))
            .w(self.look.length("toast-width"))
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.step("r-1"))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("toast-shadow-opacity")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("toast-shadow-y")),
                blur_radius: self.look.length("toast-shadow-blur"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .children(self.children)
    }
}

impl ToastBox {
    /// top makes the component an object of the top layer of the window of the slots top: its frames record its box with the radius
    /// of its look as the item id of the layer. Without slots it records nothing.
    pub fn top(
        mut self,
        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,
        id: impl Into<SharedString>,
    ) -> Self {
        self.top = top.map(|slots| (slots.clone(), id.into()));
        self
    }

    /// hold reports the pointer on the object to the handler of hold and keeps its focus handle, which holds the focus of its items.
    pub fn hold(mut self, hold: crate::components::Hold) -> Self {
        self.hold = Some(hold);
        self
    }
}

impl RenderOnce for ToastBox {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let top = self.top.take();
        let hold = self.hold.take();
        let radius = self.look.step("r-1");
        let object = self.object(window, cx);
        crate::components_top::TopShape::of(top, radius, crate::components::Hold::on(hold, object))
    }
}

// generated:end toastBox

// generated:begin toastLine by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastLine is the line of a toast in the line form, in inverted colors: its head, its first action, its close control and its bar: a row
/// of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ToastLine {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    top: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,
    hold: Option<crate::components::Hold>,
}

impl ToastLine {
    /// new returns the line of a toast in the line form, in inverted colors: its head, its first action, its close control and its bar.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
            top: None,
            hold: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for ToastLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl ToastLine {
    fn object(self, _: &mut Window, _: &mut App) -> gpui_kit::Div {
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .relative()
            .overflow_hidden()
            .h(self.look.length("toast-line-h"))
            .gap(self.look.length("toast-gap"))
            .pr(self.look.length("toast-pad-right"))
            .pl(self.look.length("toast-pad-x"))
            .bg(p.fg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.fg)
            .rounded(self.look.length("toast-line-h"))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("toast-shadow-opacity")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("toast-shadow-y")),
                blur_radius: self.look.length("toast-shadow-blur"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .children(self.children)
    }
}

impl ToastLine {
    /// top makes the component an object of the top layer of the window of the slots top: its frames record its box with the radius
    /// of its look as the item id of the layer. Without slots it records nothing.
    pub fn top(
        mut self,
        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,
        id: impl Into<SharedString>,
    ) -> Self {
        self.top = top.map(|slots| (slots.clone(), id.into()));
        self
    }

    /// hold reports the pointer on the object to the handler of hold and keeps its focus handle, which holds the focus of its items.
    pub fn hold(mut self, hold: crate::components::Hold) -> Self {
        self.hold = Some(hold);
        self
    }
}

impl RenderOnce for ToastLine {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let top = self.top.take();
        let hold = self.hold.take();
        let radius = self.look.length("toast-line-h");
        let object = self.object(window, cx);
        crate::components_top::TopShape::of(top, radius, crate::components::Hold::on(hold, object))
    }
}

// generated:end toastLine

// generated:begin toastBody by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastBody is the body of a toast, which grows: its head, its text and the row of its actions: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct ToastBody {
    children: Vec<gpui_kit::AnyElement>,
}

impl ToastBody {
    /// new returns the body of a toast, which grows: its head, its text and the row of its actions.
    pub fn new(_look: FrameLook) -> Self {
        Self {
            children: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for ToastBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToastBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end toastBody

// generated:begin toastActionRow by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastActionRow is the row of the actions of a toast, below its text: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ToastActionRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ToastActionRow {
    /// new returns the row of the actions of a toast, below its text.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for ToastActionRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToastActionRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .gap(self.look.length("toast-gap"))
            .pt(self.look.length("toast-gap"))
            .children(self.children)
    }
}

// generated:end toastActionRow

// The stack of the toasts is ToastStack of docs/spec/components/toast.json.

// generated:begin toastStack by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastStack is the stack of the toasts above the status bar of the window, newest lowest, in the form form: toast-right from the right
/// edge and toast-bottom above the status bar, or in the form line centered toast-line-bottom above it; at most toast-width wide and
/// toast-stack-share of the height of the window high, scrolled when taller; in the form deck each item behind the front one rises by
/// toast-deck-lift at the scale toast-deck-scale until spread spreads them. Its items are its children from the top, the newest last;
/// scroll keeps its offset, which starts at the newest item.
#[derive(IntoElement)]
pub struct ToastStack {
    form: SharedString,
    spread: bool,
    width: Pixels,
    bottom: Pixels,
    height: Pixels,
    items: Vec<AnyElement>,
    scroll: ScrollHandle,
    look: FrameLook,
}

impl ToastStack {
    /// new returns the stack of the toasts above the status bar of the window, newest lowest, in the form form, in a window width wide and
    /// height high whose status bar starts at bottom, scrolled by scroll.
    pub fn new(
        form: impl Into<SharedString>,
        spread: bool,
        width: Pixels,
        bottom: Pixels,
        height: Pixels,
        scroll: ScrollHandle,
        look: FrameLook,
    ) -> Self {
        Self {
            form: crate::components::choice_or(
                "toastStack",
                "form",
                form.into(),
                "card",
                &["card", "line", "deck"],
            ),
            spread,
            width,
            bottom,
            height,
            items: Vec::new(),
            scroll,
            look: look.unframed(),
        }
    }

    /// behind returns look scaled by toast-deck-scale for an item behind the front one of the deck, its lengths, paddings, texts and radii
    /// by the frame factor, as gpui gives no element a transform, or look while spread spreads the deck.
    pub fn behind(look: FrameLook, spread: bool) -> FrameLook {
        let scale = match spread {
            true => 1.,
            false => declarations().number("toast-deck-scale"),
        };
        FrameLook {
            frame: look.frame * scale,
            ..look
        }
    }

    /// part adds item as its next item, below the items before it.
    pub fn part(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }
}

impl RenderOnce for ToastStack {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let center = self.form.as_ref() == "line";
        let deck = self.form.as_ref() == "deck";
        let bleed = self.look.length("toast-shadow-blur");
        let side = self.look.length("toast-right");
        let wide = self.look.length("toast-width").min(self.width - side * 2.);
        let centered = self.look.length("toast-line-bottom");
        let above = self.look.length("toast-bottom");
        let (left, above) = match center {
            true => ((self.width - wide) / 2., centered),
            false => (self.width - side - wide, above),
        };
        let rise = match self.spread {
            true => self.look.length("toast-gap"),
            false => self.look.length("toast-deck-lift"),
        };
        let count = self.items.len();
        let mut items = Vec::with_capacity(count);
        for (at, item) in self.items.into_iter().enumerate() {
            items.push(match deck && at + 1 < count {
                true => div()
                    .flex_none()
                    .mb(rise)
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(item)
                    .into_any_element(),
                false => item,
            });
        }
        if self.scroll.offset().y <= -self.scroll.max_offset().y {
            self.scroll.scroll_to_bottom();
        }
        let stack = div()
            .id("toasts")
            .track_scroll(&self.scroll)
            .absolute()
            .left(left - bleed)
            .bottom(self.height - self.bottom + above - bleed)
            .w(wide + bleed * 2.)
            .max_h(self.height * declarations().number("toast-stack-share") + bleed * 2.)
            .p(bleed)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(self.look.length("toast-gap"));
        match center {
            true => stack.items_center(),
            false => stack.items_end(),
        }
        .children(items)
    }
}

// generated:end toastStack

// generated:begin toastHead by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastHead is the head of a toast: the mark of its kind and its title, at the first line of the title: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct ToastHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ToastHead {
    /// new returns the head of a toast: the mark of its kind and its title, at the first line of the title.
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

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(
            &mut self,
            children.into_iter().map(IntoElement::into_any_element),
        );
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}

impl ParentElement for ToastHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToastHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_start()
            .gap(self.look.length("toast-gap"))
            .children(self.children)
    }
}

// generated:end toastHead

// generated:begin toastMark by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastMark is the mark of the kind of a toast before its title, drawing the declared icon icon in the tone of kind, which turns while
/// turning is set.
#[derive(IntoElement)]
pub struct ToastMark {
    icon: SharedString,
    kind: SharedString,
    turning: bool,
    look: FrameLook,
}

impl ToastMark {
    pub fn new(
        icon: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        turning: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            icon: icon.into(),
            kind: kind.into(),
            turning,
            look: look.unframed(),
        }
    }
}

impl RenderOnce for ToastMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = match self.kind.as_ref() {
            "success" => self.look.palette.ok,
            "warning" => self.look.palette.warn,
            "error" => self.look.palette.no,
            _ => self.look.palette.rail,
        };
        let size = declarations().length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon.clone(), size)
            .text_color(color)
            .drawn("icon");
        if !self.turning || crate::components::reduce_motion(window, cx) {
            return div().flex_none().child(icon).into_any_element();
        }
        let turn = Duration::from_secs_f32(declarations().unit("spinner-turn", "s"));
        svg()
            .path(icon.path())
            .flex_none()
            .size(size)
            .text_color(color)
            .with_animation(
                ElementId::Name(format!("toastMark/{}", self.icon).into()),
                Animation::new(turn).repeat(),
                |mark, delta| mark.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    }
}

// generated:end toastMark

// generated:begin toastTitle by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

use crate::components::StackFont as _;
/// ToastTitle is the title of a toast, which wraps, showing text in the color color. It is no element.
#[derive(IntoElement)]
pub struct ToastTitle {
    text: SharedString,
    color: Rgba,
    look: FrameLook,
}

impl ToastTitle {
    pub fn new(text: impl Into<SharedString>, color: Rgba, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            color,
            look: look.unframed(),
        }
    }
}

impl ToastTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.color)
            .child(self.text)
    }
}

impl RenderOnce for ToastTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end toastTitle

// generated:begin toastText by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastText is the text of a toast, which wraps, showing text in the color fg2. It is no element.
#[derive(IntoElement)]
pub struct ToastText {
    text: SharedString,
    look: FrameLook,
}

impl ToastText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ToastText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for ToastText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end toastText

// generated:begin toastAction by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastAction is an action of a toast, whose press runs its command and closes the toast, showing text in the color focus. It is the
/// element of its name with the role button.
#[derive(IntoElement)]
pub struct ToastAction {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ToastAction {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            item: item.into(),
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// command makes the part run command, whose press the part makes from the command when it draws.
    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self
            .commands
            .on(crate::settings_controls::Gesture::Press, command);
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl ToastAction {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.focus)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(self.text.clone());
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.text)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for ToastAction {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end toastAction

// generated:begin toastClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastClose is the close control of a toast, which runs core.notices.close: the declared icon icon at the named stroke design in the
/// color fg2, which the hover draws in fg and the background in inset. It is the element of its name with the role button, and text is its
/// name and its tooltip.
#[derive(IntoElement)]
pub struct ToastClose {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ToastClose {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            icon: icon.into(),
            item: item.into(),
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// command makes the part run command, whose press the part makes from the command when it draws.
    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self
            .commands
            .on(crate::settings_controls::Gesture::Press, command);
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl RenderOnce for ToastClose {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),
            window,
            cx,
        );
        let color = if hover {
            self.look.palette.fg
        } else {
            self.look.palette.fg2
        };
        let background = crate::components::mix(
            self.look.palette.fg,
            declarations().share("inset-mix"),
            crate::components::transparent(),
        );
        let size = self.look.length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("design");
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("notice-icon-box"))
            .h(self.look.length("notice-icon-box"))
            .rounded(self.look.length("notice-radius-sm"))
            .tipped(self.text.clone(), self.look.look())
            .when(hover, |button| button.bg(background))
            .on_hover(on_hover)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(icon);
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.text)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end toastClose

// generated:begin toastLineClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastLineClose is the close control of a toast in the line form, in the inverted foregrounds of the line, which runs core.notices.close:
/// the declared icon icon at the named stroke design in the color fg2-inv, which the hover draws in bg and the background in bg at
/// inset-mix. It is the element of its name with the role button, and text is its name and its tooltip.
#[derive(IntoElement)]
pub struct ToastLineClose {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ToastLineClose {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            icon: icon.into(),
            item: item.into(),
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// command makes the part run command, whose press the part makes from the command when it draws.
    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self
            .commands
            .on(crate::settings_controls::Gesture::Press, command);
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl RenderOnce for ToastLineClose {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),
            window,
            cx,
        );
        let color = if hover {
            self.look.palette.bg
        } else {
            self.look.palette.fg2_inv
        };
        let background = crate::components::mix(
            self.look.palette.bg,
            declarations().share("inset-mix"),
            crate::components::transparent(),
        );
        let size = self.look.length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("design");
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("notice-icon-box"))
            .h(self.look.length("notice-icon-box"))
            .rounded(self.look.length("notice-radius-sm"))
            .tipped(self.text.clone(), self.look.look())
            .when(hover, |button| button.bg(background))
            .on_hover(on_hover)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(icon);
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.text)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end toastLineClose

// generated:begin toastMore by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastMore is the count of the toasts that the stack does not show, showing text in the color tone, in the tone of tone. It is the
/// element of its name with the role button.
#[derive(IntoElement)]
pub struct ToastMore {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    tone: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    top: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,
}

impl ToastMore {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            tone: tone.into(),
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            top: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// command makes the part run command, whose press the part makes from the command when it draws.
    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self
            .commands
            .on(crate::settings_controls::Gesture::Press, command);
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl ToastMore {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.text).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (fill, color) = match self.tone.as_ref() {
            "error" => (self.look.palette.no, self.look.palette.bg),
            _ => (self.look.palette.card, self.look.palette.muted),
        };
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(color)
            .pr(declarations().length("toast-more-pad-x"))
            .pl(declarations().length("toast-more-pad-x"))
            .rounded(declarations().length("toast-line-h"))
            .bg(fill)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(self.text.clone());
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.text)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl ToastMore {
    fn object(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

impl ToastMore {
    /// top makes the component an object of the top layer of the window of the slots top: its frames record its box with the radius
    /// of its look as the item id of the layer. Without slots it records nothing.
    pub fn top(
        mut self,
        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,
        id: impl Into<SharedString>,
    ) -> Self {
        self.top = top.map(|slots| (slots.clone(), id.into()));
        self
    }
}

impl RenderOnce for ToastMore {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let top = self.top.take();
        let radius = self.look.length("toast-line-h");
        crate::components_top::TopShape::of(top, radius, self.object(window, cx))
    }
}

// generated:end toastMore

// generated:begin toastBar by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastBar is the bar of the remaining time of a toast that closes by itself, along its bottom edge, from the share left of its full width
/// to none in time milliseconds, which stands while held is set, or no bar while left is None or the motion is reduced.
#[derive(IntoElement)]
pub struct ToastBar {
    left: Option<f32>,
    time: f32,
    held: bool,
    color: Rgba,
    look: FrameLook,
}

impl ToastBar {
    pub fn new(left: Option<f32>, time: f32, held: bool, color: Rgba, look: FrameLook) -> Self {
        Self {
            left,
            time,
            held,
            color,
            look: look.unframed(),
        }
    }
}

impl RenderOnce for ToastBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(left) = self.left else {
            return div();
        };
        if crate::components::reduce_motion(window, cx) {
            return div();
        }
        if !self.held && self.time > 0. {
            window.request_animation_frame();
        }
        div()
            .absolute()
            .left_0()
            .bottom_0()
            .w(relative(left.clamp(0., 1.)))
            .h(self.look.length("toast-bar"))
            .bg(self.color)
            .opacity(declarations().number("toast-bar-opacity"))
    }
}

// generated:end toastBar

// generated:begin toastLineTitle by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

/// ToastLineTitle is the title of a toast in the line form, one line that ends in an ellipsis, showing text in the color color. It is no
/// element.
#[derive(IntoElement)]
pub struct ToastLineTitle {
    text: SharedString,
    color: Rgba,
    look: FrameLook,
}

impl ToastLineTitle {
    pub fn new(text: impl Into<SharedString>, color: Rgba, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            color,
            look: look.unframed(),
        }
    }
}

impl ToastLineTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.color)
            .child(self.text)
    }
}

impl RenderOnce for ToastLineTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end toastLineTitle
