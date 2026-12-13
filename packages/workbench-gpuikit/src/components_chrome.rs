//! The title bar components of the gpuikit workbench: the bar of the window, the brand, the switches (the acts), the bell, the chip
//! of the settings tab, the button that adds a tab of a bar, the separator of the tools and the root of the window
//! ([window tools](../../../docs/spec/external-sidebars.md#window-tools)). Each length grows with the frame factor.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, ElementId, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, Keystroke, MouseButton, ParentElement, Pixels, Point, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window,
    base::{TextSelection, TextSelectionLayer, input::Copy},
    div,
    prelude::FluentBuilder,
    px, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, StackFont, Tipped},
    components_binder::Bound,
    declarations::declarations,
};

/// chrome_height returns the height of the first row: round(max(chrome-h, chrome-row-h × frame factor))
/// ([rendering](../../../docs/spec/text-size.md#rendering)).
pub fn chrome_height(look: &FrameLook) -> Pixels {
    let d = declarations();
    px(f32::from(d.length("chrome-h"))
        .max(f32::from(look.length("chrome-row-h")))
        .round())
}

/// SettingsChip is the chip of the settings tab beside the project tabs: the group ChromeSettingsChip of the open button, the gear and
/// the label, whose press brings the tab to the front, and the close control (docs/spec/components/menu.json). In front, the group and the
/// open button take the state active.
#[derive(IntoElement)]
pub struct SettingsChip {
    binder: Rc<Binder>,
    names: (SharedString, SharedString),
    label: SharedString,
    close_label: SharedString,
    front: bool,
    look: FrameLook,
    open: Option<Press>,
    close: Option<Press>,
}

impl SettingsChip {
    /// new returns the chip of the element name of names.0, whose close control has the element name names.1, with the label label
    /// and the label close_label of the close control.
    pub fn new(
        binder: &Rc<Binder>,
        names: (SharedString, SharedString),
        (label, close_label): (SharedString, SharedString),
        front: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            names,
            label,
            close_label,
            front,
            look,
            open: None,
            close: None,
        }
    }

    pub fn on_open(mut self, open: Press) -> Self {
        self.open = Some(open);
        self
    }

    pub fn on_close(mut self, close: Press) -> Self {
        self.close = Some(close);
        self
    }
}

impl RenderOnce for SettingsChip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (open_name, close_name) = self.names;
        let open = ChromeSettingsChipOpen::new(
            &self.binder,
            open_name,
            self.label,
            "settings",
            self.front,
            self.look,
        );
        let close = ChromeSettingsChipClose::new(
            &self.binder,
            close_name,
            self.close_label,
            "settings-close",
            self.look,
        );
        ChromeSettingsChip::new(self.front, self.look)
            .part(match self.open {
                Some(press) => open.on_press(press),
                None => open,
            })
            .part(match self.close {
                Some(press) => close.on_press(press),
                None => close,
            })
    }
}

// generated:begin chromeToolSeparator by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeToolSeparator is the thin line of the design .tb-sep between the side switches and the settings button of the title bar.
#[derive(IntoElement)]
pub struct ChromeToolSeparator {
    look: FrameLook,
}

impl ChromeToolSeparator {
    pub fn new(look: FrameLook) -> Self {
        Self { look }
    }
}

impl RenderOnce for ChromeToolSeparator {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .w(px(self.look.frame))
            .h(self.look.step("u-8"))
            .mx(self.look.step("u-2"))
            .bg(self.look.palette.line2)
    }
}

// generated:end chromeToolSeparator

/// Down is the handler that the pointer going down runs with the place in the window where it went down.
type Down = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

/// Release is the handler that the release of the left button runs.
type Release = Rc<dyn Fn(&mut Window, &mut App)>;

/// Up is the handler of the release of any button in a window: it gets the place of the release in the window and whether the
/// button is the primary one.
type Up = Rc<dyn Fn(Point<Pixels>, bool, &mut Window, &mut App)>;

/// WindowRoot is the root of a window: the column of the size size that holds the bar, the cards and the status bar, in the bg and
/// fg colors of the theme, which clips what leaves it, runs the handler of on_down when the pointer goes down in it, the handler of
/// on_up when a button rises in it and the handler of on_left_release when the left button rises in it.
#[derive(IntoElement)]
pub struct WindowRoot {
    size: (Pixels, Pixels),
    look: FrameLook,
    font: FontStack,
    children: Vec<AnyElement>,
    down: Option<Down>,
    release: Option<Release>,
    up: Option<Up>,
    keys: Option<(FocusHandle, Key)>,
}

