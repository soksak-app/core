//! The controls of the component set of the gpuikit workbench ([controls](../../../docs/spec/settings.md#controls)): Button, Toggle,
//! Segmented, Badge, Caption, Chip and MenuItem. Each control takes its behavior from the primitive of `gpui-base` that the component
//! table names ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)), draws the look of the settings design with
//! the chrome tokens of `workbench.json` and the colors of the applied theme, and records each interactive element through the binder
//! with its element name, its role and the handler that a press runs.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Axis, BoxShadow, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Rgba, SharedString, StatefulInteractiveElement, Styled, Window,
    base::{Button as ButtonBase, Radio, RadioGroup, Switch},
    div, point,
    prelude::FluentBuilder,
    px,
};

use crate::{
    binder::{Binder, Press},
    components::{Icon, Look, declared, mix, transparent},
    components_binder::Bound,
};

/// Change is the handler of a control that changes a value: it runs with the new value.
type Change<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// element_id returns the identity of the element of the name name with the key key, under which GPUI keeps its focus state.
fn element_id(name: &SharedString, key: &SharedString) -> ElementId {
    ElementId::Name(format!("{name}/{key}").into())
}

/// Variant is the variant of a Button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Variant {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Danger,
}

/// ButtonLook is the colors and the measures of a Button in its variant and size (`.set-btn` of the page workbench).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonLook {
    pub height: f32,
    pub padding_x: f32,
    pub text: f32,
    pub edge: Rgba,
    pub fill: Rgba,
    pub ink: Rgba,
    /// hover is the fill under the pointer, and hover_ink the color of the label under the pointer.
    pub hover: Rgba,
    pub hover_ink: Rgba,
}

/// button_look returns the look of a Button of the variant variant, small when small is true.
pub fn button_look(look: &Look, variant: Variant, small: bool) -> ButtonLook {
    let d = declared();
    let p = &look.palette;
    let (height, padding_x, text) = if small {
        ("button-sm-h", "set-btn-sm-pad", "set-text-sm")
    } else {
        ("field-h", "set-btn-pad", "set-text")
    };
    let base = ButtonLook {
        height: d.number(height),
        padding_x: d.number(padding_x),
        text: d.number(text),
        edge: p.edge,
        fill: p.card,
        ink: p.fg,
        hover: p.bg4,
        hover_ink: p.fg,
    };
    match variant {
        Variant::Secondary => base,
        Variant::Primary => ButtonLook {
            edge: p.rail,
            fill: p.rail,
            ink: p.acc_fg,
            hover: p.rail,
            hover_ink: p.acc_fg,
            ..base
        },
        Variant::Ghost => ButtonLook {
            edge: transparent(),
            fill: transparent(),
            ink: p.fg2,
            ..base
        },
        Variant::Danger => ButtonLook {
            edge: mix(p.no, d.share("set-danger-edge-mix"), p.edge),
            ink: p.no,
            hover: mix(p.no, d.share("set-danger-hover-mix"), transparent()),
            hover_ink: p.no,
            ..base
        },
    }
}

/// Button is the Button of the component set: a label in the variant and the size of the button, an optional declared icon before
/// the label, and the square icon form that draws only the icon and keeps the label as its name. Its press runs its handler; a
/// disabled button takes no press and dims at the chrome opacity set-disabled-opacity.
#[derive(IntoElement)]
pub struct Button {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    label: SharedString,
    look: Look,
    variant: Variant,
    small: bool,
    icon: Option<SharedString>,
    icon_only: bool,
    disabled: bool,
    press: Option<Press>,
}

