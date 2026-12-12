//! The notice components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! panel of the notice center with its head buttons, filter segment, text buttons, rows, entries, unread dot, turning ring, source
//! chip, progress bar and empty state, and the status line of a card for its notice
//! ([notices](../../../docs/spec/notifications.md#notices)). Each component takes its measures from the chrome
//! tokens of `workbench.json` and its colors from the look.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Animation, AnimationExt, App, Axis, ElementId, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Transformation, Window,
    base::{Radio, RadioGroup},
    div, percentage,
    prelude::FluentBuilder,
    relative, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Icon, Look, StackFont, Tipped},
    components_binder::Bound,
    components_controls::Choice,
    declarations::declarations,
    surfaces::SurfaceSlots,
};


// generated:begin noticePanel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticePanel is the panel of the notice center: a popover under the bell or a drawer at the right edge below the title bar, which scrolls
/// its head, filters, groups and foot: a row in card, recorded as the element of its name with the role group and the label label. Its
/// children are its items.
#[derive(IntoElement)]
pub struct NoticePanel {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    below: Pixels,
    room: Pixels,
    style: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    scroll: Option<gpui_kit::ScrollHandle>,
    top: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,
}

impl NoticePanel {
    /// LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL.
    pub const LEVEL: u8 = 191;

    /// new returns the panel of the notice center: a popover under the bell or a drawer at the right edge below the title bar, which scrolls its head, filters, groups and foot of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        below: Pixels,
        room: Pixels,
        style: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            below,
            room,
            style: crate::components::choice_or(
                "noticePanel",
                "style",
                style.into(),
                "popover",
                &["popover", "drawer"],
            ),
            look: look.unframed(),
            children: Vec::new(),
            scroll: None,
            top: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// scrolled_by makes the row scroll by the scroll handle scroll of its caller, which the rows inside it scroll into view.
    pub fn scrolled_by(mut self, scroll: &gpui_kit::ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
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

impl ParentElement for NoticePanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl NoticePanel {
    fn object(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .when_some(self.scroll.clone(), |row, scroll| row.track_scroll(&scroll))
            .absolute()
            .top(self.below)
            .w(self.look.length("notice-center-w"))
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.line2)
            .rounded(self.look.length("notice-radius"))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("notice-shadow-alpha")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("notice-shadow-y")),
                blur_radius: self.look.length("notice-shadow-blur"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .map(|row| {
                if &*self.style == "drawer" {
                    row.h(self.room).right(gpui_kit::px(0.))
                } else {
                    row.right(self.look.length("toast-right"))
                        .max_h(self.look.length("notice-center-max-h").min(self.room))
                }
            })
            .when(&*self.style == "drawer", |row| {
                row.rounded(gpui_kit::px(0.))
                    .shadow(vec![gpui_kit::BoxShadow {
                        color: gpui_kit::black().opacity(d.number("notice-drawer-shadow-alpha")),
                        offset: gpui_kit::point(
                            self.look.length("notice-drawer-shadow-x"),
                            self.look.length("notice-drawer-shadow-y"),
                        ),
                        blur_radius: self.look.length("notice-drawer-shadow-blur"),
                        spread_radius: gpui_kit::px(0.),
                        inset: false,
                    }])
            })
            .children(self.children);
        let layered = Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label);
        gpui_kit::deferred(layered).with_priority(191)
    }
}

impl NoticePanel {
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

impl RenderOnce for NoticePanel {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let top = self.top.take();
        let radius = if &*self.style == "drawer" {
            gpui_kit::px(0.)
        } else {
            self.look.length("notice-radius")
        };
        crate::components_top::TopShape::of(top, radius, self.object(window, cx))
    }
}

// generated:end noticePanel

/// NoticeLine is a line of the center: the border of its panel, or the line under the filter row, above an entry or above the foot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeLine {
    Panel,
    Filters,
    Entry,
    Foot,
}

/// notice_line returns the color of the line of the border width that the center draws at line in look, or none where it draws none:
/// the border of the panel in line2 (`.notice-center`), and the line under the filter row and above an entry and the foot in rule
/// (`.notice-center__filters`, `.notice-center__entry`, `.notice-center__foot`).
pub fn notice_line(look: &Look, line: NoticeLine) -> Option<Rgba> {
    let p = &look.palette;
    Some(match line {
        NoticeLine::Panel => p.line2,
        NoticeLine::Filters | NoticeLine::Entry | NoticeLine::Foot => p.rule,
    })
}

