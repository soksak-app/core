//! The bar tab components of the gpuikit workbench: the chip of a project or a space tab with its name, its activity mark and its
//! close control, and the box where a drop lands.

use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    binder::{Binder, Press},
    components::{FrameLook, Look, hovered, mix, transparent},
    components_activity::{ActivityIcon, activity_mark},
    components_binder::Bound,
    declarations::declarations,
};

/// The mark of the close control of a tab.
const CLOSE_MARK: &str = "✕";

/// TabKind is the bar that holds a tab: a project tab is the project chip of the top bar, and a space tab stands in the row of the
/// spaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabKind {
    Project,
    Space,
}

/// tab_colors returns the text color and the fill of a tab: a tab in front has the fg text on the tint of its project mixed at
/// project-tab-mix, on acc-soft as a space tab, or on chip-on as a project tab; a tab behind has fg3 on nothing, or on fg mixed at
/// the alpha step alpha-2 while the pointer stands on it.
pub fn tab_colors(
    look: &FrameLook,
    kind: TabKind,
    on: bool,
    tint: Option<Rgba>,
    hover: bool,
) -> (Rgba, Rgba) {
    let d = declarations();
    let p = look.palette;
    match (on, tint, kind) {
        (true, Some(tint), _) => (p.fg, mix(tint, d.share("project-tab-mix"), transparent())),
        (true, None, TabKind::Space) => (p.fg, p.acc_soft),
        (true, None, TabKind::Project) => (p.fg, p.chip_on()),
        (false, ..) if hover => (p.fg3, mix(p.fg, d.number("alpha-2"), transparent())),
        (false, ..) => (p.fg3, transparent()),
    }
}

/// TabClose is the close control of a tab: its element name, its label and the handler that its press runs.
pub struct TabClose {
    pub name: SharedString,
    pub label: SharedString,
    pub press: Press,
}

/// BarTab is the chip of a project or a space tab: the whole chip is the element of its name with the role button, whose press shows
/// its project or space, and a double press begins its rename. The icon of its activity stands before its name, and its close control,
/// a button of its own, after it.
#[derive(IntoElement)]
pub struct BarTab {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    title: SharedString,
    kind: TabKind,
    on: bool,
    tint: Option<Rgba>,
    activity: Option<(SharedString, SharedString)>,
    look: FrameLook,
    press: Option<Press>,
    rename: Option<Press>,
    close: Option<TabClose>,
}

impl BarTab {
    /// new returns the tab key of the element name name with the title title in the bar kind.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        kind: TabKind,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            title: title.into(),
            kind,
            on: false,
            tint: None,
            activity: None,
            look,
            press: None,
            rename: None,
            close: None,
        }
    }

    /// on marks the tab in front.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// tint sets the color of the project of the tab, which fills the tab in front.
    pub fn tint(mut self, tint: Option<Rgba>) -> Self {
        self.tint = tint;
        self
    }

    /// activity shows the icon of the activity activity as the element name, and none for None.
    pub fn activity(
        mut self,
        name: impl Into<SharedString>,
        activity: Option<impl Into<SharedString>>,
    ) -> Self {
        let name = name.into();
        self.activity = activity.map(|activity| (name, activity.into()));
        self
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// on_rename sets the handler that a double press runs.
    pub fn on_rename(mut self, rename: Press) -> Self {
        self.rename = Some(rename);
        self
    }

    pub fn close(mut self, close: TabClose) -> Self {
        self.close = Some(close);
        self
    }
}

impl RenderOnce for BarTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = self.look;
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let (hover, on_hover) = hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.key).into()),
            window,
            cx,
        );
        let (color, fill) = tab_colors(&look, self.kind, self.on, self.tint, hover);
        let (high, pad) = match self.kind {
            TabKind::Project => (
                look.length("project-chip-h"),
                look.length("project-chip-pad"),
            ),
            TabKind::Space => (look.length("space-tab-h"), look.length("space-tab-pad")),
        };
        let size = look.text("text-control-at-base");
        let (icon, gap) = activity_mark(size);
        let close = self.close.map(|close| {
            let (close_hover, on_close_hover) = hovered(
                ElementId::Name(format!("{}/{}/hover", close.name, self.key).into()),
                window,
                cx,
            );
            let press = close.press.clone();
            let mark = div()
                .id(ElementId::Name(
                    format!("{}/{}", close.name, self.key).into(),
                ))
                .flex()
                .items_center()
                .flex_none()
                .h(look.line(size))
                .ml(look.length("bar-tab-gap"))
                .px(look.length("bar-tab-x-pad"))
                .text_size(size)
                .text_color(color)
                .when(!close_hover, |mark| {
                    mark.opacity(declarations().number("bar-tab-x-opacity"))
                })
                .on_hover(on_close_hover)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
                .child(CLOSE_MARK);
            Bound::new(self.binder.clone(), close.name, mark)
                .role("button")
                .text(CLOSE_MARK)
                .disabled(false)
                .on_press(close.press)
        });
        let press = self.press.clone();
        let rename = self.rename.clone();
        let chip = div()
            .id(id)
            .flex()
            .items_center()
            .flex_none()
            .h(high)
            .pl(pad)
            .pr(pad)
            .rounded(declarations().length("bar-tab-radius") * look.frame)
            .bg(fill)
            .on_hover(on_hover)
            .on_click(move |event, window, cx| {
                if event.click_count() == 2 {
                    if let Some(rename) = rename.as_ref() {
                        rename(window, cx);
                    }
                } else if let Some(press) = press.as_ref() {
                    press(window, cx);
                }
            })
            .when_some(self.activity, |chip, (name, activity)| {
                chip.child(div().flex_none().mr(gap).child(ActivityIcon::new(
                    &self.binder,
                    (name, self.key.clone()),
                    activity,
                    icon,
                    Look {
                        palette: look.palette,
                        size: look.size,
                    },
                )))
            })
            .child(
                div()
                    .min_w_0()
                    .max_w(look.length("bar-tab-max-w"))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(look.text("bar-tab-at-base"))
                    .text_color(color)
                    .child(self.title.clone()),
            )
            .children(close);
        let bound = Bound::new(self.binder, self.name, chip)
            .role("button")
            .text(self.title)
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

/// DropZone is the box where a drop lands, over the cards of the stage: the area of the drop in the focus color mixed at drop-mix,
/// with the radius radius of a card and the focus border border. It is the element of its name with the role group.
#[derive(IntoElement)]
pub struct DropZone {
    binder: Rc<Binder>,
    name: SharedString,
    origin: (Pixels, Pixels),
    size: (Pixels, Pixels),
    radius: Pixels,
    border: Pixels,
    look: FrameLook,
}

impl DropZone {
    /// new returns the drop box of the element name name at origin with the size size.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        (origin, size): ((Pixels, Pixels), (Pixels, Pixels)),
        (radius, border): (Pixels, Pixels),
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            origin,
            size,
            radius,
            border,
            look,
        }
    }
}

impl RenderOnce for DropZone {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let zone = div()
            .absolute()
            .left(self.origin.0)
            .top(self.origin.1)
            .w(self.size.0)
            .h(self.size.1)
            .rounded(self.radius)
            .bg(mix(
                p.focus,
                declarations().share("drop-mix"),
                transparent(),
            ))
            .border(self.border)
            .border_color(p.focus);
        Bound::new(self.binder, self.name, zone).role("group")
    }
}
