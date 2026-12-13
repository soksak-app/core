//! The work area components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! work area, which places the plane of the shown project beside the column of the project tabs and above their row, the place of the
//! settings tab, the placeholder of a tab whose plugin is not loaded and the empty state of an empty card.

use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement, Pixels, RenderOnce, SharedString, Styled, Window,
    div, prelude::FluentBuilder, px,
};

use crate::components::{FrameLook, Look, StackFont, ui_font};
use crate::declarations::declarations;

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

// generated:begin workPlaceholder by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// WorkPlaceholder is the placeholder of a tab whose plugin is not loaded: its reason line and, under it, the install or enable button when
/// there is one, stacked and centered in the slot the caller places: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct WorkPlaceholder {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl WorkPlaceholder {
    /// new returns the placeholder of a tab whose plugin is not loaded: its reason line and, under it, the install or enable button when there is one, stacked and centered in the slot the caller places.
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

impl ParentElement for WorkPlaceholder {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WorkPlaceholder {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .gap(self.look.length("placeholder-gap"))
            .text_color(p.muted)
            .children(self.children)
    }
}

// generated:end workPlaceholder

// generated:begin workPlaceholderLine by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// WorkPlaceholderLine is the reason line of the placeholder of a tab whose plugin is not loaded: a paragraph at the size setting in the
/// muted color, its line line-height, with the margin of one line under it, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct WorkPlaceholderLine {
    text: SharedString,
    look: FrameLook,
}

impl WorkPlaceholderLine {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl WorkPlaceholderLine {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .mb(px(self.look.size))
            .child(self.text)
    }
}

impl RenderOnce for WorkPlaceholderLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end workPlaceholderLine

/// placeholder draws the placeholder of a tab whose plugin is not loaded, centered in its room: the line of its reason in the body
/// text size, the line height `line-height` and the muted color, and under it the action button when there is one. The line is a
/// paragraph of the page, whose margin of one line stands under it beside the gap `placeholder-gap`.
pub fn placeholder(
    look: &Look,
    line: impl Into<SharedString>,
    button: Option<AnyElement>,
) -> impl IntoElement {
    // The row of the generated WorkPlaceholder is centered in the room by this wrapper; the line is WorkPlaceholderLine of the spec,
    // whose margin of one line stands under it, so placeholder-gap and that margin stand between the line and the button as the page
    // does (F1987-26.02, F1987-70.13).
    let mut row =
        WorkPlaceholder::new(look.unframed()).part(WorkPlaceholderLine::new(line, look.unframed()));
    if let Some(button) = button {
        row = row.part(button);
    }
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(row)
}

// generated:begin workEmptyState by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// WorkEmptyState is the empty state over the body of an empty card: a muted line above the add-tab button, the line wrapping out of view
/// when the body is too low: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct WorkEmptyState {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl WorkEmptyState {
    /// new returns the empty state over the body of an empty card: a muted line above the add-tab button, the line wrapping out of view when the body is too low.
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

impl ParentElement for WorkEmptyState {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WorkEmptyState {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col_reverse()
            .justify_center()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .flex_wrap()
            .gap(self.look.length("placeholder-gap"))
            .text_color(p.muted)
            .children(self.children)
    }
}

// generated:end workEmptyState

// generated:begin workEmptyAction by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// WorkEmptyAction is the row across the body of an empty card that centers its add-tab button and keeps its height, so the button stays in
/// the body when the line wraps out of it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct WorkEmptyAction {
    children: Vec<gpui_kit::AnyElement>,
}

impl WorkEmptyAction {
    /// new returns the row across the body of an empty card that centers its add-tab button and keeps its height, so the button stays in the body when the line wraps out of it.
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

impl ParentElement for WorkEmptyAction {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WorkEmptyAction {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .justify_center()
            .flex_none()
            .w_full()
            .children(self.children)
    }
}

// generated:end workEmptyAction

// generated:begin workEmptyLine by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

/// WorkEmptyLine is the line of the empty state of an empty card: a paragraph across the body that keeps its height, centered, u-6 in from
/// both sides, at the size setting in the muted color, its line line-height, with the margin of one line under it, showing text in the
/// color muted. It is no element.
#[derive(IntoElement)]
pub struct WorkEmptyLine {
    text: SharedString,
    look: FrameLook,
}

impl WorkEmptyLine {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl WorkEmptyLine {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .pr(self.look.step("u-6"))
            .pl(self.look.step("u-6"))
            .mb(px(self.look.size))
            .w_full()
            .text_center()
            .flex_none()
            .child(self.text)
    }
}

impl RenderOnce for WorkEmptyLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end workEmptyLine

/// empty_state draws the empty state over the body of an empty card ([empty card](../../../docs/spec/example-model.md#empty-card)):
/// the line above the button, in the look of the placeholder: the line in the body text size, the line height `line-height` and
/// the muted color, inside the side padding `u-6`, and the gap `placeholder-gap` and one line between them. The column stacks
/// its children from the bottom and wraps, and the button comes first, so the line stands above the button while both fit, and a
/// body too low for both wraps the line into a second column outside the body, which clips it, and keeps the button, as
/// `emptyCardFrame` of the page lays it out. The line wraps inside the width of the body; the button keeps its label on one line.
pub fn empty_state(
    look: &Look,
    line: impl Into<SharedString>,
    button: impl IntoElement,
) -> impl IntoElement {
    // The row of the generated WorkEmptyState fills the body through this wrapper and centers it; the line is WorkEmptyLine of the
    // spec, whose margin of one line stands above the button, so placeholder-gap and that margin stand between them as the page does
    // (F1987-26.03, F1987-70.13).
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .flex_col()
        .justify_center()
        .child(
            WorkEmptyState::new(look.unframed())
                .part(
                    div()
                        .flex_none()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(button),
                )
                .part(WorkEmptyLine::new(line, look.unframed())),
        )
}
