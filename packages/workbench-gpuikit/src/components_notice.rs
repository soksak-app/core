//! The notice components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! panel of the notice center with its head buttons, filter segment, text buttons, rows, entries, unread dot, turning ring, source
//! chip, progress bar and empty state, and the status line of a card for its notice
//! ([notices](../../../docs/spec/notifications.md#notices)). Each component takes its measures from the chrome
//! tokens of `workbench.json` and its colors from the look.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Axis, BoxShadow, Edges, ElementId, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Transformation, Window,
    base::{Button, Radio, RadioGroup},
    div, percentage, point,
    prelude::FluentBuilder,
    px, relative, rgba, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Icon, Look, StackFont, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
    surfaces::SurfaceSlots,
    top_layer::TopShape,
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

/// notice_icon draws the declared notice icon name of `workbench.json`, size on each side, in color: the icon in the box of its
/// declaration at the named stroke icon, as the page workbench draws the icons of the notices.
pub fn notice_icon(name: &str, size: Pixels, color: Rgba) -> Icon {
    Icon::new(SharedString::from(name.to_string()), size, color).drawn("icon")
}

/// notice_panel draws the panel of the center below the title bar of height top, named `core.notices.panel` with the role `group`,
/// `notice-center-w` wide on the card fill with the radius `notice-radius`: a drawer at the right edge of the full body height with
/// the shadow `notice-drawer-shadow-*`, or a popover at the inset `toast-right` of at most `notice-center-max-h` with the shadow
/// `notice-shadow-*`. The panel is the object `notices` of the top layer of the window of the slots layer, its box with the radius
/// `notice-radius` ([top layer](crate::top_layer)).
pub fn notice_panel(
    binder: &Rc<Binder>,
    look: &Look,
    drawer: bool,
    top: Pixels,
    body: Pixels,
    content: impl IntoElement,
    layer: Option<&Rc<SurfaceSlots>>,
) -> impl IntoElement {
    let declared = declarations();
    let panel = div()
        .w(declared.length("notice-center-w"))
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(look.palette.card)
        .rounded(declared.length("notice-radius"))
        .when_some(notice_line(look, NoticeLine::Panel), |panel, line| {
            panel.border(look.palette.bw).border_color(line)
        })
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
        .child(TopShape::new(
            layer,
            "notices",
            declared.length("notice-radius"),
            Bound::new(binder.clone(), "core.notices.panel", panel).role("group"),
        ))
}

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
    /// The bar under the head, with the padding `notice-bar-pad`.
    Bar,
}

