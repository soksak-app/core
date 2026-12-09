//! The notice components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! panel of the notice center with its head buttons, filter segment, text buttons, rows, entries, unread dot, turning ring, source
//! chip, progress bar and empty state, and the status line of a card for its notice
//! ([notices](../../../docs/spec/notifications.md#notices)). Each component takes its measures from the chrome
//! tokens of `workbench.json` and its colors from the look.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Axis, BoxShadow, Edges, ElementId, FocusHandle,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce,
    Rgba, SharedString, StatefulInteractiveElement, Styled, Transformation, Window,
    base::{Button, Radio, RadioGroup},
    div, percentage, point,
    prelude::FluentBuilder,
    px, relative, rgba, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Icon, Look, StackFont, Tipped, mix, transparent},
    components_binder::Bound,
    components_controls::Choice,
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
        .child(Bound::new(binder.clone(), "core.notices.panel", panel).role("group"))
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
}

impl RenderOnce for NoticeHeading {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeGroupName {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeEntryTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeEntryText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeTime {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeSource {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeFootText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeEmptyText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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
}

impl RenderOnce for NoticeQuietLabel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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

// generated:end noticeQuietLabel

// generated:begin noticeFilters by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeFilters is the filter row of the notice center: the filters, a space, the label and the switch 조용히, over a rule: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeFilters {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeFilters {
    /// new returns the filter row of the notice center: the filters, a space, the label and the switch 조용히, over a rule.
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

impl ParentElement for NoticeFilters {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeFilters {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .gap(d.length("toast-gap"))
            .pr(self.look.step("u-6"))
            .pb(declarations().length("notice-pad-y"))
            .pl(declarations().length("notice-pad-x"))
            .border_b(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end noticeFilters

// generated:begin noticeFilterGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeFilterGroup draws the filters of the notice center, a text radio per filter with its count: the box of the role radiogroup under
/// the element name name and a radio under the element name choice per choice of options, the one of now checked; item tells the radios of
/// one group apart, and on_choose gives the press of a radio by its value. The arrows move the focus and choose (the RadioGroup of
/// gpui-base), and Home and End move it to the first and the last radio and choose. A now that is no value and an empty list are reported
/// once through Binder::fail, and the group is then disabled with no radio checked.
#[derive(IntoElement)]
pub struct NoticeFilterGroup {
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

impl NoticeFilterGroup {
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

impl RenderOnce for NoticeFilterGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("noticeFilterGroup: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("noticeFilterGroup: now {now} is no value of the options"))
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
                    .filter(|_| !off)
                    .map(|choose| choose(&option.value))
            })
            .collect();
        // Home and End move the focus to the first and the last radio and choose it, as the arrows of the group do.
        let (keys, chosen, pressed) = (handles.clone(), checks.clone(), presses.clone());
        let mut group = RadioGroup::new(id.clone())
            .axis(Axis::Horizontal)
            .flex()
            .flex_none()
            .gap(d.length("toast-gap"))
            .h(d.length("notice-seg-h"))
            .p(px(0.))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() || keys.is_empty() {
                    return;
                }
                let to = match event.keystroke.key.as_str() {
                    "home" => 0,
                    "end" => keys.len() - 1,
                    _ => return,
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
            let press = presses[index].clone();
            let ink = if on { p.fg } else { p.muted };
            let radio = Radio::new(ElementId::Name(format!("{id}/{index}/radio").into()))
                .checked(on)
                .disabled(off)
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
                .when(on, |radio| {
                    radio.font_weight(self.look.weight("weight-strong"))
                })
                .when_some(option.icon, |radio, icon| {
                    radio.child(Icon::new(icon, d.length("set-menu-icon"), ink))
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
                    .role("radio")
                    .text(option.text)
                    .map_press(press),
            );
        }
        Bound::new(self.binder, self.name, group).role("radiogroup")
    }
}

// generated:end noticeFilterGroup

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

// generated:begin noticeHead by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHead is the head of the notice center: its title, a space and its buttons: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeHead {
    /// new returns the head of the notice center: its title, a space and its buttons.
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
        let d = declarations();
        div()
            .flex()
            .items_center()
            .gap(d.length("toast-gap"))
            .pt(declarations().length("notice-pad-y"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-4"))
            .pl(declarations().length("notice-pad-x"))
            .children(self.children)
    }
}

// generated:end noticeHead

// generated:begin noticeSpacer by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeSpacer is the flexible space that moves the items after it to the end of a row of the notice center.
#[derive(IntoElement)]
pub struct NoticeSpacer;

impl RenderOnce for NoticeSpacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}

// generated:end noticeSpacer

// generated:begin noticeGroupLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeGroupLabel is the label row of a group of the notice center: its name and its clear button at the two ends: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeGroupLabel {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeGroupLabel {
    /// new returns the label row of a group of the notice center: its name and its clear button at the two ends.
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
            .pt(declarations().length("notice-pad-y"))
            .pr(declarations().length("notice-pad-x"))
            .pb(self.look.step("u-2"))
            .pl(declarations().length("notice-pad-x"))
            .children(self.children)
    }
}

// generated:end noticeGroupLabel

// generated:begin noticeMeta by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeMeta is the row under the text of an entry that holds its source chip: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeMeta {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeMeta {
    /// new returns the row under the text of an entry that holds its source chip.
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
        let d = declarations();
        div()
            .flex()
            .items_center()
            .gap(d.length("notice-meta-gap"))
            .pt(declarations().length("notice-meta-top"))
            .children(self.children)
    }
}

// generated:end noticeMeta

// generated:begin noticeEntryActions by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryActions is the row of the actions of an entry of the notice center: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeEntryActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeEntryActions {
    /// new returns the row of the actions of an entry of the notice center.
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
        let d = declarations();
        div()
            .flex()
            .gap(d.length("notice-act-gap"))
            .pt(declarations().length("notice-act-top"))
            .children(self.children)
    }
}