impl Button {
    /// new returns the button of the element name name with the label label.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            label: label.into(),
            look,
            variant: Variant::default(),
            small: false,
            icon: None,
            icon_only: false,
            disabled: false,
            press: None,
        }
    }

    /// key sets the key of the button among the buttons of its name.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    /// small makes the button the small size `sm`.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// icon draws the declared icon name before the label.
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// icon_only makes the button the square icon button, which draws its icon and no visible label.
    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// on_press sets the handler that a press of the button runs.
    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        if self.icon_only && self.icon.is_none() {
            panic!("the icon-only button {} names no icon", self.label);
        }
        let d = declared();
        let look = button_look(&self.look, self.variant, self.small);
        let press = self.press.filter(|_| !self.disabled);
        let icon_size = d.length("set-menu-icon");
        let hover = (look.hover, look.hover_ink);
        let base = ButtonBase::new(element_id(&self.name, &self.key))
            .accessibility_label(self.label.clone())
            .disabled(self.disabled)
            .flex_none()
            .gap(d.length("set-btn-gap"))
            .h(px(look.height))
            .border(self.look.palette.bw)
            .border_color(look.edge)
            .rounded(d.length("set-r"))
            .bg(look.fill)
            .text_color(look.ink)
            .text_size(px(look.text))
            .font_weight(FontWeight(d.number("set-btn-weight")))
            .whitespace_nowrap()
            .hover(move |style| style.bg(hover.0).text_color(hover.1))
            .when(self.disabled, |button| {
                button.opacity(d.number("set-disabled-opacity"))
            })
            .map(|button| {
                if self.icon_only {
                    button.w(px(look.height)).px_0()
                } else {
                    button.px(px(look.padding_x))
                }
            })
            .when_some(self.icon, |button, icon| {
                button.child(Icon::new(icon, icon_size, look.ink))
            })
            .when(!self.icon_only, |button| button.child(self.label.clone()))
            .when_some(press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
            });
        Bound::new(self.binder, self.name, base)
            .role("button")
            .map_press(press)
    }
}

/// MapPress gives the binder element the press handler of a control that has one.
trait MapPress {
    fn map_press(self, press: Option<Press>) -> Self;
}

impl MapPress for Bound {
    fn map_press(self, press: Option<Press>) -> Self {
        match press {
            Some(press) => self.on_press(press),
            None => self,
        }
    }
}

/// Toggle is the switch of the component set: the track in edge and the knob in fg at the start while off, the track in rail and
/// the knob in acc-fg at the end while on. Its press runs its handler with the other state.
#[derive(IntoElement)]
pub struct Toggle {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    label: SharedString,
    look: Look,
    checked: bool,
    disabled: bool,
    change: Option<Change<bool>>,
}

impl Toggle {
    /// new returns the switch of the element name name with the accessible name label in the state checked.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        checked: bool,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            label: label.into(),
            look,
            checked,
            disabled: false,
            change: None,
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// on_change sets the handler that a press runs with the other state.
    pub fn on_change(mut self, change: Change<bool>) -> Self {
        self.change = Some(change);
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declared();
        let p = self.look.palette;
        let (width, height, knob, inset) = (
            d.number("set-toggle-w"),
            d.number("set-toggle-h"),
            d.number("set-knob"),
            d.number("set-knob-inset"),
        );
        let checked = self.checked;
        let change = self.change.filter(|_| !self.disabled);
        let press: Option<Press> = change
            .clone()
            .map(|change| -> Press { Rc::new(move |window, cx| change(!checked, window, cx)) });
        let (track, ink, left) = if checked {
            (p.rail, p.acc_fg, width - knob - inset)
        } else {
            (p.edge, p.fg, inset)
        };
        let switch = Switch::new(element_id(&self.name, &self.key))
            .checked(checked)
            .disabled(self.disabled)
            .accessibility_label(self.label)
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded(d.length("set-r-pill"))
            .bg(track)
            .when(self.disabled, |switch| {
                switch.opacity(d.number("set-disabled-opacity"))
            })
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(inset))
                    .size(px(knob))
                    .rounded_full()
                    .bg(ink),
            )
            .when_some(change, |switch, change| {
                switch.on_change(move |next, _, window, cx| change(next, window, cx))
            });
        Bound::new(self.binder, self.name, switch)
            .role("switch")
            .map_press(press)
    }
}

/// Choice is one choice of a Segmented: its value, its text and an optional declared icon before the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: SharedString,
    pub text: SharedString,
    pub icon: Option<SharedString>,
}

/// Segmented is the segments of a choice in one box of the field height: the box is the element of the name of the box with the
/// role radiogroup, and each segment the element of the name of the segments with the role radio, whose press runs the handler with
/// its value. The arrow keys move between the segments and check them, as the radio group of `gpui-base` gives.
#[derive(IntoElement)]
pub struct Segmented {
    binder: Rc<Binder>,
    box_name: SharedString,
    name: SharedString,
    key: SharedString,
    label: SharedString,
    look: Look,
    choices: Vec<Choice>,
    now: SharedString,
    disabled: bool,
    choose: Option<Change<SharedString>>,
}

