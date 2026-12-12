//! The generic kinds of a spec surface ([spec renderer](../../../docs/spec/spec-renderer.md#generic-kinds)): each component draws
//! one kind from its component spec in docs/spec/components/generic.json.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Axis, Bounds, BoxShadow, ElementId, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, MouseDownEvent, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window,
    base::{
        Align, Placement, Positioner, Radio, RadioGroup, Select as SelectBase,
        actions::{SelectDown, SelectUp},
    },
    deferred, div, point,
    prelude::FluentBuilder,
    px, relative,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Icon, StackFont},
    components_binder::Bound,
    components_controls::{Choice, SelectOption},
    declarations::declarations,
};

/// Change is the handler of a control that changes a value: it runs with the new value.
type Change<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

// generated:begin genericText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericText is one text run of a spec surface: its size, tone, weight and font from its props, ellipsis at its end, showing text in the
/// color fg. A named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct GenericText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    mono: bool,
    accented: bool,
    text_size: SharedString,
    tone: SharedString,
    text_weight: SharedString,
    look: FrameLook,
}

impl GenericText {
    pub fn new(
        text: impl Into<SharedString>,
        mono: bool,
        accented: bool,
        text_size: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        text_weight: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            named: None,
            text: text.into(),
            mono,
            accented,
            text_size: text_size.into(),
            tone: crate::components::choice_or(
                "genericText",
                "tone",
                tone.into(),
                "default",
                &["default", "muted", "warn", "accent"],
            ),
            text_weight: text_weight.into(),
            look: look.unframed(),
        }
    }

    /// named records the item as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let Some((_, name)) = &self.named else {
            return Vec::new();
        };
        let control = crate::settings_controls::Control::new(name.clone(), self.text.clone());
        vec![control]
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
            .letter_spacing(
                self.look.step("size-small") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-small"))
            .text_color(self.look.palette.fg)
            .when(&*self.text_size == "caption", |text| {
                text.text_size(self.look.step("size-caption"))
            })
            .when(&*self.text_weight == "strong", |text| {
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
            .when(self.accented, |text| {
                text.text_color(self.look.palette.acc_fg)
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

// generated:begin genericDivider by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericDivider is a line across a spec surface with its label centered between two lines: a line of rule, the label in fg3 and a line,
/// or one line for an empty label.
#[derive(IntoElement)]
pub struct GenericDivider {
    label: SharedString,
    look: FrameLook,
}

impl GenericDivider {
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for GenericDivider {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let line = move || div().flex_1().h(p.bw).bg(p.rule);
        let label = self.label;
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-caption-at-base"))
            .text_color(p.fg3);
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-3"))
            .child(line())
            .when(!label.is_empty(), |row| {
                row.child(text.child(label)).child(line())
            })
    }
}

// generated:end genericDivider

// generated:begin genericElapsedText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericElapsedText is the time since a start in a spec surface after its prefix, which the host draws from its frame clock; of the form
/// time, the clock time of the start after its first hour, showing label in the color fg. A named item is the element of its name, whose
/// text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct GenericElapsedText {
    named: Option<(Rc<Binder>, SharedString)>,
    label: SharedString,
    accented: bool,
    tone: SharedString,
    look: FrameLook,
}

impl GenericElapsedText {
    pub fn new(
        label: impl Into<SharedString>,
        accented: bool,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            named: None,
            label: label.into(),
            accented,
            tone: crate::components::choice_or(
                "genericElapsedText",
                "tone",
                tone.into(),
                "default",
                &["default", "muted", "warn", "accent"],
            ),
            look: look.unframed(),
        }
    }

    /// named records the item as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let Some((_, name)) = &self.named else {
            return Vec::new();
        };
        let control = crate::settings_controls::Control::new(name.clone(), self.label.clone());
        vec![control]
    }
}

impl GenericElapsedText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.step("size-small"))
            .letter_spacing(
                self.look.step("size-small") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-small"))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .when(&*self.tone == "muted", |text| {
                text.text_color(self.look.palette.fg3)
            })
            .when(&*self.tone == "warn", |text| {
                text.text_color(self.look.palette.warn)
            })
            .when(&*self.tone == "accent", |text| {
                text.text_color(self.look.palette.rail)
            })
            .when(self.accented, |text| {
                text.text_color(self.look.palette.acc_fg)
            })
            .child(self.label.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.label)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for GenericElapsedText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end genericElapsedText

// generated:begin genericRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericRow is a horizontal stack of a spec surface: its children centered across it with a small gap, broken into lines by its prop
/// wrap; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above the foot: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericRow {
    wrap: bool,
    band: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericRow {
    /// new returns a horizontal stack of a spec surface: its children centered across it with a small gap, broken into lines by its prop wrap; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above the foot.
    pub fn new(wrap: bool, band: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            wrap,
            band: crate::components::choice_or(
                "genericRow",
                "band",
                band.into(),
                "none",
                &["none", "head", "lines", "foot"],
            ),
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

impl ParentElement for GenericRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .when(self.wrap, |row| row.flex_wrap())
            .gap(self.look.step("u-3"))
            .when(&*self.band == "head", |row| {
                row.border_color(p.rule)
                    .border_t(gpui_kit::px(0.))
                    .border_r(gpui_kit::px(0.))
                    .border_b(p.bw)
                    .border_l(gpui_kit::px(0.))
                    .pt(self.look.step("u-4"))
                    .pr(self.look.step("u-6"))
                    .pb(self.look.step("u-4"))
                    .pl(self.look.step("u-6"))
            })
            .when(&*self.band == "lines", |row| {
                row.bg(p.bg1)
                    .pt(self.look.step("u-6"))
                    .pr(self.look.length("set-plugin-row-pad-x"))
                    .pb(self.look.step("u-6"))
                    .pl(self.look.length("set-plugin-row-pad-x"))
            })
            .when(&*self.band == "foot", |row| {
                row.border_color(p.rule)
                    .border_t(p.bw)
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(gpui_kit::px(0.))
                    .pt(self.look.step("u-4"))
                    .pr(self.look.length("set-input-pad"))
                    .pb(self.look.step("u-4"))
                    .pl(self.look.length("set-input-pad"))
            })
            .children(self.children)
    }
}

// generated:end genericRow

