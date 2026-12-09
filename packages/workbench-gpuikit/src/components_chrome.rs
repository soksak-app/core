//! The title bar components of the gpuikit workbench: the bar of the window, the brand, the switches (the acts), the bell, the chip
//! of the settings tab, the button that adds a tab of a bar, the separator of the tools and the root of the window
//! ([window tools](../../../docs/spec/external-sidebars.md#window-tools)). Each length grows with the frame factor.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    Keystroke, MouseButton, ParentElement, Pixels, Point, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Toggled, Window, WindowControlArea, base::Button, div,
    prelude::FluentBuilder, px,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Icon, StackFont, Tipped, hovered, mix, transparent},
    components_binder::Bound,
    components_tabs::TabKind,
    declarations::declarations,
};

/// act_color returns the color of the icon or the text of a switch of the title bar: fg2 at rest and fg while the pointer stands on
/// it. The on state keeps fg2, as the cascade of the design draws it.
pub fn act_color(look: &FrameLook, hover: bool) -> Rgba {
    if hover {
        look.palette.fg
    } else {
        look.palette.fg2
    }
}

/// chrome_height returns the height of the first row: round(max(chrome-h, chrome-row-h × frame factor))
/// ([rendering](../../../docs/spec/text-size.md#rendering)).
pub fn chrome_height(look: &FrameLook) -> Pixels {
    let d = declarations();
    px(f32::from(d.length("chrome-h"))
        .max(f32::from(look.length("chrome-row-h")))
        .round())
}

/// pressed returns the click listener that runs press.
fn pressed(
    press: Option<Press>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        if let Some(press) = press.as_ref() {
            press(window, cx);
        }
    }
}

/// bound records element as the element name with the role button, the text text that it draws and the press press; an element
/// without a press does not act.
fn bound(
    binder: Rc<Binder>,
    name: SharedString,
    element: impl IntoElement + Styled,
    text: impl Into<String>,
    press: Option<Press>,
) -> Bound {
    let bound = Bound::new(binder, name, element)
        .role("button")
        .text(text)
        .disabled(press.is_none());
    match press {
        Some(press) => bound.on_press(press),
        None => bound,
    }
}

/// Act is an icon switch of the title bar: the declared icon in its box at the named stroke act in a button of act-w by act-h,
/// which fg mixed at inset-mix fills while the pointer stands on it. A badge, such as the count of the bell, stands over its corner.
/// Its title is its label, and a switch reports its on state as toggled, as the `.act` of the page workbench carries its title and
/// its `data-on`; the on state keeps the color of [`act_color`].
#[derive(IntoElement)]
pub struct Act {
    binder: Rc<Binder>,
    name: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    badge: Option<(AnyElement, SharedString)>,
    title: SharedString,
    on: Option<bool>,
}

impl Act {
    /// new returns the switch of the element name name with the declared icon icon.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            icon: icon.into(),
            look,
            press: None,
            badge: None,
            title: SharedString::default(),
            on: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// title sets the label of the act, the title of the `.act` of the page workbench.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// on makes the act a switch in the state on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// badge stands badge, which shows the text text, over the corner of the act.
    fn badge(mut self, badge: impl IntoElement, text: SharedString) -> Self {
        self.badge = Some((badge.into_any_element(), text));
        self
    }
}

impl RenderOnce for Act {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = self.look;
        let (hover, on_hover) = hovered(
            ElementId::Name(format!("{}/hover", self.name).into()),
            window,
            cx,
        );
        let act = Button::new(ElementId::Name(self.name.clone()))
            .when(!self.title.is_empty(), |act| {
                act.accessibility_label(self.title.clone())
            })
            .when_some(self.on, |act, on| {
                act.aria_toggled(if on { Toggled::True } else { Toggled::False })
            })
            .relative()
            .flex_none()
            .w(look.length("act-w"))
            .h(look.length("act-h"))
            .rounded(look.radius_small())
            .when(hover, |act| {
                act.bg(mix(
                    look.palette.fg,
                    declarations().share("inset-mix"),
                    transparent(),
                ))
            })
            .on_hover(on_hover)
            .on_click(pressed(self.press.clone()))
            .child(
                Icon::new(self.icon, look.length("act-icon"), act_color(&look, hover)).drawn("act"),
            );
        let (act, text) = match self.badge {
            Some((badge, text)) => (act.child(badge), text),
            None => (act, SharedString::default()),
        };
        bound(self.binder, self.name, act, text, self.press)
    }
}

/// Bell is the bell of the title bar: an act with the icon bell and, while notices are unread, their count in the error color while
/// an unread warning or error exists, else in the focus color ([bell](../../../docs/spec/notifications.md#bell)). Its label names the
/// notice center and the count of the unread notices, and it is on while the notice center is open.
#[derive(IntoElement)]
pub struct Bell {
    binder: Rc<Binder>,
    name: SharedString,
    unread: usize,
    problems: bool,
    look: FrameLook,
    press: Option<Press>,
    open: bool,
}