impl Segmented {
    /// new returns the segments choices of the element name name in the box of the element name box_name, with the value now
    /// checked. A Segmented has at least two choices, and now is one of them.
    pub fn new(
        binder: &Rc<Binder>,
        box_name: impl Into<SharedString>,
        name: impl Into<SharedString>,
        choices: Vec<Choice>,
        now: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            box_name: box_name.into(),
            name: name.into(),
            key: SharedString::default(),
            label: SharedString::default(),
            look,
            choices,
            now: now.into(),
            disabled: false,
            choose: None,
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// label sets the accessible name of the box.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// on_choose sets the handler that the press of a segment runs with its value.
    pub fn on_choose(mut self, choose: Change<SharedString>) -> Self {
        self.choose = Some(choose);
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        if self.choices.len() < 2 {
            panic!(
                "Segmented takes at least 2 values, and {} has {}",
                self.key,
                self.choices.len()
            );
        }
        if !self.choices.iter().any(|choice| choice.value == self.now) {
            panic!(
                "settings choice {} of {} is not declared",
                self.now, self.key
            );
        }
        let d = declared();
        let p = self.look.palette;
        let pad = d.length("set-seg-pad");
        let icon_size = d.length("set-menu-icon");
        let count = self.choices.len();
        let choose = self.choose.filter(|_| !self.disabled);
        let id = element_id(&self.box_name, &self.key);
        let mut group = RadioGroup::new(id.clone())
            .axis(Axis::Horizontal)
            .flex()
            .flex_none()
            .gap(pad)
            .h(d.length("field-h"))
            .p(pad)
            .border(p.bw)
            .border_color(p.edge)
            .rounded(d.length("set-r"))
            .bg(p.bg)
            .when(!self.label.is_empty(), |group| {
                group.aria_label(self.label.clone())
            });
        for (index, choice) in self.choices.into_iter().enumerate() {
            let on = choice.value == self.now;
            let press: Option<Press> = choose.clone().map(|choose| -> Press {
                let value = choice.value.clone();
                Rc::new(move |window, cx| choose(value.clone(), window, cx))
            });
            let ink = if on { p.fg } else { p.muted };
            let segment = Radio::new(ElementId::Name(format!("{id}/{index}").into()))
                .checked(on)
                .disabled(self.disabled)
                .set_position(index + 1, count)
                .accessibility_label(choice.text.clone())
                .flex()
                .items_center()
                .gap(d.length("set-seg-b-gap"))
                .px(d.length("set-seg-b-pad"))
                .rounded(d.length("set-r-in"))
                .text_size(d.length("set-text-sm"))
                .text_color(ink)
                .whitespace_nowrap()
                .when(self.disabled, |segment| {
                    segment.opacity(d.number("set-input-disabled-opacity"))
                })
                .when(!self.disabled, |segment| {
                    segment.hover(move |style| style.text_color(p.fg))
                })
                .when(on, |segment| {
                    segment
                        .bg(self.look.palette.chip_on())
                        .font_weight(FontWeight::SEMIBOLD)
                        .shadow(vec![BoxShadow {
                            color: mix(p.rail, d.share("set-seg-on-mix"), transparent()).into(),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: p.bw,
                            inset: true,
                        }])
                })
                .when_some(choice.icon, |segment, icon| {
                    segment.child(Icon::new(icon, icon_size, ink))
                })
                .child(choice.text)
                .when_some(press.clone(), |segment, press| {
                    segment.on_change(move |_, _, window, cx| press(window, cx))
                });
            group = group.child(
                Bound::new(self.binder.clone(), self.name.clone(), segment)
                    .role("radio")
                    .map_press(press),
            );
        }
        Bound::new(self.binder, self.box_name, group).role("radiogroup")
    }
}

/// Tone is the tone of a Badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tone {
    Ok,
    Warn,
    Acc,
    #[default]
    Neutral,
    Err,
}