// generated:end noticeEntryActions

// generated:begin noticeSide by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeSide is the side column of an entry: its time above its close control at its end: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct NoticeSide {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeSide {
    /// new returns the side column of an entry: its time above its close control at its end.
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
        let d = declarations();
        div()
            .flex()
            .flex_col()
            .items_end()
            .flex_none()
            .gap(d.length("toast-gap"))
            .children(self.children)
    }
}

// generated:end noticeSide

// generated:begin noticeEmpty by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEmpty is the empty state of the list of the notice center: its mark above its text: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct NoticeEmpty {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeEmpty {
    /// new returns the empty state of the list of the notice center: its mark above its text.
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
        let d = declarations();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(d.length("toast-gap"))
            .pt(declarations().length("notice-empty-pad-y"))
            .pr(declarations().length("notice-empty-pad-x"))
            .pb(declarations().length("notice-empty-pad-y"))
            .pl(declarations().length("notice-empty-pad-x"))
            .children(self.children)
    }
}

// generated:end noticeEmpty

// generated:begin noticeEmptyMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEmptyMark is the mark of the empty state of the notice center, drawing the declared icon icon in muted.
#[derive(IntoElement)]
pub struct NoticeEmptyMark {
    icon: SharedString,
    look: FrameLook,
}

impl NoticeEmptyMark {
    pub fn new(icon: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            icon: icon.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for NoticeEmptyMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.look.palette.muted;
        let size = declarations().length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon.clone(), size, color).drawn("icon");
        div().flex_none().child(icon)
    }
}

// generated:end noticeEmptyMark

