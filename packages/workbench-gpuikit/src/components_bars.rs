//! The bar components of the gpuikit workbench: the status bar of a window and its items, a text, a button and the space that moves
//! the items after it to the end of the bar.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, Tipped},
    components_binder::Bound,
    declarations::declarations,
};

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusBar is the status bar of a window: a row of its size in bg2 whose top line has the width top_line, recorded as the element of its
/// name with the role group. Its children are its items.
#[derive(IntoElement)]
pub struct StatusBar {
    binder: Rc<Binder>,
    name: SharedString,
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    top_line: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl StatusBar {
    /// new returns the status bar of a window of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        size: (
            crate::components_spec::SpecLength,
            crate::components_spec::SpecLength,
        ),
        top_line: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            size,
            top_line,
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

impl ParentElement for StatusBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.name.clone())
            .flex()
            .items_center()
            .flex_none()
            .when_some(self.size.0.px(), |row, width| row.w(width))
            .when(
                self.size.0 == crate::components_spec::SpecLength::Fill,
                |row| row.flex_grow(1.).flex_basis(gpui_kit::px(0.)).min_w_0(),
            )
            .when_some(self.size.1.px(), |row, height| row.h(height))
            .when(
                self.size.1 == crate::components_spec::SpecLength::Fill,
                |row| row.flex_grow(1.).flex_basis(gpui_kit::px(0.)).min_h_0(),
            )
            .px(self.look.length("statusbar-pad"))
            .gap(self.look.length("statusbar-gap"))
            .bg(p.bg2)
            .border_t(self.top_line)
            .border_color(p.line)
            .children(self.children);
        Bound::new(self.binder, self.name, row).role("group")
    }
}

/// WorkStatusBarValues are the values that the status bar of the work screen shows.
#[derive(Clone, Debug, Default)]
pub struct WorkStatusBarValues {
    pub project: SharedString,
    pub cards: usize,
    pub theme: SharedString,
    pub mode: SharedString,
    pub settings_key: SharedString,
    pub layers: Vec<WorkStatusBarLayersItem>,
    pub folds: Vec<WorkStatusBarFoldsItem>,
    pub rooms: Vec<WorkStatusBarRoomsItem>,
}

/// WorkStatusBarLayersItem is an item of the list layers of WorkStatusBarValues.
#[derive(Clone, Debug, Default)]
pub struct WorkStatusBarLayersItem {
    pub tab: SharedString,
    pub plugin: SharedString,
    pub title: SharedString,
    pub icon: SharedString,
    pub activity: SharedString,
    pub shown: bool,
    pub form: SharedString,
}

/// WorkStatusBarFoldsItem is an item of the list folds of WorkStatusBarValues.
#[derive(Clone, Debug, Default)]
pub struct WorkStatusBarFoldsItem {
    pub kind: SharedString,
    pub label: SharedString,
    pub attention: bool,
}

/// WorkStatusBarRoomsItem is an item of the list rooms of WorkStatusBarValues.
#[derive(Clone, Debug, Default)]
pub struct WorkStatusBarRoomsItem {
    pub room: SharedString,
    pub count: usize,
}