impl Tone {
    /// color returns the theme color of the tone: ok from ok, acc from rail, warn from focus, neutral from muted and err from no.
    pub fn color(self, look: &Look) -> Rgba {
        let p = &look.palette;
        match self {
            Tone::Ok => p.ok,
            Tone::Warn => p.focus,
            Tone::Acc => p.rail,
            Tone::Neutral => p.muted,
            Tone::Err => p.no,
        }
    }
}

/// Badge is a text in the color of its tone on a pill of that color at the chrome share set-badge-mix, with an optional declared icon
/// before the text. A badge inside a Chip takes the smaller measures of the chip badge. A badge without a name is no element.
#[derive(IntoElement)]
pub struct Badge {
    binder: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: Look,
    tone: Tone,
    icon: Option<SharedString>,
    in_chip: bool,
}

impl Badge {
    /// new returns the badge text in the tone tone.
    pub fn new(text: impl Into<SharedString>, tone: Tone, look: Look) -> Self {
        Self {
            binder: None,
            text: text.into(),
            look,
            tone,
            icon: None,
            in_chip: false,
        }
    }

    /// named makes the badge the element of the name name.
    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.binder = Some((binder.clone(), name.into()));
        self
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// in_chip gives the badge the measures of a badge inside a Chip.
    pub fn in_chip(mut self) -> Self {
        self.in_chip = true;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declared();
        let color = self.tone.color(&self.look);
        let (height, pad, text) = if self.in_chip {
            (
                "set-chip-badge-h",
                "set-chip-badge-pad",
                "set-text-chip-badge",
            )
        } else {
            ("set-badge-h", "set-badge-pad", "set-text-xs")
        };
        let badge = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(d.length("space-1"))
            .h(d.length(height))
            .px(d.length(pad))
            .rounded(d.length("set-r-pill"))
            .bg(mix(color, d.share("set-badge-mix"), transparent()))
            .text_color(color)
            .text_size(d.length(text))
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .when_some(self.icon, |badge, icon| {
                badge.child(Icon::new(icon, d.length("set-menu-icon"), color))
            })
            .child(self.text);
        match self.binder {
            Some((binder, name)) => Bound::new(binder, name, badge).into_any_element(),
            None => badge.into_any_element(),
        }
    }
}

/// Caption is one line of muted help text at the frame caption size; the help form is the help text of a set card in fg3 at the chrome
/// size set-text-help.
#[derive(IntoElement)]
pub struct Caption {
    text: SharedString,
    look: Look,
    help: bool,
}

impl Caption {
    pub fn new(text: impl Into<SharedString>, look: Look) -> Self {
        Self {
            text: text.into(),
            look,
            help: false,
        }
    }

    /// help makes the caption the help caption.
    pub fn help(mut self) -> Self {
        self.help = true;
        self
    }
}

impl RenderOnce for Caption {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let (size, color) = if self.help {
            (declared().length("set-text-help"), p.fg3)
        } else {
            (self.look.text("text-caption-at-base"), p.muted)
        };
        div().text_size(size).text_color(color).child(self.text)
    }
}

/// ChipRemove is the remove control of a removable Chip: its element name, its label and the handler that its press runs.
pub struct ChipRemove {
    pub name: SharedString,
    pub label: SharedString,
    pub press: Press,
}

/// Chip is a text in a chip of the rule edge on bg4, with an optional remove control × and the missing form of a section whose
/// plugin is not loaded: dashed, faded at the chrome opacity set-miss-opacity and struck through, with its reason as its tip.
#[derive(IntoElement)]
pub struct Chip {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    text: SharedString,
    look: Look,
    missing: Option<SharedString>,
    remove: Option<ChipRemove>,
    badges: Vec<AnyElement>,
}

impl Chip {
    /// new returns the chip of the element name name with the text text.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            text: text.into(),
            look,
            missing: None,
            remove: None,
            badges: Vec::new(),
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// missing gives the chip the missing form with the reason reason.
    pub fn missing(mut self, reason: impl Into<SharedString>) -> Self {
        self.missing = Some(reason.into());
        self
    }

    /// remove gives the chip its remove control.
    pub fn remove(mut self, remove: ChipRemove) -> Self {
        self.remove = Some(remove);
        self
    }