/// notice_bar draws a row of the items of a section of the center in look with the padding of that section and the gap `toast-gap`,
/// its items centered on the cross axis, and the line of the filter row under it or of the foot above it.
pub fn notice_bar(
    look: &Look,
    section: Section,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let pad = edges(match section {
        Section::Bar => "notice-bar-pad",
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
    .map(|bar| match section {
        Section::Bar => match notice_line(look, NoticeLine::Filters) {
            Some(line) => bar.border_b(look.palette.bw).border_color(line),
            None => bar,
        },
    })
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
            .font_weight(FontWeight(declarations().number("notice-title-weight")))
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
            .font_weight(FontWeight(declarations().number("notice-title-weight")))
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
            .font_weight(self.look.weight("weight-strong"))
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
        div().flex_none().size(diameter).rounded_full().bg(fill)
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
        let icon = crate::components::Icon::new(self.icon.clone(), size, color).drawn("icon");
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
            Some((binder, name)) => Bound::new(binder, name, div().flex_none().child(mark))
                .item(self.item.clone())
                .role("img")
                .into_any_element(),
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
        let icon = crate::components::Icon::new("bell", size, color);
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
        let diameter = self.look.length("notice-dot-size");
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
        let icon = crate::components::Icon::new(self.icon, size, color).drawn("icon");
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
                    .opacity(self.look.opacity("button-disabled-opacity"))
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
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

// generated:end noticeHeadButton

// generated:begin noticeHeadGear by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHeadGear is the settings gear of the head of the notice center, at the size of the title bar gear: the declared icon icon at the
/// named stroke icon in the color fg2. It is the element of its name with the role button, and text is its name and its tooltip.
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
        let icon = crate::components::Icon::new(self.icon, size, color).drawn("icon");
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
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end noticeHeadGear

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
            .font_weight(FontWeight(declarations().number("notice-title-weight")))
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

/// notice_entry draws the press target of an entry, a button named `core.notices.entry` with the role `button`, which runs press
/// when a person or the binder presses it: a row with the padding `notice-item-pad` and the gap `toast-gap`, on the bg color while
/// the entry is shown. While the entry is unread, dot is its unread dot, NoticeUnreadDot, which stands at `notice-dot-left` and
/// `notice-dot-top`.
pub fn notice_entry(
    binder: &Rc<Binder>,
    look: &Look,
    id: impl Into<SharedString>,
    shown: bool,
    dot: Option<NoticeUnreadDot>,
    press: Press,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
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
    .when_some(notice_line(look, NoticeLine::Entry), |entry, line| {
        entry.border_t(look.palette.bw).border_color(line)
    })
    .on_click(move |_, window, cx| click(window, cx))
    .when_some(dot, |entry, dot| {
        // The spec has no field of a place yet, so the entry places its unread dot by hand.
        entry.child(
            div()
                .absolute()
                .left(declared.length("notice-dot-left"))
                .top(declared.length("notice-dot-top"))
                .child(dot),
        )
    })
    .child(content);
    Bound::new(binder.clone(), "core.notices.entry", entry)
        .role("button")
        .disabled(false)
        .on_press(press)
}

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
            .h(height)
            .flex()
            .flex_row()
            .rounded(radius)
            .bg(self.look.palette.line2)
            .child(
                div()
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

/// notice_progress draws the bar of the progress of a save of the logs folder (`debug_progress`) in the look of `NoticeProgressBar`
/// of the components spec, `u-2` high with ends round at `u-1`: the track in `line2` with the done part of fraction, between 0 and 1,
/// in `rail`. `gpui_base::Progress` around it reports its value, so it has no role of its own; the debug family moves it to the spec.
pub fn notice_progress(look: &Look, fraction: f32) -> impl IntoElement {
    let declared = declarations();
    let (height, radius) = (declared.length("u-2"), declared.length("u-1"));
    div()
        .w_full()
        .h(height)
        .flex()
        .flex_row()
        .bg(look.palette.line2)
        .rounded(radius)
        .child(
            div()
                .w(relative(fraction.clamp(0., 1.)))
                .h_full()
                .bg(look.palette.rail)
                .rounded(radius),
        )
}

/// notice_card_line draws the status line of a card for its notice, named `core.card.notice` with the role `status`:
/// `notice-line-h` high with the gap and the side padding `notice-line-gap`, with the title of the notice (NoticeCardTitle) between
/// the lead of the line, the icon of its kind, and its tail, its text, its action and its close control.
/// A warning or an error line takes tone, the color of its kind, at the share `notice-tone-mix` over the card; the other lines have
/// no fill. The line is keyed by card, the card that it stands in, as mygo keys it and the page sets data-key.
pub fn notice_card_line(
    binder: &Rc<Binder>,
    look: &Look,
    card: impl Into<SharedString>,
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
        .child(NoticeCardTitle::new(title.clone(), look.unframed()))
        .children(tail);
    Bound::new(binder.clone(), "core.card.notice", line)
        .item(card)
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

/// NoticeFilterLook is the look of the filter segment of the center: the fill of the group and its inset, and for one choice its fill,
/// the color of its label and its weight, or none for the regular weight.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NoticeFilterLook {
    pub group_fill: Option<Rgba>,
    pub group_inset: Pixels,
    pub fill: Option<Rgba>,
    pub ink: Rgba,
    pub weight: Option<f32>,
}

/// notice_filter_look returns the look of the filter segment in look for a choice that is checked when on, the look of
/// `.notice-center__filters button` of the page: no group fill and no inset, no fill of a choice, the checked choice in fg at weight
/// 600 and the others in muted.
pub fn notice_filter_look(look: &Look, on: bool) -> NoticeFilterLook {
    let p = &look.palette;
    NoticeFilterLook {
        group_fill: None,
        group_inset: px(0.),
        fill: None,
        ink: if on { p.fg } else { p.muted },
        weight: on.then_some(600.),
    }
}

/// notice_filters draws the filter segment of the center, a radio group `notice-seg-h` high in the look of `notice_filter_look`: each
/// choice is a radio named `core.notices.filter` with the parameter `filter` and the side padding `notice-filter-pad` in the caption
/// size, which runs its press when a person or the binder presses it.
pub fn notice_filters(
    binder: &Rc<Binder>,
    look: &Look,
    choices: Vec<FilterChoice>,
    now: &str,
) -> impl IntoElement {
    let declared = declarations();
    let count = choices.len();
    let pad = edges("notice-filter-pad");
    let outer = notice_filter_look(look, false);
    let mut group = RadioGroup::new("notice-filters")
        .axis(Axis::Horizontal)
        .flex()
        .flex_none()
        .items_center()
        .h(declared.length("notice-seg-h"))
        .p(outer.group_inset)
        .when_some(outer.group_fill, |segment, fill| segment.bg(fill))
        .aria_label(SharedString::from("알림 필터"));
    for (index, choice) in choices.into_iter().enumerate() {
        let on = choice.filter.as_ref() == now;
        let drawn = notice_filter_look(look, on);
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
        .whitespace_nowrap()
        .cursor_pointer()
        .text_size(look.text("text-caption-at-base"))
        .text_color(drawn.ink)
        .when_some(drawn.weight, |segment, weight| {
            segment.font_weight(FontWeight(weight))
        })
        .when_some(drawn.fill, |segment, fill| segment.bg(fill))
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

/// effective_reduce_motion is the reduced motion of the application: the override of the application when one is set, else the
/// platform value, the rule of `effectiveReduceMotion` of mygo and `reduceMotionValue` of the page.
pub fn effective_reduce_motion(override_motion: Option<bool>, platform: bool) -> bool {
    override_motion.unwrap_or(platform)
}

/// notice_entry_parts draws the parts of an entry in its row: the mark of its kind in a column `notice-item-grid` wide, its body,
/// which takes the free width, and its side column (NoticeSide) with the time and the close control, which keeps its size.
pub fn notice_entry_parts(
    mark: impl IntoElement,
    body: impl IntoElement,
    side: impl IntoElement,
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
        .child(div().flex_none().child(side))
}