impl Bell {
    /// new returns the bell of the element name name with unread unread notices, of which problems tells whether one is a warning or
    /// an error.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        (unread, problems): (usize, bool),
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            unread,
            problems,
            look,
            press: None,
            open: false,
        }
    }

    /// open sets whether the notice center is open, the on state of the bell.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for Bell {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let look = self.look;
        let title = match self.unread {
            0 => "알림 센터".to_string(),
            unread => format!("알림 센터, 읽지 않음 {unread}개"),
        };
        let act = Act::new(&self.binder, self.name, "bell", look)
            .title(title)
            .on(self.open);
        let act = match self.press {
            Some(press) => act.on_press(press),
            None => act,
        };
        if self.unread == 0 {
            return act;
        }
        // The count is the badge ChromeBellCount of the spec, in the tone problem while an unread notice is a warning or an error; its
        // place over the corner of the bell stays here.
        let count = SharedString::from(self.unread.to_string());
        let tone = if self.problems { "problem" } else { "" };
        act.badge(
            div()
                .absolute()
                .top_0()
                .right_0()
                .child(ChromeBellCount::new(tone, count.clone(), look)),
            count,
        )
    }
}

/// SettingsChip is the chip of the settings tab beside the project tabs: the gear and the label, whose press brings the tab to the
/// front, and the close control. In front, the chip and its close control stand in one group of bg4 with the border line2.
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = self.look;
        let p = look.palette;
        let ink = if self.front { p.fg } else { p.fg2 };
        let (open_name, close_name) = self.names;
        let chip = div()
            .id(ElementId::Name(open_name.clone()))
            .flex()
            .items_center()
            .flex_none()
            // A line of the base text with u-1 above and below it (heightOf of scale.js).
            .h(look.step("line-base") + look.step("u-1") * 2.)
            .px(look.step("u-6"))
            .gap(look.step("u-3"))
            .rounded(look.radius_small())
            .border(p.bw)
            .border_color(transparent())
            .on_click(pressed(self.open.clone()))
            .child(Icon::new("settings", look.length("act-icon"), ink).drawn("act"))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_size(look.text("text-control-at-base"))
                    .text_color(ink)
                    .child(self.label.clone()),
            );
        let (hover, on_hover) = hovered(
            ElementId::Name(format!("{close_name}/hover").into()),
            window,
            cx,
        );
        // The icon box of size-control with u-2 on each side (iconBoxOf of scale.js).
        let side = look.step("size-control") + look.step("u-2") * 2.;
        let closing = div()
            .id(ElementId::Name(close_name.clone()))
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(side)
            .mr(look.step("u-1"))
            .aria_label(self.close_label.clone())
            .rounded(look.length("set-r-in"))
            .when(hover, |closing| closing.bg(p.line2))
            .on_hover(on_hover)
            .on_click(pressed(self.close.clone()))
            .child(Icon::new(
                "settings-close",
                look.length("set-menu-icon"),
                if hover { p.fg } else { p.fg3 },
            ));
        div()
            .flex()
            .items_center()
            .flex_none()
            .ml(look.length("u-4"))
            .when(self.front, |group| {
                group
                    .bg(p.bg4)
                    .border(p.bw)
                    .border_color(p.line2)
                    .rounded(look.radius_small())
            })
            .child(bound(
                self.binder.clone(),
                open_name,
                chip,
                self.label,
                self.open,
            ))
            .child(bound(self.binder, close_name, closing, "", self.close))
    }
}

/// BarAdd is the button that adds a tab of a bar, which has no chip until the pointer stands on it: as high as a tab of its bar, with
/// the mark + in the muted color.
#[derive(IntoElement)]
pub struct BarAdd {
    binder: Rc<Binder>,
    name: SharedString,
    kind: TabKind,
    look: FrameLook,
    press: Option<Press>,
}

impl BarAdd {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        kind: TabKind,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            kind,
            look,
            press: None,
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for BarAdd {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let look = self.look;
        let p = look.palette;
        let high = match self.kind {
            TabKind::Project => look.length("project-chip-h"),
            TabKind::Space => look.length("space-tab-h"),
        };
        let add = div()
            .id(ElementId::Name(self.name.clone()))
            .flex()
            .items_center()
            .flex_none()
            .h(high)
            .px(look.step("u-4"))
            .rounded(look.radius_small())
            .text_size(look.step("size-title"))
            .text_color(p.muted)
            .hover(move |style| {
                style.bg(mix(
                    p.fg,
                    declarations().share("chip-hover-mix"),
                    transparent(),
                ))
            })
            .on_click(pressed(self.press.clone()))
            .child("+");
        bound(self.binder, self.name, add, "+", self.press)
    }
}

/// ToolSeparator is the separator of the tools of the title bar: one point wide, the step u-8 high in line2, with u-2 on both
/// sides.
#[derive(IntoElement)]
pub struct ToolSeparator {
    look: FrameLook,
}

impl ToolSeparator {
    pub fn new(look: FrameLook) -> Self {
        Self { look }
    }
}

