//! The project tab components of the gpuikit workbench: a tab of the column of the project tabs with its close control; the column
//! and the row of the project tabs under the work area are the components ProjectColumn and ProjectRow of components_home
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set), [values](../../../docs/spec/settings.md#values),
//! `projectTabs`). Each component takes its measures and colors from a [`ProjectsLook`], which reads the chrome metrics of the
//! declarations and the theme of the window, and records each element of a declared element name through
//! [`Bound`].

use std::rc::Rc;

use gpui_kit::{
    ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
    base::Button, div, px,
};

use crate::{
    binder::{Binder, Press},
    components::FrameLook,
    components_binder::Bound,
    components_chrome::ChromeBarAdd,
};

/// ProjectsLook holds the chrome metrics of the declarations that the project tab components read, in points at the text size of
/// the window, and the colors of the theme that they draw with.
#[derive(Clone)]
pub struct ProjectsLook {
    /// column_gap is the gap of the column, which a tab of the column keeps between its activity mark and its name
    /// (`project-column-gap`).
    pub column_gap: f32,
    /// tab_h is the height of a tab of the column (`project-tab-h`), tab_pad its side padding (`project-tab-pad`), tab_x_inset the
    /// inset of its close control (`project-tab-x-inset`) and bar_x_pad the side padding of that control (`bar-tab-x-pad`).
    pub tab_h: f32,
    pub tab_pad: f32,
    pub tab_x_inset: f32,
    pub bar_x_pad: f32,
    /// radius is the small radius of the theme, text the size of the text of a control and border_width the width of a line.
    pub radius: f32,
    pub text: f32,
    pub border_width: f32,
    /// frame is the frame look of the window.
    pub frame: FrameLook,
    /// The colors of the theme: the card, the line, the text and the muted text.
    pub card: Hsla,
    pub edge: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
}

impl ProjectsLook {
    /// declared reads the look from the declarations at the text size and the frame factor of look, with the colors of its theme.
    pub fn declared(look: &FrameLook) -> Self {
        let length = |name: &str| f32::from(look.length(name));
        let palette = &look.palette;
        Self {
            column_gap: length("project-column-gap"),
            tab_h: length("project-tab-h"),
            tab_pad: length("project-tab-pad"),
            tab_x_inset: length("project-tab-x-inset"),
            bar_x_pad: length("bar-tab-x-pad"),
            radius: f32::from(look.radius_small()),
            text: f32::from(look.text("text-control-at-base")),
            border_width: f32::from(palette.bw),
            frame: *look,
            card: palette.card.into(),
            edge: palette.edge.into(),
            fg: palette.fg.into(),
            muted: palette.muted.into(),
        }
    }
}

/// ProjectTab is a project tab as a tab of the column shows it: its title, its colors, the press of its name and of its close
/// control, and the slot of the mark of its activity.
pub struct ProjectTab {
    pub id: SharedString,
    pub title: SharedString,
    /// color is the color of its text and fill the color of its background, which the bar tab colors give for its state.
    pub color: Hsla,
    pub fill: Hsla,
    pub open: Press,
    pub close: Press,
}

/// column_tab draws a tab of the column (element `core.project-tab`) at width: the name centred in the tab, and the close control
/// (element `core.project-tab.close`) over the name at the top right, which shows while the pointer or the focus is on the tab.
pub fn column_tab(
    binder: &Rc<Binder>,
    tab: &ProjectTab,
    look: &ProjectsLook,
    activity: Option<impl IntoElement>,
) -> impl IntoElement {
    let group = SharedString::from(format!("project-tab-{}", tab.id));
    let open = tab.open.clone();
    let close = tab.close.clone();
    let name = Bound::new(
        binder.clone(),
        "core.project-tab",
        Button::new(ElementId::Name(format!("project-tab-{}", tab.id).into()))
            .accessibility_label(tab.title.clone())
            .size_full()
            .px(px(look.tab_pad))
            .gap(px(look.column_gap))
            .on_click(move |_, window, cx| open(window, cx))
            .children(activity)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(look.text))
                    .text_color(tab.color)
                    .child(tab.title.clone()),
            ),
    )
    .role("button")
    .text(tab.title.clone())
    .disabled(false)
    .on_press(tab.open.clone());
    let closing = Bound::new(
        binder.clone(),
        "core.project-tab.close",
        div()
            .absolute()
            .top(px(look.tab_x_inset))
            .right(px(look.tab_x_inset))
            .child(
                Button::new(ElementId::Name(
                    format!("project-tab-close-{}", tab.id).into(),
                ))
                .accessibility_label("닫기")
                .px(px(look.bar_x_pad))
                .opacity(0.)
                .group_hover(group.clone(), |style| style.opacity(1.))
                .focus_visible(|style| style.opacity(1.))
                .on_click(move |_, window, cx| close(window, cx))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(px(look.text))
                        .text_color(tab.color)
                        .child("×"),
                ),
            ),
    )
    .role("button")
    .text("×")
    .disabled(false)
    .on_press(tab.close.clone());
    div()
        .group(group)
        .relative()
        .w_full()
        .h(px(look.tab_h))
        .flex_shrink_0()
        .rounded(px(look.radius))
        .bg(tab.fill)
        .child(name)
        .child(closing)
}

/// column_add draws the add button at the end of the column of the project tabs (element `core.project-tab.add`, place column), the
/// button that browses the projects, as the column of mygo draws it through chromeBarAdd.
pub fn column_add(binder: &Rc<Binder>, press: Press, look: FrameLook) -> impl IntoElement {
    ChromeBarAdd::new(binder, "core.project-tab.add", "+", "column", look).on_press(press)
}