/// Key is the handler of a key that reaches the root of a window: it gets the keystroke and whether a text input has the keyboard,
/// and returns whether it took the key.
type Key = Rc<dyn Fn(&Keystroke, bool, &mut Window, &mut App) -> bool>;

impl WindowRoot {
    /// new returns the root of a window of size in the look look, whose text takes the font stack font of the font setting unless
    /// a component sets its own, as the page sets `--font` on its body.
    pub fn new(size: (Pixels, Pixels), look: FrameLook, font: FontStack) -> Self {
        Self {
            size,
            look,
            font,
            children: Vec::new(),
            down: None,
            release: None,
            up: None,
            keys: None,
        }
    }

    /// on_key runs key with each key that the focused element and its key bindings leave, and with each key while no element has the
    /// keyboard, which focus then holds: the root takes the keyboard of a window in which no element holds it.
    pub fn on_key(
        mut self,
        focus: &FocusHandle,
        key: impl Fn(&Keystroke, bool, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.keys = Some((focus.clone(), Rc::new(key)));
        self
    }

    /// on_down runs down with the place in the window where the pointer goes down, before the element under the pointer handles it.
    pub fn on_down(
        mut self,
        down: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.down = Some(Rc::new(down));
        self
    }

    /// on_up runs up with the place in the window where a button rises and whether it is the primary button, before the elements
    /// under the pointer handle the release.
    pub fn on_up(
        mut self,
        up: impl Fn(Point<Pixels>, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.up = Some(Rc::new(up));
        self
    }

    /// on_left_release runs release when the left button rises in the window, before the elements under the pointer handle the
    /// release; a handler that needs what they changed defers its work.
    pub fn on_left_release(mut self, release: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.release = Some(Rc::new(release));
        self
    }

    /// part adds part as the next row of the root: a page composes the root through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl ParentElement for WindowRoot {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WindowRoot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // GPUI sends a key to the elements on the path of the focus, so the root holds the keyboard while no element holds it.
        if let Some((focus, _)) = &self.keys
            && window.focused(cx).is_none()
        {
            window.focus(focus, cx);
        }
        document_root(&self.look, &self.font)
            .w(self.size.0)
            .h(self.size.1)
            // The window holds the selection of its selectable texts (F1987-8.61): the text selection layer of gpui-base, and the copy
            // key that gpui_kit::init binds in the key context Root, which copies the selected text, as the Root of gpui-base does.
            .key_context("Root")
            .on_action(|_: &Copy, window, cx| {
                let text = TextSelection::selected_text(window, cx).trim().to_string();
                if text.is_empty() {
                    cx.propagate();
                    return;
                }
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            })
            .child(TextSelectionLayer)
            .when_some(self.down, |root, down| {
                root.capture_any_mouse_down(move |event, window, cx| {
                    down(event.position, window, cx)
                })
            })
            .when_some(self.release, |root, release| {
                root.capture_any_mouse_up(move |event, window, cx| {
                    if event.button == MouseButton::Left {
                        release(window, cx)
                    }
                })
            })
            .when_some(self.up, |root, up| {
                root.capture_any_mouse_up(move |event, window, cx| {
                    up(
                        event.position,
                        event.button == MouseButton::Left,
                        window,
                        cx,
                    )
                })
            })
            .when_some(self.keys, |root, (focus, key)| {
                root.track_focus(&focus)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        // The key context `Input` of gpui-base marks each element that takes text, the number field among them.
                        let typing = window
                            .context_stack()
                            .iter()
                            .any(|context| context.contains("Input"));
                        if key(&event.keystroke, typing, window, cx) {
                            cx.stop_propagation();
                        }
                    })
            })
            .children(self.children)
    }
}

