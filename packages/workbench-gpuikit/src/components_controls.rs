//! The controls of the component set of the gpuikit workbench ([controls](../../../docs/spec/settings.md#controls)): Button, the
//! workbench button, Toggle, Segmented, Badge, Caption, Chip, Text, Search, Number, Slider and the select (ControlsSelect). Each control takes its behavior from the primitive of `gpui-base` that the component
//! table names ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)), draws the look of the settings design with
//! the chrome tokens of `workbench.json` and the colors of the applied theme, and records each interactive element through the binder
//! with its element name, its role and the handler that a press runs.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{
    AnyElement, App, AppContext, Axis, BoxShadow, ElementId, Entity, FocusHandle, Focusable,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseDownEvent, ParentElement,
    Pixels, RenderOnce, Rgba, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window,
    base::{
        Align, Button as ButtonBase, ElementExt, Placement, Positioner, Radio, RadioGroup,
        Select as SelectBase, Switch, TestTextExt,
        actions::{SelectDown, SelectUp},
        input::{Escape as InputEscape, InputEvent, InputState},
        slider::SliderState,
    },
    deferred, div, point,
    prelude::FluentBuilder,
    px,
};

use crate::{
    binder::{Binder, Press, RangeChange, Value},
    components::{FontStack, FrameLook, Icon, Look, StackFont, Tipped, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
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

impl Variant {
    /// name is the variant as the controls button of the component set names it: primary, secondary, ghost or danger.
    pub fn name(&self) -> &'static str {
        match self {
            Variant::Primary => "primary",
            Variant::Secondary => "secondary",
            Variant::Ghost => "ghost",
            Variant::Danger => "danger",
        }
    }
}

/// Button is the Button of the component set, drawn by ControlsButton of the spec: a label in the variant and the size of the button,
/// an optional declared icon before the label, and the square icon form that draws only the icon and keeps the label as its name. Its press runs its handler; a
/// disabled button takes no press and dims at the chrome opacity set-disabled-opacity. A title shows as its Tooltip, also while the
/// button is disabled, as the page shows the `title` of a button.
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
    disabled: bool,
    title: Option<SharedString>,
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
            disabled: false,
            title: None,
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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// title shows the text title as the Tooltip of the button, or none for None.
    pub fn title(mut self, title: Option<impl Into<SharedString>>) -> Self {
        self.title = title.map(Into::into);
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
        // The button is ControlsButton of the spec (docs/spec/components/controls.json), its title its tip; an icon-only button is the
        // IconButton of the spec.
        // default: a button without a title shows no tip, as ControlsButton draws none for an empty tip.
        let tip = self.title.unwrap_or_default();
        let button = ControlsButton::new(
            &self.binder,
            self.name,
            self.label,
            self.key,
            tip,
            self.icon,
            false,
            self.disabled,
            false,
            self.variant.name(),
            if self.small { "sm" } else { "md" },
            self.look.unframed(),
        );
        match self.press {
            Some(press) => button.on_press(press),
            None => button,
        }
    }
}

/// MapPress gives the binder element the press handler of a control that has one, and states the control disabled while it has
/// none.
pub(crate) trait MapPress {
    fn map_press(self, press: Option<Press>) -> Self;
}

impl MapPress for Bound {
    fn map_press(self, press: Option<Press>) -> Self {
        let bound = self.disabled(press.is_none());
        match press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

/// Choice is one choice of a ControlsSegmented: its value, its text and an optional declared icon before the text, the count that
/// radios with a count show after the text, and whether the choice is disabled on its own (F1987-17.01).
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: SharedString,
    pub text: SharedString,
    pub icon: Option<SharedString>,
    pub count: Option<usize>,
    pub disabled: bool,
}

/// choosing returns the press of a choice of [ControlsSegmented] from change, the handler of the chosen value: the press of a radio
/// runs change with the value of the radio.
pub fn choosing(
    change: Rc<dyn Fn(SharedString, &mut Window, &mut App)>,
) -> impl Fn(&SharedString) -> Press + 'static {
    move |value: &SharedString| -> Press {
        let (change, value) = (change.clone(), value.clone());
        Rc::new(move |window, cx| change(value.clone(), window, cx))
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
    /// NAMED holds the tones of a Badge by their names, one table for every badge that the window draws: those of the Badge of the view
    /// component kit ([view component kit](../../../docs/spec/plugins.md#view-component-kit)) and of the form component set
    /// ([controls](../../../docs/spec/settings.md#controls)).
    pub const NAMED: [(&'static str, Tone); 5] = [
        ("ok", Tone::Ok),
        ("warn", Tone::Warn),
        ("err", Tone::Err),
        ("acc", Tone::Acc),
        ("neutral", Tone::Neutral),
    ];

    /// named returns the tone of the name, or None for a name that no tone of a Badge has.
    pub fn named(name: &str) -> Option<Tone> {
        Self::NAMED
            .iter()
            .find(|(named, _)| *named == name)
            .map(|(_, tone)| *tone)
    }

    /// color returns the theme color of the tone, the .t-ok, .t-acc, .t-warn, .t-err and .t-neutral of the design: ok from ok, acc
    /// from rail, warn from warn, neutral from fg2 and err from no.
    pub fn color(self, look: &Look) -> Rgba {
        let p = &look.palette;
        match self {
            Tone::Ok => p.ok,
            Tone::Warn => p.warn,
            Tone::Acc => p.rail,
            Tone::Neutral => p.fg2,
            Tone::Err => p.no,
        }
    }
}

/// Badge builds the generated ControlsBadge: a text in the color of its tone on a pill of that color at the chrome share set-badge-mix,
/// with an optional declared icon before the text. A badge inside a Chip takes the smaller measures of the chip badge. A badge without
/// a name is no element.
#[derive(IntoElement)]
pub struct Badge {
    binder: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: Look,
    tone: Tone,
    icon: Option<SharedString>,
    in_chip: bool,
    tip: Option<SharedString>,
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
            tip: None,
        }
    }

    /// tip shows text in a tooltip while the pointer is over the badge, as the title of the badge.
    pub fn tip(mut self, text: impl Into<SharedString>) -> Self {
        self.tip = Some(text.into());
        self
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
        // The badge is ControlsBadge of the spec (docs/spec/components/controls.json); a badge without a name is no element, and a
        // badge without a tip shows no tooltip.
        let tone = Tone::NAMED
            .iter()
            .find(|(_, tone)| *tone == self.tone)
            .map(|(name, _)| *name)
            // default: a tone outside the named tones draws as the neutral badge.
            .unwrap_or("neutral");
        let badge = ControlsBadge::new(
            "",
            self.text,
            tone,
            // default: a badge without a tip shows no tooltip.
            self.tip.unwrap_or_default(),
            self.icon,
            self.in_chip,
            self.look.unframed(),
        );
        match self.binder {
            Some((binder, name)) => badge.named(&binder, name).into_any_element(),
            None => badge.into_any_element(),
        }
    }
}

/// Caption is one line of muted help text at the frame caption size; the help form is the help text of a set card at the chrome size
/// set-text-help. ControlsCaption of the spec draws it (F1987-9.24). A bound caption is the element of its name, whose text is the caption.
#[derive(IntoElement)]
pub struct Caption {
    text: SharedString,
    look: Look,
    help: bool,
    strong: bool,
    bound: Option<(Rc<Binder>, SharedString)>,
}

impl Caption {
    pub fn new(text: impl Into<SharedString>, look: Look) -> Self {
        Self {
            text: text.into(),
            look,
            help: false,
            strong: false,
            bound: None,
        }
    }

    /// help makes the caption the help caption.
    pub fn help(mut self) -> Self {
        self.help = true;
        self
    }

    /// strong makes the caption use the strong weight.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// bound makes the caption the element of the name name in the element tree of binder.
    pub fn bound(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.bound = Some((binder.clone(), name.into()));
        self
    }
}

impl RenderOnce for Caption {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let line = ControlsCaption::new(self.text.clone(), self.help, self.strong, false, self.look.unframed());
        match self.bound {
            Some((binder, name)) => Bound::new(binder, name, div().child(line))
                .text(self.text)
                .into_any_element(),
            None => line.into_any_element(),
        }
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
        // The chip is ControlsChip of the spec, its text ControlsChipText and its × ControlsChipRemove
        // (docs/spec/components/controls.json); a missing chip names its reason in its tooltip.
        let look = self.look.unframed();
        let missing = self.missing.is_some();
        let remove = self.remove.map(|remove| {
            ControlsChipRemove::new(
                &self.binder,
                remove.name,
                self.key.clone(),
                remove.label,
                "settings-close",
                look,
            )
            .on_press(remove.press)
        });
        ControlsChip::new(
            &self.binder,
            self.name,
            self.key,
            self.text.clone(),
            // default: a chip that misses nothing shows no tip, the empty text.
            self.missing.unwrap_or_default(),
            missing,
            remove.is_some(),
            look,
        )
        .part(ControlsChipText::new(self.text, look))
        .children(self.badges)
        .children(remove)
    }
}

/// Slot holds the handler of the last frame that drew a component, which a subscription of the component runs.
pub(crate) type Slot<T> = Rc<RefCell<Option<Change<T>>>>;

/// FieldEvents is the subscription of a field component to the events of its input, kept in the element state of the field, with
/// the handlers of the last frame that drew it. sent holds the text that the field last sent or showed as its value, and limit the
/// most characters that the field holds, or none.
pub(crate) struct FieldEvents {
    pub(crate) submit: Slot<SharedString>,
    pub(crate) change: Slot<SharedString>,
    pub(crate) sent: Rc<RefCell<SharedString>>,
    pub(crate) limit: Rc<Cell<Option<usize>>>,
    _subscription: Subscription,
}

/// field_events returns the subscription of the field id to the events of state: a change of the text runs the change handler with
/// the text, and Enter and the loss of the focus run the submit handler with the text when it differs from the text that the field
/// last sent or showed. The input also reports a change for a key that leaves the text as it was, such as Enter, so the field
/// compares the text and counts no event. A field with a limit holds that many characters, Unicode scalar values: at each event
/// outside a composition a longer text keeps its first characters before a handler reads it. An input method composes without a
/// change event and ends its composition with one, so a composed text is cut when the composition ends and never while it is
/// composed ([controls](../../../docs/spec/settings.md#controls)).
pub(crate) fn field_events(
    id: ElementId,
    state: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<FieldEvents> {
    let state = state.clone();
    window.use_keyed_state(id, cx, move |window, cx| {
        let submit: Slot<SharedString> = Rc::default();
        let change: Slot<SharedString> = Rc::default();
        let sent = Rc::new(RefCell::new(state.read(cx).value()));
        let limit: Rc<Cell<Option<usize>>> = Rc::default();
        let subscription = cx.subscribe_in(&state, window, {
            let (submit, change, sent, limit) =
                (submit.clone(), change.clone(), sent.clone(), limit.clone());
            move |_, state, event: &InputEvent, window, cx| {
                let mut text = state.read(cx).value();
                if let Some(most) = limit.get()
                    && !state.read(cx).is_composing()
                    && text.chars().count() > most
                {
                    text = text.chars().take(most).collect::<String>().into();
                    state.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
                }
                let handler = match event {
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        if *sent.borrow() == text {
                            None
                        } else {
                            sent.replace(text.clone());
                            submit.borrow().clone()
                        }
                    }
                    InputEvent::Change => change.borrow().clone(),
                    InputEvent::Focus => None,
                };
                if let Some(handler) = handler {
                    handler(text, window, cx);
                }
            }
        });
        FieldEvents {
            submit,
            change,
            sent,
            limit,
            _subscription: subscription,
        }
    })
}

