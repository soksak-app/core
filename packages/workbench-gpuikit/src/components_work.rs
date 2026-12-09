//! The work area components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! work area, which places the plane of the shown project beside the column of the project tabs and above their row, the place of the
//! settings tab, the placeholder of a tab whose plugin is not loaded and the empty state of an empty card.

use gpui_kit::{
    AnyElement, IntoElement, ParentElement, Pixels, SharedString, Styled, base::TestTextExt, div,
    prelude::FluentBuilder, px, relative,
};

use crate::{
    components::{Look, StackFont, ui_font},
    declarations::declarations,
};

/// ProjectTabs is the place of the project tabs around the work: the width of the column at the left and at the right, and the height
/// of the row at the bottom, each 0 where no project tabs stand.
#[derive(Clone, Copy, Default)]
pub struct ProjectTabs {
    pub left: Pixels,
    pub right: Pixels,
    pub bottom: Pixels,
}

/// WorkParts are the objects that the work area places: the work, which holds the spaces and the plane of the shown project, the
/// columns of the project tabs at the left and at the right and their row at the bottom. A column or a row of zero size in
/// [ProjectTabs] has no object.
pub struct WorkParts {
    pub work: AnyElement,
    pub left: Option<AnyElement>,
    pub right: Option<AnyElement>,
    pub bottom: Option<AnyElement>,
}

/// work_area draws the work area of width by height: the work beside the columns of the project tabs at the left and the right, and
/// above the row of the project tabs, which runs across the area. Each column runs from the top of the area to the row.
pub fn work_area(
    width: Pixels,
    height: Pixels,
    tabs: ProjectTabs,
    parts: WorkParts,
) -> impl IntoElement {
    let work_height = height - tabs.bottom;
    let WorkParts {
        work,
        left,
        right,
        bottom,
    } = parts;
    div()
        .w(width)
        .h(height)
        .flex()
        .flex_col()
        .child(
            div()
                .w(width)
                .h(work_height)
                .flex()
                .flex_row()
                .when_some(left, |row, left| {
                    row.child(div().w(tabs.left).h_full().flex_shrink_0().child(left))
                })
                .child(
                    div()
                        .w(width - tabs.left - tabs.right)
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(work),
                )
                .when_some(right, |row, right| {
                    row.child(div().w(tabs.right).h_full().flex_shrink_0().child(right))
                }),
        )
        .when_some(bottom, |area, bottom| {
            area.child(div().w(width).h(tabs.bottom).flex_shrink_0().child(bottom))
        })
}

/// settings_tab_place draws the empty place of width by height that the content takes while the settings tab is in front, which
/// draws over it, so the status bar keeps its place at the bottom edge
/// ([status bar](../../../docs/spec/external-sidebars.md#status-bar)).
pub fn settings_tab_place(width: Pixels, height: Pixels) -> impl IntoElement {
    div().w(width).h(height).flex_shrink_0()
}

/// work_column draws the work of the shown project, the object that the work area places: the row of its spaces above the stage of
/// its active space.
pub fn work_column(spaces: impl IntoElement, stage: impl IntoElement) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(spaces)
        .child(stage)
}

/// settings_tab_host draws the settings tab in the content rectangle of width by height, which the work or the project home takes
/// while the tab stands behind them, so the status bar keeps its place at the bottom edge
/// ([status bar](../../../docs/spec/external-sidebars.md#status-bar)), in the UI font, which the tab draws its text in
/// ([pages](../../../docs/spec/settings.md#pages)).
pub fn settings_tab_host(width: Pixels, height: Pixels, tab: impl IntoElement) -> impl IntoElement {
    div()
        .w(width)
        .h(height)
        .flex_shrink_0()
        .stack_font(&ui_font())
        .child(tab)
}

/// placeholder draws the placeholder of a tab whose plugin is not loaded, centered in its room: the line of its reason in the body
/// text size, the line height `line-height` and the muted color, and under it the action button when there is one. The line is a
/// paragraph of the page, whose margin of one line stands under it beside the gap `placeholder-gap`.
pub fn placeholder(
    look: &Look,
    line: impl Into<SharedString>,
    button: Option<AnyElement>,
) -> impl IntoElement {
    let declared = declarations();
    let line: SharedString = line.into();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(declared.length("placeholder-gap") + px(look.size))
        .child(
            div()
                .text_size(px(look.size))
                .line_height(relative(declared.number("line-height")))
                .text_color(look.palette.muted)
                .child(line.clone())
                .test_text(line),
        )
        .children(button)
}

/// empty_state draws the empty state over the body of an empty card ([empty card](../../../docs/spec/example-model.md#empty-card)):
/// the line above the button, in the look of the placeholder: the line in the body text size, the line height `line-height` and
/// the muted color, inside the side padding `space-3`, and the gap `placeholder-gap` and one line between them. The column stacks
/// its children from the bottom and wraps, and the button comes first, so the line stands above the button while both fit, and a
/// body too low for both wraps the line into a second column outside the body, which clips it, and keeps the button, as
/// `emptyCardFrame` of the page lays it out. The line wraps inside the width of the body; the button keeps its label on one line.
pub fn empty_state(
    look: &Look,
    line: impl Into<SharedString>,
    button: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
    let line: SharedString = line.into();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .flex_col_reverse()
        .flex_wrap()
        .justify_center()
        .content_start()
        .overflow_hidden()
        .gap(declared.length("placeholder-gap") + px(look.size))
        .child(
            div()
                .flex_none()
                .w_full()
                .flex()
                .justify_center()
                .child(button),
        )
        .child(
            div()
                .flex_none()
                .w_full()
                .px(declared.length("space-3"))
                .text_center()
                .text_size(px(look.size))
                .line_height(relative(declared.number("line-height")))
                .text_color(look.palette.muted)
                .child(line.clone())
                .test_text(line),
        )
}