/// NoticeButton is a text button of the center: the clear button of a group, the clear-all button of the foot or the action of an
/// entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeButton {
    Clear,
    ClearAll,
    Action,
}

/// NoticeButtonLook is the look of a text button of the center: the size of its label, its weight or none for the regular weight, its
/// color, and its color while the pointer is over it, if it changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NoticeButtonLook {
    pub size: Pixels,
    pub weight: Option<f32>,
    pub color: Rgba,
    pub hover: Option<Rgba>,
}

/// notice_button_look returns the look of the text button button of the center in look, the text buttons of the page without a frame,
/// a fill or a hover: the clear button of a group in fg3 at the caption size and weight 650 of its label (`.notice-center__label
/// button`), the clear-all button in rail at the caption size of the foot (`.notice-center__foot button`), and an action in focus at the
/// small size and weight 600 (`.toast__action`).
pub fn notice_button_look(look: &Look, button: NoticeButton) -> NoticeButtonLook {
    let p = &look.palette;
    let caption = look.text("text-caption-at-base");
    match button {
        NoticeButton::Clear => NoticeButtonLook {
            size: caption,
            weight: Some(650.),
            color: p.fg3,
            hover: None,
        },
        NoticeButton::ClearAll => NoticeButtonLook {
            size: caption,
            weight: None,
            color: p.rail,
            hover: None,
        },
        NoticeButton::Action => NoticeButtonLook {
            size: look.text("text-small-at-base"),
            weight: Some(600.),
            color: p.focus,
            hover: None,
        },
    }
}