// generated:begin genericColumn by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericColumn is a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and filling
/// the remaining height by its props; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above
/// the foot: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericColumn {
    fill: bool,
    align: SharedString,
    scroll: SharedString,
    band: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericColumn {
    /// new returns a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and filling the remaining height by its props; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above the foot.
    pub fn new(
        fill: bool,
        align: impl Into<SharedString>,
        scroll: impl Into<SharedString>,
        band: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            fill,
            align: crate::components::choice_or(
                "genericColumn",
                "align",
                align.into(),
                "stretch",
                &["stretch", "start", "center", "end"],
            ),
            scroll: crate::components::choice_or(
                "genericColumn",
                "scroll",
                scroll.into(),
                "none",
                &["none", "y"],
            ),
            band: crate::components::choice_or(
                "genericColumn",
                "band",
                band.into(),
                "none",
                &["none", "head", "lines", "foot"],
            ),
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

impl ParentElement for GenericColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .id("genericColumn")
            .flex()
            .flex_col()
            .when(&*self.align == "start", |row| row.items_start())
            .when(&*self.align == "center", |row| row.items_center())
            .when(&*self.align == "end", |row| row.items_end())
            .when(&*self.scroll == "y", |row| {
                row.overflow_y_scroll().min_h_0()
            })
            .when(self.fill, |row| row.flex_1().min_w_0().min_h_0())
            .gap(self.look.step("u-3"))
            .when(&*self.band == "head", |row| {
                row.border_color(p.rule)
                    .border_t(gpui_kit::px(0.))
                    .border_r(gpui_kit::px(0.))
                    .border_b(p.bw)
                    .border_l(gpui_kit::px(0.))
                    .pt(self.look.step("u-4"))
                    .pr(self.look.step("u-6"))
                    .pb(self.look.step("u-4"))
                    .pl(self.look.step("u-6"))
            })
            .when(&*self.band == "lines", |row| {
                row.bg(p.bg1)
                    .pt(self.look.step("u-6"))
                    .pr(self.look.length("set-plugin-row-pad-x"))
                    .pb(self.look.step("u-6"))
                    .pl(self.look.length("set-plugin-row-pad-x"))
            })
            .when(&*self.band == "foot", |row| {
                row.border_color(p.rule)
                    .border_t(p.bw)
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(gpui_kit::px(0.))
                    .pt(self.look.step("u-4"))
                    .pr(self.look.length("set-input-pad"))
                    .pb(self.look.step("u-4"))
                    .pl(self.look.length("set-input-pad"))
            })
            .children({
                let held = &*self.scroll == "y";
                self.children.into_iter().map(move |child| match held {
                    true => div()
                        .flex()
                        .flex_col()
                        .flex_shrink_0()
                        .child(child)
                        .into_any_element(),
                    false => child,
                })
            })
    }
}

// generated:end genericColumn

// generated:begin genericButton by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

use gpui_kit::base::TestTextExt as _;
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
    commands: crate::settings_controls::Gestures,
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
            tone: crate::components::choice_or(
                "genericButton",
                "tone",
                tone.into(),
                "default",
                &["default", "accent"],
            ),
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
            crate::settings_controls::Control::new(self.name.clone(), self.label.clone());
        control.command = self.commands.press().cloned();
        control.disabled =
            self.disabled || (self.press.is_none() && self.commands.press().is_none());
        vec![control]
    }
}