/// show_value sets the text of the input state to value unless the field is focused with a typed text that it has not sent; a
/// focused field keeps the text that is typed in it.
fn show_value(
    state: &Entity<InputState>,
    events: &Entity<FieldEvents>,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let text = state.read(cx).value();
    let sent = events.read(cx).sent.clone();
    let typing = state.focus_handle(cx).is_focused(window) && *sent.borrow() != text;
    if typing {
        return;
    }
    if text.as_ref() != value {
        state.update(cx, |state, cx| {
            state.set_value(value.to_string(), window, cx)
        });
    }
    sent.replace(value.to_string().into());
}

/// set_text returns the value handler of a field: it sets the text of state to the value and runs then with it, as typing the value
/// and Enter do.
pub(crate) fn set_text(
    state: &Entity<InputState>,
    sent: &Rc<RefCell<SharedString>>,
    then: Option<Change<SharedString>>,
) -> Value {
    let (state, sent) = (state.clone(), sent.clone());
    Rc::new(move |value: &str, window: &mut Window, cx: &mut App| {
        state.update(cx, |state, cx| {
            state.set_value(value.to_string(), window, cx)
        });
        sent.replace(value.to_string().into());
        if let Some(then) = then.as_ref() {
            then(value.to_string().into(), window, cx);
        }
    })
}

/// Text is the one-line field of the component set: it runs its submit handler with its text on Enter and when it loses the focus.
/// A field whose value is refused draws its edge in the no color; the mono form draws its text at the chrome size set-text-sm. The
/// page owns the input state, so the typed text stays while the field is drawn. A field with a value shows the value when it is first
/// drawn and each time the value changes. A field with a validate function shows the message that it gives for the typed text under
/// the field, as the element core.settings-tab.text-error, while the text is typed, and submits no text that it gives a message for
/// ([controls](../../../docs/spec/settings.md#controls)).
#[derive(IntoElement)]
pub struct Text {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    state: Entity<InputState>,
    look: Look,
    mono: bool,
    masked: bool,
    invalid: bool,
    disabled: bool,
    value: Option<SharedString>,
    placeholder: Option<SharedString>,
    max_length: Option<usize>,
    validate: Option<Validate>,
    submit: Option<Change<SharedString>>,
    change: Option<Change<SharedString>>,
    label: Option<SharedString>,
}

/// Validate is the function of a Text that gives the message of a typed text that the field does not submit, or none.
type Validate = Rc<dyn Fn(&str) -> Option<SharedString>>;

impl Text {
    /// new returns the field of the element name name over the input state state.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &Entity<InputState>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            state: state.clone(),
            look,
            mono: false,
            masked: false,
            invalid: false,
            disabled: false,
            value: None,
            placeholder: None,
            max_length: None,
            validate: None,
            submit: None,
            change: None,
            label: None,
        }
    }

    /// label sets the accessible name of the field, the label of its text (controlsTextBox).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// max_length sets the most characters, Unicode scalar values, that the field holds; a composed text is cut when its composition
    /// ends ([controls](../../../docs/spec/settings.md#controls)).
    pub fn max_length(mut self, most: usize) -> Self {
        self.max_length = Some(most);
        self
    }

    /// validate sets the function that gives the message of a typed text that the field does not submit.
    pub fn validate(mut self, validate: impl Fn(&str) -> Option<SharedString> + 'static) -> Self {
        self.validate = Some(Rc::new(validate));
        self
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// value sets the stored value that the field shows when it is first drawn and when the value changes.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// placeholder sets the text that the empty field shows.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// masked draws each typed character as a mask, as the field of a secret does.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// invalid marks the typed value as refused.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// on_submit sets the handler that Enter and the loss of the focus run with the text.
    pub fn on_submit(mut self, submit: Change<SharedString>) -> Self {
        self.submit = Some(submit);
        self
    }

    /// on_change sets the handler that each change of the typed text runs with the text, for a field whose text the page keeps as
    /// it is typed.
    pub fn on_change(mut self, change: Change<SharedString>) -> Self {
        self.change = Some(change);
        self
    }
}

impl RenderOnce for Text {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // A text that validate gives a message for is not submitted, and its message shows under the field while it is typed.
        let submit = self.submit.filter(|_| !self.disabled).map(|submit| {
            let validate = self.validate.clone();
            Rc::new(
                move |text: SharedString, window: &mut Window, cx: &mut App| {
                    if validate
                        .as_ref()
                        .is_none_or(|validate| validate(&text).is_none())
                    {
                        submit(text, window, cx);
                    }
                },
            ) as Change<SharedString>
        });
        let events = field_events(element_id(&self.name, &self.key), &self.state, window, cx);
        *events.read(cx).submit.borrow_mut() = submit.clone();
        events.read(cx).limit.set(self.max_length);
        // A field with a validate function draws its message again at each change of its text.
        let changed = self.change.clone().filter(|_| !self.disabled);
        *events.read(cx).change.borrow_mut() = match (self.validate.is_some(), changed) {
            (_, Some(change)) => Some(change),
            (true, None) => Some(Rc::new(|_, window, _| window.refresh())),
            (false, None) => None,
        };
        let disabled = self.disabled;
        // The placeholder of a field is set once, when its state is made, because a set notifies the field and draws it again; the
        // field of the spec masks a secret the same way.
        if let Some(placeholder) = self.placeholder.clone() {
            let state = self.state.clone();
            window.use_keyed_state(
                element_id(&self.name, &format!("{}/placeholder", self.key).into()),
                cx,
                move |window, cx| {
                    state.update(cx, |state, cx| {
                        state.set_placeholder(placeholder, window, cx)
                    })
                },
            );
        }
        if let Some(value) = self.value.clone() {
            let shown = window.use_keyed_state(
                element_id(&self.name, &format!("{}/shown", self.key).into()),
                cx,
                |_, _| None::<SharedString>,
            );
            if shown.read(cx).as_ref() != Some(&value) {
                self.state
                    .update(cx, |state, cx| state.set_value(value.clone(), window, cx));
                events.read(cx).sent.replace(value.clone());
                shown.update(cx, |shown, _| *shown = Some(value));
            }
        }
        let message = self
            .validate
            .as_ref()
            .and_then(|validate| validate(&self.state.read(cx).value()));
        // The field of the spec (controlsTextInput) draws the set-input look, the mono font, the mask and the error edge; the Text keeps
        // the events, the value and the error line of the box (F1987-7.77).
        let sent = events.read(cx).sent.clone();
        let field = ControlsTextInput::new(
            &self.binder,
            self.name,
            &self.state,
            self.masked,
            self.mono,
            self.invalid || message.is_some(),
            disabled,
            self.look.unframed(),
        )
        .key(self.key.clone());
        let field = match self.label.clone() {
            Some(label) => field.label(label),
            None => field,
        }
        .on_value(set_text(&self.state, &sent, submit));
        // The box of the field and its error line is the generated controlsTextBox of no element name, as the page draws it.
        ControlsTextBox::new(&self.binder, "", "", self.look.unframed())
            .part(field)
            .children(message.map(|message| {
                crate::components_settings::field_error(
                    &self.binder,
                    &self.look,
                    self.key.clone(),
                    message,
                )
            }))
    }
}

/// FieldState is the state of a text field, which the page of the field keeps across frames: the text, the selection and the focus
/// that a Text, a Search or a Number edits.
pub struct FieldState(Entity<InputState>);

impl FieldState {
    /// new returns the state of an empty field of window.
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self(cx.new(|cx| InputState::new(window, cx)))
    }

    /// with_placeholder returns the state of an empty field of window that shows placeholder while it is empty.
    pub fn with_placeholder(
        window: &mut Window,
        cx: &mut App,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        let placeholder = placeholder.into();
        Self(cx.new(|cx| InputState::new(window, cx).placeholder(placeholder)))
    }

    /// state returns the input state that a field control edits.
    pub fn state(&self) -> &Entity<InputState> {
        &self.0
    }

    /// show makes the field show text unless it has the focus, which keeps what the person types.
    pub fn show(&self, text: &str, window: &mut Window, cx: &mut App) {
        if self.0.focus_handle(cx).is_focused(window) || self.0.read(cx).value() == text {
            return;
        }
        self.0.update(cx, |state, cx| {
            state.set_value(text.to_string(), window, cx)
        });
    }

    /// focus moves the focus of window to the field, which then takes the keys of the window.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |state, cx| state.focus(window, cx));
    }
}

/// Search is the search field of the component set: the search icon at its start, the hint of its shortcut at its end and no clear
/// control. Each change of its text runs its query handler with the text, and Escape empties a field with a text, which runs the
/// handler with the empty text; a field with no text passes Escape on to the window, whose Escape rows then hold.
#[derive(IntoElement)]
pub struct Search {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    state: Entity<InputState>,
    look: Look,
    placeholder: SharedString,
    hint: Option<SharedString>,
    query: Option<Change<SharedString>>,
}

impl Search {
    /// new returns the search field of the element name name over the input state state.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &Entity<InputState>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            state: state.clone(),
            look,
            placeholder: SharedString::default(),
            hint: None,
            query: None,
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// placeholder sets the placeholder of the field, which also labels its box.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// hint sets the key text of the shortcut that focuses the field; an empty text shows no hint.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        let hint: SharedString = hint.into();
        self.hint = (!hint.is_empty()).then_some(hint);
        self
    }

    /// on_query sets the handler that each change of the text runs with the text.
    pub fn on_query(mut self, query: Change<SharedString>) -> Self {
        self.query = Some(query);
        self
    }
}

impl RenderOnce for Search {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let events = field_events(element_id(&self.name, &self.key), &self.state, window, cx);
        *events.read(cx).change.borrow_mut() = self.query.clone();
        // The placeholder is set once, when the state is made, because a set notifies the field and draws it again.
        if !self.placeholder.is_empty() {
            let (state, placeholder) = (self.state.clone(), self.placeholder.clone());
            window.use_keyed_state(
                element_id(&self.name, &format!("{}/placeholder", self.key).into()),
                cx,
                move |window, cx| {
                    state.update(cx, |state, cx| {
                        state.set_placeholder(placeholder, window, cx)
                    })
                },
            );
        }
        // The parts are the components controlsSearchBox, controlsSearchIcon, controlsSearchField, controlsSearchKey and
        // controlsSearchKeyText of docs/spec/components/controls.json; Search only composes them and runs the query (F1987-7.87).
        let look = self.look.unframed();
        // The box is keyed by the element name of its field, or by the key of a field of a key, the search field of a plugin page.
        let item = if self.key.is_empty() {
            self.name.clone()
        } else {
            self.key.clone()
        };
        let field = ControlsSearchField::new(&self.binder, self.name.clone(), &self.state, look)
            .key(self.key.clone())
            .on_value(set_text(
                &self.state,
                &events.read(cx).sent.clone(),
                self.query,
            ));
        let state = self.state.clone();
        // The input keeps Escape only to clean its text; the capture phase, which runs before the input, decides from the text at the
        // key whether the input cleans it or passes the key on.
        let room = div()
            .flex_1()
            .min_w_0()
            .capture_action(move |_: &InputEscape, _, cx| {
                state.update(cx, |state, _| {
                    let clean = !state.value().is_empty();
                    state.set_clean_on_escape(clean);
                });
            })
            .child(field);
        ControlsSearchBox::new(
            &self.binder,
            "core.settings-tab.search-box",
            item,
            self.placeholder,
            look,
        )
        .part(ControlsSearchIcon::new(look))
        .part(room)
        .children(
            self.hint.map(|hint| {
                ControlsSearchKey::new(look).part(ControlsSearchKeyText::new(hint, look))
            }),
        )
    }
}