/// work_status_bar returns the status bar of the work screen as the element core.statusbar, its slots in the order of the spec: the status
/// bar of a window of the size size whose top line has the width top_line; press gives the handler that runs the command of a button.
pub fn work_status_bar(
    binder: &Rc<Binder>,
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    top_line: Pixels,
    look: FrameLook,
    values: WorkStatusBarValues,
    press: impl Fn(&str) -> Press,
) -> StatusBar {
    let p = look.palette;
    let mut bar = StatusBar::new(binder, "core.statusbar", size, top_line, look);
    let label = "홈";
    let part = StatusButton::new(binder, "core.statusbar.home", label, p.fg2, look);
    let part = part.on_press(press("core.home.show"));
    bar = bar.part(part);
    if !values.project.is_empty() {
        let text = values.project.clone();
        let part = StatusText::new(text, p.fg3, look);
        let part = part.named(binder, "core.statusbar.project");
        bar = bar.part(part);
    }
    let text = format!("카드 {}", values.cards);
    let part = StatusText::new(text, p.fg3, look);
    let part = part.named(binder, "core.statusbar.cards");
    bar = bar.part(part);
    let text = format!("{} · {}", values.theme, values.mode);
    let part = StatusText::new(text, p.fg3, look);
    let part = part.named(binder, "core.statusbar.theme");
    bar = bar.part(part);
    for entry in values.layers {
        if !entry.activity.is_empty() {
            let mark = crate::components_activity::ActivityIcon::new(
                binder,
                ("core.activity.layer", entry.tab.clone()),
                entry.activity.clone(),
                declarations().activity_name(&entry.activity),
                declarations().length("statusbar-text"),
                crate::components::Look {
                    palette: look.palette,
                    size: look.size,
                },
            );
            bar = bar.part(mark);
        }
        let label: SharedString = if entry.title.is_empty() {
            entry.plugin.clone()
        } else {
            entry.title.clone()
        };
        let icon = if entry.icon.is_empty() {
            None
        } else {
            Some(entry.icon.clone())
        };
        let activity: SharedString = if entry.activity.is_empty() {
            SharedString::from("idle")
        } else {
            entry.activity.clone()
        };
        let form: SharedString = if entry.form.is_empty() {
            SharedString::from("title")
        } else {
            entry.form.clone()
        };
        let part = StatusLayerIcon::new(
            binder,
            "core.statusbar.layer",
            label,
            entry.tab.clone(),
            activity,
            icon,
            entry.shown,
            form,
            look,
        );
        let command = if entry.shown {
            "core.layer.hide"
        } else {
            "core.layer.show"
        };
        let params = serde_json::json!({"tab": entry.tab.clone()});
        let part = part.command(crate::settings_controls::Command::new(command, params));
        bar = bar.part(part);
    }
    for entry in values.folds {
        let part = StatusFold::new(
            binder,
            "core.statusbar.fold",
            entry.label.clone(),
            entry.kind.clone(),
            entry.attention,
            look,
        );
        let command = "core.layers.folded";
        let params = serde_json::json!({"kind": entry.kind.clone()});
        let part = part.command(crate::settings_controls::Command::new(command, params));
        bar = bar.part(part);
    }
    for entry in values.rooms {
        let part = StatusWaiting::new(
            binder,
            "core.statusbar.waiting",
            SharedString::from(format!("대기 {}", entry.count)),
            entry.room.clone(),
            look,
        );
        let command = "core.layers.waiting";
        let room = (!entry.room.is_empty()).then(|| entry.room.clone());
        let params = serde_json::json!({"room": room});
        let part = part.command(crate::settings_controls::Command::new(command, params));
        bar = bar.part(part);
    }
    bar = bar.part(StatusSpacer);
    if !values.settings_key.is_empty() {
        let text = format!("{} 설정", values.settings_key);
        let part = StatusText::new(text, p.fg3, look);
        bar = bar.part(part);
    }
    bar
}

/// HomeStatusBarValues are the values that the status line of the project home shows.
#[derive(Clone, Debug, Default)]
pub struct HomeStatusBarValues {
    pub projects: usize,
    pub open: usize,
    pub enabled: usize,
    pub installed: usize,
    pub plugins_read: bool,
    pub can_return: bool,
}

