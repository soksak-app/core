//! The project tab components of the gpuikit workbench: the column of the project tabs beside the work area, a tab of that column
//! with its close control, the add button of the column, and the row of the project tabs under the work area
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
    components_sidebar::faded,
    declarations::declarations,
};

/// ProjectsLook holds the chrome metrics of the declarations that the project tab components read, in points at the text size of
/// the window, and the colors of the theme that they draw with.
#[derive(Clone)]
pub struct ProjectsLook {
    /// column_pad and column_gap are the padding and the gap of the column (`project-column-pad`, `project-column-gap`); tabs_gap is
    /// the gap of the row (`tabs-gap`).
    pub column_pad: f32,
    pub column_gap: f32,
    pub tabs_gap: f32,
    /// tab_h is the height of a tab of the column (`project-tab-h`), tab_pad its side padding (`project-tab-pad`), tab_x_inset the
    /// inset of its close control (`project-tab-x-inset`) and bar_x_pad the side padding of that control (`bar-tab-x-pad`).
    pub tab_h: f32,
    pub tab_pad: f32,
    pub tab_x_inset: f32,
    pub bar_x_pad: f32,
    /// add_h is the height of the add button of the column (`project-tab-add-h`) and add_text the size of its mark (the step `size-title`).
    pub add_h: f32,
    pub add_text: f32,
    /// radius is the small radius of the theme, text the size of the text of a control, border_width the width of a line and
    /// chip_hover_mix the text share of the fill of a control under the pointer.
    pub radius: f32,
    pub text: f32,
    pub border_width: f32,
    pub chip_hover_mix: f32,
    /// The colors of the theme: the card, the line, the text and the muted text.
    pub card: Hsla,
    pub edge: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
}

impl ProjectsLook {
    /// declared reads the look from the declarations at the text size and the frame factor of look, with the colors of its theme.
    pub fn declared(look: &FrameLook) -> Self {
        let declared = declarations();
        let length = |name: &str| f32::from(look.length(name));
        let palette = &look.palette;
        Self {
            column_pad: length("project-column-pad"),
            column_gap: length("project-column-gap"),
            tabs_gap: length("tabs-gap"),
            tab_h: length("project-tab-h"),
            tab_pad: length("project-tab-pad"),
            tab_x_inset: length("project-tab-x-inset"),
            bar_x_pad: length("bar-tab-x-pad"),
            add_h: length("project-tab-add-h"),
            add_text: f32::from(look.step("size-title")),
            radius: f32::from(look.radius_small()),
            text: f32::from(look.text("text-control-at-base")),
            border_width: f32::from(palette.bw),
            chip_hover_mix: declared.share("chip-hover-mix"),
            card: palette.card.into(),
            edge: palette.edge.into(),
            fg: palette.fg.into(),
            muted: palette.muted.into(),
        }
    }
}

/// Place is the side of the work area where the column of the project tabs stands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Left,
    Right,
}

/// project_column draws the column of the project tabs at the side place of the work area (element `core.projects.column`): its
/// padding and gap, the card background and the line on its inner edge, the tabs and then the add button.
pub fn project_column(
    binder: &Rc<Binder>,
    width: f32,
    height: f32,
    place: Place,
    look: &ProjectsLook,
    tabs: impl IntoIterator<Item = impl IntoElement>,
    add: Press,
) -> impl IntoElement {
    let column = div()
        .flex()
        .flex_col()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .overflow_hidden()
        .p(px(look.column_pad))
        .gap(px(look.column_gap))
        .bg(look.card)
        .border_color(look.edge);
    // The line stands on the inner edge of the column: the right edge of the left column and the left edge of the right column.
    let column = match place {
        Place::Left => column.border_r(px(look.border_width)),
        Place::Right => column.border_l(px(look.border_width)),
    };
    let hover = faded(look.fg, look.chip_hover_mix);
    Bound::new(
        binder.clone(),
        "core.projects.column",
        column.children(tabs).child(
            Bound::new(
                binder.clone(),
                "core.project-tab.add",
                Button::new("project-column-add")
                    .accessibility_label("+")
                    .w_full()
                    .h(px(look.add_h))
                    .rounded(px(look.radius))
                    .hover(move |style| style.bg(hover))
                    .on_click({
                        let add = add.clone();
                        move |_, window, cx| add(window, cx)
                    })
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(look.add_text))
                            .text_color(look.muted)
                            .child("+"),
                    ),
            )
            .role("button")
            .text("+")
            .disabled(false)
            .on_press(add),
        ),
    )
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

/// project_row draws the row of the project tabs under the work area: the tabs in one line and then the add button, with the line
/// of its top edge ([values](../../../docs/spec/settings.md#values), `projectTabs` = `bottom`). The tabs and the add button are the
/// bar tab components.
pub fn project_row(
    width: f32,
    height: f32,
    look: &ProjectsLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .p(px(look.column_pad))
        .gap(px(look.tabs_gap))
        .bg(look.card)
        .border_t(px(look.border_width))
        .border_color(look.edge)
        .children(children)
}