/// Number is the stepper of the component set: `− value unit +` in one box of the field height. A step runs the change handler with
/// the value one step away, and a step at its bound is disabled; Enter and the loss of the focus run it with the typed text, which
/// the store refuses when it is outside the range. The box is the element of its name with the role group, labelled by the label of
/// its setting, each step the element of the step name with the role button, and the value field the element of the value name with
/// the role spinbutton, which takes an entry and whose keys Up and Down run the steps. Its parts are generated from
/// docs/spec/components/controls.json.
#[derive(IntoElement)]
pub struct Number {
    binder: Rc<Binder>,
    name: SharedString,
    step_name: SharedString,
    value_name: SharedString,
    key: SharedString,
    label: SharedString,
    state: Entity<InputState>,
    look: Look,
    value: i64,
    min: i64,
    max: i64,
    step: i64,
    unit: Option<SharedString>,
    disabled: bool,
    change: Option<Change<SharedString>>,
}

impl Number {
    /// new returns the stepper of the element name name, whose steps have the element name step_name and whose value field the
    /// element name value_name, showing value from min to max in the input state state.
    pub fn new(
        binder: &Rc<Binder>,
        (name, step_name, value_name): (&'static str, &'static str, &'static str),
        state: &Entity<InputState>,
        (value, min, max): (i64, i64, i64),
        look: Look,
    ) -> Self {
        let name: SharedString = name.into();
        // A stored value outside the range, or a range that holds no value, draws clamped into a range of at least one step.
        let max = if min >= max {
            crate::components::fell_back(
                format!("the stepper {name} has the range {min} to {max}"),
                min + 1,
            )
        } else {
            max
        };
        let value = if value < min || value > max {
            crate::components::fell_back(
                format!(
                    "the stepper {name} has the value {value} outside the range {min} to {max}"
                ),
                value.clamp(min, max),
            )
        } else {
            value
        };
        Self {
            binder: binder.clone(),
            name,
            step_name: step_name.into(),
            value_name: value_name.into(),
            key: SharedString::default(),
            label: SharedString::default(),
            state: state.clone(),
            look,
            value,
            min,
            max,
            step: 1,
            unit: None,
            disabled: false,
            change: None,
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// label sets the label of the setting, the accessible name of the box.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// step sets the distance of one step; a step that is not positive is refused.
    pub fn step(mut self, step: i64) -> Self {
        if step <= 0 {
            let text = format!(
                "the stepper {} has the step {step}, not a positive step",
                self.name
            );
            return crate::components::fell_back(text, self);
        }
        self.step = step;
        self
    }

    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// on_change sets the handler that a step and an entry run with the value.
    pub fn on_change(mut self, change: Change<SharedString>) -> Self {
        self.change = Some(change);
        self
    }
}

impl RenderOnce for Number {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let change = self.change.filter(|_| !self.disabled);
        let events = field_events(element_id(&self.name, &self.key), &self.state, window, cx);
        *events.read(cx).submit.borrow_mut() = change.clone();
        let (disabled, value) = (self.disabled, self.value);
        show_value(&self.state, &events, &value.to_string(), window, cx);
        // A step sets the text of the box before it runs the change, so the focus that the press leaves in the box sends no older text.
        let enter = set_text(&self.state, &events.read(cx).sent.clone(), change.clone());
        // The parts are the components controlsNumber, controlsStepButton, controlsStepRule, controlsStepValue, controlsStepUnit and
        // controlsStepUnitText of docs/spec/components/controls.json; Number only composes them and runs the change.
        let look = self.look.unframed();
        // A step runs the change with the value one step away, and none at its bound; the press of a step and the keys Up and Down of
        // the value run the same step.
        let press = |next: i64, at_bound: bool| -> Option<Press> {
            let enter = enter.clone();
            (change.is_some() && !at_bound).then(|| -> Press {
                Rc::new(move |window, cx| enter(&next.to_string(), window, cx))
            })
        };
        let lower = press((value - self.step).max(self.min), value <= self.min);
        let higher = press((value + self.step).min(self.max), value >= self.max);
        let step = |mark: &'static str, direction: &str, press: Option<Press>, at_bound: bool| {
            let button = ControlsStepButton::new(
                &self.binder,
                self.step_name.clone(),
                mark,
                format!("{}:{direction}", self.key),
                disabled || at_bound,
                look,
            );
            match press {
                Some(press) => button.on_press(press),
                None => button,
            }
        };
        let down = step("−", "down", lower.clone(), value <= self.min);
        let up = step("+", "up", higher.clone(), value >= self.max);
        let on_step = crate::components::Step::new(move |action, window, cx| {
            let press = match action {
                gpui_kit::base::StepAction::Decrement => &lower,
                gpui_kit::base::StepAction::Increment => &higher,
            };
            if let Some(press) = press {
                press(window, cx);
            }
        });
        let field =
            ControlsStepValue::new(&self.binder, self.value_name, &self.state, disabled, look)
                .key(self.key.clone())
                .on_value(enter)
                .on_step(on_step);
        ControlsNumber::new(
            &self.binder,
            self.name,
            self.key,
            self.label,
            disabled,
            look,
        )
        .part(down)
        .part(ControlsStepRule::new(look).part(field))
        .children(
            self.unit.map(|unit| {
                ControlsStepUnit::new(look).part(ControlsStepUnitText::new(unit, look))
            }),
        )
        .part(up)
    }
}

/// Slider is the slider of the component set: the range and, after it, an editable box of the value with the unit inside it. A
/// drag shows its value in the box and runs the change handler once, at the release, with a value that differs from the shown one;
/// Enter and the loss of the focus run it with the text typed in the box, and the keys Up and Down run the value one step away. The
/// range is the element of its name with the role slider, the box the group controlsSliderValueBox of the box name, and the value in it
/// the spin button controlsSliderValue of the value name. The component keeps the state of the range per key and range.
#[derive(IntoElement)]
pub struct Slider {
    binder: Rc<Binder>,
    name: SharedString,
    box_name: SharedString,
    value_name: SharedString,
    key: SharedString,
    label: SharedString,
    input: Entity<InputState>,
    look: Look,
    value: i64,
    min: i64,
    max: i64,
    step: i64,
    unit: SharedString,
    disabled: bool,
    change: Option<Change<SharedString>>,
}

impl Slider {
    /// new returns the slider of the element name name, whose value box has the element name box_name and whose value has the
    /// element name value_name and the input state input, showing value from min to max in steps of step with the unit unit.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        (box_name, value_name): (&'static str, &'static str),
        input: &Entity<InputState>,
        (value, min, max, step): (i64, i64, i64, i64),
        unit: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        let name: SharedString = name.into();
        let unit: SharedString = unit.into();
        // A stored value outside the range, a range that holds no value or a step that is not positive draws clamped to a range of at
        // least one step and the step 1.
        if min >= max || value < min || value > max || step <= 0 || unit.is_empty() {
            crate::components::fell_back(
                format!(
                    "the slider {name} has the value {value} in the range {min} to {max} with the step {step} and the unit {unit:?}"
                ),
                (),
            );
        }
        let max = max.max(min + 1);
        let value = value.clamp(min, max);
        let step = step.max(1);
        Self {
            binder: binder.clone(),
            name,
            box_name: box_name.into(),
            value_name: value_name.into(),
            key: SharedString::default(),
            label: SharedString::default(),
            input: input.clone(),
            look,
            value,
            min,
            max,
            step,
            unit,
            disabled: false,
            change: None,
        }
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = key.into();
        self
    }

    /// label sets the label of the setting, which labels the value box.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// on_change sets the handler that the release of a drag and an entry in the box run with the value.
    pub fn on_change(mut self, change: Change<SharedString>) -> Self {
        self.change = Some(change);
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (value, disabled) = (self.value, self.disabled);
        let change = self.change.filter(|_| !disabled);
        let range_key: SharedString =
            format!("{}/{}/{}/{}", self.key, self.min, self.max, self.step).into();
        let (min, max, step) = (self.min as f32, self.max as f32, self.step as f32);
        let range = window.use_keyed_state(element_id(&self.name, &range_key), cx, |_, _| {
            SliderState::new()
                .min(min)
                .max(max)
                .step(step)
                .default_value(value as f32)
        });
        // The value of a drag that has not ended, which the box shows; the range keeps it per key and range.
        let dragged = window
            .use_keyed_state(
                element_id(&self.name, &format!("{range_key}/dragged").into()),
                cx,
                |_, _| Rc::new(Cell::new(None::<i64>)),
            )
            .read(cx)
            .clone();
        let shown = dragged.get();
        if shown.is_none() && range.read(cx).value().end() != value as f32 {
            range.update(cx, |range, cx| range.set_value(value as f32, window, cx));
        }
        let field = field_events(
            element_id(&self.value_name, &self.key),
            &self.input,
            window,
            cx,
        );
        *field.read(cx).submit.borrow_mut() = change.clone();
        show_value(
            &self.input,
            &field,
            // default: the field shows the dragged value while a drag runs and the value otherwise.
            &shown.unwrap_or(value).to_string(),
            window,
            cx,
        );
        let enter = set_text(&self.input, &field.read(cx).sent.clone(), change.clone());
        // The range is ControlsSliderRange of the spec; its change shows a move in the box and runs the change of the Slider once, at
        // the release, with a value that differs from the one that the Slider shows.
        let look = self.look.unframed();
        let moved: RangeChange = {
            let (dragged, input, change) = (dragged.clone(), self.input.clone(), change.clone());
            Rc::new(
                move |moved: f32, done: bool, window: &mut Window, cx: &mut App| {
                    let moved = moved.round() as i64;
                    if !done {
                        dragged.set(Some(moved));
                        input.update(cx, |input, cx| {
                            input.set_value(moved.to_string(), window, cx)
                        });
                        return;
                    }
                    dragged.set(None);
                    if let Some(change) = change.as_ref().filter(|_| moved != value) {
                        change(moved.to_string().into(), window, cx);
                    }
                },
            )
        };
        let slide = ControlsSliderRange::new(
            &self.binder,
            self.name,
            &range,
            self.key.clone(),
            disabled,
            look,
        )
        .on_change(moved);
        // The parts of the box are the components controlsSliderValueBox, controlsSliderValue and controlsSliderUnit of
        // docs/spec/components/controls.json; Slider only composes them and runs the change. The keys Up and Down of the value run the
        // value one step away inside the range, as the arrows of an input of the type number on the page do.
        // default: a step starts from the dragged value while a drag runs and from the value otherwise.
        let stepped = shown.unwrap_or(value);
        let on_step: crate::components::Step = {
            let (enter, step, min, max) = (enter.clone(), self.step, self.min, self.max);
            crate::components::Step::new(move |action, window, cx| {
                let next = match action {
                    gpui_kit::base::StepAction::Decrement => (stepped - step).max(min),
                    gpui_kit::base::StepAction::Increment => (stepped + step).min(max),
                };
                if !disabled && next != stepped {
                    enter(&next.to_string(), window, cx);
                }
            })
        };
        let number =
            ControlsSliderValue::new(&self.binder, self.value_name, &self.input, disabled, look)
                .key(self.key.clone())
                .on_step(on_step);
        let number = if disabled {
            number
        } else {
            number.on_value(enter)
        };
        let number_box = ControlsSliderValueBox::new(
            &self.binder,
            self.box_name,
            self.key,
            self.label.clone(),
            disabled,
            look,
        )
        .part(number)
        .part(ControlsSliderUnit::new(self.unit, look));
        // The row is ControlsSlider of the spec, the range and the box after it.
        ControlsSlider::new(self.label, look)
            .part(slide)
            .part(number_box)
    }
}