// generated:begin noticeHeading by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHeading is the title of the head of the notice center in one line, showing text in the color fg. A named item is the element of
/// its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeHeading {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeHeading {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeHeading {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("notice-title-size"))
            .letter_spacing(
                declarations().length("notice-title-size")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("notice-title-size")))
            .font_weight(FontWeight(declarations().number("notice-title-weight")))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeHeading {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeHeading

// generated:begin noticeGroupName by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeGroupName is the name of a group of the notice center in one line, showing text in the color fg3. A named item is the element of
/// its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeGroupName {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeGroupName {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeGroupName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(FontWeight(declarations().number("notice-title-weight")))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg3)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeGroupName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeGroupName

// generated:begin noticeEntryTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryTitle is the title of an entry of the notice center, which wraps, showing text in the color fg. A named item is the element
/// of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeEntryTitle {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeEntryTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeEntryTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeEntryTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeEntryTitle

// generated:begin noticeEntryText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryText is the text of an entry of the notice center, which wraps, showing text in the color fg2. A named item is the element of
/// its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeEntryText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeEntryText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeEntryText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .mt(declarations().length("notice-meta-top"))
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeEntryText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeEntryText

// generated:begin noticeTime by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeTime is the time of an entry of the notice center in one line of the mono font, showing text in the color fg3. A named item is the
/// element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeTime {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeTime {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeTime {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("notice-src-size"))
            .letter_spacing(
                declarations().length("notice-src-size")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("notice-src-size")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg3)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeTime {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeTime

// generated:begin noticeSource by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeSource is the source chip of an entry of the notice center: its text in one line of the mono font on its fill, showing text in the
/// color fg2. A named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeSource {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeSource {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeSource {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("notice-src-size"))
            .letter_spacing(
                declarations().length("notice-src-size")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("notice-src-size")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg2)
            .pr(self.look.step("u-3"))
            .pl(self.look.step("u-3"))
            .rounded(declarations().length("notice-radius-xs"))
            .bg(self.look.palette.bg4)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeSource {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeSource

// generated:begin noticeFootText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeFootText is the rule of the lifetime of the entries in the foot of the notice center, which wraps, showing text in the color
/// muted. A named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeFootText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeFootText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeFootText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeFootText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeFootText

// generated:begin noticeEmptyText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEmptyText is the text of the empty state of the notice center in one line, showing text in the color muted. A named item is the
/// element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeEmptyText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeEmptyText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeEmptyText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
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
            .text_color(self.look.palette.muted)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeEmptyText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeEmptyText

// generated:begin noticeQuietLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeQuietLabel is the label of the quiet switch of the notice center in one line, showing text in the color fg2. A named item is the
/// element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeQuietLabel {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeQuietLabel {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeQuietLabel {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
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
            .text_color(self.look.palette.fg2)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeQuietLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeQuietLabel

// generated:begin noticeUnreadDot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeUnreadDot is the unread dot at the left of an unread entry, in the tone of kind.
#[derive(IntoElement)]
pub struct NoticeUnreadDot {
    kind: SharedString,
    look: FrameLook,
}

impl NoticeUnreadDot {
    pub fn new(kind: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            kind: kind.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for NoticeUnreadDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = match self.kind.as_ref() {
            "error" => self.look.palette.no,
            _ => self.look.palette.rail,
        };
        let diameter = self.look.step("u-3");
        div()
            .absolute()
            .top(declarations().length("notice-dot-top"))
            .left(declarations().length("notice-dot-left"))
            .flex_none()
            .size(diameter)
            .rounded_full()
            .bg(fill)
    }
}

// generated:end noticeUnreadDot

// generated:begin noticeEntryMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryMark is the mark of the kind of an entry of the notice center, whose ring turns while a progress entry runs, drawing the
/// declared icon icon in the tone of kind, which turns while turning is set, the element of the name that named gives.
#[derive(IntoElement)]
pub struct NoticeEntryMark {
    named: Option<(Rc<Binder>, SharedString)>,
    item: SharedString,
    icon: SharedString,
    kind: SharedString,
    turning: bool,
    look: FrameLook,
}

impl NoticeEntryMark {
    pub fn new(
        item: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        turning: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            named: None,
            item: item.into(),
            icon: icon.into(),
            kind: kind.into(),
            turning,
            look: look.unframed(),
        }
    }

    /// named records the mark as the element name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }
}

impl RenderOnce for NoticeEntryMark {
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
        let mark = if !self.turning || crate::components::reduce_motion(window, cx) {
            div().flex_none().child(icon).into_any_element()
        } else {
            let turn = Duration::from_secs_f32(declarations().unit("spinner-turn", "s"));
            svg()
                .path(icon.path())
                .flex_none()
                .size(size)
                .text_color(color)
                .with_animation(
                    ElementId::Name(format!("noticeEntryMark/{}", self.item).into()),
                    Animation::new(turn).repeat(),
                    |mark, delta| {
                        mark.with_transformation(Transformation::rotate(percentage(delta)))
                    },
                )
                .into_any_element()
        };
        match self.named {
            Some((binder, name)) => {
                let id = ElementId::Name(format!("{}/{}", name, self.item).into());
                Bound::new(
                    binder,
                    name,
                    crate::components::accessible(div().id(id), "img", "")
                        .flex_none()
                        .child(mark),
                )
                .item(self.item.clone())
                .role("img")
                .into_any_element()
            }
            None => mark,
        }
    }
}

// generated:end noticeEntryMark

// generated:begin noticeEmpty by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEmpty is the empty state of the list of the notice center: its bell above the text of the filter: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct NoticeEmpty {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeEmpty {
    /// new returns the empty state of the list of the notice center: its bell above the text of the filter.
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

impl ParentElement for NoticeEmpty {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeEmpty {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(self.look.length("toast-gap"))
            .pt(self.look.length("notice-empty-pad-y"))
            .pr(self.look.length("notice-empty-pad-x"))
            .pb(self.look.length("notice-empty-pad-y"))
            .pl(self.look.length("notice-empty-pad-x"))
            .w_full()
            .children(self.children)
    }
}

// generated:end noticeEmpty

// generated:begin noticeEmptyBell by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEmptyBell is the bell of the empty state of the notice center.
#[derive(IntoElement)]
pub struct NoticeEmptyBell {
    look: FrameLook,
}

impl NoticeEmptyBell {
    pub fn new(look: FrameLook) -> Self {
        Self { look }
    }
}

impl RenderOnce for NoticeEmptyBell {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = declarations().length("notice-glyph");
        let color = self.look.palette.muted;
        let icon = crate::components::Icon::new("bell", size).text_color(color);
        div().flex_none().size(size).child(icon.drawn("icon"))
    }
}

// generated:end noticeEmptyBell