/// home_status_bar returns the status line of the project home as the element core.home.status, its slots in the order of the spec: the
/// status bar of a window of the size size whose top line has the width top_line; press gives the handler that runs the command of a
/// button.
pub fn home_status_bar(
    binder: &Rc<Binder>,
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    top_line: Pixels,
    look: FrameLook,
    values: HomeStatusBarValues,
    press: impl Fn(&str) -> Press,
) -> StatusBar {
    let p = look.palette;
    let mut bar = StatusBar::new(binder, "core.home.status", size, top_line, look);
    let text = format!("프로젝트 {}", values.projects);
    let part = StatusText::new(text, p.fg3, look);
    let part = part.named(binder, "core.home.status.projects");
    bar = bar.part(part);
    let text = "·";
    let part = StatusText::new(text, p.fg3, look);
    bar = bar.part(part);
    let text = format!("열림 {}", values.open);
    let part = StatusText::new(text, p.fg3, look);
    let part = part.named(binder, "core.home.status.open");
    bar = bar.part(part);
    if values.plugins_read {
        let text = format!("플러그인 {}/{}", values.enabled, values.installed);
        let part = StatusText::new(text, p.fg3, look);
        let part = part.named(binder, "core.home.status.plugins");
        bar = bar.part(part);
    }
    if values.can_return {
        let label = "← 작업 화면으로";
        let part = StatusButton::new(binder, "core.home.status.back", label, p.fg2, look);
        let part = part.on_press(press("core.home.back"));
        bar = bar.part(part);
    }
    bar = bar.part(StatusSpacer);
    let label = "+ 새 창";
    let part = StatusButton::new(binder, "core.home.status.new", label, p.fg2, look);
    let part = part.on_press(press("core.window.new"));
    bar = bar.part(part);
    bar
}

// generated:end statusBar

// generated:begin statusText by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

use crate::components::StackFont as _;
/// StatusText is one text item of a status bar in one line of the size statusbar-text, showing text in the color color. A named item is the
/// element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct StatusText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    color: Rgba,
    look: FrameLook,
}