// generated:begin noticeFoot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeFoot is the foot of the notice center: its text and its clear-all button at the two ends, under a rule: a row of no element name.
/// Its children are its items.
#[derive(IntoElement)]
pub struct NoticeFoot {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeFoot {
    /// new returns the foot of the notice center: its text and its clear-all button at the two ends, under a rule.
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
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(d.length("toast-gap"))
            .pt(self.look.step("u-4"))
            .pr(declarations().length("notice-pad-x"))
            .pb(self.look.step("u-4"))
            .pl(declarations().length("notice-pad-x"))
            .border_t(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end noticeFoot

// generated:begin noticeClearButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeClearButton is the button that clears a group of the notice center, in the caption of its label, showing text in the color fg3. It
/// is the element of its name with the role button.
#[derive(IntoElement)]
pub struct NoticeClearButton {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeClearButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
                button.on_click(move |_, window, cx| press(window, cx))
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

// generated:end noticeClearButton

// generated:begin noticeClearAllButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeClearAllButton is the button of the foot of the notice center that clears every entry, showing text in the color rail. It is the
/// element of its name with the role button.
#[derive(IntoElement)]
pub struct NoticeClearAllButton {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
    press: Option<Press>,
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeClearAllButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
                button.on_click(move |_, window, cx| press(window, cx))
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

// generated:end noticeClearAllButton

// generated:begin noticeHeadButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeHeadButton is an icon button of the head of the notice center, read all or close: the declared icon icon at the named stroke icon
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeHeadButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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

// generated:begin noticeSettingsButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeSettingsButton is the gear of the head of the notice center, the settings icon at the size and stroke of the title bar gear, which
/// opens the settings of the notices: the declared icon icon at the named stroke act in the color fg2, which the hover draws in fg and the
/// background in inset. It is the element of its name with the role button, and text is its name and its tooltip.
#[derive(IntoElement)]
pub struct NoticeSettingsButton {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
}

impl NoticeSettingsButton {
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeSettingsButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/hover", self.name).into()),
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
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size, color).drawn("act");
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
                button.on_click(move |_, window, cx| press(window, cx))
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

// generated:end noticeSettingsButton

// generated:begin noticeRemove by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeRemove is the close control of an entry of the notice center, which runs core.notices.close: the declared icon icon at the named
/// stroke icon in the color muted, which the hover draws in fg. It is the element of its name with the role button, and text is its name
/// and its tooltip.
#[derive(IntoElement)]
pub struct NoticeRemove {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
}

impl NoticeRemove {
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeRemove {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
            self.look.palette.muted
        };
        let size = self.look.length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon, size, color).drawn("icon");
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("notice-glyph"))
            .h(self.look.length("notice-glyph"))
            .tipped(self.text.clone(), self.look.look())
            .on_hover(on_hover)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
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

// generated:end noticeRemove

// generated:begin noticeEntryMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryMark is the mark of the kind of an entry of the notice center, in the column before its body, drawing the declared icon icon
/// in the tone of kind, which turns while turning is set.
#[derive(IntoElement)]
pub struct NoticeEntryMark {
    icon: SharedString,
    kind: SharedString,
    turning: bool,
    look: FrameLook,
}

impl NoticeEntryMark {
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

impl RenderOnce for NoticeEntryMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = match self.kind.as_ref() {
            "success" => self.look.palette.ok,
            "warning" => self.look.palette.warn,
            "error" => self.look.palette.no,
            _ => self.look.palette.focus,
        };
        let size = declarations().length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon.clone(), size, color).drawn("icon");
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
                ElementId::Name(format!("noticeEntryMark/{}", self.icon).into()),
                Animation::new(turn).repeat(),
                |mark, delta| mark.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    }
}

// generated:end noticeEntryMark

// generated:begin noticeGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeGroup is a group of the notice center: its label row above its entries: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeGroup {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeGroup {
    /// new returns a group of the notice center: its label row above its entries.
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

impl ParentElement for NoticeGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().children(self.children)
    }
}

// generated:end noticeGroup

// generated:begin noticeEntryBody by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeEntryBody is the body of an entry of the notice center: its title, text, progress, meta row and actions, in the free width of the
/// entry: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeEntryBody {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeEntryBody {
    /// new returns the body of an entry of the notice center: its title, text, progress, meta row and actions, in the free width of the entry.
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
            .flex_1()
            .min_w_0()
            .children(self.children)
    }
}

// generated:end noticeEntryBody

// generated:begin noticeCardMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardMark is the mark of the kind of the status line of a card notice, the icon of the kind at its start, drawing the declared icon
/// icon in the tone of kind, which turns while turning is set.
#[derive(IntoElement)]
pub struct NoticeCardMark {
    icon: SharedString,
    kind: SharedString,
    turning: bool,
    look: FrameLook,
}

impl NoticeCardMark {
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

impl RenderOnce for NoticeCardMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = match self.kind.as_ref() {
            "success" => self.look.palette.ok,
            "warning" => self.look.palette.warn,
            "error" => self.look.palette.no,
            _ => self.look.palette.focus,
        };
        let size = declarations().length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon.clone(), size, color).drawn("icon");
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
                ElementId::Name(format!("noticeCardMark/{}", self.icon).into()),
                Animation::new(turn).repeat(),
                |mark, delta| mark.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    }
}

// generated:end noticeCardMark

// generated:begin noticeCardTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardTitle is the tab name and the title of the status line of a card notice, cut with an ellipsis, showing text in the color fg. A
/// named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeCardTitle {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeCardTitle {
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
}

impl RenderOnce for NoticeCardTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("text-caption-at-base"))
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

// generated:end noticeCardTitle

// generated:begin noticeCardText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardText is the text of the status line of a card notice, cut with an ellipsis, showing text in the color muted. A named item is
/// the element of its name, whose text the commands read; an item without a name is no element.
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
}