    /// badge adds a badge after the text, which takes the measures of a chip badge.
    pub fn badge(mut self, badge: Badge) -> Self {
        self.badges.push(badge.in_chip().into_any_element());
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declared();
        let p = self.look.palette;
        let missing = self.missing.is_some();
        let end = if self.remove.is_some() {
            d.length("set-chip-rm-pad")
        } else {
            d.length("space-2")
        };
        let remove = self.remove.map(|remove| {
            let side = d.length("set-chip-x");
            let press = remove.press.clone();
            let x = ButtonBase::new(element_id(&remove.name, &self.key))
                .accessibility_label(remove.label)
                .size(side)
                .flex_none()
                .rounded(d.length("set-r-in"))
                .text_color(p.muted)
                .hover(move |style| style.bg(p.edge).text_color(p.fg))
                .child(Icon::new(
                    "settings-close",
                    d.length("set-menu-icon"),
                    p.muted,
                ))
                .on_click(move |_, window, cx| press(window, cx));
            Bound::new(self.binder.clone(), remove.name, x)
                .role("button")
                .on_press(remove.press)
        });
        let chip = div()
            .id(element_id(&self.name, &self.key))
            .flex()
            .items_center()
            .gap(d.length("set-chip-gap"))
            .h(d.length("set-chip-h"))
            .pl(d.length("space-2"))
            .pr(end)
            .border(p.bw)
            .border_color(p.rule)
            .rounded(d.length("set-r-chip"))
            .bg(p.bg4)
            .text_color(p.fg)
            .text_size(d.length("set-text-help"))
            .whitespace_nowrap()
            .when(missing, |chip| {
                chip.border_dashed()
                    .opacity(d.number("set-miss-opacity"))
                    .line_through()
                    .text_decoration_color(mix(p.fg, d.share("set-miss-line-mix"), transparent()))
            })
            .child(self.text)
            .children(self.badges)
            .children(remove);
        Bound::new(self.binder, self.name, chip)
    }
}

/// MenuItem is one item of the menu of the settings tab: its declared icon, its label and its end mark (a badge, a count or a dot);
/// the selected item has the fill chip-on. Its press runs its handler. The item reports the role menuitem, which the Button of
/// `gpui-base` takes as a parameter.
#[derive(IntoElement)]
pub struct MenuItem {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    label: SharedString,
    look: Look,
    icon: Option<SharedString>,
    on: bool,
    end: Option<AnyElement>,
    press: Option<Press>,
}

impl MenuItem {
    /// new returns the item of the element name name with the label label.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            label: label.into(),
            look,
            icon: None,
            on: false,
            end: None,
            press: None,
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// on marks the item as the selected item.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// end sets the mark at the end of the item.
    pub fn end(mut self, end: impl IntoElement) -> Self {
        self.end = Some(end.into_any_element());
        self
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for MenuItem {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declared();
        let p = self.look.palette;
        let ink = if self.on { p.fg } else { p.muted };
        let press = self.press.clone();
        let item = ButtonBase::new(element_id(&self.name, &self.key))
            .role(gpui_kit::Role::MenuItem)
            .accessibility_label(self.label.clone())
            .flex_none()
            .justify_start()
            .gap(d.length("space-2"))
            .w_full()
            .h(d.length("set-menu-item-h"))
            .pl(d.length("set-menu-item-pad-start"))
            .pr(d.length("space-2"))
            .rounded(d.length("set-r"))
            .text_color(ink)
            .text_size(d.length("set-text"))
            .map(|item| {
                if self.on {
                    item.bg(p.chip_on()).font_weight(FontWeight::SEMIBOLD)
                } else {
                    item.hover(move |style| {
                        style
                            .bg(mix(p.fg, d.share("inset-mix"), transparent()))
                            .text_color(p.fg)
                    })
                }
            })
            .when_some(self.icon, |item, icon| {
                item.child(Icon::new(icon, d.length("set-menu-icon"), ink))
            })
            .child(self.label)
            .when_some(self.end, |item, end| item.child(div().ml_auto().child(end)))
            .when_some(press, |item, press| {
                item.on_click(move |_, window, cx| press(window, cx))
            });
        Bound::new(self.binder, self.name, item)
            .role("menuitem")
            .map_press(self.press)
    }
}