// generated:begin noticeFoot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeFoot is the foot of the notice center below a rule: its text and its clear-all button at the two ends: a row of no element name.
/// Its children are its items.
#[derive(IntoElement)]
pub struct NoticeFoot {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeFoot {
    /// new returns the foot of the notice center below a rule: its text and its clear-all button at the two ends.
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

impl ParentElement for NoticeFoot {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeFoot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(self.look.length("toast-gap"))
            .pt(self.look.length("notice-foot-pad-y"))
            .pr(self.look.length("notice-foot-pad-x"))
            .pb(self.look.length("notice-foot-pad-y"))
            .pl(self.look.length("notice-foot-pad-x"))
            .w_full()
            .border_t(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end noticeFoot

// generated:begin noticeHead by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHead is the head of the notice center: its title, its quiet switch and its icon buttons: a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct NoticeHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeHead {
    /// new returns the head of the notice center: its title, its quiet switch and its icon buttons.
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

impl ParentElement for NoticeHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("toast-gap"))
            .pt(self.look.length("notice-head-pad-top"))
            .pr(self.look.length("notice-head-pad-right"))
            .pb(self.look.length("notice-head-pad-bottom"))
            .pl(self.look.length("notice-head-pad-left"))
            .w_full()
            .children(self.children)
    }
}

// generated:end noticeHead

// generated:begin noticeGroupLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeGroupLabel is the label row of a group of the notice center: its name and its clear control at the two ends: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeGroupLabel {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeGroupLabel {
    /// new returns the label row of a group of the notice center: its name and its clear control at the two ends.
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

impl ParentElement for NoticeGroupLabel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeGroupLabel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .pt(self.look.length("notice-group-pad-top"))
            .pr(self.look.length("notice-group-pad-x"))
            .pb(self.look.length("notice-group-pad-bottom"))
            .pl(self.look.length("notice-group-pad-x"))
            .w_full()
            .children(self.children)
    }
}

// generated:end noticeGroupLabel

// generated:begin noticeCardTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardTitle is the title or the tab name of a card status line in one line, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct NoticeCardTitle {
    text: SharedString,
    look: FrameLook,
}

impl NoticeCardTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl NoticeCardTitle {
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
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for NoticeCardTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeCardTitle

// generated:begin noticeSpacer by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeSpacer is the empty space that takes the free width of a row of the notice center.
#[derive(IntoElement)]
pub struct NoticeSpacer;

impl RenderOnce for NoticeSpacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}

// generated:end noticeSpacer

// generated:begin noticeGroups by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeGroups is the column of groups of entries in the notice center: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeGroups {
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeGroups {
    /// new returns the column of groups of entries in the notice center.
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

impl ParentElement for NoticeGroups {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeGroups {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().w_full().children(self.children)
    }
}

// generated:end noticeGroups
// generated:begin noticeGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeGroup is a group of the notice center: its label row above its entries: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeGroup {
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeGroup {
    /// new returns a group of the notice center: its label row above its entries.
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

impl ParentElement for NoticeGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().w_full().children(self.children)
    }
}

// generated:end noticeGroup

// generated:begin noticeCardMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardMark is the dot of the kind of a card status line, in the tone of kind.
#[derive(IntoElement)]
pub struct NoticeCardMark {
    kind: SharedString,
    look: FrameLook,
}

impl NoticeCardMark {
    pub fn new(kind: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            kind: kind.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for NoticeCardMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = match self.kind.as_ref() {
            "success" => self.look.palette.ok,
            "warning" => self.look.palette.warn,
            "error" => self.look.palette.no,
            _ => self.look.palette.focus,
        };
        let diameter = self.look.step("u-3");
        div().flex_none().size(diameter).rounded_full().bg(fill)
    }
}

// generated:end noticeCardMark

// generated:begin noticeHeadButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHeadButton is an icon button of the head of the notice center, named by its label: the declared icon icon at the named stroke icon
/// in the color fg2, which the hover draws in fg and the background in inset. It is the element of its name with the role button, and text
/// is its name and its tooltip.
#[derive(IntoElement)]
pub struct NoticeHeadButton {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    disabled: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl NoticeHeadButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            icon: icon.into(),
            disabled,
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
        control.disabled =
            self.disabled || (self.press.is_none() && self.commands.press().is_none());
        vec![control]
    }
}