impl RenderOnce for ToolSeparator {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let look = self.look;
        div()
            .flex_none()
            .w(px(look.frame))
            .h(look.step("u-8"))
            .mx(look.step("u-2"))
            .bg(look.palette.line2)
    }
}

/// ChromeBar is the bar of the window, a band of the card color with its edge under it: the brand, the tabs of the projects, which
/// take the room that is left, the chip of the settings tab and the tools. The bar moves the window, and the controls of the window
/// keep controls_width at its start. It is the element of its name with the role group.
#[derive(IntoElement)]
pub struct ChromeBar {
    binder: Rc<Binder>,
    name: SharedString,
    width: Pixels,
    controls_width: Pixels,
    look: FrameLook,
    brand: Option<AnyElement>,
    tabs: Vec<AnyElement>,
    chip: Option<AnyElement>,
    tools: Vec<AnyElement>,
}

impl ChromeBar {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        (width, controls_width): (Pixels, Pixels),
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            width,
            controls_width,
            look,
            brand: None,
            tabs: Vec::new(),
            chip: None,
            tools: Vec::new(),
        }
    }

    pub fn brand(mut self, brand: impl IntoElement) -> Self {
        self.brand = Some(brand.into_any_element());
        self
    }

    pub fn tab(mut self, tab: impl IntoElement) -> Self {
        self.tabs.push(tab.into_any_element());
        self
    }

    pub fn chip(mut self, chip: impl IntoElement) -> Self {
        self.chip = Some(chip.into_any_element());
        self
    }

    pub fn tool(mut self, tool: impl IntoElement) -> Self {
        self.tools.push(tool.into_any_element());
        self
    }
}

impl RenderOnce for ChromeBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let look = self.look;
        let p = look.palette;
        let bar = div()
            .id(ElementId::Name(self.name.clone()))
            .flex()
            .items_center()
            .flex_none()
            .w(self.width)
            .h(chrome_height(&look))
            .pl(d.length("u-6") + self.controls_width)
            .pr(d.length("u-4"))
            .gap(d.length("u-6"))
            .bg(p.card)
            .border_b(p.bw)
            .border_color(p.edge)
            .window_control_area(WindowControlArea::Drag)
            // The brand is ChromeBrand of docs/spec/components/menu.json; its margin is the place of the bar.
            .children(
                self.brand
                    .map(|brand| div().flex_none().mr(look.step("u-1")).child(brand)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap(look.length("tabs-gap"))
                    .children(self.tabs),
            )
            .children(self.chip)
            .child(ChromeTools::new(look).children(self.tools));
        Bound::new(self.binder, self.name, bar).role("group")
    }
}

/// Down is the handler that the pointer going down runs with the place in the window where it went down.
type Down = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

/// Release is the handler that the release of the left button runs.
type Release = Rc<dyn Fn(&mut Window, &mut App)>;

/// WindowRoot is the root of a window: the column of the size size that holds the bar, the cards and the status bar, in the bg and
/// fg colors of the theme, which clips what leaves it, runs the handler of on_down when the pointer goes down in it and the handler
/// of on_left_release when the left button rises in it.
#[derive(IntoElement)]
pub struct WindowRoot {
    size: (Pixels, Pixels),
    look: FrameLook,
    font: FontStack,
    children: Vec<AnyElement>,
    down: Option<Down>,
    release: Option<Release>,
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
        let p = self.look.palette;
        // GPUI sends a key to the elements on the path of the focus, so the root holds the keyboard while no element holds it.
        if let Some((focus, _)) = &self.keys
            && window.focused(cx).is_none()
        {
            window.focus(focus, cx);
        }
        div()
            .flex()
            .flex_col()
            .w(self.size.0)
            .h(self.size.1)
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.fg)
            .stack_font(&self.font)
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for ChromeBrand {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .tipped(self.label.clone(), self.look.look())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| press(window, cx))
            })
            .children(icon);
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.label)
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
/// which the hover draws in fg and the background in inset. It is the element of its name with the role button, and label is its name and
/// its tooltip.
#[derive(IntoElement)]
pub struct ChromeAct {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for ChromeAct {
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
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.radius_small())
            .tipped(self.label.clone(), self.look.look())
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
            .text(self.label)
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
/// in the color fg2, which the hover draws in fg and the background in inset. It is the element of its name with the role button, and label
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
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }
}

impl RenderOnce for ChromeSwitch {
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
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .track_focus(&focus)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("act-w"))
            .h(self.look.length("act-h"))
            .rounded(self.look.radius_small())
            .tipped(self.label.clone(), self.look.look())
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
            .checked(self.pressed)
            .text(self.label)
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
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl ChromeTools {
    /// new returns the group of tools at the end of the title bar.
    pub fn new(look: FrameLook) -> Self {
        Self {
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
            .children(self.children)
    }
}

// generated:end chromeTools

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

impl RenderOnce for ChromeBellCount {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = match self.tone.as_ref() {
            "problem" => self.look.palette.no,
            _ => self.look.palette.focus,
        };
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("text-caption-at-base"))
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

// generated:end chromeBellCount