impl StatusText {
    pub fn new(text: impl Into<SharedString>, color: Rgba, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
            color,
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

impl StatusText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .letter_spacing(
                declarations().length("statusbar-text")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.color)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for StatusText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end statusText

// generated:begin statusButton by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusButton is a button item of a status bar: its label in one line of the size statusbar-text, showing label in the color color, which
/// the hover draws in fg and underlines. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct StatusButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    color: Rgba,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl StatusButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        color: Rgba,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            color,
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

impl StatusButton {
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
        let fg = self.look.palette.fg;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .letter_spacing(
                declarations().length("statusbar-text")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.color)
            .hover(move |style| style.text_color(fg).underline())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(self.label.clone());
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

impl RenderOnce for StatusButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end statusButton

// generated:begin statusSpacer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusSpacer is the flexible space that moves the items after it to the end of a status bar.
#[derive(IntoElement)]
pub struct StatusSpacer;

impl RenderOnce for StatusSpacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}

// generated:end statusSpacer

// generated:begin statusDot by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusDot is the round run-state dot of a member or a work item, in the tone of state.
#[derive(IntoElement)]
pub struct StatusDot {
    state: SharedString,
    look: FrameLook,
}

impl StatusDot {
    pub fn new(state: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            state: state.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for StatusDot {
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

// generated:end statusDot

// generated:begin statusLayerIcon by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusLayerIcon is the button for one layer in the status bar, with its plugin icon, title and declared activity, showing label in the
/// color muted, which the hover draws the background in bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct StatusLayerIcon {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    activity: SharedString,
    icon: Option<SharedString>,
    pressed: bool,
    form: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl StatusLayerIcon {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        activity: impl Into<SharedString>,
        icon: Option<SharedString>,
        pressed: bool,
        form: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            activity: activity.into(),
            icon,
            pressed,
            form: crate::components::choice_or(
                "statusLayerIcon",
                "form",
                form.into(),
                "title",
                &["title", "short", "icon"],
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
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl StatusLayerIcon {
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
        let hover_background = self.look.palette.bg4;
        let mut color = self.look.palette.muted;
        if &*self.activity == "attention" {
            color = self.look.palette.focus;
        }
        if &*self.activity == "running" {
            color = self.look.palette.rail;
        }
        if &*self.activity == "failed" {
            color = self.look.palette.fail;
        }
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .track_focus(&focus)
            .cursor_pointer()
            .when(&*self.form == "icon", |button| {
                button.tipped(self.label.clone(), self.look.look())
            })
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-2"))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .rounded(self.look.step("r-2"))
            .h(declarations().length("button-sm-h"))
            .hover(move |style| style.bg(hover_background))
            .when(&*self.activity == "attention", |button| {
                button.text_color(self.look.palette.focus)
            })
            .when(&*self.activity == "running", |button| {
                button.text_color(self.look.palette.rail)
            })
            .when(&*self.activity == "failed", |button| {
                button.text_color(self.look.palette.fail)
            })
            .when(&*self.form == "icon", |button| {
                button
                    .pt(gpui_kit::px(0.))
                    .pr(gpui_kit::px(0.))
                    .pb(gpui_kit::px(0.))
                    .pl(gpui_kit::px(0.))
            })
            .when(self.pressed, |button| button.bg(self.look.palette.bg4))
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                div()
                    .w(declarations().length("statusbar-text"))
                    .h(declarations().length("statusbar-text"))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when_some(self.icon.clone(), |slot, path| {
                        slot.child(
                            svg()
                                .path(path)
                                .w(declarations().length("statusbar-text"))
                                .h(declarations().length("statusbar-text"))
                                .text_color(color),
                        )
                    }),
            )
            .when(&*self.form != "icon", |button| {
                button.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(declarations().length("statusbar-text"))
                        .letter_spacing(
                            declarations().length("statusbar-text")
                                * declarations().unit("letter-spacing", "em"),
                        )
                        .line_height(self.look.line(declarations().length("statusbar-text")))
                        .font_weight(self.look.weight("weight-regular"))
                        .stack_font(&self.look.palette.font_token("font"))
                        .when(&*self.form == "short", |text| {
                            text.max_w(self.look.step("w-layer-short"))
                        })
                        .child(self.label.clone()),
                )
            });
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

impl RenderOnce for StatusLayerIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end statusLayerIcon

// generated:begin statusWaiting by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusWaiting is the button of the idle layers of one room in the status bar, the waiting label and their count, whose press opens the
/// list of them, showing label in the color fg3, which the hover draws in fg and underlines. It is the element of its name with the role
/// button.
#[derive(IntoElement)]
pub struct StatusWaiting {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl StatusWaiting {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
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
            crate::settings_controls::Control::new(self.name.clone(), self.label.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl StatusWaiting {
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
        let fg = self.look.palette.fg;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .letter_spacing(
                declarations().length("statusbar-text")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg3)
            .hover(move |style| style.text_color(fg).underline())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(self.label.clone());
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

impl RenderOnce for StatusWaiting {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end statusWaiting

// generated:begin statusFold by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

use gpui_kit::base::TestTextExt as _;
/// StatusFold is the button of the folded layer buttons in the status bar, the running fold or the attention and running lump keyed by its
/// kind, whose press opens the list of them, with an outline in warn while it holds a layer that needs the person, showing label in the
/// color fg2, which the hover draws in fg. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct StatusFold {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    attention: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl StatusFold {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        attention: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            attention,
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

impl StatusFold {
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
        let fg = self.look.palette.fg;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .flex_none()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-4"))
            .rounded(self.look.step("r-2"))
            .h(declarations().length("button-sm-h"))
            .border(self.look.palette.bw)
            .border_color(self.look.palette.rule)
            .bg(self.look.palette.bg2)
            .hover(move |style| style.text_color(fg))
            .when(self.attention, |button| {
                button.border_color(self.look.palette.warn)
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
                    .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("statusbar-text"))
                    .letter_spacing(
                        declarations().length("statusbar-text")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("statusbar-text")))
                    .font_weight(self.look.weight("weight-regular"))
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

impl RenderOnce for StatusFold {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end statusFold

// generated:begin statusLayer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// StatusLayer is a layer in the status bar: the icon of its tab, its activity and its count stand together: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct StatusLayer {
    children: Vec<gpui_kit::AnyElement>,
}

impl StatusLayer {
    /// new returns a layer in the status bar: the icon of its tab, its activity and its count stand together.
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

impl ParentElement for StatusLayer {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for StatusLayer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().children(self.children)
    }
}

// generated:end statusLayer