impl GenericButton {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.label).into());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let hover_border = self.look.palette.rail;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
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
                |button, press| {
                    button.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        press(window, cx)
                    })
                },
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-control-at-base"))
                    .letter_spacing(
                        self.look.text("text-control-at-base")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(self.look.text("text-control-at-base")))
                    .font_weight(self.look.weight("weight-regular"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

impl RenderOnce for GenericButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end genericButton

// generated:begin genericChoiceGroup by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

use crate::components_controls::MapPress as _;
/// GenericChoiceGroup draws a row of buttons of a spec surface, one per option, which runs its select with the pressed option: the box of
/// the role radiogroup under the element name name and a radio under the element name choice per choice of options, the one of now checked;
/// item tells the radios of one group apart, and on_choose gives the press of a radio by its value. The arrows move the focus and choose
/// (the RadioGroup of gpui-base), and Home and End move it to the first and the last radio and choose. A now that is no value and an empty
/// list are reported once through Binder::fail, and the group is then disabled with no radio checked.
#[derive(IntoElement)]
pub struct GenericChoiceGroup {
    binder: Rc<Binder>,
    name: SharedString,
    choice: SharedString,
    label: Option<SharedString>,
    item: SharedString,
    options: Vec<Choice>,
    now: Option<SharedString>,
    disabled: bool,
    look: FrameLook,
    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,
}

impl GenericChoiceGroup {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        choice: impl Into<SharedString>,
        options: Vec<Choice>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            choice: choice.into(),
            label: None,
            item: SharedString::default(),
            options,
            now: None,
            disabled: false,
            look,
            choose: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn item(mut self, item: impl Into<SharedString>) -> Self {
        self.item = item.into();
        self
    }

    pub fn now(mut self, now: impl Into<SharedString>) -> Self {
        self.now = Some(now.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_choose(mut self, choose: impl Fn(&SharedString) -> Press + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl RenderOnce for GenericChoiceGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("genericChoiceGroup: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("genericChoiceGroup: now {now} is no value of the options"))
        };
        let failed = error.is_some();
        if let Some(error) = error {
            self.binder.fail("workbench", error);
        }
        let off = self.disabled || failed;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let count = self.options.len();
        let handles: Vec<FocusHandle> = (0..count)
            .map(|index| {
                window
                    .use_keyed_state(
                        ElementId::Name(format!("{id}/{index}").into()),
                        cx,
                        |_, cx| cx.focus_handle(),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let checks: Vec<bool> = self
            .options
            .iter()
            .map(|option| !failed && self.now.as_ref() == Some(&option.value))
            .collect();
        let presses: Vec<Option<Press>> = self
            .options
            .iter()
            .map(|option| {
                self.choose
                    .as_ref()
                    .filter(|_| !off && !option.disabled)
                    .map(|choose| choose(&option.value))
            })
            .collect();
        // A choice of its own field disabled takes no focus of Home and End (F1987-17.01).
        let lives: Vec<usize> = self
            .options
            .iter()
            .enumerate()
            .filter(|(_, option)| !option.disabled)
            .map(|(index, _)| index)
            .collect();
        // Home and End move the focus to the first and the last radio and choose it, as the arrows of the group do.
        let (keys, chosen, pressed) = (handles.clone(), checks.clone(), presses.clone());
        let mut group = RadioGroup::new(id.clone())
            .axis(Axis::Horizontal)
            .flex()
            .flex_none()
            .gap(d.length("set-seg-pad"))
            .h(d.length("field-h"))
            .p(d.length("set-seg-pad"))
            .border(p.bw)
            .border_color(p.edge)
            .rounded(d.length("set-r"))
            .bg(p.bg)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() || keys.is_empty() {
                    return;
                }
                let to = match event.keystroke.key.as_str() {
                    "home" => lives.first(),
                    "end" => lives.last(),
                    _ => return,
                };
                let Some(&to) = to else {
                    return;
                };
                cx.stop_propagation();
                window.focus(&keys[to], cx);
                if let Some(press) = pressed[to].as_ref().filter(|_| !chosen[to]) {
                    press(window, cx);
                }
            })
            .when_some(self.label.clone(), |group, label| group.aria_label(label));
        for (index, option) in self.options.into_iter().enumerate() {
            let on = checks[index];
            let dead = off || option.disabled;
            let press = presses[index].clone();
            let ink = if on { p.fg } else { p.fg2 };
            let radio = Radio::new(ElementId::Name(format!("{id}/{index}/radio").into()))
                .checked(on)
                .disabled(dead)
                .set_position(index + 1, count)
                .accessibility_label(option.text.clone())
                .track_focus(&handles[index])
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(d.length("set-seg-b-gap"))
                .px(d.length("set-seg-b-pad"))
                .rounded(d.length("set-r-in"))
                .stack_font(&FontStack::declared(d.token("ui-font")))
                .text_size(d.length("set-text-sm"))
                .text_color(ink)
                .whitespace_nowrap()
                .when(dead, |radio| {
                    radio.opacity(d.number("set-input-disabled-opacity"))
                })
                .when(!dead, |radio| {
                    radio.hover(move |style| style.text_color(p.fg))
                })
                .when(on, |radio| {
                    radio
                        .bg(p.acc_soft)
                        .font_weight(self.look.weight("weight-strong"))
                        .shadow(vec![BoxShadow {
                            color: crate::components::mix(
                                p.rail,
                                declarations().share("set-seg-on-mix"),
                                crate::components::transparent(),
                            )
                            .into(),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: p.bw,
                            inset: true,
                        }])
                })
                .when_some(option.icon, |radio, icon| {
                    radio.child(Icon::new(icon, d.length("set-menu-icon")).text_color(ink))
                })
                .child(
                    div()
                        .child(option.text.clone())
                        .test_text(option.text.clone()),
                )
                .when_some(press.clone(), |radio, press| {
                    radio.on_change(move |_, _, window, cx| press(window, cx))
                });
            group = group.child(
                Bound::new(self.binder.clone(), self.choice.clone(), radio)
                    .item(format!("{}:{}", self.item, option.value))
                    .role("radio")
                    .text(option.text)
                    .map_press(press),
            );
        }
        Bound::new(self.binder, self.name, group)
            .item(self.item.clone())
            .role("radiogroup")
    }
}

// generated:end genericChoiceGroup

// generated:begin genericSelect by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

use gpui_kit::base::ElementExt as _;
/// GenericSelect draws a drop-down of a spec surface: the chosen option and a chevron in one box, and the list of the options under it; it
/// gives way to the room of its line by its prop shrink, its chosen text ending with an ellipsis: the box of the role combobox under the
/// element name name that shows the chosen choice of options and its chevron, and the list of an option per choice under the element name
/// option, the one of now checked; item tells the selects of one name apart, and on_choose gives the press of a choice of a new value. The
/// Select of gpui-base opens the list on Down and Up, chooses on Enter and Space and closes it on Escape; Down and Up move the highlight
/// round at the ends while it is open, and Tab and a press outside close it. A now that is no value, an empty list and a value of no option
/// are reported through Binder::fail, and the box is then disabled and shows no text.
#[derive(IntoElement)]
pub struct GenericSelect {
    binder: Rc<Binder>,
    name: SharedString,
    option: SharedString,
    current: SharedString,
    label: Option<SharedString>,
    item: SharedString,
    options: Vec<SelectOption>,
    now: Option<SharedString>,
    disabled: bool,
    shrink: bool,
    look: FrameLook,
    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,
}

impl GenericSelect {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        option: impl Into<SharedString>,
        current: impl Into<SharedString>,
        options: Vec<SelectOption>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            option: option.into(),
            current: current.into(),
            label: None,
            item: SharedString::default(),
            options,
            now: None,
            disabled: false,
            shrink: false,
            look,
            choose: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn item(mut self, item: impl Into<SharedString>) -> Self {
        self.item = item.into();
        self
    }

    pub fn now(mut self, now: impl Into<SharedString>) -> Self {
        self.now = Some(now.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn shrink(mut self, shrink: bool) -> Self {
        self.shrink = shrink;
        self
    }

    pub fn on_choose(mut self, choose: impl Fn(&SharedString) -> Press + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl RenderOnce for GenericSelect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("genericSelect: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("genericSelect: now {now} is no value of the options"))
        };
        let failed = error.is_some();
        if let Some(error) = error {
            self.binder.fail("workbench", error);
        }
        let off = self.disabled || failed;
        // The checked option is the one of now; an absent now shows the text of the first choice and checks no option.
        let checked = self
            .now
            .as_ref()
            .filter(|_| !failed)
            .and_then(|now| self.options.iter().position(|option| option.value == *now));
        let shown: SharedString = if failed {
            SharedString::default()
        } else {
            // default: an absent value shows the text of the first choice, as the comment above states.
            self.options[checked.unwrap_or_default()].text.clone()
        };
        let id = format!("{}/{}", self.name, self.item);
        let state = window.use_keyed_state(ElementId::Name(id.clone().into()), cx, |_, cx| {
            crate::components::SelectState {
                open: false,
                at: 0,
                trigger: None,
                focus: cx.focus_handle(),
            }
        });
        if off && state.read(cx).open {
            state.update(cx, |state, _| state.open = false);
        }
        let (open, at, trigger, focus) = {
            let state = state.read(cx);
            (state.open, state.at, state.trigger, state.focus.clone())
        };
        // The list closes as the focus leaves the box, as by Tab, Shift+Tab or a command; a choice gives the focus back to the box.
        let open = open && focus.is_focused(window);
        if !open && state.read(cx).open {
            state.update(cx, |state, _| state.open = false);
        }
        let count = self.options.len();
        // The list opens with the checked option highlighted, else the first.
        let set_open: Change<bool> = Rc::new({
            let state = state.clone();
            move |open, _, cx| {
                state.update(cx, |state, cx| {
                    state.open = open;
                    // default: the list opens on the first option when no option is checked.
                    state.at = checked.unwrap_or_default();
                    cx.notify();
                })
            }
        });
        // A choice of now presses nothing.
        let presses: Vec<Option<Press>> = self
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                self.choose
                    .as_ref()
                    .filter(|_| !off && checked != Some(index))
                    .map(|choose| choose(&option.value))
            })
            .collect();
        // A choice closes the list, gives the focus back to the box and runs its press.
        let choose: Change<usize> = Rc::new({
            let (state, focus) = (state.clone(), focus.clone());
            move |index, window, cx| {
                state.update(cx, |state, cx| {
                    state.open = false;
                    cx.notify();
                });
                focus.focus(window, cx);
                if let Some(press) = presses.get(index).cloned().flatten() {
                    press(window, cx);
                }
            }
        });
        let highlight = {
            let state = state.clone();
            move |index: usize, cx: &mut App| {
                state.update(cx, |state, cx| {
                    if state.at != index {
                        state.at = index;
                        cx.notify();
                    }
                })
            }
        };
        let edge = if open { p.rail } else { p.edge };
        // The box draws the focus of a part while it holds the focus by the keyboard, as the focus_visible of GPUI.
        let visible = !open && focus.is_focused(window) && window.last_input_was_keyboard();
        let select = SelectBase::new(ElementId::Name(format!("{id}/box").into()))
            .open(open)
            .disabled(off)
            .focus_handle(&focus)
            .when_some(self.label.clone(), |select, label| {
                select.accessibility_label(label)
            })
            .accessibility_value(shown.clone())
            .on_open_change({
                let set_open = set_open.clone();
                move |open, window, cx| set_open(open, window, cx)
            })
            .on_confirm({
                let choose = choose.clone();
                move |window, cx| choose(at, window, cx)
            })
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .size_full()
            .pr(self.look.step("u-4"))
            .pl(d.length("set-input-pad"))
            .child(
                Bound::new(
                    self.binder.clone(),
                    self.current.clone(),
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(shown.clone()),
                )
                .item(self.item.clone())
                .text(shown.clone()),
            )
            .child(
                Icon::new("settings-down", d.length("set-menu-icon"))
                    .text_color(p.muted)
                    .drawn("design"),
            );
        let press: Press = Rc::new({
            let (set_open, focus) = (set_open.clone(), focus.clone());
            move |window, cx| {
                focus.focus(window, cx);
                set_open(!open, window, cx);
            }
        });
        let face = div()
            .id(ElementId::Name(format!("{id}/face").into()))
            .w_full()
            .h(d.length("field-h"))
            .border(p.bw)
            .border_color(edge)
            .rounded(d.length("set-r"))
            .bg(p.bg)
            .text_color(p.fg)
            .stack_font(&FontStack::declared(d.token("ui-font")))
            .text_size(d.length("set-text"))
            .when(open, |face| {
                face.shadow(vec![BoxShadow {
                    color: p.acc_soft.into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: d.length("set-focus-ring"),
                    inset: false,
                }])
            })
            .when(visible, |face| {
                face.shadow(crate::components::part_focus(&self.look))
            })
            .when(off, |face| {
                face.opacity(d.number("set-input-disabled-opacity"))
                    .cursor_not_allowed()
            })
            .when(!off, |face| face.cursor_pointer())
            .when(!off && !open, |face| {
                face.hover(move |style| {
                    style.border_color(crate::components::mix(
                        p.fg,
                        declarations().share("set-hover-edge-mix"),
                        p.edge,
                    ))
                })
            })
            .when(!off, |face| {
                let press = press.clone();
                face.on_click(move |_, window, cx| press(window, cx))
            })
            // Tab and Shift+Tab close the list also where the focus has no other stop to move to.
            .on_key_down({
                let set_open = set_open.clone();
                move |event: &KeyDownEvent, window, cx| {
                    if open && event.keystroke.key == "tab" {
                        set_open(false, window, cx);
                    }
                }
            })
            .child(select)
            .on_prepaint({
                let state = state.clone();
                move |bounds, _, cx| {
                    if state.read(cx).trigger != Some(bounds) {
                        state.update(cx, |state, _| state.trigger = Some(bounds));
                    }
                }
            });
        let face =
            crate::components::accessible(face, "combobox", shown.clone()).aria_expanded(open);
        let face = Bound::new(self.binder.clone(), self.name.clone(), face)
            .item(self.item.clone())
            .role("combobox")
            .focus(&focus)
            .expanded(open)
            .text(shown.clone())
            .disabled(off);
        let face = if off {
            face
        } else {
            let (choose, binder) = (choose.clone(), self.binder.clone());
            let values: Vec<SharedString> = self
                .options
                .iter()
                .map(|option| option.value.clone())
                .collect();
            face.on_press(press).on_value(Rc::new(
                move |value: &str, window: &mut Window, cx: &mut App| match values
                    .iter()
                    .position(|option| option.as_ref() == value)
                {
                    Some(index) => choose(index, window, cx),
                    None => binder.fail(
                        "workbench",
                        format!("genericSelect: value {value} is no value of the options"),
                    ),
                },
            ))
        };
        let list = (open && !off).then_some(trigger).flatten().map(|trigger| {
            let rows = self.options.iter().enumerate().map(|(index, option)| {
                let on = checked == Some(index);
                let row = div()
                    .id(ElementId::Name(format!("{id}/option/{index}").into()))
                    .flex()
                    .items_center()
                    .gap(d.length("set-btn-gap"))
                    .h(d.length("field-h"))
                    .pr(d.length("set-input-pad"))
                    .pl(d.length("set-opt-pad-start"))
                    .rounded(d.length("set-r-chip"))
                    .text_color(p.fg)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .when(index == at, |row| row.bg(p.acc_soft))
                    .on_mouse_move({
                        let highlight = highlight.clone();
                        move |_, _, cx| highlight(index, cx)
                    })
                    .on_click({
                        let choose = choose.clone();
                        move |_, window, cx| choose(index, window, cx)
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .justify_center()
                            .w(d.length("set-menu-icon"))
                            .when(on, |mark| {
                                mark.child(
                                    Icon::new("settings-check", d.length("set-menu-icon"))
                                        .text_color(p.rail)
                                        .drawn("design"),
                                )
                            }),
                    )
                    .child(option.text.clone())
                    .when_some(option.hint.clone(), |row, hint| {
                        row.child(
                            div()
                                .ml_auto()
                                .pl(d.length("set-opt-hint-gap"))
                                .text_color(p.muted)
                                .stack_font(&FontStack::declared(d.token("ui-mono-font")))
                                .text_size(d.length("set-text-xs"))
                                .child(hint),
                        )
                    });
                let choose = choose.clone();
                Bound::new(self.binder.clone(), self.option.clone(), row)
                    .item(option.value.clone())
                    .role("option")
                    .checked(on)
                    .text(option.text.clone())
                    .on_press(Rc::new(move |window, cx| choose(index, window, cx)))
            });
            let pop = div()
                .id(ElementId::Name(format!("{id}/list").into()))
                .min_w(trigger.size.width)
                .max_h(d.length("set-pop-max-h"))
                .overflow_y_scroll()
                .p(self.look.step("u-2"))
                .border(p.bw)
                .border_color(p.edge)
                .rounded(d.length("set-pop-r"))
                .bg(p.card)
                // The declared shadow: black at its opacity, its y below the list and blurred by its blur.
                .shadow(vec![BoxShadow {
                    color: gpui_kit::black().opacity(d.number("set-pop-shadow-opacity")),
                    offset: point(px(0.), d.length("set-pop-shadow-y")),
                    blur_radius: d.length("set-pop-shadow-blur"),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .stack_font(&FontStack::declared(d.token("ui-font")))
                .text_size(d.length("set-text"))
                .on_mouse_down_out({
                    let set_open = set_open.clone();
                    move |event: &MouseDownEvent, window, cx| {
                        if !trigger.contains(&event.position) {
                            set_open(false, window, cx);
                        }
                    }
                })
                .children(rows);
            deferred(
                Positioner::side(trigger)
                    .placement(Placement::Bottom)
                    .align(Align::Start)
                    .offset(d.length("set-pop-gap"))
                    .margin(d.length("set-pop-edge"))
                    .occlude()
                    .child(pop),
            )
        });
        div()
            .relative()
            .w_full()
            .when(self.shrink, |select| {
                select.w_auto().flex_shrink(1.).min_w_0()
            })
            .on_action({
                let highlight = highlight.clone();
                move |_: &SelectUp, _, cx| {
                    if open && count > 0 {
                        highlight((at + count - 1) % count, cx);
                    }
                }
            })
            .on_action(move |_: &SelectDown, _, cx| {
                if open && count > 0 {
                    highlight((at + 1) % count, cx);
                }
            })
            .child(face)
            .children(list)
    }
}

// generated:end genericSelect

// generated:begin genericTextArea by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericTextArea is a text field of several lines of a spec surface, at least its rows high, which commits its draft, a text input of the
/// state that the caller keeps, which holds the typed text and the placeholder, in the color fg. It is the element of its name with the
/// role textbox.
#[derive(IntoElement)]
pub struct GenericTextArea {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::TextareaState>,
    disabled: bool,
    look: FrameLook,
    key: SharedString,
    value: Option<crate::binder::Value>,
}

impl GenericTextArea {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::TextareaState>,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            disabled,
            look,
            key: SharedString::default(),
            value: None,
        }
    }

    /// key sets the key of the item, which names the field among the fields of its element name.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// on_value sets the hook that the binder runs when a command sets the value of the element, while the field is not disabled.
    pub fn on_value(mut self, value: crate::binder::Value) -> Self {
        self.value = Some(value);
        self
    }
}

impl RenderOnce for GenericTextArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
        let focused = focus.is_focused(window);
        let ring = self.look.palette.acc_soft;
        let ring = crate::components::edge_ring(ring, declarations().length("set-focus-ring"));
        let color = self.look.palette.fg;
        let hint = {
            let state = self.state.read(cx);
            Some(state.presentation().placeholder().clone())
                .filter(|hint| state.value().is_empty() && !hint.is_empty())
        };
        let editor = gpui_kit::base::input::InputEditorStyle {
            foreground: color.into(),
            muted_foreground: crate::components::transparent().into(),
            caret: color.into(),
            ..Default::default()
        };
        let disabled = self.disabled;
        self.state.update(cx, |state, cx| {
            state.set_editor_style(editor);
            state.set_disabled(disabled, cx);
            state.set_disabled_dim(false, cx);
        });
        let field = div()
            .flex()
            .items_center()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-text"))
            .pr(declarations().length("set-input-pad"))
            .pl(declarations().length("set-input-pad"))
            .w_full()
            .min_w_0()
            .bg(self.look.palette.bg)
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .rounded(declarations().length("set-r"))
            .when(focused, |field| field.border_color(self.look.palette.rail))
            .when(self.disabled, |field| {
                field.opacity(self.look.opacity("alpha-4"))
            })
            .when(focused, |field| field.shadow(ring))
            .pt(self.look.step("u-3"))
            .pb(self.look.step("u-3"))
            .line_height(gpui_kit::relative(declarations().number("line-height")))
            .child(
                div()
                    .grid()
                    .grid_cols(1)
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .row_start(1)
                            .col_start(1)
                            .child(gpui_kit::base::input::Textarea::new(&self.state)),
                    )
                    .when_some(hint, |cell, hint| {
                        cell.child(
                            div()
                                .row_start(1)
                                .col_start(1)
                                .min_w_0()
                                .text_color(self.look.palette.muted)
                                .child(hint),
                        )
                    }),
            );
        let bound = Bound::new(self.binder, self.name, field)
            .role("textbox")
            .focus(&focus)
            .disabled(self.disabled);
        match self.value {
            Some(value) if !disabled => bound.on_value(value),
            _ => bound,
        }
    }
}

// generated:end genericTextArea

// generated:begin genericCard by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericCard is a bordered, padded box of a spec surface that stacks its children: its tone end takes the accent fill, warn a border of
/// warn, answering a border of the accent and none a dashed border: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericCard {
    tone: SharedString,
    color: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericCard {
    /// new returns a bordered, padded box of a spec surface that stacks its children: its tone end takes the accent fill, warn a border of warn, answering a border of the accent and none a dashed border.
    pub fn new(
        tone: impl Into<SharedString>,
        color: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            tone: crate::components::choice_or(
                "genericCard",
                "tone",
                tone.into(),
                "default",
                &["default", "start", "end", "warn", "answering", "none"],
            ),
            color: crate::components::choice_or(
                "genericCard",
                "color",
                color.into(),
                "none",
                &["none", "0", "1", "2", "3", "4", "5"],
            ),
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

impl ParentElement for GenericCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-2"))
            .pt(self.look.step("u-3"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-3"))
            .pl(self.look.step("u-4"))
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.step("r-2"))
            .when(&*self.color == "0", |row| {
                row.bg(p.member_0).border_color(p.rail)
            })
            .when(&*self.color == "1", |row| {
                row.bg(p.member_1).border_color(p.ok)
            })
            .when(&*self.color == "2", |row| {
                row.bg(p.member_2).border_color(p.focus)
            })
            .when(&*self.color == "3", |row| {
                row.bg(p.member_3).border_color(p.fail)
            })
            .when(&*self.color == "4", |row| {
                row.bg(p.member_4).border_color(p.warn)
            })
            .when(&*self.color == "5", |row| {
                row.bg(p.member_5).border_color(p.no)
            })
            .when(&*self.tone == "end", |row| {
                row.bg(p.rail).border_color(p.rail)
            })
            .when(&*self.tone == "warn", |row| row.border_color(p.warn))
            .when(&*self.tone == "answering", |row| row.border_color(p.rail))
            .when(&*self.tone == "none", |row| row.border_dashed())
            .children(self.children)
    }
}

// generated:end genericCard

// generated:begin genericAvatar by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericAvatar is a round badge of a spec surface with its initials centered, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct GenericAvatar {
    text: SharedString,
    look: FrameLook,
}

impl GenericAvatar {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl GenericAvatar {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .pr(declarations().length("set-badge-pad"))
            .pl(declarations().length("set-badge-pad"))
            .min_w(declarations().length("set-badge-h"))
            .h(declarations().length("set-badge-h"))
            .line_height(declarations().length("set-badge-h"))
            .flex()
            .justify_center()
            .rounded(declarations().length("set-r-pill"))
            .bg(self.look.palette.bg4)
            .child(self.text)
    }
}

impl RenderOnce for GenericAvatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end genericAvatar

// generated:begin genericDot by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericDot is the round state dot of a spec surface: its fill from its state, working in the rail color, waiting in the warn color and
/// idle in the edge color, in the tone of state.
#[derive(IntoElement)]
pub struct GenericDot {
    state: SharedString,
    look: FrameLook,
}

impl GenericDot {
    pub fn new(state: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            state: state.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for GenericDot {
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

// generated:end genericDot

// generated:begin genericChip by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericChip is a value chip of a spec surface: its text in a small bordered box on bg4, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct GenericChip {
    text: SharedString,
    look: FrameLook,
}

impl GenericChip {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl GenericChip {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-4"))
            .h(declarations().length("set-chip-h"))
            .line_height(declarations().length("set-chip-h"))
            .flex()
            .justify_center()
            .rounded(declarations().length("set-r-chip"))
            .bg(self.look.palette.bg4)
            .border(self.look.palette.bw)
            .border_color(self.look.palette.rule)
            .child(self.text)
    }
}

impl RenderOnce for GenericChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end genericChip

// generated:begin genericProgress by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericProgress is a progress bar of a spec surface: its fraction filled in the rail color on the line2 track, filled by the share
/// fraction of 0 to 1, or empty while fraction is None.
#[derive(IntoElement)]
pub struct GenericProgress {
    fraction: Option<f32>,
    look: FrameLook,
}

impl GenericProgress {
    pub fn new(fraction: Option<f32>, look: FrameLook) -> Self {
        Self { fraction, look }
    }
}

impl RenderOnce for GenericProgress {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (height, radius) = (self.look.step("u-2"), self.look.step("u-1"));
        let share = self.fraction.map(|share| share.clamp(0., 1.));
        let id = ElementId::Name("genericProgress".into());
        crate::components::progressbar(div().id(id), share)
            .w_full()
            .h(height)
            .flex()
            .flex_row()
            .rounded(radius)
            .bg(self.look.palette.line2)
            .child(
                div()
                    // default: a bar without a known share is empty, its fill at no width.
                    .w(relative(share.unwrap_or(0.)))
                    .h_full()
                    .rounded(radius)
                    .bg(self.look.palette.rail),
            )
    }
}

// generated:end genericProgress

// generated:begin genericBadge by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericBadge is a status pill of a spec surface: its text in a tone color on that tone at its mix, the tones ok, acc, warn, err and
/// neutral, showing text in the color tone, in the tone of tone. It is no element.
#[derive(IntoElement)]
pub struct GenericBadge {
    text: SharedString,
    tone: SharedString,
    look: FrameLook,
}

impl GenericBadge {
    pub fn new(
        text: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            text: text.into(),
            tone: tone.into(),
            look: look.unframed(),
        }
    }
}

impl GenericBadge {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (fill, color) = match self.tone.as_ref() {
            "ok" => (
                crate::components::mix(
                    self.look.palette.ok,
                    declarations().share("set-badge-mix"),
                    crate::components::transparent(),
                ),
                self.look.palette.ok,
            ),
            "acc" => (
                crate::components::mix(
                    self.look.palette.rail,
                    declarations().share("set-badge-mix"),
                    crate::components::transparent(),
                ),
                self.look.palette.rail,
            ),
            "warn" => (
                crate::components::mix(
                    self.look.palette.warn,
                    declarations().share("set-badge-mix"),
                    crate::components::transparent(),
                ),
                self.look.palette.warn,
            ),
            "err" => (
                crate::components::mix(
                    self.look.palette.no,
                    declarations().share("set-badge-mix"),
                    crate::components::transparent(),
                ),
                self.look.palette.no,
            ),
            "neutral" => (
                crate::components::mix(
                    self.look.palette.fg2,
                    declarations().share("set-badge-mix"),
                    crate::components::transparent(),
                ),
                self.look.palette.fg2,
            ),
            _ => (
                crate::components::mix(
                    self.look.palette.fg2,
                    declarations().share("set-badge-mix"),
                    crate::components::transparent(),
                ),
                self.look.palette.fg2,
            ),
        };
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(color)
            .pr(declarations().length("set-badge-pad"))
            .pl(declarations().length("set-badge-pad"))
            .h(declarations().length("set-badge-h"))
            .line_height(declarations().length("set-badge-h"))
            .flex()
            .justify_center()
            .rounded(declarations().length("set-r-pill"))
            .bg(fill)
            .child(self.text)
    }
}

impl RenderOnce for GenericBadge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end genericBadge

// generated:begin genericRichText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericRichTextRun is a run of a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are bold,
/// italic, code, a mention or a link: its text, and whether it is bold, italic, code or a mention, or the address it links to.
#[derive(Clone, Default)]
pub struct GenericRichTextRun {
    pub text: SharedString,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub mention: bool,
    pub href: Option<SharedString>,
}

/// GenericRichTextBlock is a block of a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are
/// bold, italic, code, a mention or a link: a paragraph (the default), an item of a list or a block of code, of its runs.
#[derive(Clone, Default)]
pub struct GenericRichTextBlock {
    pub block: SharedString,
    pub runs: Vec<GenericRichTextRun>,
}

/// generic_rich_text_blocks reads the blocks of a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose
/// runs are bold, italic, code, a mention or a link from a value of a spec, a list of {block, runs}; a block or a run that is no object is
/// left out.
pub fn generic_rich_text_blocks(value: Option<&serde_json::Value>) -> Vec<GenericRichTextBlock> {
    let text = |value: Option<&serde_json::Value>| {
        value
            .and_then(|value| value.as_str())
            .map(|text| text.to_string())
    };
    let flag =
        |value: Option<&serde_json::Value>| value.and_then(|value| value.as_bool()) == Some(true);
    let list = value
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default(); // default: a value that is no list holds no blocks.
    list.iter()
        .filter_map(|each| each.as_object())
        .map(|fields| GenericRichTextBlock {
            // default: a block without its kind is a paragraph, the empty kind.
            block: text(fields.get("block")).unwrap_or_default().into(),
            runs: fields
                .get("runs")
                .and_then(|runs| runs.as_array())
                .map(|runs| {
                    runs.iter()
                        .filter_map(|run| run.as_object())
                        .map(|field| GenericRichTextRun {
                            // default: a run without its text shows the empty text.
                            text: text(field.get("text")).unwrap_or_default().into(),
                            bold: flag(field.get("bold")),
                            italic: flag(field.get("italic")),
                            code: flag(field.get("code")),
                            mention: flag(field.get("mention")),
                            href: text(field.get("href")).map(SharedString::from),
                        })
                        .collect()
                })
                // default: a block without a list of runs shows no text.
                .unwrap_or_default(),
        })
        .collect()
}

/// GenericRichText is a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are bold, italic, code,
/// a mention or a link: the blocks of blocks, in the colors of onAccent while set.
#[derive(IntoElement)]
pub struct GenericRichText {
    id: SharedString,
    blocks: Vec<GenericRichTextBlock>,
    on_accent: bool,
    look: FrameLook,
}

impl GenericRichText {
    pub fn new(
        id: impl Into<SharedString>,
        blocks: Vec<GenericRichTextBlock>,
        on_accent: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            id: id.into(),
            blocks,
            on_accent,
            look,
        }
    }
}

impl RenderOnce for GenericRichText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let ink = if self.on_accent {
            self.look.palette.acc_fg
        } else {
            self.look.palette.fg
        };
        let mention = if self.on_accent {
            self.look.palette.acc_fg
        } else {
            self.look.palette.rail
        };
        let link = if self.on_accent {
            self.look.palette.acc_fg
        } else {
            self.look.palette.rail
        };
        let code = if self.on_accent {
            self.look.alpha(self.look.palette.acc_fg, "alpha-2")
        } else {
            self.look.palette.bg4
        };
        let size = self.look.text("text-small-at-base");
        let gap = self.look.step("u-2");
        let strong = self.look.weight("weight-strong");
        let heavy = self.look.weight("weight-strong");
        let mono = FontStack::declared(declarations().token("ui-mono-font"));
        let id = self.id.clone();
        let boxes = self
            .blocks
            .into_iter()
            .enumerate()
            .map(|(at, block)| {
                if block.block.as_ref() == "code" {
                    let text: String = block.runs.iter().map(|run| run.text.as_ref()).collect();
                    return div()
                        .min_w_0()
                        .p(self.look.step("u-2"))
                        .rounded(self.look.step("r-1"))
                        .bg(code)
                        .stack_font(&mono)
                        .child(text)
                        .into_any_element();
                }
                let mut text = String::new();
                let mut highlights = Vec::new();
                let mut links = Vec::new();
                for run in &block.runs {
                    let range = text.len()..text.len() + run.text.len();
                    text.push_str(&run.text);
                    let mut style = gpui_kit::HighlightStyle::default();
                    if run.bold {
                        style.font_weight = Some(strong);
                    }
                    if run.italic {
                        style.font_style = Some(gpui_kit::FontStyle::Italic);
                    }
                    if run.code {
                        style.background_color = Some(code.into());
                    }
                    if run.mention {
                        style.color = Some(mention.into());
                        style.font_weight = Some(heavy);
                    }
                    if let Some(href) = run.href.as_ref().filter(|href| {
                        ["https://", "http://", "mailto:"]
                            .iter()
                            .any(|scheme| href.len() > scheme.len() && href.starts_with(scheme))
                    }) {
                        style.color = Some(link.into());
                        style.underline = Some(gpui_kit::UnderlineStyle {
                            thickness: gpui_kit::px(1.),
                            ..Default::default()
                        });
                        links.push((range.clone(), href.clone()));
                    }
                    highlights.push((range, style));
                }
                let ranges = links
                    .iter()
                    .map(|(range, _)| range.clone())
                    .collect::<Vec<_>>();
                let styled = gpui_kit::StyledText::new(text).with_highlights(highlights);
                let paragraph = gpui_kit::InteractiveText::new(
                    ElementId::Name(format!("{id}-{at}").into()),
                    styled,
                )
                .on_click(ranges, move |index, _, cx| {
                    cx.open_url(&links[index].1);
                });
                if block.block.as_ref() == "item" {
                    div()
                        .flex()
                        .min_w_0()
                        .gap(gap)
                        .child(div().flex_none().child("•"))
                        .child(div().flex_1().min_w_0().child(paragraph))
                        .into_any_element()
                } else {
                    div().min_w_0().child(paragraph).into_any_element()
                }
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(gap)
            .text_size(size)
            .text_color(ink)
            .children(boxes)
    }
}

// generated:end genericRichText

// generated:begin genericList by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericList is the rows of a list of a spec surface: stacked from the top, or wrapped into responsive lines of cards for the layout
/// grid: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericList {
    layout: SharedString,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericList {
    /// new returns the rows of a list of a spec surface: stacked from the top, or wrapped into responsive lines of cards for the layout grid.
    pub fn new(layout: impl Into<SharedString>, _look: FrameLook) -> Self {
        Self {
            layout: crate::components::choice_or(
                "genericList",
                "layout",
                layout.into(),
                "column",
                &["column", "grid"],
            ),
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

impl ParentElement for GenericList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .when(&*self.layout == "grid", |row| row.flex_row().flex_wrap())
            .children(self.children)
    }
}

// generated:end genericList

// generated:begin genericListRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericListRow is a row of a list of a spec surface: the item of the row with the space to the next row after it and at its end: a row
/// of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericListRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericListRow {
    /// new returns a row of a list of a spec surface: the item of the row with the space to the next row after it and at its end.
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

impl ParentElement for GenericListRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericListRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .pr(self.look.step("u-3"))
            .pb(self.look.step("u-3"))
            .children(self.children)
    }
}

// generated:end genericListRow

// generated:begin genericListScroll by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericListScroll is the scroll of a list of a spec surface: the rows of its window between the space of the rows before and after it,
/// in one column that takes the room of its container and scrolls them: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericListScroll {
    position: gpui_kit::ScrollHandle,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericListScroll {
    /// new returns the scroll of a list of a spec surface: the rows of its window between the space of the rows before and after it, in one column that takes the room of its container and scrolls them.
    pub fn new(position: &gpui_kit::ScrollHandle, _look: FrameLook) -> Self {
        Self {
            position: position.clone(),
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

impl ParentElement for GenericListScroll {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericListScroll {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .relative()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .id("genericListScroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.position)
                    .flex()
                    .flex_col()
                    .children(self.children),
            )
            .child(gpui_kit::base::Scrollbar::vertical(&self.position))
    }
}

// generated:end genericListScroll

// generated:begin genericListSpace by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericListSpace is the space of the rows of a list of a spec surface before or after the rows of its window, as high as those rows: a
/// row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericListSpace {
    height: Pixels,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericListSpace {
    /// new returns the space of the rows of a list of a spec surface before or after the rows of its window, as high as those rows.
    pub fn new(height: Pixels, _look: FrameLook) -> Self {
        Self {
            height,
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

impl ParentElement for GenericListSpace {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericListSpace {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .h(self.height)
            .children(self.children)
    }
}

// generated:end genericListSpace

// generated:begin genericCaretMirror by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericCaretMirror is a box out of sight in the box and the font of a text field at its place, which holds the text before the caret and
/// the mark of the caret, so the place of the mark is the place of the caret: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericCaretMirror {
    text: SharedString,
    mark: SharedString,
    left: Pixels,
    top: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericCaretMirror {
    /// new returns a box out of sight in the box and the font of a text field at its place, which holds the text before the caret and the mark of the caret, so the place of the mark is the place of the caret.
    pub fn new(
        text: impl Into<SharedString>,
        mark: impl Into<SharedString>,
        left: Pixels,
        top: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            text: text.into(),
            mark: mark.into(),
            left,
            top,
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

impl ParentElement for GenericCaretMirror {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericCaretMirror {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .absolute()
            .left(self.left)
            .top(self.top)
            .child(
                div()
                    .text_size(px(self.look.size))
                    .letter_spacing(
                        px(self.look.size) * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(px(self.look.size)))
                    .font_weight(self.look.weight("weight-regular"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .text_color(self.look.palette.fg)
                    .child(self.text.clone())
                    .test_text(self.text.clone()),
            )
            .child(
                div()
                    .text_size(px(self.look.size))
                    .letter_spacing(
                        px(self.look.size) * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(px(self.look.size)))
                    .font_weight(self.look.weight("weight-regular"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .text_color(self.look.palette.fg)
                    .child(self.mark.clone())
                    .test_text(self.mark.clone()),
            )
            .children(self.children)
    }
}

// generated:end genericCaretMirror

// generated:begin genericSuggest by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericSuggest draws the suggestion list of a text area of a spec surface: a row per suggestion, drawn by the item of its suggest, the
/// marked row highlighted, above the field where it fits and else below: deferred above the bounds anchor of the text area, or below them
/// where above has no room, at no distance from the window edge, a row of the content of each (key, content) of rows, the row of mark
/// highlighted. A press of a row runs on_pick with its key, and the pointer over another row on_hover.
#[derive(IntoElement)]
pub struct GenericSuggest {
    id: SharedString,
    anchor: Bounds<Pixels>,
    rows: Vec<(SharedString, AnyElement)>,
    mark: Option<SharedString>,
    look: FrameLook,
    pick: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,
    hover: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,
    named: Option<(Rc<Binder>, SharedString)>,
}

impl GenericSuggest {
    pub fn new(
        id: impl Into<SharedString>,
        anchor: Bounds<Pixels>,
        rows: Vec<(SharedString, AnyElement)>,
        look: FrameLook,
    ) -> Self {
        Self {
            id: id.into(),
            anchor,
            rows,
            mark: None,
            look,
            pick: None,
            hover: None,
            named: None,
        }
    }

    pub fn mark(mut self, mark: Option<SharedString>) -> Self {
        self.mark = mark;
        self
    }

    pub fn on_pick(
        mut self,
        pick: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    pub fn on_hover(
        mut self,
        hover: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.hover = Some(Rc::new(hover));
        self
    }

    /// named names each row the element name, the item of its row key, which a press of the element picks; an empty name names none.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }
}

impl RenderOnce for GenericSuggest {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let (id, mark, pick, hover, named) = (
            self.id.clone(),
            self.mark.clone(),
            self.pick.clone(),
            self.hover.clone(),
            self.named.clone(),
        );
        let rows = self.rows.into_iter().map(move |(key, content)| {
            let marked = mark.as_ref() == Some(&key);
            let (pick, hover, hovered) = (pick.clone(), hover.clone(), key.clone());
            let (pressed, picked) = (pick.clone(), key.clone());
            let row = div()
                .id(ElementId::Name(format!("{id}/row/{key}").into()))
                .flex()
                .items_center()
                .gap(d.length("set-btn-gap"))
                .pt(self.look.step("u-2"))
                .pr(d.length("set-input-pad"))
                .pb(self.look.step("u-2"))
                .pl(d.length("set-input-pad"))
                .rounded(d.length("set-r-chip"))
                .text_color(p.fg)
                .whitespace_nowrap()
                .cursor_pointer()
                .when(marked, |row| row.bg(p.acc_soft))
                .on_mouse_move(move |_, window, cx| {
                    if let Some(hover) = hover.as_ref().filter(|_| !marked) {
                        hover(&hovered, window, cx);
                    }
                })
                .on_click(move |_, window, cx| {
                    if let Some(pick) = pick.as_ref() {
                        pick(&key, window, cx);
                    }
                })
                .child(content);
            // Each row is the element name of the list, the item of its row key, which a press of the element picks; the row key, not its
            // index, identifies the row, so a changed list keeps each row its own element (F2117).
            match &named {
                Some((binder, name)) if !name.is_empty() => {
                    Bound::new(binder.clone(), name.clone(), row)
                        .item(picked.clone())
                        .role("option")
                        .on_press(Rc::new(move |window: &mut Window, cx: &mut App| {
                            if let Some(pick) = pressed.as_ref() {
                                pick(&picked, window, cx);
                            }
                        }))
                        .into_any_element()
                }
                _ => row.into_any_element(),
            }
        });
        let pop = div()
            .id(ElementId::Name(format!("{}/list", self.id).into()))
            .min_w(self.anchor.size.width)
            .max_h(d.length("set-pop-max-h"))
            .overflow_y_scroll()
            .p(self.look.step("u-2"))
            .border(p.bw)
            .border_color(p.edge)
            .rounded(d.length("set-pop-r"))
            .bg(p.card)
            // The declared shadow: black at its opacity, its y below the list and blurred by its blur.
            .shadow(vec![BoxShadow {
                color: gpui_kit::black().opacity(d.number("set-pop-shadow-opacity")),
                offset: point(px(0.), d.length("set-pop-shadow-y")),
                blur_radius: d.length("set-pop-shadow-blur"),
                spread_radius: px(0.),
                inset: false,
            }])
            .stack_font(&FontStack::declared(d.token("ui-font")))
            .text_size(d.length("set-text"))
            .children(rows);
        deferred(
            Positioner::side(self.anchor)
                .placement(Placement::Top)
                .align(Align::Start)
                .offset(d.length("set-pop-gap"))
                .margin(px(0.))
                .occlude()
                .child(pop),
        )
    }
}

// generated:end genericSuggest

// generated:begin genericSuggestAnchor by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

/// GenericSuggestAnchor is the box that the suggestion list of a text area stands at, the caret as high as the caret and as wide as the
/// field from it, in the top layer of the window: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct GenericSuggestAnchor {
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
    children: Vec<gpui_kit::AnyElement>,
}

impl GenericSuggestAnchor {
    /// new returns the box that the suggestion list of a text area stands at, the caret as high as the caret and as wide as the field from it, in the top layer of the window.
    pub fn new(left: Pixels, top: Pixels, width: Pixels, height: Pixels, _look: FrameLook) -> Self {
        Self {
            left,
            top,
            width,
            height,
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

impl ParentElement for GenericSuggestAnchor {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GenericSuggestAnchor {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .absolute()
            .left(self.left)
            .top(self.top)
            .w(self.width)
            .h(self.height)
            .children(self.children)
    }
}

// generated:end genericSuggestAnchor