/// SelectOption is one option of a select (ControlsSelect): its value, its text and an optional hint at the end of its line.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption {
    pub value: SharedString,
    pub text: SharedString,
    pub hint: Option<SharedString>,
}

// generated:begin controlsLink by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsLink is the link of a web address, showing text in the color rail. It is the element of its name with the role link.
#[derive(IntoElement)]
pub struct ControlsLink {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    url: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ControlsLink {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        url: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            url: url.into(),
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

impl ControlsLink {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        if let Some(press) = &self.press {
            let opens = self.binder.pressed_command(press);
            assert!(
                opens.is_some_and(|(command, params)| {
                    command.as_ref() == "core.url.open" && params["url"] == *self.url
                }),
                "the press of the link {} opens no address {} with core.url.open",
                self.name,
                self.url
            );
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.text).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let link = crate::components::accessible(div().id(id), "link", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .tipped(self.url.clone(), self.look.look())
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .underline()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.rail)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(self.text.clone());
        let bound = Bound::new(self.binder, self.name, link)
            .focus(&focus)
            .role("link")
            .text(self.text)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for ControlsLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsLink

// generated:begin controlsOverlayToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsOverlayToggle is the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown,
/// showing label in the color fg, which the hover draws the border in rail. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct ControlsOverlayToggle {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    pressed: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ControlsOverlayToggle {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        pressed: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            pressed,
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
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl ControlsOverlayToggle {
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
        let p = self.look.palette;
        let hover_border = self.look.palette.rail;
        let pressed_hover_background = self.look.mix(p.rail, "mix-3", p.bg);
        let pressed_hover_border = self.look.palette.rail;
        let pressed_over = self.pressed;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .track_focus(&focus)
            .cursor_pointer()
            .tipped(
                controls_overlay_toggle_title(&self.label, self.pressed),
                self.look.look(),
            )
            .flex()
            .items_center()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-4"))
            .rounded(self.look.step("r-2"))
            .h(declarations().length("card-button"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .bg(self.look.palette.bg)
            .hover(move |mut style| {
                style = style.border_color(hover_border);
                if pressed_over {
                    style = style
                        .bg(pressed_hover_background)
                        .border_color(pressed_hover_border);
                }
                style
            })
            .when(self.pressed, |button| {
                button
                    .bg(self
                        .look
                        .mix(self.look.palette.rail, "mix-3", self.look.palette.bg))
                    .border_color(self.look.palette.rail)
            })
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-small-at-base"))
                    .letter_spacing(
                        self.look.text("text-small-at-base")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(self.look.text("text-small-at-base")))
                    .font_weight(self.look.weight("weight-regular"))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .command("core.tab.overlay")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for ControlsOverlayToggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

/// The title of the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown, its tooltip.
pub fn controls_overlay_toggle_title(label: &str, pressed: bool) -> String {
    if pressed {
        format!("{label} 닫고 탭 보기")
    } else {
        format!("{label} 보기")
    }
}

// generated:end controlsOverlayToggle

// generated:begin controlsValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsValue is a read-only value of a row, showing text in the color fg. It is the element of its name.
#[derive(IntoElement)]
pub struct ControlsValue {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    mono: bool,
    look: FrameLook,
}

impl ControlsValue {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        mono: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            mono,
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl ControlsValue {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mono_stack = FontStack::declared(declarations().token("ui-mono-font"));
        let text = div()
            .id(ElementId::Name(self.name.clone()))
            .tipped(self.text.clone(), self.look.look())
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .when(self.mono, |text| {
                text.stack_font(&mono_stack)
                    .text_size(declarations().length("set-text-sm"))
            })
            .child(self.text.clone());
        Bound::new(self.binder, self.name, text).text(self.text)
    }
}

impl RenderOnce for ControlsValue {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsValue

// generated:begin controlsSegmented by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSegmented draws the segments of a choice in one box of the field height: the box of the role radiogroup under the element name
/// name and a radio under the element name choice per choice of options, the one of now checked; item tells the radios of one group apart,
/// and on_choose gives the press of a radio by its value. The arrows move the focus and choose (the RadioGroup of gpui-base), and Home and
/// End move it to the first and the last radio and choose. A now that is no value and an empty list are reported once through Binder::fail,
/// and the group is then disabled with no radio checked.
#[derive(IntoElement)]
pub struct ControlsSegmented {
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

impl ControlsSegmented {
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

impl RenderOnce for ControlsSegmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("controlsSegmented: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("controlsSegmented: now {now} is no value of the options"))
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
            let focus_ring = vec![BoxShadow {
                color: p.rail.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: d.length("focus-outline"),
                inset: true,
            }];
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
                .focus_visible(move |style| style.shadow(focus_ring))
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

// generated:end controlsSegmented

// generated:begin controlsSelect by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSelect draws the select of a choice: the chosen choice and a chevron in one box of the field height, and the list of the choices
/// under it: the box of the role combobox under the element name name that shows the chosen choice of options and its chevron, and the list
/// of an option per choice under the element name option, the one of now checked; item tells the selects of one name apart, and on_choose
/// gives the press of a choice of a new value. The Select of gpui-base opens the list on Down and Up, chooses on Enter and Space and closes
/// it on Escape; Down and Up move the highlight round at the ends while it is open, and Tab and a press outside close it. A now that is no
/// value, an empty list and a value of no option are reported through Binder::fail, and the box is then disabled and shows no text.
#[derive(IntoElement)]
pub struct ControlsSelect {
    binder: Rc<Binder>,
    name: SharedString,
    option: SharedString,
    current: SharedString,
    label: Option<SharedString>,
    item: SharedString,
    options: Vec<SelectOption>,
    now: Option<SharedString>,
    disabled: bool,
    look: FrameLook,
    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,
}

impl ControlsSelect {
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

impl RenderOnce for ControlsSelect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("controlsSelect: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("controlsSelect: now {now} is no value of the options"))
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
                        format!("controlsSelect: value {value} is no value of the options"),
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

// generated:end controlsSelect

// generated:begin controlsSectionTitle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSectionTitle is the title of a Section of the component set above its box, a heading of level 3 on one line that ends in an
/// ellipsis; a named title is the element of its name, showing text in the color fg. A named item is the element of its name, whose text
/// the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct ControlsSectionTitle {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl ControlsSectionTitle {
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

impl ControlsSectionTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text-sm"))
            .letter_spacing(
                declarations().length("set-text-sm") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-sm")))
            .font_weight(FontWeight(declarations().number("set-grp-t-weight")))
            .text_color(self.look.palette.fg)
            .pb(declarations().length("set-grp-t-gap"))
            .pl(declarations().length("set-grp-indent"))
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => {
                let text = crate::components::accessible(
                    text.id(ElementId::Name(name.clone())),
                    "heading",
                    self.text.clone(),
                );
                let text = text.aria_level(3);
                Bound::new(binder, name, text)
                    .role("heading")
                    .level(3)
                    .text(self.text)
                    .into_any_element()
            }
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for ControlsSectionTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsSectionTitle

// generated:begin controlsSectionDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSectionDescription is the description of a Section of the component set under its title, one paragraph that wraps within the
/// reading width, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsSectionDescription {
    text: SharedString,
    look: FrameLook,
}

impl ControlsSectionDescription {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsSectionDescription {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .pb(declarations().length("set-grp-d-gap"))
            .pl(declarations().length("set-grp-indent"))
            .max_w(self.look.step("w-reading"))
            .child(self.text)
    }
}

impl RenderOnce for ControlsSectionDescription {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsSectionDescription

// generated:begin controlsRowName by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsRowName is the name line of a Row of the component set at the top of its label, one line of the row label of the design (.c-lab)
/// that ends in an ellipsis, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct ControlsRowName {
    text: SharedString,
    look: FrameLook,
}

impl ControlsRowName {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsRowName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(FontWeight(declarations().number("set-row-name-weight")))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for ControlsRowName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsRowName

// generated:begin controlsRowDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsRowDescription is the description of a Row of the component set under its label, one paragraph of help text that wraps within
/// the label column, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsRowDescription {
    text: SharedString,
    look: FrameLook,
}

impl ControlsRowDescription {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsRowDescription {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for ControlsRowDescription {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsRowDescription
// generated:begin controlsBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsBox is the box of the rows of a Section of the component set, the card of the design (.c-card) in the rule line on the card
/// fill, which its rows lay out by: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsBox {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl ControlsBox {
    /// new returns the box of the rows of a Section of the component set, the card of the design (.c-card) in the rule line on the card fill, which its rows lay out by.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for ControlsBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rule)
            .rounded(self.look.length("set-box-r"))
            .children(self.children.into_iter().enumerate().map(|(at, child)| {
                div()
                    .flex()
                    .flex_col()
                    .when(at > 0, |cell| cell.border_t(p.bw).border_color(p.rule))
                    .child(child)
            }))
    }
}

// generated:end controlsBox

// generated:begin toastUndo by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ToastUndo is the undo toast of the foot of a settings tab: its text and its undo button: a row in bg4, recorded as the element of its
/// name with the role status and the label text. Its children are its items.
#[derive(IntoElement)]
pub struct ToastUndo {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ToastUndo {
    /// new returns the undo toast of the foot of a settings tab: its text and its undo button of the element name name.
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

impl ParentElement for ToastUndo {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToastUndo {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "status", self.text.clone())
            .flex()
            .items_center()
            .h(self.look.length("set-toast-h"))
            .gap(self.look.step("u-4"))
            .pr(self.look.step("u-2"))
            .pl(self.look.length("set-toast-pad-l"))
            .bg(p.bg4)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r"))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("status")
            .text(self.text)
    }
}

// generated:end toastUndo

// generated:begin toastUndoText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ToastUndoText is the text of the undo toast, on one line that ends in an ellipsis, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct ToastUndoText {
    text: SharedString,
    look: FrameLook,
}

impl ToastUndoText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ToastUndoText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for ToastUndoText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end toastUndoText

// generated:begin controlsCaption by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsCaption is one line of muted help text that wraps anywhere, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsCaption {
    text: SharedString,
    help: bool,
    strong: bool,
    regular: bool,
    look: FrameLook,
}

impl ControlsCaption {
    pub fn new(
        text: impl Into<SharedString>,
        help: bool,
        strong: bool,
        regular: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            text: text.into(),
            help,
            strong,
            regular,
            look: look.unframed(),
        }
    }
}

impl ControlsCaption {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .text_color(self.look.palette.muted)
            .when(self.help, |text| {
                text.text_size(declarations().length("set-text-help"))
            })
            .when(self.strong, |text| {
                text.font_weight(self.look.weight("weight-strong"))
            })
            .when(self.regular, |text| {
                text.font_weight(self.look.weight("weight-regular"))
            })
            .child(self.text)
    }
}

impl RenderOnce for ControlsCaption {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsCaption

// generated:begin controlsPath by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsPath is a file path in the small mono font in muted, which wraps anywhere or keeps its end on one line, showing text in the
/// color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsPath {
    text: SharedString,
    elide: bool,
    look: FrameLook,
}

impl ControlsPath {
    pub fn new(text: impl Into<SharedString>, elide: bool, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            elide,
            look: look.unframed(),
        }
    }
}

impl ControlsPath {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .when(self.elide, |text| {
                text.min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
            })
            .child(self.text)
    }
}

impl RenderOnce for ControlsPath {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsPath

// generated:begin controlsTextInput by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsTextInput is the field of a text in one line or several lines, a text input of the state that the caller keeps, which holds the
/// typed text and the placeholder, in the color fg. It is the element of its name with the role textbox.
#[derive(IntoElement)]
pub struct ControlsTextInput {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::InputState>,
    secret: bool,
    mono: bool,
    invalid: bool,
    disabled: bool,
    look: FrameLook,
    key: SharedString,
    value: Option<crate::binder::Value>,
    label: Option<SharedString>,
}

impl ControlsTextInput {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
        secret: bool,
        mono: bool,
        invalid: bool,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            secret,
            mono,
            invalid,
            disabled,
            look,
            key: SharedString::default(),
            value: None,
            label: None,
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

    /// label sets the accessible name of the input, which the field of a text takes from its label (controlsTextBox).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for ControlsTextInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
        if self.secret {
            let state = self.state.clone();
            window.use_keyed_state(
                gpui_kit::ElementId::Name(format!("{}/{}/masked", self.name, self.key).into()),
                cx,
                move |window, cx| state.update(cx, |state, cx| state.set_masked(true, window, cx)),
            );
        }
        let focused = focus.is_focused(window);
        let p = self.look.palette;
        let mut ring = self.look.palette.acc_soft;
        if self.invalid {
            ring = crate::components::mix(
                p.no,
                declarations().share("set-err-ring-mix"),
                crate::components::transparent(),
            );
        }
        let ring = crate::components::edge_ring(ring, declarations().length("set-focus-ring"));
        let (hovered, on_hover) = crate::components::hovered(
            gpui_kit::ElementId::Name(format!("{}/{}/hover", self.name, self.key).into()),
            window,
            cx,
        );
        let hover = hovered && !focused && !self.invalid && !self.disabled;
        let color = self.look.palette.fg;
        let editor = gpui_kit::base::input::InputEditorStyle {
            foreground: color.into(),
            muted_foreground: self.look.palette.muted.into(),
            caret: color.into(),
            ..Default::default()
        };
        let disabled = self.disabled;
        self.state.update(cx, |state, cx| {
            state.set_editor_style(editor);
            state.set_disabled(disabled, cx);
            state.set_disabled_dim(false, cx);
        });
        let mono_stack = FontStack::declared(declarations().token("ui-mono-font"));
        let field = div()
            .id(gpui_kit::ElementId::Name(
                format!("{}/{}", self.name, self.key).into(),
            ))
            .flex()
            .items_center()
            .h(declarations().length("field-h"))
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
            .when(hover, |field| {
                field.border_color(crate::components::mix(
                    p.fg,
                    declarations().share("set-hover-edge-mix"),
                    p.edge,
                ))
            })
            .when(self.mono, |field| {
                field
                    .stack_font(&mono_stack)
                    .text_size(declarations().length("set-text-sm"))
            })
            .when(self.invalid, |field| {
                field.border_color(self.look.palette.no)
            })
            .when(self.disabled, |field| {
                field
                    .opacity(self.look.opacity("alpha-5"))
                    .cursor_not_allowed()
            })
            .when(focused, |field| field.shadow(ring))
            .on_hover(on_hover)
            .child(
                gpui_kit::base::input::Input::new(&self.state)
                    .when_some(self.label.clone(), |input, label| {
                        input.accessibility_label(label)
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

// generated:end controlsTextInput

// generated:begin controlsChip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsChip is a value chip: its text in a small bordered box on bg4, which ends at its remove button when it is removable and is
/// dashed, faded and struck through when its plugin is missing: a row in bg4, recorded as the element of its name keyed by its item with
/// the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsChip {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    tip: SharedString,
    missing: bool,
    removable: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsChip {
    /// new returns a value chip: its text in a small bordered box on bg4, which ends at its remove button when it is removable and is dashed, faded and struck through when its plugin is missing of the element name name.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tip: impl Into<SharedString>,
        missing: bool,
        removable: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            tip: tip.into(),
            missing,
            removable,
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

impl ParentElement for ControlsChip {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsChip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .h(self.look.length("set-chip-h"))
            .gap(self.look.length("set-chip-gap"))
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-4"))
            .bg(p.bg4)
            .text_color(p.fg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rule)
            .rounded(self.look.length("set-r-chip"))
            .when(self.missing, |row| {
                row.border_dashed()
                    .opacity(d.number("set-miss-opacity"))
                    .line_through()
                    .text_decoration_color(crate::components::mix(
                        p.fg,
                        declarations().share("set-miss-line-mix"),
                        crate::components::transparent(),
                    ))
            })
            .when(self.removable, |row| {
                row.pr(self.look.length("set-chip-rm-pad"))
            })
            .when(!self.tip.is_empty(), |row| {
                row.tipped(self.tip.clone(), self.look.look())
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end controlsChip

// generated:begin controlsChipText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsChipText is the text of a value chip, on one line, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct ControlsChipText {
    text: SharedString,
    look: FrameLook,
}

impl ControlsChipText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsChipText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for ControlsChipText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsChipText

// generated:begin controlsChipRemove by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsChipRemove is the remove button at the end of a removable chip: the declared icon icon at the named stroke design in the color
/// muted, which the hover draws in fg and the background in edge. It is the element of its name with the role button, and label is its name
/// and its tooltip.
#[derive(IntoElement)]
pub struct ControlsChipRemove {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ControlsChipRemove {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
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
            crate::settings_controls::Control::new(self.name.clone(), self.label.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl RenderOnce for ControlsChipRemove {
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
            self.look.palette.muted
        };
        let background = self.look.palette.edge;
        let size = self.look.length("set-menu-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("design");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("set-chip-x"))
            .h(self.look.length("set-chip-x"))
            .rounded(self.look.length("set-r-in"))
            .tipped(self.label.clone(), self.look.look())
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
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end controlsChipRemove
// generated:begin controlsKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsKeyText is the label after the key of a shortcut line, in the help size in muted, showing text in the color muted. It is no
/// element.
#[derive(IntoElement)]
pub struct ControlsKeyText {
    text: SharedString,
    look: FrameLook,
}

impl ControlsKeyText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsKeyText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for ControlsKeyText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsKeyText
// generated:begin controlsKeyItem by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsKeyItem is one key of a shortcut line: the key box and its label, in a row: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct ControlsKeyItem {
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsKeyItem {
    /// new returns one key of a shortcut line: the key box and its label, in a row.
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

impl ParentElement for ControlsKeyItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsKeyItem {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().items_center().children(self.children)
    }
}

// generated:end controlsKeyItem
// generated:begin controlsKeyLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsKeyLine is a wrapping line of key items, each key box followed by its label, then the controls: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct ControlsKeyLine {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsKeyLine {
    /// new returns a wrapping line of key items, each key box followed by its label, then the controls.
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

impl ParentElement for ControlsKeyLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsKeyLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap_x(self.look.length("set-keys-gap-x"))
            .gap_y(self.look.length("set-keys-gap-y"))
            .mt(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end controlsKeyLine
// generated:begin controlsChoiceText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsChoiceText is the text of a choice, in the row label weight, which wraps between words and inside a long word, showing text in
/// the color fg. It is no element.
#[derive(IntoElement)]
pub struct ControlsChoiceText {
    text: SharedString,
    look: FrameLook,
}

impl ControlsChoiceText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsChoiceText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-medium"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for ControlsChoiceText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsChoiceText
// generated:begin controlsChoiceBody by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsChoiceBody is the body of a choice: its text and the help caption under it, in a column that takes the rest of the row: a row of
/// no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsChoiceBody {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsChoiceBody {
    /// new returns the body of a choice: its text and the help caption under it, in a column that takes the rest of the row.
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

impl ParentElement for ControlsChoiceBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsChoiceBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end controlsChoiceBody
// generated:begin controlsChoiceRow by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsChoiceRow is one choice of a list in a box: its body with the text and an optional help caption, and the small Button at the
/// end, primary for the current choice: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsChoiceRow {
    top_line: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    body: Vec<gpui_kit::AnyElement>,
    place: SharedString,
}

impl ControlsChoiceRow {
    /// new returns one choice of a list in a box: its body with the text and an optional help caption, and the small Button at the end, primary for the current choice.
    pub fn new(place: impl Into<SharedString>, top_line: Pixels, look: FrameLook) -> Self {
        Self {
            top_line,
            look: look.unframed(),
            children: Vec::new(),
            body: Vec::new(),
            place: place.into(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// body adds part as the next part of the body of the row.
    pub fn body(mut self, part: impl IntoElement) -> Self {
        self.body.push(part.into_any_element());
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

impl ParentElement for ControlsChoiceRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsChoiceRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [
            self.look.step("bp-row-narrow"),
            self.look.step("bp-row-stack"),
        ];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("controlsChoiceRow.below.{}", self.place).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .min_h(self.look.length("set-row-h"))
            .gap(self.look.length("set-row-gap"))
            .pt(self.look.length("set-row-pad-y"))
            .pr(self.look.length("set-row-pad-x"))
            .pb(self.look.length("set-row-pad-y"))
            .pl(self.look.length("set-row-pad-x"))
            .w_full()
            .border_t(self.top_line)
            .border_color(p.rule)
            .when(below == 2, |row| row.flex_col())
            .when(below == 2, |row| row.items_start())
            .when(below == 2, |row| row.gap(self.look.step("u-4")))
            .when(below == 2, |row| row.pt(self.look.step("u-4")))
            .when(below == 2, |row| row.pr(self.look.step("u-6")))
            .when(below == 2, |row| row.pb(self.look.step("u-4")))
            .when(below == 2, |row| row.pl(self.look.step("u-6")))
            .when(below == 2, |row| row.min_h(gpui_kit::px(0.)))
            .when(below == 1, |row| row.gap(self.look.step("u-6")))
            .when(below == 1, |row| row.pt(self.look.step("u-2")))
            .when(below == 1, |row| row.pr(self.look.step("u-6")))
            .when(below == 1, |row| row.pb(self.look.step("u-2")))
            .when(below == 1, |row| row.pl(self.look.step("u-6")))
            .when(below == 1, |row| row.min_h(gpui_kit::px(0.)))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .when(![2].contains(&below), |row| {
                        row.flex_grow(1.).flex_basis(gpui_kit::px(0.)).min_w_0()
                    })
                    .when(below == 2, |row| row.flex_none())
                    .when(below == 2, |row| row.self_stretch())
                    .children(self.body),
            )
            .children(self.children)
    }
}

// generated:end controlsChoiceRow
// generated:begin controlsFolder by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsFolder is the folder control: the folder path, which wraps, and the small Browse button after it: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct ControlsFolder {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl ControlsFolder {
    /// new returns the folder control: the folder path, which wraps, and the small Browse button after it.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for ControlsFolder {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsFolder {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .flex_wrap()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end controlsFolder

// generated:begin controlsBadge by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsBadge is Status pill: text with an optional icon before it, in a tone color on that tone at its mix; tones ok, acc, warn, err,
/// neutral; smaller inside a chip, showing text in the color tone, in the tone of tone. A named item is the element of its name, whose text
/// the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct ControlsBadge {
    named: Option<(Rc<Binder>, SharedString)>,
    item: SharedString,
    text: SharedString,
    tone: SharedString,
    tip: SharedString,
    icon: Option<SharedString>,
    chip: bool,
    look: FrameLook,
}

impl ControlsBadge {
    pub fn new(
        item: impl Into<SharedString>,
        text: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        tip: impl Into<SharedString>,
        icon: Option<SharedString>,
        chip: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            named: None,
            item: item.into(),
            text: text.into(),
            tone: tone.into(),
            tip: tip.into(),
            icon,
            chip,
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

impl ControlsBadge {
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
        let mut text_size = declarations().length("set-text-xs");
        if self.chip {
            text_size = declarations().length("set-text-chip-badge");
        }
        let text = div()
            .id(ElementId::Name(self.named.as_ref().map_or_else(
                || self.text.clone(),
                |(_, name)| format!("{name}/{}", self.item).into(),
            )))
            .when(!self.tip.is_empty(), |text| {
                text.tipped(self.tip.clone(), self.look.look())
            })
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-2"))
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(color)
            .pr(declarations().length("set-badge-pad"))
            .pl(declarations().length("set-badge-pad"))
            .h(declarations().length("set-badge-h"))
            .line_height(declarations().length("set-badge-h"))
            .rounded(declarations().length("set-r-pill"))
            .bg(fill)
            .justify_center()
            .h(declarations().length("set-badge-h"))
            .when(self.chip, |text| {
                text.text_size(declarations().length("set-text-chip-badge"))
                    .h(declarations().length("set-chip-badge-h"))
                    .pt(gpui_kit::px(0.))
                    .pr(declarations().length("set-chip-badge-pad"))
                    .pb(gpui_kit::px(0.))
                    .pl(declarations().length("set-chip-badge-pad"))
            })
            .when_some(self.icon.clone(), |button, icon| {
                button.child(
                    crate::components::Icon::new(icon, declarations().length("set-menu-icon"))
                        .text_color(color)
                        .drawn("design"),
                )
            })
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(text_size)
                    .letter_spacing(
                        declarations().length("set-text-xs")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text-xs")))
                    .font_weight(self.look.weight("weight-strong"))
                    .text_color(color)
                    .child(self.text.clone()),
            );
        match self.named {
            Some((binder, name)) => {
                let text = crate::components::accessible(text, "group", self.text.clone());
                Bound::new(binder, name, text)
                    .item(self.item.clone())
                    .role("group")
                    .text(self.text)
                    .into_any_element()
            }
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for ControlsBadge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsBadge

// generated:begin controlsAppliedMark by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsAppliedMark is the applied mark of a project override in the common scope, the warn badge '<project>: <value>' whose press opens
/// the project scope, showing label in the color warn. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct ControlsAppliedMark {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ControlsAppliedMark {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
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
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl ControlsAppliedMark {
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
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .flex_none()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.warn)
            .pr(declarations().length("set-badge-pad"))
            .pl(declarations().length("set-badge-pad"))
            .rounded(declarations().length("set-r-pill"))
            .h(declarations().length("set-badge-h"))
            .bg(crate::components::mix(
                self.look.palette.warn,
                declarations().share("set-badge-mix"),
                crate::components::transparent(),
            ))
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("set-text-xs"))
                    .letter_spacing(
                        declarations().length("set-text-xs")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text-xs")))
                    .font_weight(self.look.weight("weight-strong"))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for ControlsAppliedMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end controlsAppliedMark
// generated:begin controlsKeyBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsKeyBox is the key of a shortcut line: its text in the mono font in a small edged box, in fg2, showing text in the color fg2. It
/// is no element.
#[derive(IntoElement)]
pub struct ControlsKeyBox {
    text: SharedString,
    look: FrameLook,
}

impl ControlsKeyBox {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsKeyBox {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-kbd"))
            .letter_spacing(
                declarations().length("set-text-kbd") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-kbd")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .pr(self.look.step("u-2"))
            .pl(self.look.step("u-2"))
            .rounded(declarations().length("set-r-in"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .child(self.text)
    }
}

impl RenderOnce for ControlsKeyBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsKeyBox

// generated:begin controlsNumber by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsNumber is the box of a number stepper: − [number unit] + in one field-high frame: a row in bg, recorded as the element of its
/// name keyed by its item with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsNumber {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    disabled: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsNumber {
    /// new returns the box of a number stepper: − [number unit] + in one field-high frame of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            disabled,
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

impl ParentElement for ControlsNumber {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsNumber {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), false, window, cx);
        let within = focus.contains_focused(window, cx) && !focus.is_focused(window);
        let p = self.look.palette;
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .flex()
            .flex_none()
            .relative()
            .overflow_hidden()
            .h(self.look.length("field-h"))
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r"))
            .when(self.disabled, |row| {
                row.opacity(self.look.opacity("alpha-5"))
            })
            .when(within, |row| {
                row.border_color(p.rail)
                    .shadow(crate::components::edge_ring(
                        p.acc_soft,
                        self.look.length("set-focus-ring"),
                    ))
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end controlsNumber

// generated:begin controlsStepButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsStepButton is the − or + button of a number stepper, disabled at its bound, showing label in the color fg2, which the hover
/// draws in fg and the background in bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct ControlsStepButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    disabled: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ControlsStepButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            disabled,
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

impl ControlsStepButton {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let fg = self.look.palette.fg;
        let hover_background = self.look.palette.bg4;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .cursor_pointer()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-step-text"))
            .letter_spacing(
                declarations().length("set-step-text")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-step-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .w(self.look.step("w-step"))
            .flex()
            .items_center()
            .justify_center()
            .when(!self.disabled, |button| {
                button.hover(move |style| style.text_color(fg).bg(hover_background))
            })
            .when(self.disabled, |button| {
                button
                    .opacity(self.look.opacity("alpha-7"))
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
            .child(self.label.clone());
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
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

impl RenderOnce for ControlsStepButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsStepButton

// generated:begin controlsStepRule by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsStepRule is the rule line before the number of a stepper: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsStepRule {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsStepRule {
    /// new returns the rule line before the number of a stepper.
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

impl ParentElement for ControlsStepRule {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsStepRule {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .border_l(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end controlsStepRule

// generated:begin controlsStepValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsStepValue is the number of a stepper, bare in its box, at the end of its line, a text input of the state that the caller keeps,
/// which holds the typed text and the placeholder, in the color fg. It is the element of its name with the role spinbutton, whose steps the
/// keys Up and Down run.
#[derive(IntoElement)]
pub struct ControlsStepValue {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::InputState>,
    disabled: bool,
    look: FrameLook,
    key: SharedString,
    value: Option<crate::binder::Value>,
    step: Option<crate::components::Step>,
    label: Option<SharedString>,
}

impl ControlsStepValue {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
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
            step: None,
            label: None,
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

    /// label sets the accessible name of the input, which the field of a text takes from its label (controlsTextBox).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// on_step sets the hook that the keys Up and Down run with the direction of the step, while the field is not disabled.
    pub fn on_step(mut self, step: crate::components::Step) -> Self {
        self.step = Some(step);
        self
    }
}

impl RenderOnce for ControlsStepValue {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
        let color = self.look.palette.fg;
        let editor = gpui_kit::base::input::InputEditorStyle {
            foreground: color.into(),
            caret: color.into(),
            ..Default::default()
        };
        let disabled = self.disabled;
        self.state.update(cx, |state, cx| {
            state.set_editor_style(editor);
            state.set_disabled(disabled, cx);
            state.set_disabled_dim(false, cx);
            state.set_text_align(gpui_kit::TextAlign::Right, cx);
        });
        let field = div()
            .flex()
            .items_center()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .text_size(declarations().length("set-text-sm"))
            .pr(self.look.step("u-1"))
            .pl(self.look.step("u-1"))
            .w(self.look.step("w-step-number"))
            .when(self.disabled, |field| field.cursor_not_allowed())
            .child(
                gpui_kit::base::NumberInput::new(&self.state)
                    .stepper(false)
                    .disabled(disabled)
                    .size_full()
                    .when_some(self.step, |number, step| {
                        number.on_step(move |action, window, cx| step.run(action, window, cx))
                    })
                    .input(gpui_kit::base::input::Input::new(&self.state)),
            );
        let bound = Bound::new(self.binder, self.name, field)
            .role("spinbutton")
            .focus(&focus)
            .disabled(self.disabled);
        match self.value {
            Some(value) if !disabled => bound.on_value(value),
            _ => bound,
        }
    }
}

// generated:end controlsStepValue

// generated:begin controlsStepUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsStepUnit is the unit of a stepper with the rule line after it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsStepUnit {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsStepUnit {
    /// new returns the unit of a stepper with the rule line after it.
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

impl ParentElement for ControlsStepUnit {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsStepUnit {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .border_r(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end controlsStepUnit

// generated:begin controlsStepUnitText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsStepUnitText is the text of the unit of a stepper, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsStepUnitText {
    text: SharedString,
    look: FrameLook,
}

impl ControlsStepUnitText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsStepUnitText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .pr(self.look.step("u-4"))
            .pl(declarations().length("set-unit-in-pad-start"))
            .child(self.text)
    }
}

impl RenderOnce for ControlsStepUnitText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsStepUnitText

// generated:begin controlsSliderValueBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSliderValueBox is the box of the value of a slider: the number and its unit in one field-high frame of the design width: a row
/// in bg, recorded as the element of its name keyed by its item with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsSliderValueBox {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    disabled: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsSliderValueBox {
    /// new returns the box of the value of a slider: the number and its unit in one field-high frame of the design width of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            disabled,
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

impl ParentElement for ControlsSliderValueBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsSliderValueBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), false, window, cx);
        let within = focus.contains_focused(window, cx) && !focus.is_focused(window);
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),
            window,
            cx,
        );
        let hover = hovered && !self.disabled;
        let p = self.look.palette;
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .flex()
            .items_center()
            .flex_none()
            .h(self.look.length("field-h"))
            .gap(self.look.step("u-1"))
            .pr(self.look.step("u-4"))
            .w(self.look.step("w-number-box"))
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r"))
            .when(self.disabled, |row| {
                row.opacity(self.look.opacity("alpha-5"))
            })
            .on_hover(on_hover)
            .when(hover, |row| {
                row.border_color(crate::components::mix(
                    p.fg,
                    declarations().share("set-hover-edge-mix"),
                    p.edge,
                ))
            })
            .when(within, |row| {
                row.border_color(p.rail)
                    .shadow(crate::components::edge_ring(
                        p.acc_soft,
                        self.look.length("set-focus-ring"),
                    ))
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end controlsSliderValueBox

// generated:begin controlsSliderValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSliderValue is the number of a slider, bare in its box, at the end of its line, a text input of the state that the caller keeps,
/// which holds the typed text and the placeholder, in the color fg. It is the element of its name with the role spinbutton, whose steps the
/// keys Up and Down run.
#[derive(IntoElement)]
pub struct ControlsSliderValue {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::InputState>,
    disabled: bool,
    look: FrameLook,
    key: SharedString,
    value: Option<crate::binder::Value>,
    step: Option<crate::components::Step>,
    label: Option<SharedString>,
}

impl ControlsSliderValue {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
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
            step: None,
            label: None,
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

    /// label sets the accessible name of the input, which the field of a text takes from its label (controlsTextBox).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// on_step sets the hook that the keys Up and Down run with the direction of the step, while the field is not disabled.
    pub fn on_step(mut self, step: crate::components::Step) -> Self {
        self.step = Some(step);
        self
    }
}

impl RenderOnce for ControlsSliderValue {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
        let color = self.look.palette.fg;
        let editor = gpui_kit::base::input::InputEditorStyle {
            foreground: color.into(),
            caret: color.into(),
            ..Default::default()
        };
        let disabled = self.disabled;
        self.state.update(cx, |state, cx| {
            state.set_editor_style(editor);
            state.set_disabled(disabled, cx);
            state.set_disabled_dim(false, cx);
            state.set_text_align(gpui_kit::TextAlign::Right, cx);
        });
        let field = div()
            .flex()
            .items_center()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .text_size(declarations().length("set-text-sm"))
            .pr(self.look.step("u-1"))
            .pl(self.look.step("u-3"))
            .w_full()
            .min_w_0()
            .when(self.disabled, |field| field.cursor_not_allowed())
            .child(
                gpui_kit::base::NumberInput::new(&self.state)
                    .stepper(false)
                    .disabled(disabled)
                    .size_full()
                    .when_some(self.step, |number, step| {
                        number.on_step(move |action, window, cx| step.run(action, window, cx))
                    })
                    .input(gpui_kit::base::input::Input::new(&self.state)),
            );
        let bound = Bound::new(self.binder, self.name, field)
            .role("spinbutton")
            .focus(&focus)
            .disabled(self.disabled);
        match self.value {
            Some(value) if !disabled => bound.on_value(value),
            _ => bound,
        }
    }
}

// generated:end controlsSliderValue

// generated:begin controlsSliderUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSliderUnit is the unit of a slider after its number, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsSliderUnit {
    text: SharedString,
    look: FrameLook,
}

impl ControlsSliderUnit {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsSliderUnit {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for ControlsSliderUnit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsSliderUnit

// generated:begin controlsSearchBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSearchBox is the box of a search field: the search icon, the field and the key hint in one field-high frame: a row in bg,
/// recorded as the element of its name keyed by its item with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsSearchBox {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsSearchBox {
    /// new returns the box of a search field: the search icon, the field and the key hint in one field-high frame of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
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

impl ParentElement for ControlsSearchBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsSearchBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), false, window, cx);
        let within = focus.contains_focused(window, cx) && !focus.is_focused(window);
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),
            window,
            cx,
        );
        let hover = hovered;
        let p = self.look.palette;
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .track_focus(&focus)
            .flex()
            .items_center()
            .h(self.look.length("field-h"))
            .gap(self.look.step("u-3"))
            .pr(self.look.step("u-3"))
            .pl(self.look.step("u-4"))
            .w_full()
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r"))
            .on_hover(on_hover)
            .when(hover, |row| {
                row.border_color(crate::components::mix(
                    p.fg,
                    declarations().share("set-hover-edge-mix"),
                    p.edge,
                ))
            })
            .when(within, |row| {
                row.border_color(p.rail)
                    .shadow(crate::components::edge_ring(
                        p.acc_soft,
                        self.look.length("set-focus-ring"),
                    ))
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end controlsSearchBox

// generated:begin controlsSearchIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSearchIcon is the search icon at the start of a search box.
#[derive(IntoElement)]
pub struct ControlsSearchIcon {
    look: FrameLook,
}

impl ControlsSearchIcon {
    pub fn new(look: FrameLook) -> Self {
        Self { look }
    }
}

impl RenderOnce for ControlsSearchIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = declarations().length("set-menu-icon");
        let color = self.look.palette.muted;
        let icon = crate::components::Icon::new("search", size).text_color(color);
        div().flex_none().size(size).child(icon.drawn("design"))
    }
}

// generated:end controlsSearchIcon

// generated:begin controlsIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsIcon is the bare icon a view of the component kit draws, the svg of its markup: the declared icon of its icon at the stroke
/// icon.
#[derive(IntoElement)]
pub struct ControlsIcon {
    look: FrameLook,
    icon: SharedString,
}

impl ControlsIcon {
    pub fn new(look: FrameLook, icon: impl Into<SharedString>) -> Self {
        Self {
            look,
            icon: icon.into(),
        }
    }
}

impl RenderOnce for ControlsIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = declarations().length("set-menu-icon");
        let color = self.look.palette.fg;
        let icon = crate::components::Icon::new(self.icon, size).text_color(color);
        div().flex_none().size(size).child(icon.drawn("icon"))
    }
}

// generated:end controlsIcon

// generated:begin controlsSearchField by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSearchField is the text of a search, bare in its box between the icon and the key hint, a text input of the state that the
/// caller keeps, which holds the typed text and the placeholder, in the color fg. It is the element of its name with the role textbox.
#[derive(IntoElement)]
pub struct ControlsSearchField {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::InputState>,
    look: FrameLook,
    key: SharedString,
    value: Option<crate::binder::Value>,
    label: Option<SharedString>,
}

impl ControlsSearchField {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            look,
            key: SharedString::default(),
            value: None,
            label: None,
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

    /// label sets the accessible name of the input, which the field of a text takes from its label (controlsTextBox).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for ControlsSearchField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = gpui_kit::Focusable::focus_handle(&self.state, cx);
        let color = self.look.palette.fg;
        let editor = gpui_kit::base::input::InputEditorStyle {
            foreground: color.into(),
            muted_foreground: self.look.palette.muted.into(),
            caret: color.into(),
            ..Default::default()
        };
        self.state.update(cx, |state, _| {
            state.set_editor_style(editor);
        });
        let field = div()
            .flex()
            .items_center()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-text"))
            .w_full()
            .min_w_0()
            .child(
                gpui_kit::base::input::Input::new(&self.state)
                    .when_some(self.label.clone(), |input, label| {
                        input.accessibility_label(label)
                    }),
            );
        let bound = Bound::new(self.binder, self.name, field)
            .role("textbox")
            .focus(&focus)
            .disabled(false);
        match self.value {
            Some(value) => bound.on_value(value),
            _ => bound,
        }
    }
}

// generated:end controlsSearchField

// generated:begin controlsSearchKey by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSearchKey is the key hint at the end of a search box: the key text in an edged box: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct ControlsSearchKey {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsSearchKey {
    /// new returns the key hint at the end of a search box: the key text in an edged box.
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

impl ParentElement for ControlsSearchKey {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsSearchKey {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .h(self.look.length("set-kbd-h"))
            .pr(self.look.step("u-2"))
            .pl(self.look.step("u-2"))
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r-in"))
            .children(self.children)
    }
}

// generated:end controlsSearchKey

// generated:begin controlsSearchKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSearchKeyText is the key text of the hint of a search box, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct ControlsSearchKeyText {
    text: SharedString,
    look: FrameLook,
}

impl ControlsSearchKeyText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl ControlsSearchKeyText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-kbd"))
            .letter_spacing(
                declarations().length("set-text-kbd") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-kbd")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for ControlsSearchKeyText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsSearchKeyText

// generated:begin controlsButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsButton is the button of the component set: a label with an optional icon before it, the variants secondary, primary, ghost and
/// danger, the sizes md and sm, an icon-only square and disabled, showing label in the color fg, which the hover draws the background in
/// bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct ControlsButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    tip: SharedString,
    icon: Option<SharedString>,
    icon_only: bool,
    disabled: bool,
    selected: bool,
    variant: SharedString,
    size: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ControlsButton {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        tip: impl Into<SharedString>,
        icon: Option<SharedString>,
        icon_only: bool,
        disabled: bool,
        selected: bool,
        variant: impl Into<SharedString>,
        size: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            tip: tip.into(),
            icon,
            icon_only,
            disabled,
            selected,
            variant: crate::components::choice_or(
                "controlsButton",
                "variant",
                variant.into(),
                "secondary",
                &["secondary", "primary", "ghost", "danger"],
            ),
            size: crate::components::choice_or(
                "controlsButton",
                "size",
                size.into(),
                "md",
                &["md", "sm"],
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

impl ControlsButton {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let p = self.look.palette;
        let hover_background = self.look.palette.bg4;
        let variant_primary_hover_background = self.look.palette.rail;
        let variant_ghost_hover_color = self.look.palette.fg;
        let variant_ghost_hover_background = self.look.palette.bg4;
        let variant_danger_hover_background = crate::components::mix(
            p.no,
            declarations().share("set-danger-hover-mix"),
            crate::components::transparent(),
        );
        let variant_primary_over = &*self.variant == "primary";
        let variant_ghost_over = &*self.variant == "ghost";
        let variant_danger_over = &*self.variant == "danger";
        let mut text_size = declarations().length("set-text");
        if &*self.size == "sm" {
            text_size = declarations().length("set-text-sm");
        }
        let mut color = self.look.palette.fg;
        if &*self.variant == "primary" {
            color = self.look.palette.acc_fg;
        }
        if &*self.variant == "ghost" {
            color = self.look.palette.fg2;
        }
        if &*self.variant == "danger" {
            color = self.look.palette.no;
        }
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .cursor_pointer()
            .when(self.icon_only || !self.tip.is_empty(), |button| {
                button.tipped(
                    if self.icon_only {
                        self.label.clone()
                    } else {
                        self.tip.clone()
                    },
                    self.look.look(),
                )
            })
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-3"))
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .pr(declarations().length("set-btn-pad"))
            .pl(declarations().length("set-btn-pad"))
            .rounded(declarations().length("set-r"))
            .justify_center()
            .h(declarations().length("field-h"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .bg(self.look.palette.card)
            .when(!self.disabled, |button| {
                button.hover(move |mut style| {
                    style = style.bg(hover_background);
                    if variant_primary_over {
                        style = style.bg(variant_primary_hover_background);
                    }
                    if variant_ghost_over {
                        style = style
                            .text_color(variant_ghost_hover_color)
                            .bg(variant_ghost_hover_background);
                    }
                    if variant_danger_over {
                        style = style.bg(variant_danger_hover_background);
                    }
                    style
                })
            })
            .when(&*self.variant == "primary", |button| {
                button
                    .text_color(self.look.palette.acc_fg)
                    .bg(self.look.palette.rail)
                    .border_color(self.look.palette.rail)
            })
            .when(&*self.variant == "ghost", |button| {
                button
                    .text_color(self.look.palette.fg2)
                    .bg(crate::components::transparent())
                    .border_color(crate::components::transparent())
            })
            .when(&*self.variant == "danger", |button| {
                button
                    .text_color(self.look.palette.no)
                    .border_color(crate::components::mix(
                        self.look.palette.no,
                        declarations().share("set-danger-edge-mix"),
                        self.look.palette.edge,
                    ))
            })
            .when(&*self.size == "sm", |button| {
                button
                    .text_size(declarations().length("set-text-sm"))
                    .h(declarations().length("button-sm-h"))
                    .pt(gpui_kit::px(0.))
                    .pr(declarations().length("set-btn-sm-pad"))
                    .pb(gpui_kit::px(0.))
                    .pl(declarations().length("set-btn-sm-pad"))
            })
            .when(self.icon_only, |button| {
                button
                    .pt(gpui_kit::px(0.))
                    .pr(gpui_kit::px(0.))
                    .pb(gpui_kit::px(0.))
                    .pl(gpui_kit::px(0.))
                    .aspect_square()
            })
            .when(self.selected, |button| {
                button.bg(self.look.alpha(self.look.palette.fg, "alpha-2"))
            })
            .when(self.disabled, |button| {
                button
                    .opacity(declarations().number("set-disabled-opacity"))
                    .cursor(gpui_kit::CursorStyle::Arrow)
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
            .when_some(self.icon.clone(), |button, icon| {
                button.child(
                    crate::components::Icon::new(icon, declarations().length("set-menu-icon"))
                        .text_color(color)
                        .drawn("design"),
                )
            })
            .when(!self.icon_only, |button| {
                button.child(
                    div()
                        .stack_font(&FontStack::declared(declarations().token("ui-font")))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_size(text_size)
                        .letter_spacing(
                            declarations().length("set-text")
                                * declarations().unit("letter-spacing", "em"),
                        )
                        .line_height(self.look.line(declarations().length("set-text")))
                        .font_weight(FontWeight(declarations().number("set-btn-weight")))
                        .child(self.label.clone()),
                )
            });
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(if self.icon_only {
                SharedString::default()
            } else {
                self.label.clone()
            })
            .held(self.commands.press())
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

impl RenderOnce for ControlsButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsButton
// generated:begin controlsToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsToggle is the switch of controlsToggle: its element name, its accessible label and its state checked, in the track of its tokens
/// and the knob at the start while off and at the end while checked. Its press runs its handler with the other state.
#[derive(IntoElement)]
pub struct ControlsToggle {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    label: SharedString,
    look: FrameLook,
    checked: bool,
    disabled: bool,
    change: Option<Change<bool>>,
}

impl ControlsToggle {
    /// new returns the switch of the element name name with the accessible name label in the state checked.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        checked: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: SharedString::default(),
            label: label.into(),
            look: look.unframed(),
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

impl RenderOnce for ControlsToggle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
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
            .text("")
            .map_press(press)
    }
}

// generated:end controlsToggle

// generated:begin controlsTextBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsTextBox is Text: the field and its error line under it, in one column of the width of the field: a row, recorded as the element
/// of its name with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsTextBox {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsTextBox {
    /// new returns Text: the field and its error line under it, in one column of the width of the field of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        _look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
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

impl ParentElement for ControlsTextBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsTextBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .w_full()
            .children(self.children);
        if self.name.is_empty() {
            return row.into_any_element();
        }
        Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label)
            .into_any_element()
    }
}

// generated:end controlsTextBox

// generated:begin controlsHelpLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsHelpLine is the help line under a control: its warn icon and its message at the error or the warn color, hidden while no message
/// is shown: a row, recorded as the element of its name keyed by its item with the role status. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsHelpLine {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    text: SharedString,
    shown: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ControlsHelpLine {
    /// new returns the help line under a control: its warn icon and its message at the error or the warn color, hidden while no message is shown of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        text: impl Into<SharedString>,
        shown: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            text: text.into(),
            shown,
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

impl ParentElement for ControlsHelpLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsHelpLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "status", self.name.clone())
            .flex()
            .items_center()
            .gap(self.look.step("u-2"))
            .mt(self.look.step("u-2"))
            .text_size(self.look.length("set-text-help"))
            .line_height(gpui_kit::relative(d.number("set-help-line")))
            .when(!(self.shown), |row| row.absolute().w_0().overflow_hidden())
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("status")
            .text(self.text.clone())
    }
}

// generated:end controlsHelpLine

// generated:begin controlsHelpIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsHelpIcon is the warn icon at the start of a help line, drawing the declared icon icon in the tone of tone.
#[derive(IntoElement)]
pub struct ControlsHelpIcon {
    icon: SharedString,
    tone: SharedString,
    look: FrameLook,
}

impl ControlsHelpIcon {
    pub fn new(
        icon: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            icon: icon.into(),
            tone: tone.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for ControlsHelpIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = match self.tone.as_ref() {
            "warn" => self.look.palette.warn,
            _ => self.look.palette.no,
        };
        let size = declarations().length("set-menu-icon");
        let icon = crate::components::Icon::new(self.icon.clone(), size)
            .text_color(color)
            .drawn("design");
        div().flex_none().child(icon)
    }
}

// generated:end controlsHelpIcon

// generated:begin controlsHelpText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsHelpText is the message of a help line, in the error or the warn color, showing text in the color no. It is no element.
#[derive(IntoElement)]
pub struct ControlsHelpText {
    text: SharedString,
    warn: bool,
    look: FrameLook,
}

impl ControlsHelpText {
    pub fn new(text: impl Into<SharedString>, warn: bool, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            warn,
            look: look.unframed(),
        }
    }
}

impl ControlsHelpText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.no)
            .when(self.warn, |text| text.text_color(self.look.palette.warn))
            .child(self.text)
    }
}

impl RenderOnce for ControlsHelpText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end controlsHelpText

// generated:begin controlsSlider by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSlider is Slider: the range filled in rail up to the value with a round thumb, followed by the value box: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct ControlsSlider {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl ControlsSlider {
    /// new returns Slider: the range filled in rail up to the value with a round thumb, followed by the value box.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for ControlsSlider {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ControlsSlider {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .gap(self.look.length("set-slider-gap"))
            .w_full()
            .min_w_0()
            .children(self.children)
    }
}

// generated:end controlsSlider

// generated:begin controlsSliderRange by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsSliderRange is the range of a Slider: a track in edge filled in rail up to the value, with a round thumb, a range of the state
/// that the caller keeps, which holds the bounds, the step and the value, on a track in edge filled in rail up to the value, with a thumb
/// in rail. It is the element of its name with the role slider.
#[derive(IntoElement)]
pub struct ControlsSliderRange {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::slider::SliderState>,
    label: SharedString,
    disabled: bool,
    look: FrameLook,
    change: Option<RangeChange>,
}

impl ControlsSliderRange {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::slider::SliderState>,
        label: impl Into<SharedString>,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            label: label.into(),
            disabled,
            look,
            change: None,
        }
    }

    /// on_change runs change with the value at each move of the range and with done at its release.
    pub fn on_change(mut self, change: RangeChange) -> Self {
        self.change = Some(change);
        self
    }
}

impl RenderOnce for ControlsSliderRange {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some(change) = self.change.clone() {
            crate::components::range_change(&self.state, change, window, cx);
        }
        let id = gpui_kit::ElementId::Name(self.name.clone());
        let focus = crate::components::part_focus_handle(id, !self.disabled, window, cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let ring = crate::components::part_focus(&self.look);
        let share = self.state.read(cx).percentage().end;
        let height = self.look.length("set-range-h");
        let radius = self.look.length("set-range-r");
        let thumb = self.look.length("set-range-thumb");
        // The thumb moves inside the track: its center runs from half its diameter after the start to half its diameter before the end.
        let range = gpui_kit::base::slider::Slider::new(&self.state)
            .disabled(self.disabled)
            .when(!self.disabled, |range| range.track_focus(&focus))
            .accessibility_label(self.label.clone())
            .flex_1()
            .min_w(self.look.length("set-range-min-w"))
            .h(height)
            .rounded(radius)
            .cursor_pointer()
            .when(self.disabled, |range| {
                range
                    .opacity(self.look.opacity("alpha-4"))
                    .cursor_not_allowed()
            })
            .when(ringed, |range| range.shadow(ring))
            .child(
                gpui_kit::base::slider::SliderTrack::new(&self.state)
                    .disabled(self.disabled)
                    .relative()
                    .size_full()
                    .px(thumb / 2.)
                    .rounded(radius)
                    .bg(self.look.palette.edge)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(gpui_kit::relative(share))
                            .rounded(radius)
                            .bg(self.look.palette.rail),
                    )
                    .child(
                        gpui_kit::base::slider::SliderIndicator::new(&self.state)
                            .relative()
                            .size_full()
                            .child(
                                gpui_kit::base::slider::SliderThumb::new(&self.state)
                                    .disabled(self.disabled)
                                    .absolute()
                                    .left(gpui_kit::relative(share))
                                    .ml(-thumb / 2.)
                                    .top((height - thumb) / 2.)
                                    .size(thumb)
                                    .rounded_full()
                                    .border(self.look.length("set-range-thumb-ring"))
                                    .border_color(self.look.palette.bg1)
                                    .bg(self.look.palette.rail)
                                    .shadow(crate::components::edge_ring(
                                        self.look.palette.rail,
                                        self.look.palette.bw,
                                    )),
                            ),
                    ),
            );
        let bound = Bound::new(self.binder, self.name, range)
            .role("slider")
            .focus(&focus)
            .disabled(self.disabled);
        match self.change {
            Some(change) if !self.disabled => bound.on_value(Rc::new(
                move |text: &str, window: &mut Window, cx: &mut App| {
                    if let Ok(value) = text.parse::<f32>() {
                        change(value, true, window, cx);
                    }
                },
            )),
            _ => bound,
        }
    }
}

// generated:end controlsSliderRange

// generated:begin controlsActivityDot by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

/// ControlsActivityDot is the activity dot of a layer tab chip, in the tone of activity.
#[derive(IntoElement)]
pub struct ControlsActivityDot {
    activity: SharedString,
    look: FrameLook,
}

impl ControlsActivityDot {
    pub fn new(activity: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            activity: activity.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for ControlsActivityDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = match self.activity.as_ref() {
            "attention" => self.look.palette.focus,
            "running" => self.look.palette.rail,
            "failed" => self.look.palette.fail,
            "idle" => self.look.palette.muted,
            _ => self.look.palette.muted,
        };
        let diameter = self.look.length("notice-dot-size");
        div().flex_none().size(diameter).rounded_full().bg(fill)
    }
}

// generated:end controlsActivityDot