// generated:begin chromeBrand by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeBrand is the logo of the workbench at the start of the title bar: the declared icon icon, an image of its own colors, at the text
/// size brand-logo-at-base in the mode color brand-text. It is the element of its name with the role button, and label is its name and its
/// tooltip.
#[derive(IntoElement)]
pub struct ChromeBrand {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeBrand {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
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

impl RenderOnce for ChromeBrand {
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
        let icon = match crate::components::ImageIcon::new(
            self.icon,
            format!("brand-text-{}", self.look.palette.mode),
            self.look.text("brand-logo-at-base"),
        ) {
            Ok(icon) => Some(icon),
            Err(error) => {
                self.binder.fail("workbench", error);
                None
            }
        };
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .tipped(self.label.clone(), self.look.look())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .children(icon);
        let bound = Bound::new(self.binder, self.name, button)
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

// generated:end chromeBrand

// generated:begin chromeAct by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeAct is an icon button of the title bar, the settings button: the declared icon icon at the named stroke act in the color fg2,
/// which the hover draws in fg and the background in bg4. It is the element of its name with the role button, and label is its name and its
/// tooltip.
#[derive(IntoElement)]
pub struct ChromeAct {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeAct {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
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

impl RenderOnce for ChromeAct {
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
        let background = self.look.palette.bg4;
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("act");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.step("r-2"))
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

// generated:end chromeAct

// generated:begin chromeSwitch by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeSwitch is a side switch of the title bar, pressed while its window sidebar shows: the declared icon icon at the named stroke act
/// in the color fg2, which the hover draws in fg and the background in bg4. It is the element of its name with the role button, and label
/// is its name and its tooltip.
#[derive(IntoElement)]
pub struct ChromeSwitch {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    pressed: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeSwitch {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        pressed: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            pressed,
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

impl RenderOnce for ChromeSwitch {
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
        let background = self.look.palette.bg4;
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("act");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.step("r-2"))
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
            .focus(&focus)
            .role("button")
            .checked(self.pressed)
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end chromeSwitch

// generated:begin chromeTools by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeTools is the group of tools at the end of the title bar: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ChromeTools {
    inbodyscreenhome: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ChromeTools {
    /// new returns the group of tools at the end of the title bar.
    pub fn new(inbodyscreenhome: bool, look: FrameLook) -> Self {
        Self {
            inbodyscreenhome,
            look,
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

impl ParentElement for ChromeTools {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ChromeTools {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-1"))
            .when(self.inbodyscreenhome, |row| row.ml_auto())
            .children(self.children)
    }
}

// generated:end chromeTools

// generated:begin chromeBell by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeBell is the bell at the end of the title bar, pressed while the notice center is open, which toggles the notice center and holds
/// the count of the unread notices over its corner: the declared icon icon at the named stroke act in the color fg2, which the hover draws
/// in fg and the background in bg4. It is the element of its name with the role button, and label is its name and its tooltip.
#[derive(IntoElement)]
pub struct ChromeBell {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    pressed: bool,
    look: FrameLook,
    press: Option<Press>,
    count: Option<gpui_kit::AnyElement>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeBell {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        pressed: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            pressed,
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            count: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    pub fn count(mut self, count: impl IntoElement) -> Self {
        self.count = Some(count.into_any_element());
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

impl RenderOnce for ChromeBell {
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
        let background = self.look.palette.bg4;
        let size = self.look.length("act-icon");
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .drawn("act");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.step("r-2"))
            .ml(self.look.step("u-1"))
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
            .child(icon)
            .when_some(self.count, |button, count| {
                let offset = self.look.length("notice-badge-offset");
                button.child(div().absolute().top(offset).right(offset).child(count))
            });
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .checked(self.pressed)
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end chromeBell

// generated:begin chromeBellCount by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeBellCount is the count of the unread notices over the corner of the bell, in focus, or in the error color while a warning or an
/// error is unread, showing text in the color bg, in the tone of tone. It is no element.
#[derive(IntoElement)]
pub struct ChromeBellCount {
    tone: SharedString,
    text: SharedString,
    look: FrameLook,
}

impl ChromeBellCount {
    pub fn new(
        tone: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            tone: tone.into(),
            text: text.into(),
            look,
        }
    }
}

impl ChromeBellCount {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = match self.tone.as_ref() {
            "problem" => self.look.palette.no,
            _ => self.look.palette.focus,
        };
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
            .text_color(self.look.palette.bg)
            .pr(self.look.length("toast-more-pad-x"))
            .pl(self.look.length("toast-more-pad-x"))
            .min_w(self.look.length("notice-badge-min"))
            .h(self.look.length("notice-badge-min"))
            .line_height(self.look.length("notice-badge-min"))
            .flex()
            .justify_center()
            .rounded(self.look.length("notice-badge-radius"))
            .bg(fill)
            .child(self.text)
    }
}

impl RenderOnce for ChromeBellCount {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end chromeBellCount
// generated:begin chromeSettingsChip by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeSettingsChip is the group of the settings tab chip beside the project tabs, framed while the settings tab is in front: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct ChromeSettingsChip {
    active: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ChromeSettingsChip {
    /// new returns the group of the settings tab chip beside the project tabs, framed while the settings tab is in front.
    pub fn new(active: bool, look: FrameLook) -> Self {
        Self {
            active,
            look,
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

impl ParentElement for ChromeSettingsChip {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ChromeSettingsChip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .pr(self.look.step("u-1"))
            .rounded(self.look.step("r-2"))
            .when(self.active, |row| {
                row.bg(p.bg4).border(p.bw).border_color(p.line2)
            })
            .children(self.children)
    }
}

// generated:end chromeSettingsChip
// generated:begin chromeSettingsChipOpen by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

use gpui_kit::base::TestTextExt as _;
/// ChromeSettingsChipOpen is the open button of the settings tab chip, the gear and its label, in fg while the tab is in front, showing
/// label in the color fg2. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct ChromeSettingsChipOpen {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    active: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeSettingsChipOpen {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        active: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            active,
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

impl ChromeSettingsChipOpen {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.label).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let mut color = self.look.palette.fg2;
        if self.active {
            color = self.look.palette.fg;
        }
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(self.look.step("u-3"))
            .text_size(px(self.look.size * self.look.frame))
            .letter_spacing(
                px(self.look.size * self.look.frame) * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(px(self.look.size * self.look.frame)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .pr(self.look.step("u-6"))
            .pl(self.look.step("u-6"))
            .rounded(self.look.step("r-2"))
            .h(self.look.step("line-base") + self.look.step("u-1") * 2.)
            .border(self.look.palette.bw)
            .border_color(crate::components::transparent())
            .when(self.active, |button| {
                button.text_color(self.look.palette.fg)
            })
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                crate::components::Icon::new(self.icon.clone(), self.look.length("act-icon"))
                    .text_color(color)
                    .drawn("act"),
            )
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.step("size-control"))
                    .letter_spacing(
                        self.look.step("size-control")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.step("line-control"))
                    .font_weight(self.look.weight("weight-regular"))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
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

impl RenderOnce for ChromeSettingsChipOpen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end chromeSettingsChipOpen
// generated:begin chromeSettingsChipClose by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeSettingsChipClose is the close button of the settings tab chip: the declared icon icon at the named stroke design in the color
/// fg3, which the hover draws in fg and the background in line2. It is the element of its name with the role button, and label is its name
/// and its tooltip.
#[derive(IntoElement)]
pub struct ChromeSettingsChipClose {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeSettingsChipClose {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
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

impl RenderOnce for ChromeSettingsChipClose {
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
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/hover", self.name).into()),
            window,
            cx,
        );
        let color = if hover {
            self.look.palette.fg
        } else {
            self.look.palette.fg3
        };
        let background = self.look.palette.line2;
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
            .w((self.look.step("size-control") + self.look.step("u-2") * 2.).round())
            .h((self.look.step("size-control") + self.look.step("u-2") * 2.).round())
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

// generated:end chromeSettingsChipClose
// generated:begin chromeBarAdd by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeBarAdd is the add button + at the end of a tab strip or of the column of the projects, showing text in the color muted, which the
/// hover draws the background in bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct ChromeBarAdd {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    place: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl ChromeBarAdd {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        place: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            place: crate::components::choice_or(
                "chromeBarAdd",
                "place",
                place.into(),
                "project",
                &["project", "space", "column"],
            ),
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

impl ChromeBarAdd {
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
        let hover_background = self.look.palette.bg4;
        let button = crate::components::accessible(div().id(id), "button", self.text.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.step("size-title"))
            .letter_spacing(
                self.look.step("size-title") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-title"))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.muted)
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-4"))
            .rounded(self.look.length("bar-tab-radius"))
            .flex()
            .items_center()
            .justify_center()
            .hover(move |style| style.bg(hover_background))
            .when(&*self.place == "project", |button| {
                button.h(self.look.length("project-chip-h"))
            })
            .when(&*self.place == "space", |button| {
                button.h(self.look.length("space-tab-h"))
            })
            .when(&*self.place == "column", |button| {
                button.h(self.look.length("project-tab-add-h")).w_full()
            })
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

impl RenderOnce for ChromeBarAdd {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end chromeBarAdd
// generated:begin chromeBar by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ChromeBar is the title bar of the window, a band of the card color with its edge under it: the brand, then the project tabs, the
/// settings tab chip and the tools, which moves the window and keeps the room of the window controls at its start: a row in card, recorded
/// as the element of its name with the role group. Its children are its items.
#[derive(IntoElement)]
pub struct ChromeBar {
    binder: Rc<Binder>,
    name: SharedString,
    height: Pixels,
    controls: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    brand: Vec<gpui_kit::AnyElement>,
}

impl ChromeBar {
    /// new returns the title bar of the window, a band of the card color with its edge under it: the brand, then the project tabs, the settings tab chip and the tools, which moves the window and keeps the room of the window controls at its start of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        height: Pixels,
        controls: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            height,
            controls,
            look: look.unframed(),
            children: Vec::new(),
            brand: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// brand adds part as the next part of the brand of the row.
    pub fn brand(mut self, part: impl IntoElement) -> Self {
        self.brand.push(part.into_any_element());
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

impl ParentElement for ChromeBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ChromeBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.name.clone())
            .flex()
            .items_center()
            .flex_none()
            .h(self.height)
            .gap(self.look.step("u-6"))
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-6") + self.controls)
            .w_full()
            .window_control_area(gpui_kit::WindowControlArea::Drag)
            .bg(p.card)
            .border_b(p.bw)
            .border_color(p.edge)
            .child(
                div()
                    .flex()
                    .mr(self.look.step("u-1"))
                    .flex_none()
                    .children(self.brand),
            )
            .children(self.children);
        Bound::new(self.binder, self.name, row).role("group")
    }
}

// generated:end chromeBar

// generated:begin pickerLayer by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// PickerLayer is the popover card of a picker layer, its question over its items, at most picker-max-h high at the frame factor: a row in
/// card, recorded as the element of its name with the role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct PickerLayer {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    grouped: bool,
    inplanegutter: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl PickerLayer {
    /// new returns the popover card of a picker layer, its question over its items, at most picker-max-h high at the frame factor of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        grouped: bool,
        inplanegutter: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            grouped,
            inplanegutter,
            look,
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

impl ParentElement for PickerLayer {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PickerLayer {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .max_h(self.look.length("picker-max-h"))
            .pt(self.look.step("u-2"))
            .pr(self.look.step("u-2"))
            .pb(self.look.step("u-2"))
            .pl(self.look.step("u-2"))
            .min_w(self.look.step("w-picker-min"))
            .max_w(self.look.step("w-picker"))
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.radius_ratio("r-sm-ratio"))
            .line_height(gpui_kit::relative(d.number("line-height")))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("picker-shadow-alpha")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.step("u-6")),
                blur_radius: self.look.step("u-16"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .when(self.grouped, |row| {
                row.max_w(self.look.step("w-picker-grouped")).max_h(
                    self.look
                        .length("picker-grouped-max-h")
                        .min(window.viewport_size().height - self.look.step("u-12")),
                )
            })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label)
    }
}

// generated:end pickerLayer

// generated:begin dialogBackdrop by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// DialogBackdrop is the backdrop of an open dialog over the whole window, the title bar included, under the error toasts, which takes
/// every pointer under the dialog and blurs the window by scrim-blur: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct DialogBackdrop {
    children: Vec<gpui_kit::AnyElement>,
}

impl DialogBackdrop {
    /// new returns the backdrop of an open dialog over the whole window, the title bar included, under the error toasts, which takes every pointer under the dialog and blurs the window by scrim-blur.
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

impl ParentElement for DialogBackdrop {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DialogBackdrop {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .children(self.children)
    }
}

// generated:end dialogBackdrop
// generated:begin documentRoot by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// document_root returns the document of a workbench window, the root that holds every other part: a column in bg with the text in fg in
/// the font stack font of the font setting, whose texts keep every word whole, as the page's body and the document of mygo do, and which
/// clips what leaves it; the caller gives it its size and its children.
pub fn document_root(look: &FrameLook, font: &FontStack) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(look.palette.bg)
        .text_color(look.palette.fg)
        .stack_font(font)
        .word_break_keep_all()
}

// generated:end documentRoot
// generated:begin dialogSeat by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// DIALOG_SEAT_LAYER is the layer of the seat of a plugin dialog or a modal surface, the content of the window below the title bar over
/// every other surface, dialog-seat-z.
pub const DIALOG_SEAT_LAYER: u8 = 30;

/// dialog_seat returns the frame (x, y, w, h) of the seat of a plugin dialog or a modal surface, the content of the window below the title
/// bar over every other surface: the content of a window of width by height below its title bar of row high.
pub fn dialog_seat(row: f64, width: f64, height: f64) -> (f64, f64, f64, f64) {
    (0., row, width, (height - row).max(0.))
}

// generated:end dialogSeat
// generated:begin layerSeat by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// LAYER_SEAT_LAYER is the layer of the seat of a layer of the plane, at the frame of the layer over the cards and under a dialog,
/// layer-seat-z.
pub const LAYER_SEAT_LAYER: u8 = 20;

// generated:end layerSeat

// generated:begin appBackground by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// AppBackground is the background of the window in bg, over the whole body behind every part, which the compositor cuts the native
/// surfaces out of, placed by its caller at its rectangle in the stage.
#[derive(IntoElement)]
pub struct AppBackground {
    rect: Bounds<Pixels>,
    look: FrameLook,
}

impl AppBackground {
    /// new returns the background of the window in bg, over the whole body behind every part, which the compositor cuts the native surfaces
    /// out of at rect in the stage.
    pub fn new(rect: Bounds<Pixels>, look: FrameLook) -> Self {
        Self { rect, look }
    }
}

impl RenderOnce for AppBackground {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let fill = self.look.palette.bg;
        div()
            .absolute()
            .left(self.rect.origin.x)
            .top(self.rect.origin.y)
            .w(self.rect.size.width)
            .h(self.rect.size.height)
            .bg(fill)
    }
}

// generated:end appBackground

// generated:begin pickerHead by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// PickerHead is the question line at the top of a picker layer, in the caption size spaced by the tracking of a section, showing text in
/// the color muted. It is no element.
#[derive(IntoElement)]
pub struct PickerHead {
    text: SharedString,
    look: FrameLook,
}

impl PickerHead {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look,
        }
    }
}

impl PickerHead {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("section-tracking", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .pt(self.look.step("u-2"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-3"))
            .pl(self.look.step("u-4"))
            .child(self.text)
    }
}

impl RenderOnce for PickerHead {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end pickerHead
// generated:begin pickerGroup by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// PickerGroup is the heading of a group of the picker, the map of its plane and its name at the depth of the group: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct PickerGroup {
    binder: Rc<Binder>,
    group: SharedString,
    label: SharedString,
    plane: Option<SharedString>,
    depth: u32,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl PickerGroup {
    /// new returns the heading of a group of the picker, the map of its plane and its name at the depth of the group.
    pub fn new(
        binder: &Rc<Binder>,
        group: impl Into<SharedString>,
        label: impl Into<SharedString>,
        plane: Option<SharedString>,
        depth: u32,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            group: group.into(),
            label: label.into(),
            plane,
            depth,
            look,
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

impl ParentElement for PickerGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PickerGroup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .pt(self.look.step("u-3"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-2"))
            .pl(self.look.step("u-4") + self.look.step("u-6") * self.depth as f32)
            .w_full()
            .child(
                Bound::new(
                    self.binder.clone(),
                    "core.picker.group-icon",
                    div()
                        .w(self.look.step("u-12"))
                        .h(self.look.step("size-lead"))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(self.plane.clone(), |slot, path| {
                            slot.child(
                                svg()
                                    .path(path)
                                    .w(self.look.step("u-12"))
                                    .h(self.look.step("size-lead"))
                                    .text_color(self.look.palette.muted),
                            )
                        }),
                )
                .item(self.group.clone()),
            )
            .child(
                Bound::new(
                    self.binder.clone(),
                    "core.picker.group-name",
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(self.look.step("size-small"))
                        .letter_spacing(
                            self.look.step("size-small")
                                * declarations().unit("letter-spacing", "em"),
                        )
                        .line_height(self.look.step("line-small"))
                        .font_weight(self.look.weight("weight-regular"))
                        .stack_font(&self.look.palette.font_token("font"))
                        .text_color(self.look.palette.muted)
                        .child(self.label.clone())
                        .test_text(self.label.clone()),
                )
                .item(self.group.clone())
                .text(self.label.clone()),
            )
            .children(self.children)
    }
}

// generated:end pickerGroup

// generated:begin pickerItem by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// PickerItem is an item of the picker: its icon, its name and its mark at the end of the row, at the depth of its group, showing label in
/// the color fg, which the hover draws the background in bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct PickerItem {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    label: SharedString,
    mark: SharedString,
    icon: Option<SharedString>,
    active: bool,
    highlighted: bool,
    grouped: bool,
    depth: u32,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    focus: Option<FocusHandle>,
}

impl PickerItem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        mark: impl Into<SharedString>,
        icon: Option<SharedString>,
        active: bool,
        highlighted: bool,
        grouped: bool,
        depth: u32,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            label: label.into(),
            mark: mark.into(),
            icon,
            active,
            highlighted,
            grouped,
            depth,
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            focus: None,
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

    pub fn focus(mut self, focus: FocusHandle) -> Self {
        self.focus = Some(focus);
        self
    }
}

impl PickerItem {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let focus = self
            .focus
            .clone()
            // default: a button that its caller gives no focus handle tracks a handle of its own.
            .unwrap_or_else(|| crate::components::part_focus_handle(id.clone(), true, window, cx));
        let hover_background = self.look.palette.bg4;
        let highlighted_hover_background = self.look.palette.bg4;
        let active_hover_background = self.look.palette.acc_soft;
        let highlighted_over = self.highlighted;
        let active_over = self.active;
        let slot = if self.grouped {
            self.look.step("u-12")
        } else {
            self.look.step("size-lead")
        };
        let color = self.look.palette.fg;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .text_size(px(self.look.size * self.look.frame))
            .letter_spacing(
                px(self.look.size * self.look.frame) * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(px(self.look.size * self.look.frame)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .pt(self.look.step("u-3"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-3"))
            .pl(self.look.step("u-4") + self.look.step("u-6") * self.depth as f32)
            .w_full()
            .rounded(self.look.step("r-2"))
            .hover(move |mut style| {
                style = style.bg(hover_background);
                if highlighted_over {
                    style = style.bg(highlighted_hover_background);
                }
                if active_over {
                    style = style.bg(active_hover_background);
                }
                style
            })
            .when(self.highlighted, |button| button.bg(self.look.palette.bg4))
            .when(self.active, |button| button.bg(self.look.palette.acc_soft))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                Bound::new(
                    self.binder.clone(),
                    "core.picker.item-icon",
                    div()
                        .w(slot)
                        .h(self.look.step("size-lead"))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(self.icon.clone(), |slot, path| {
                            slot.child(
                                svg()
                                    .path(path)
                                    .w(self.look.step("size-lead"))
                                    .h(self.look.step("size-lead"))
                                    .text_color(color),
                            )
                        }),
                )
                .item(self.key.clone()),
            )
            .child(
                Bound::new(
                    self.binder.clone(),
                    "core.picker.item-name",
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(self.look.text("text-control-at-base"))
                        .letter_spacing(
                            self.look.text("text-control-at-base")
                                * declarations().unit("letter-spacing", "em"),
                        )
                        .line_height(self.look.line(self.look.text("text-control-at-base")))
                        .font_weight(self.look.weight("weight-regular"))
                        .stack_font(&self.look.palette.font_token("font"))
                        .child(self.label.clone()),
                )
                .item(self.key.clone())
                .text(self.label.clone()),
            )
            .child(
                div()
                    .ml_auto()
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
                    .pl(self.look.step("u-4"))
                    .child(self.mark.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.key.clone())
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

impl RenderOnce for PickerItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end pickerItem
// generated:begin workArea by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// WorkArea is the work area below the title bar: the settings tab and the work screen, beside the columns of the project tabs: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct WorkArea {
    inbodyscreenhome: bool,
    children: Vec<gpui_kit::AnyElement>,
}

impl WorkArea {
    /// new returns the work area below the title bar: the settings tab and the work screen, beside the columns of the project tabs.
    pub fn new(inbodyscreenhome: bool, _look: FrameLook) -> Self {
        Self {
            inbodyscreenhome,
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

impl ParentElement for WorkArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WorkArea {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_auto()
            .min_h_0()
            .when(self.inbodyscreenhome, |row| row.hidden())
            .children(self.children)
    }
}

// generated:end workArea

// generated:begin workScreen by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// WorkScreen is the work screen: the space tabs, the stage of the plane and the row of the project tabs, stacked, over which the closed
/// settings hint is placed: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct WorkScreen {
    children: Vec<gpui_kit::AnyElement>,
}

impl WorkScreen {
    /// new returns the work screen: the space tabs, the stage of the plane and the row of the project tabs, stacked, over which the closed settings hint is placed.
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

impl ParentElement for WorkScreen {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WorkScreen {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .relative()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end workScreen

// generated:begin surfaceModuleHost by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// surfaceModuleHost is the host of the view of a surface in its slot: gpuikit draws no element of it; it places the native view of the
// surface at its slot and sends the view the text factor of the card, which the page writes as the zoom of the host.

// generated:end surfaceModuleHost

// generated:begin projectTabs by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// ProjectTabs is the row of the project tabs in the title bar, as high as the chrome row less its block padding, which clips the tabs it
/// has no room for: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct ProjectTabs {
    inbodyscreenhome: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ProjectTabs {
    /// new returns the row of the project tabs in the title bar, as high as the chrome row less its block padding, which clips the tabs it has no room for.
    pub fn new(inbodyscreenhome: bool, look: FrameLook) -> Self {
        Self {
            inbodyscreenhome,
            look,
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

impl ParentElement for ProjectTabs {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ProjectTabs {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .relative()
            .overflow_hidden()
            .h(self.look.length("chrome-row-h"))
            .gap(self.look.length("tabs-gap"))
            .pt(self.look.length("tabs-pad"))
            .pb(self.look.length("tabs-pad"))
            .items_stretch()
            .flex_auto()
            .min_w_0()
            .self_center()
            .when(self.inbodyscreenhome, |row| row.hidden())
            .children(self.children)
    }
}

// generated:end projectTabs



// generated:begin topLayerCopy by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// TopLayerCopy is a copy of a part of the main page in the layer document of the top layer, at the box of the part, in its classes and
/// with its markup: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct TopLayerCopy {
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
    children: Vec<gpui_kit::AnyElement>,
}

impl TopLayerCopy {
    /// new returns a copy of a part of the main page in the layer document of the top layer, at the box of the part, in its classes and with its markup.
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

impl ParentElement for TopLayerCopy {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TopLayerCopy {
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

// generated:end topLayerCopy

// generated:begin topLayerSheet by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// TopLayerSheet is the style sheet of the layer document of the top layer, which holds the rules of the main page: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct TopLayerSheet {
    children: Vec<gpui_kit::AnyElement>,
}

impl TopLayerSheet {
    /// new returns the style sheet of the layer document of the top layer, which holds the rules of the main page.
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

impl ParentElement for TopLayerSheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TopLayerSheet {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().children(self.children)
    }
}

// generated:end topLayerSheet
// generated:begin tooltipFrame by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// TooltipFrame is the frame of the tooltip of an element, the floating surface of the design (.set-pop) around the text of the tooltip:
/// one line for each line of the text in fg at the small text size, inside the padding u-2 above and below and u-4 at the sides: a row of
/// no element name. Its children are its items.
#[derive(IntoElement)]
pub struct TooltipFrame {
    text: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl TooltipFrame {
    /// new returns the frame of the tooltip of an element, the floating surface of the design (.set-pop) around the text of the tooltip: one line for each line of the text in fg at the small text size, inside the padding u-2 above and below and u-4 at the sides.
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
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

impl ParentElement for TooltipFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TooltipFrame {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .pt(self.look.step("u-2"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-2"))
            .pl(self.look.step("u-4"))
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-pop-r"))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("set-pop-shadow-opacity")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("set-pop-shadow-y")),
                blur_radius: self.look.length("set-pop-shadow-blur"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-small-at-base"))
                    .letter_spacing(
                        self.look.text("text-small-at-base")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(
                        self.look.text("text-small-at-base")
                            * declarations().number("line-height-tight"),
                    )
                    .font_weight(self.look.weight("weight-regular"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .text_color(self.look.palette.fg)
                    .child(self.text.clone())
                    .test_text(self.text.clone()),
            )
            .children(self.children)
    }
}

// generated:end tooltipFrame

// generated:begin pickerList by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

/// PickerList is the list of the items of the picker under its question, which scrolls while the question stays: a row of no element name.
/// Its children are its items.
#[derive(IntoElement)]
pub struct PickerList {
    children: Vec<gpui_kit::AnyElement>,
}

impl PickerList {
    /// new returns the list of the items of the picker under its question, which scrolls while the question stays.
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

impl ParentElement for PickerList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PickerList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().children(self.children)
    }
}

// generated:end pickerList