impl RenderOnce for NoticeCardText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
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

// generated:end noticeCardText

// generated:begin noticeCardSeparator by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardSeparator is the middot between two parts of the status line of a card notice, showing text in the color muted. A named item
/// is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct NoticeCardSeparator {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl NoticeCardSeparator {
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
}

impl RenderOnce for NoticeCardSeparator {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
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

// generated:end noticeCardSeparator

// generated:begin noticeCardAction by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardAction is the first action of the status line of a card notice, in brackets, showing text in the color focus. It is the
/// element of its name with the role button.
#[derive(IntoElement)]
pub struct NoticeCardAction {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeCardAction {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-caption-at-base"))
            .text_color(self.look.palette.focus)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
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

// generated:end noticeCardAction

// generated:begin noticeCardClose by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardClose is the close control of the status line of a card notice, which runs core.notices.close: the declared icon icon at the
/// named stroke icon in the color muted, which the hover draws in fg. It is the element of its name with the role button, and text is its
/// name and its tooltip.
#[derive(IntoElement)]
pub struct NoticeCardClose {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
}

impl NoticeCardClose {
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for NoticeCardClose {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
            self.look.palette.muted
        };
        let size = self.look.length("notice-glyph");
        let icon = crate::components::Icon::new(self.icon, size, color).drawn("icon");
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("notice-glyph"))
            .h(self.look.length("notice-glyph"))
            .tipped(self.text.clone(), self.look.look())
            .on_hover(on_hover)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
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

// generated:end noticeCardClose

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

// generated:begin noticeCardLine by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

/// NoticeCardLine is the status line of a card that shows its newest notice, `● <title> · <text> · [<action>] · ×`, keyed by its card, in
/// the free width of the status row of the card, cut at its end, in the light tone of a warning or an error: a row in the tone of kind, no
/// fill for another value, recorded as the element of its name keyed by card with the role alert while kind is error and status otherwise,
/// and label as its label. Its children are its items.
#[derive(IntoElement)]
pub struct NoticeCardLine {
    binder: Rc<Binder>,
    name: SharedString,
    card: SharedString,
    label: SharedString,
    kind: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl NoticeCardLine {
    /// new returns the status line of a card that shows its newest notice, `● <title> · <text> · [<action>] · ×`, keyed by its card, in the free width of the status row of the card, cut at its end, in the light tone of a warning or an error of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        card: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            card: card.into(),
            label: label.into(),
            kind: kind.into(),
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

impl ParentElement for NoticeCardLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for NoticeCardLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.card).into());
        let fill = match self.kind.as_ref() {
            "warning" => Some(crate::components::mix(
                p.warn,
                declarations().share("notice-tone-mix"),
                crate::components::transparent(),
            )),
            "error" => Some(crate::components::mix(
                p.no,
                declarations().share("notice-tone-mix"),
                crate::components::transparent(),
            )),
            _ => None,
        };
        let role = if self.kind.as_ref() == "error" {
            "alert"
        } else {
            "status"
        };
        let row = crate::components::accessible(div().id(id), role, self.label.clone())
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .relative()
            .overflow_hidden()
            .h(d.length("notice-line-h"))
            .px(d.length("notice-line-gap"))
            .gap(d.length("notice-line-gap"))
            .when_some(fill, |row, fill| row.bg(fill))
            .children(self.children);
        Bound::new(self.binder, self.name, row).role(role)
    }
}

// generated:end noticeCardLine

/// notice_ring names mark, the NoticeEntryMark of a progress entry, as the element `core.notices.ring` with the role `img`, which the
/// check of the turning ring samples. It runs no command.
pub fn notice_ring(binder: &Rc<Binder>, mark: impl IntoElement) -> impl IntoElement {
    Bound::new(
        binder.clone(),
        "core.notices.ring",
        div().flex_none().child(mark),
    )
    .role("img")
}

/// notice_entry_parts draws the parts of an entry in its row: the mark of its kind in a column `notice-item-grid` wide, its body,
/// which takes the free width, and its side column, NoticeSide of the spec with the time and the close control.
pub fn notice_entry_parts(
    mark: impl IntoElement,
    body: impl IntoElement,
    side: impl IntoElement,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_start()
        .child(
            div()
                .flex_none()
                .w(declarations().length("notice-item-grid"))
                .child(mark),
        )
        .child(div().flex_1().min_w_0().child(body))
        .child(side)
}