impl RenderOnce for NoticeHeadButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(self.name.clone());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/hover", self.name).into()),
            window,
            cx,
        );
        let hover = hovered && !self.disabled;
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
            .drawn("icon");
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .aria_disabled(self.disabled)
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
            .when(self.disabled, |button| {
                button
                    .opacity(declarations().number("button-disabled-opacity"))
                    .cursor_not_allowed()
            })
            .when(hover, |button| button.bg(background))
            .on_hover(on_hover)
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
            .child(icon);
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.text)
            .held(self.commands.press())
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

// generated:end noticeHeadButton

// generated:begin noticeHeadGear by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHeadGear is the settings gear of the head of the notice center, on the metrics of the title bar gear chromeAct: the declared icon
/// icon at the named stroke act in the color fg2. It is the element of its name with the role button, and text is its name and its tooltip.
#[derive(IntoElement)]
pub struct NoticeHeadGear {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl NoticeHeadGear {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            icon: icon.into(),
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

impl RenderOnce for NoticeHeadGear {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(self.name.clone());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let color = self.look.palette.fg2;
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("act");
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.step("r-2"))
            .tipped(self.text.clone(), self.look.look())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(icon);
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

// generated:end noticeHeadGear

// generated:begin noticeFilters by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeFilters is the filter row of the notice center above a rule: its filters, a space, the quiet label and switch: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeFilters {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeFilters {
    /// new returns the filter row of the notice center above a rule: its filters, a space, the quiet label and switch.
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

impl ParentElement for NoticeFilters {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeFilters {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.length("toast-gap"))
            .pr(self.look.length("notice-bar-pad-right"))
            .pb(self.look.length("notice-bar-pad-bottom"))
            .pl(self.look.length("notice-bar-pad-left"))
            .w_full()
            .border_b(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end noticeFilters

// generated:begin noticeFilter by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

use crate::components_controls::MapPress as _;
use gpui_kit::base::TestTextExt as _;
/// NoticeFilter draws the filters of the notice center, a radio for each filter with the count of its entries: the box of the role
/// radiogroup under the element name name and a radio under the element name choice per choice of options, the one of now checked; item
/// tells the radios of one group apart, and on_choose gives the press of a radio by its value. The arrows move the focus and choose (the
/// RadioGroup of gpui-base), and Home and End move it to the first and the last radio and choose. A now that is no value and an empty list
/// are reported once through Binder::fail, and the group is then disabled with no radio checked.
#[derive(IntoElement)]
pub struct NoticeFilter {
    binder: Rc<Binder>,
    name: SharedString,
    choice: SharedString,
    label: Option<SharedString>,
    item: SharedString,
    options: Vec<Choice>,
    now: Option<SharedString>,
    look: FrameLook,
    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,
}

impl NoticeFilter {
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

    pub fn on_choose(mut self, choose: impl Fn(&SharedString) -> Press + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl RenderOnce for NoticeFilter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("noticeFilter: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("noticeFilter: now {now} is no value of the options"))
        };
        let failed = error.is_some();
        if let Some(error) = error {
            self.binder.fail("workbench", error);
        }
        let off = failed;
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
            .gap(d.length("toast-gap"))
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
            let ink = if on { p.fg } else { p.muted };
            let radio = Radio::new(ElementId::Name(format!("{id}/{index}/radio").into()))
                .checked(on)
                .disabled(dead)
                .set_position(index + 1, count)
                .accessibility_label(option.text.clone())
                .track_focus(&handles[index])
                .cursor_pointer()
                .flex()
                .items_center()
                .px(d.length("notice-filter-pad-x"))
                .text_size(self.look.text("text-caption-at-base"))
                .text_color(ink)
                .whitespace_nowrap()
                .h(d.length("notice-seg-h"))
                .when(on, |radio| {
                    radio.font_weight(self.look.weight("weight-strong"))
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

// generated:end noticeFilter

// generated:begin noticeCardLine by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardLine is the status line of a card that shows its newest notice: its mark, its title, its text, its first action and its close
/// control, tinted in the tone of a warning or an error: a row, recorded as the element of its name keyed by its item with the role status
/// and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeCardLine {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    tone: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeCardLine {
    /// new returns the status line of a card that shows its newest notice: its mark, its title, its text, its first action and its close control, tinted in the tone of a warning or an error of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            tone: crate::components::choice_or(
                "noticeCardLine",
                "tone",
                tone.into(),
                "plain",
                &["plain", "warning", "error"],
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

impl ParentElement for NoticeCardLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeCardLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "status", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .relative()
            .overflow_hidden()
            .h(self.look.length("notice-line-h"))
            .gap(self.look.length("notice-line-gap"))
            .pr(self.look.length("notice-line-gap"))
            .pl(self.look.length("notice-line-gap"))
            .w_full()
            .when(&*self.tone == "warning", |row| {
                row.bg(crate::components::mix(
                    p.warn,
                    declarations().share("notice-tone-mix"),
                    crate::components::transparent(),
                ))
            })
            .when(&*self.tone == "error", |row| {
                row.bg(crate::components::mix(
                    p.no,
                    declarations().share("notice-tone-mix"),
                    crate::components::transparent(),
                ))
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("status")
            .text(self.label)
    }
}

// generated:end noticeCardLine

// generated:begin noticeClearAllButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeClearAllButton is the clear-all control of the foot of the notice center, which runs core.notices.clear-all in one line, showing
/// text in the color rail. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct NoticeClearAllButton {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl NoticeClearAllButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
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

impl NoticeClearAllButton {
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
            .text_color(self.look.palette.rail)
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

impl RenderOnce for NoticeClearAllButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeClearAllButton

// generated:begin noticeClearButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeClearButton is the clear control of a group of the notice center, which runs core.notices.clear with its group in one line,
/// showing text in the color fg3. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct NoticeClearButton {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl NoticeClearButton {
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

impl NoticeClearButton {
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
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(FontWeight(declarations().number("notice-title-weight")))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg3)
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

impl RenderOnce for NoticeClearButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeClearButton

// generated:begin noticeCardAction by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardAction is the action of the status line of a card, in brackets, which runs its command in one line, showing text in the color
/// focus. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct NoticeCardAction {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl NoticeCardAction {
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

impl NoticeCardAction {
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
            .font_weight(self.look.weight("weight-regular"))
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

impl RenderOnce for NoticeCardAction {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeCardAction

// generated:begin noticeCardText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardText is the text of the status line of a card, in one line at the size of the line that ends in an ellipsis where the line
/// cuts it, showing text in the color muted. A named item is the element of its name, whose text the commands read; an item without a name
/// is no element.
#[derive(IntoElement)]
pub struct NoticeCardText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeCardText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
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

impl NoticeCardText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for NoticeCardText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeCardText

// generated:begin noticeEntry by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntry is one entry of the notice center, one press target: its mark, its body and its side column under a rule, on bg while it is
/// shown: a row, recorded as the element of its name keyed by its item with the role button and the label label. Its children are its
/// items.
#[derive(IntoElement)]
pub struct NoticeEntry {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    shown: bool,
    reveal: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    scroll: Option<gpui_kit::ScrollHandle>,
}

impl NoticeEntry {
    /// new returns one entry of the notice center, one press target: its mark, its body and its side column under a rule, on bg while it is shown of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        shown: bool,
        reveal: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            shown,
            reveal,
            look: look.unframed(),
            children: Vec::new(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            scroll: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// on_press makes press the press of the row, which a click and the binder run.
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
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }

    /// scrolled_by gives the row the scroll handle of the scroller that holds it, which it scrolls to its box while it is revealed.
    pub fn scrolled_by(mut self, scroll: &gpui_kit::ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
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

impl ParentElement for NoticeEntry {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeEntry {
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
        let press = self.press.clone();
        let revealed = window.use_keyed_state(
            ElementId::Name(format!("{}/{}/reveal", self.name, self.item).into()),
            cx,
            |_, _| false,
        );
        let reveal = self.reveal && !*revealed.read(cx);
        revealed.update(cx, |shown, _| *shown = self.reveal);
        let p = self.look.palette;
        let zero = gpui_kit::TrackSize::Length(gpui_kit::px(0.).into());
        let cols = [
            gpui_kit::GridTrack::length(self.look.length("notice-item-grid")),
            gpui_kit::GridTrack::minmax(zero, gpui_kit::TrackSize::Fr(1.)),
            gpui_kit::GridTrack::auto(),
        ];
        let row = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .grid()
            .items_start()
            .relative()
            .overflow_hidden()
            .gap(self.look.length("toast-gap"))
            .pt(self.look.length("notice-item-pad-top"))
            .pr(self.look.length("notice-item-pad-right"))
            .pb(self.look.length("notice-item-pad-bottom"))
            .pl(self.look.length("notice-item-pad-left"))
            .w_full()
            .grid_template_cols(cols)
            .border_t(p.bw)
            .border_color(p.rule)
            .when(self.shown, |row| row.bg(p.bg))
            .focus_visible(move |style| style.shadow(ring))
            .when_some(press.clone(), |row, press| {
                row.on_click(move |_, window, cx| press(window, cx))
            })
            .when_some(self.scroll.clone().filter(|_| reveal), |row, scroll| {
                row.relative().child(
                    gpui_kit::canvas(
                        move |bounds, _, _| crate::components::reveal_nearest(&scroll, bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .children(self.children);
        let bound = Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.label)
            .disabled(press.is_none());
        match press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end noticeEntry

// generated:begin noticeProgressBar by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeProgressBar is the progress bar of a progress entry, filled by the share fraction of 0 to 1, or empty while fraction is None.
#[derive(IntoElement)]
pub struct NoticeProgressBar {
    fraction: Option<f32>,
    look: FrameLook,
}

impl NoticeProgressBar {
    pub fn new(fraction: Option<f32>, look: FrameLook) -> Self {
        Self { fraction, look }
    }
}

impl RenderOnce for NoticeProgressBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (height, radius) = (self.look.step("u-2"), self.look.step("u-1"));
        let share = self.fraction.map(|share| share.clamp(0., 1.));
        let id = ElementId::Name("noticeProgressBar".into());
        crate::components::progressbar(div().id(id), share)
            .w_full()
            .mt(self.look.length("notice-act-top"))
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

// generated:end noticeProgressBar
// generated:begin noticeMeta by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeMeta is meta row of an entry under its text: the source chip (gpuikit also the actions): a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct NoticeMeta {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeMeta {
    /// new returns meta row of an entry under its text: the source chip (gpuikit also the actions).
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

impl ParentElement for NoticeMeta {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeMeta {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("notice-meta-gap"))
            .mt(self.look.length("notice-meta-top"))
            .children(self.children)
    }
}

// generated:end noticeMeta
// generated:begin noticeEntryActions by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryActions is row of the action buttons of an entry: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeEntryActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeEntryActions {
    /// new returns row of the action buttons of an entry.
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

impl ParentElement for NoticeEntryActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeEntryActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .gap(self.look.length("notice-act-gap"))
            .mt(self.look.length("notice-act-top"))
            .children(self.children)
    }
}

// generated:end noticeEntryActions
// generated:begin noticeSide by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeSide is side column of an entry: time above the close control: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeSide {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeSide {
    /// new returns side column of an entry: time above the close control.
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

impl ParentElement for NoticeSide {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeSide {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap(self.look.length("toast-gap"))
            .children(self.children)
    }
}

// generated:end noticeSide
// generated:begin noticeCardClose by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardClose is close control of a card notice line, showing text in the color muted. It is the element of its name with the role
/// button.
#[derive(IntoElement)]
pub struct NoticeCardClose {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl NoticeCardClose {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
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

impl NoticeCardClose {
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
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .text_size(gpui_kit::px(self.look.size))
            .letter_spacing(
                gpui_kit::px(self.look.size) * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(gpui_kit::px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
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

impl RenderOnce for NoticeCardClose {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end noticeCardClose

/// effective_reduce_motion is the reduced motion of the application: the override of the application when one is set, else the
/// platform value, the rule of `effectiveReduceMotion` of mygo and `reduceMotionValue` of the page.
pub fn effective_reduce_motion(override_motion: Option<bool>, platform: bool) -> bool {
    // default: an application without its own override follows the platform value, as the doc line states.
    override_motion.unwrap_or(platform)
}

// generated:begin noticeEntryBody by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryBody is the body of an entry of the notice center: its title, its text, its progress, its meta line and its actions: a row of
/// no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeEntryBody {
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeEntryBody {
    /// new returns the body of an entry of the notice center: its title, its text, its progress, its meta line and its actions.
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

impl ParentElement for NoticeEntryBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeEntryBody {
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

// generated:end noticeEntryBody
