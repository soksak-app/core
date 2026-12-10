//! The components of the sidebars of the gpuikit workbench: the frame of a sidebar, its head, its sections, the tab strip of a tabs
//! set, its status line and the edge buttons of the hidden sides ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set),
//! [sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)). Each component draws one visible object and
//! takes its measures and colors from a [`SidebarLook`], which reads the chrome metrics of the declarations and the theme of the
//! window. Each element of a declared element name records itself in the element tree through [`Bound`].

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, ParentElement, Pixels, RenderOnce, SharedString, StatefulInteractiveElement,
    Styled, Window,
    base::{Button, Tab},
    div, point,
    prelude::FluentBuilder,
    px,
};

use crate::{
    binder::{Binder, Press},
    components::{FontStack, FrameLook, StackFont, Tipped},
    components_binder::{Bound, Measured},
    components_spec::SpecLength,
    declarations::declarations,
    sidebar_sections::{DrawnSection, DrawnSidebar, SET_RECT, height_of},
};

/// faded is color with its alpha multiplied by share, as the workbench mixes a color into transparency.
pub fn faded(color: Hsla, share: f32) -> Hsla {
    Hsla {
        a: color.a * share,
        ..color
    }
}

/// pressed returns a click handler of a GPUI element that runs press.
fn pressed(press: &Press) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static {
    let press = press.clone();
    move |_, window, cx| press(window, cx)
}

/// SidebarLook holds the chrome metrics of the declarations that the components of a sidebar read, in points at the text size of the
/// window, and the colors of the theme that they draw with.
#[derive(Clone)]
pub struct SidebarLook {
    /// head_h is the height of the head of a window sidebar (`head-h`), sidebar_head_gap the gap of its items (`sidebar-head-gap`) and
    /// card_head_pad its side padding (`card-head-pad`).
    pub head_h: f32,
    pub sidebar_head_gap: f32,
    pub card_head_pad: f32,
    /// frame is the look that the generated parts of a sidebar draw with, and section_cap_h the height of the caption of a section,
    /// the generated `sidebar_section_header_height`, which the layout of a set reads.
    pub frame: FrameLook,
    pub section_cap_h: f32,
    /// section_min_h is the least height of the body of a fill section (`section-min-h`).
    pub section_min_h: f32,
    /// The chips of a tabs set (`sidebar-tab-*`, `tab-gap`, `sidebar-tabs-mb`): the text size and font, the padding, the radius, the
    /// background, the gap, the margin below the strip and the opacity of the chip of a missing section.
    pub tab_text: f32,
    pub tab_font: FontStack,
    pub tab_pad_y: f32,
    pub tab_pad_x: f32,
    pub tab_radius: f32,
    pub tab_bg: Hsla,
    pub tab_gap: f32,
    pub tabs_mb: f32,
    pub tab_miss_opacity: f32,
    /// tab_ring_mix is the accent share of the ring of the selected chip (`set-tab-ring-mix`), and chip_on_mix the accent share of
    /// its background.
    pub tab_ring_mix: f32,
    pub chip_on_mix: f32,
    /// section_head_line is the line height of the text of a chip as a share of its size.
    pub section_head_line: f32,
    /// section_tab_text is the label color of an unselected chip.
    pub section_tab_text: Hsla,
    /// The sidebar notice in the status line of a card sidebar: its gap (the step `u-3`, as the generated sidebarStatus), the width of the top line and its text
    /// size; the status line itself is the generated sidebarStatus.
    pub status_gap: f32,
    pub border_width: f32,
    pub status_text: f32,
    /// fold_button and fold_icon are the sizes of the fold control of a head and of its icon (`fold-button`), fold_radius its corner
    /// radius and fold_hover_mix the text share of its background under the pointer.
    pub fold_button: f32,
    pub fold_icon: f32,
    pub fold_radius: f32,
    pub fold_hover_mix: f32,
    /// edge_gap is the gap and the padding of the button at the edge of a hidden side (`u-4`), edge_radius its radius and
    /// edge_icon the size of its icon.
    pub edge_gap: f32,
    pub edge_radius: f32,
    pub edge_icon: f32,
    pub edge_text: f32,
    /// The colors of the theme: the card, the text, the muted text, the lines, the focus, the soft accent, the third text and the
    /// warning of a status line.
    pub card: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub edge: Hsla,
    pub line2: Hsla,
    pub focus: Hsla,
    pub acc_soft: Hsla,
    pub fg3: Hsla,
    pub warn: Hsla,
}

impl SidebarLook {
    /// declared reads the look from the declarations at the text size and the frame factor of look, with the colors of its theme. The
    /// texts of a sidebar grow with the size setting, and the edge button of a hidden side grows with the frame chrome.
    pub fn declared(look: &FrameLook) -> Self {
        let declared = declarations();
        let length = |name: &str| f32::from(declared.length(name));
        let text =
            |at_base: &str| look.size * declared.number(at_base) / declared.number("text-base");
        let mono = FontStack::declared(declared.font_stack("mono-system"));
        let palette = &look.palette;
        let radius_small = f32::from(look.radius_small());
        Self {
            head_h: length("head-h"),
            sidebar_head_gap: length("sidebar-head-gap"),
            card_head_pad: length("card-head-pad"),
            frame: *look,
            section_cap_h: f32::from(sidebar_section_header_height(look)),
            section_min_h: length("section-min-h"),
            tab_text: length("sidebar-tab-text"),
            tab_font: mono,
            tab_pad_y: length("sidebar-tab-pad-y"),
            tab_pad_x: length("sidebar-tab-pad-x"),
            tab_radius: length("sidebar-tab-r"),
            tab_bg: palette.bg4.into(),
            tab_gap: f32::from(look.step("u-2")),
            tabs_mb: length("sidebar-tabs-mb"),
            tab_miss_opacity: declared.number("sidebar-tab-miss-opacity"),
            tab_ring_mix: declared.share("set-tab-ring-mix"),
            chip_on_mix: declared.number("alpha-3"),
            section_head_line: declared.number("line-height"),
            section_tab_text: palette.fg2.into(),
            status_gap: f32::from(look.step("u-3")),
            border_width: f32::from(palette.bw),
            status_text: text("text-caption-at-base"),
            fold_button: length("fold-button"),
            fold_icon: length("card-icon"),
            fold_radius: radius_small,
            fold_hover_mix: declared.share("inset-mix"),
            edge_gap: f32::from(look.length("u-4")),
            edge_radius: radius_small,
            edge_icon: length("card-icon"),
            edge_text: f32::from(look.text("text-caption-at-base")),
            card: palette.card.into(),
            text: palette.fg.into(),
            text_muted: palette.muted.into(),
            edge: palette.edge.into(),
            line2: palette.line2.into(),
            focus: palette.focus.into(),
            acc_soft: palette.acc_soft.into(),
            fg3: palette.fg3.into(),
            warn: palette.warn.into(),
        }
    }
}

/// CardSurface is the surface of the card id of a window sidebar in its rectangle with the card background, the card line and the card
/// radius, which clips its children (element `core.card`), whose bounds the binder keeps for id ([Binder::reported_bounds]). It keeps
/// whether the pointer is over it, and its head is drawn with that hover, as the fold of the head shows under it (sidebarFoldHold of the
/// spec, F1987-35.30).
#[derive(IntoElement)]
pub struct CardSurface {
    binder: Rc<Binder>,
    id: SharedString,
    rect: Bounds<Pixels>,
    border: f32,
    radius: f32,
    look: SidebarLook,
    head: Box<dyn FnOnce(bool) -> AnyElement>,
    rest: Vec<AnyElement>,
}

impl CardSurface {
    /// new returns the surface of the card id at rect, whose head draws head with the hover of the card, above rest.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        id: impl Into<SharedString>,
        rect: Bounds<Pixels>,
        border: f32,
        radius: f32,
        look: &SidebarLook,
        head: impl FnOnce(bool) -> AnyElement + 'static,
        rest: impl IntoIterator<Item = AnyElement>,
    ) -> Self {
        Self {
            binder: binder.clone(),
            id: id.into(),
            rect,
            border,
            radius,
            look: look.clone(),
            head: Box::new(head),
            rest: rest.into_iter().collect(),
        }
    }
}

impl RenderOnce for CardSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("core.card/{}/hover", self.id).into()),
            window,
            cx,
        );
        let head = (self.head)(hovered);
        Bound::new(
            self.binder.clone(),
            "core.card",
            div()
                .id(ElementId::Name(format!("core.card/{}", self.id).into()))
                .on_hover(on_hover)
                .absolute()
                .left(self.rect.origin.x)
                .top(self.rect.origin.y)
                .w(self.rect.size.width)
                .h(self.rect.size.height)
                .bg(self.look.card)
                .border(px(self.border))
                .border_color(self.look.edge)
                .rounded(px(self.radius))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(head)
                .children(self.rest),
        )
        .item(self.id.to_string())
        .report(self.id.to_string(), serde_json::Value::Null)
    }
}

/// sidebar_content draws the box in which the frame of a sidebar is drawn.
pub fn sidebar_content(
    width: f32,
    height: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div().w(px(width)).h(px(height)).children(children)
}

/// SetInsets are the insets of the set of a sidebar inside its column, which keep the room of a card line and a grip.
#[derive(Clone, Copy, Default)]
pub struct SetInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// sidebar_named_set draws the set of the named sidebar sidebar in its size with its insets (element `core.sidebar` keyed by sidebar, as
/// mygo keys it and the page sets data-key).
pub fn sidebar_named_set(
    binder: &Rc<Binder>,
    sidebar: impl Into<SharedString>,
    width: f32,
    room: f32,
    inset: SetInsets,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> Bound {
    Bound::new(
        binder.clone(),
        "core.sidebar",
        div()
            .flex()
            .flex_col()
            .w(px(width))
            .h(px(room))
            .mt(px(inset.top))
            .mr(px(inset.right))
            .mb(px(inset.bottom))
            .ml(px(inset.left))
            .children(children),
    )
    .item(sidebar)
}

/// sidebar_plain_set draws the set of a sidebar that has no name, in its size.
pub fn sidebar_plain_set(
    width: f32,
    room: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .h(px(room))
        .children(children)
}

/// hidden_set draws the set of a folded sidebar without a place: the element `core.sidebar` out of the layout, and its children, which
/// are the absent elements of its sections.
pub fn hidden_set(
    binder: &Rc<Binder>,
    sidebar: impl Into<SharedString>,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .absolute()
        .size_0()
        .child(Bound::absent(binder.clone(), "core.sidebar").item(sidebar))
        .children(children)
}

/// hidden_tab_list is the tab strip of a folded sidebar without a place (element `core.sidebar.tabs`).
pub fn hidden_tab_list(binder: &Rc<Binder>, sidebar: impl Into<SharedString>) -> impl IntoElement {
    Bound::absent(binder.clone(), "core.sidebar.tabs")
        .item(sidebar)
        .role("tablist")
}

/// hidden_section_name is the name of a section of a folded sidebar without a place (element `core.sidebar.section.name`).
pub fn hidden_section_name(binder: &Rc<Binder>, item: impl Into<SharedString>) -> impl IntoElement {
    Bound::absent(binder.clone(), "core.sidebar.section.name").item(item)
}

/// hidden_status is the status line of a folded card sidebar without a place (element `core.card.sidebar.status`).
pub fn hidden_status(binder: &Rc<Binder>) -> impl IntoElement {
    Bound::absent(binder.clone(), CARD_STATUS_NAME).role("status")
}

/// absent_section is a section that the window holds without a place (element `core.sidebar.section`).
pub fn absent_section(binder: &Rc<Binder>) -> impl IntoElement {
    Bound::absent(binder.clone(), "core.sidebar.section")
}

/// hidden_section_header is the header of a section of a folded sidebar without a place (element `core.sidebar.section.header`).
pub fn hidden_section_header(
    binder: &Rc<Binder>,
    item: impl Into<SharedString>,
) -> impl IntoElement {
    Bound::absent(binder.clone(), "core.sidebar.section.header")
        .item(item)
        .role("listitem")
}

/// hidden_section_tab is the chip of the section name of a folded tabs set without a place (element `core.sidebar.section.tab`).
pub fn hidden_section_tab(
    binder: &Rc<Binder>,
    name: impl Into<SharedString>,
    press: Press,
) -> impl IntoElement {
    let name: SharedString = name.into();
    Bound::absent(binder.clone(), "core.sidebar.section.tab")
        .role("tab")
        .text(name)
        .on_press(press)
}

/// line_box returns the height of a line of the text size size at the line height multiple: its whole points, as a line box of the
/// page takes them ([settings](../../../docs/spec/settings.md)).
pub fn line_box(size: f32, multiple: f32) -> f32 {
    (size * multiple + 1e-3).floor()
}

/// list_column draws the column of the sections of a vertical list at its width in a box of the height room, which scrolls the whole
/// set when the sections do not fit in it ([sections](../../../docs/spec/plugins.md#sections)). id names the scroll state.
pub fn list_column(
    id: impl Into<ElementId>,
    width: f32,
    room: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(width))
        .h(px(room))
        .overflow_y_scroll()
        .child(div().flex().flex_col().w(px(width)).children(children))
}

// generated:begin sidebarSection by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarSection is one section of a set: a column of its element name, labelled by its name, that holds its caption and its body, at the
/// size its layout measures: a row of its size, recorded as the element of its name keyed by its item with the role group and the label
/// label. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarSection {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarSection {
    /// new returns one section of a set: a column of its element name, labelled by its name, that holds its caption and its body, at the size its layout measures of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        size: (
            crate::components_spec::SpecLength,
            crate::components_spec::SpecLength,
        ),
        _look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            size,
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

impl ParentElement for SidebarSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarSection {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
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
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end sidebarSection

// generated:begin sidebarSectionBody by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarSectionBody is the body of a section: the slot where the view of its section surface is placed, at the size its layout measures:
/// a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarSectionBody {
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarSectionBody {
    /// new returns the body of a section: the slot where the view of its section surface is placed, at the size its layout measures.
    pub fn new(
        size: (
            crate::components_spec::SpecLength,
            crate::components_spec::SpecLength,
        ),
        _look: FrameLook,
    ) -> Self {
        Self {
            size,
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

impl ParentElement for SidebarSectionBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarSectionBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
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
            .children(self.children)
    }
}

// generated:end sidebarSectionBody

/// section_row draws the row of the sections of a horizontal list in its size.
pub fn section_row(
    width: f32,
    room: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .w(px(width))
        .h(px(room))
        .children(children)
}

/// CARD_STATUS_NAME is the element name of the status line of a card sidebar; a window sidebar has no status line
/// ([sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)).
pub const CARD_STATUS_NAME: &str = "core.card.sidebar.status";

/// status_text draws the text of a status line in color, on one line that the room cuts.
pub fn status_text(
    text: impl Into<SharedString>,
    look: &SidebarLook,
    color: Hsla,
) -> impl IntoElement {
    div()
        .min_w_0()
        .flex_grow_1()
        .flex_shrink(1.)
        .truncate()
        .text_size(px(look.status_text))
        .text_color(color)
        .child(text.into())
}

// generated:begin sidebarHeadOrder by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarHeadOrder is the order badge of the head of a window sidebar, the place of its side in sidebarOrder counted from 1, in a box
/// filled with acc-soft, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct SidebarHeadOrder {
    text: SharedString,
    look: FrameLook,
}

impl SidebarHeadOrder {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SidebarHeadOrder {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.step("size-caption"))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg)
            .pr(self.look.step("u-2"))
            .pl(self.look.step("u-2"))
            .min_w(declarations().length("order-badge-min"))
            .h(declarations().length("order-badge-min"))
            .line_height(declarations().length("order-badge-min"))
            .flex()
            .justify_center()
            .rounded(self.look.step("r-3"))
            .bg(self.look.palette.acc_soft)
            .child(self.text)
    }
}

impl RenderOnce for SidebarHeadOrder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end sidebarHeadOrder

// generated:begin sidebarHeadTitle by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarHeadTitle is the title of the head of a window sidebar, the title of its set or the name of its side, in one line that ends in an
/// ellipsis where the head cuts it, showing text in the color fg2. It is no element.
#[derive(IntoElement)]
pub struct SidebarHeadTitle {
    text: SharedString,
    look: FrameLook,
}

impl SidebarHeadTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SidebarHeadTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.step("size-small"))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for SidebarHeadTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end sidebarHeadTitle

// generated:begin sidebarHeadLayout by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarHeadLayout is the layout word of the head of a window sidebar, the tab or the list word for the layout of its set, in one line,
/// showing text in the color fg3. A named item is the element of its name, whose text the commands read; an item without a name is no
/// element.
#[derive(IntoElement)]
pub struct SidebarHeadLayout {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl SidebarHeadLayout {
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

impl SidebarHeadLayout {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.step("size-control"))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg3)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for SidebarHeadLayout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end sidebarHeadLayout
// generated:begin sidebarFoldHold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarFoldHold is the holder of the fold control of the head of a window sidebar, which takes no place until the pointer is over the
/// sidebar card or the keyboard focus is in it, keyed by its side: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarFoldHold {
    item: SharedString,
    hovered: bool,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarFoldHold {
    /// new returns the holder of the fold control of the head of a window sidebar, which takes no place until the pointer is over the sidebar card or the keyboard focus is in it, keyed by its side.
    pub fn new(item: impl Into<SharedString>, hovered: bool, _look: FrameLook) -> Self {
        Self {
            item: item.into(),
            hovered,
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

impl ParentElement for SidebarFoldHold {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarFoldHold {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reveal_id = ElementId::Name(format!("{}/{}", "sidebarFoldHold", self.item).into());
        let focus = crate::components::part_focus_handle(
            ElementId::Name(format!("sidebarFoldHold/{}", self.item).into()),
            false,
            window,
            cx,
        );
        let within = focus.contains_focused(window, cx);
        div()
            .id(reveal_id)
            .track_focus(&focus)
            .flex()
            .items_center()
            .flex_none()
            .when(!(self.hovered || within), |row| {
                row.absolute()
                    .w_0()
                    .overflow_hidden()
                    .group_hover("sidebar-window", |style| {
                        crate::components::natural_size(style.relative())
                    })
            })
            .children(self.children)
    }
}

// generated:end sidebarFoldHold
// generated:begin sidebarFold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarFold is the fold control of the head of a window sidebar, the × at the end of the head that turns its side off, keyed by its
/// side: the declared icon icon at the named stroke icon in the color muted, which the hover draws in fg and the background in inset. It is
/// the element of its name with the role button, and label is its name and its tooltip.
#[derive(IntoElement)]
pub struct SidebarFold {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl SidebarFold {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            item: item.into(),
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

impl RenderOnce for SidebarFold {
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
        let background = crate::components::mix(
            self.look.palette.fg,
            declarations().share("inset-mix"),
            crate::components::transparent(),
        );
        let size = self.look.length("card-icon");
        let icon = crate::components::Icon::new(self.icon, size, color).drawn("icon");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("fold-button"))
            .h(self.look.length("fold-button"))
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

// generated:end sidebarFold

// generated:begin sidebarNoSet by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarNoSet is the text that a window sidebar of no set shows in place of its sections, which names where a set is chosen, showing text
/// in the color fg3. It is no element.
#[derive(IntoElement)]
pub struct SidebarNoSet {
    text: SharedString,
    look: FrameLook,
}

impl SidebarNoSet {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SidebarNoSet {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(self.look.step("size-small"))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg3)
            .pt(self.look.step("u-3"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-3"))
            .pl(self.look.step("u-4"))
            .child(self.text)
    }
}

impl RenderOnce for SidebarNoSet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end sidebarNoSet

// generated:begin sidebarSectionHeader by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarSectionHeader is the caption of a section in a list set, a list item named by its section: one line of its name between the
/// margins of the caption, with no band and no rule: a row, recorded as the element of its name keyed by its item with the role listitem
/// and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarSectionHeader {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarSectionHeader {
    /// new returns the caption of a section in a list set, a list item named by its section: one line of its name between the margins of the caption, with no band and no rule of the element name name.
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

impl ParentElement for SidebarSectionHeader {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarSectionHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "listitem", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-3"))
            .pt(self.look.length("sidebar-section-mt"))
            .pr(self.look.step("u-4"))
            .pb(self.look.length("sidebar-section-mb"))
            .pl(self.look.step("u-4"))
            .w_full()
            .h(sidebar_section_header_height(&self.look))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("listitem")
            .text(self.label)
    }
}

/// sidebar_section_header_height is the height of the caption of a section in a list set, a list item named by its section: one line of its
/// name between the margins of the caption, with no band and no rule: the line sidebar-section-line between the top and the bottom side of
/// its padding, which a layout reads.
pub fn sidebar_section_header_height(look: &FrameLook) -> Pixels {
    let look = look.unframed();
    look.line_up(look.text("sidebar-section-at-base"), "sidebar-section-line")
        + look.length("sidebar-section-mt")
        + look.length("sidebar-section-mb")
}

// generated:end sidebarSectionHeader

// generated:begin sidebarStatus by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarStatus is the status line at the bottom of a card sidebar, a status named by its sidebar: one line foot-h high under its top line
/// that holds the status text of the sidebar or, in place of it, the sidebar notice: a row whose top line has the width top_line, recorded
/// as the element of its name keyed by its item with the role status and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarStatus {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    top_line: Pixels,
    insidebarcardfolded: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarStatus {
    /// new returns the status line at the bottom of a card sidebar, a status named by its sidebar: one line foot-h high under its top line that holds the status text of the sidebar or, in place of it, the sidebar notice of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        top_line: Pixels,
        insidebarcardfolded: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            top_line,
            insidebarcardfolded,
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

impl ParentElement for SidebarStatus {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarStatus {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "status", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .h(self.look.length("foot-h"))
            .px(self.look.step("u-4"))
            .gap(self.look.step("u-3"))
            .w_full()
            .border_t(self.top_line)
            .border_color(p.edge)
            .when(self.insidebarcardfolded, |row| row.hidden())
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("status")
            .text(self.label)
    }
}

// generated:end sidebarStatus

// generated:begin sidebarGrip by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarGripDrag is the value that GPUI carries while a SidebarGrip is dragged: the key of the seam.
#[derive(Clone, Debug)]
pub struct SidebarGripDrag {
    pub key: String,
}

/// SidebarGrip is the grip band on the inner edge of a card sidebar: a drag sizes the side and a press folds or opens it, and a folded side
/// shows three dots at its center, the band on the inner edge of its side of its parent, the element of its name of the role separator.
#[derive(IntoElement)]
pub struct SidebarGrip {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    side: SharedString,
    folded: bool,
    title: SharedString,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    size: Option<(SharedString, serde_json::Value)>,
    look: FrameLook,
}

impl SidebarGrip {
    /// new returns the grip band on the inner edge of a card sidebar: a drag sizes the side and a press folds or opens it, and a folded
    /// side shows three dots at its center, the element name keyed by key on the inner edge of side, top, bottom, left or right, folded
    /// while folded is set and named by title.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        side: impl Into<SharedString>,
        folded: bool,
        title: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            side: crate::components::choice_or(
                "sidebarGrip",
                "side",
                side.into(),
                "left",
                &["top", "bottom", "left", "right"],
            ),
            folded,
            title: title.into(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            size: None,
            look,
        }
    }

    /// on_press sets the handler that a press runs.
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
            crate::settings_controls::Control::new(self.name.clone(), self.title.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }

    /// size records command with params as the command that a drag of the seam runs.
    pub fn size(mut self, command: impl Into<SharedString>, params: serde_json::Value) -> Self {
        self.size = Some((command.into(), params));
        self
    }
}

impl RenderOnce for SidebarGrip {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let d = declarations();
        let (thick, dot, spacing) = (
            d.length("divider"),
            d.length("grip-dot"),
            d.length("grip-dot-spacing"),
        );
        let rest = crate::components::mix(
            self.look.palette.muted,
            declarations().share("sp-grip-mix"),
            crate::components::transparent(),
        );
        let active = self.look.palette.focus;
        let across = matches!(self.side.as_ref(), "top" | "bottom");
        let group = SharedString::from(format!("{}:{}", self.name, self.key));
        let look = crate::components::Look {
            palette: self.look.palette,
            size: self.look.size,
        };
        let press = self.press.clone();
        let strip = crate::components::accessible(
            div().id(ElementId::Name(group.clone())),
            "separator",
            self.title.clone(),
        )
        .group(group.clone())
        .absolute()
        .map(|strip| match self.side.as_ref() {
            "top" => strip.left_0().right_0().bottom_0().h(thick),
            "bottom" => strip.left_0().right_0().top_0().h(thick),
            "left" => strip.top_0().bottom_0().right_0().w(thick),
            _ => strip.top_0().bottom_0().left_0().w(thick),
        })
        .map(|strip| match (self.folded, across) {
            (true, _) => strip.cursor_pointer(),
            (false, true) => strip.cursor_row_resize(),
            (false, false) => strip.cursor_col_resize(),
        })
        .tipped(self.title.clone(), look)
        .when_some(press.clone(), |strip, press| {
            strip.on_click(move |_, window, cx| press(window, cx))
        })
        .on_drag(
            SidebarGripDrag {
                key: self.key.to_string(),
            },
            |_, _, _, cx| {
                // The side follows the pointer, so the pointer carries no view.
                gpui_kit::AppContext::new(cx, |_| gpui_kit::EmptyView)
            },
        )
        .when(self.folded, |strip| {
            // The dots stand spacing apart from center to center along the side, as the shadows of the page dot do.
            let dots = (0..3).map(|_| {
                div()
                    .flex_shrink_0()
                    .size(dot)
                    .rounded(dot / 2.)
                    .bg(rest)
                    .group_hover(group.clone(), |dot| dot.bg(active))
            });
            strip.flex().items_center().justify_center().child(
                div()
                    .flex()
                    .map(|row| match across {
                        true => row.flex_row(),
                        false => row.flex_col(),
                    })
                    .gap(spacing - dot)
                    .children(dots),
            )
        });
        let bound = Bound::new(self.binder.clone(), self.name.clone(), strip)
            .item(self.key.clone())
            .role("separator");
        let bound = match self.size {
            Some((command, params)) => bound.command(command).params(params),
            None => bound,
        };
        match press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end sidebarGrip

// generated:begin sidebarCard by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarCard is the body of a card sidebar, the side inside a content card that holds its set, its status line and its grip: a clipped
/// column on the card color that fills the place of the side, with its line on the inner edge of its side: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SidebarCard {
    folded: bool,
    side: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarCard {
    /// new returns the body of a card sidebar, the side inside a content card that holds its set, its status line and its grip: a clipped column on the card color that fills the place of the side, with its line on the inner edge of its side.
    pub fn new(folded: bool, side: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            folded,
            side: crate::components::choice_or(
                "sidebarCard",
                "side",
                side.into(),
                "left",
                &["left", "right", "top", "bottom"],
            ),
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

impl ParentElement for SidebarCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .h_full()
            .relative()
            .overflow_hidden()
            .w_full()
            .bg(p.card)
            .border_r(p.bw)
            .border_color(p.edge)
            .when(&*self.side == "right", |row| {
                row.border_t(gpui_kit::px(0.))
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(p.bw)
            })
            .when(&*self.side == "top", |row| {
                row.border_t(gpui_kit::px(0.))
                    .border_r(gpui_kit::px(0.))
                    .border_b(p.bw)
                    .border_l(gpui_kit::px(0.))
            })
            .when(&*self.side == "bottom", |row| {
                row.border_t(p.bw)
                    .border_r(gpui_kit::px(0.))
                    .border_b(gpui_kit::px(0.))
                    .border_l(gpui_kit::px(0.))
            })
            .children(self.children)
    }
}

// generated:end sidebarCard
// generated:begin sidebarEdge by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarEdge is the edge of a hidden window side with a choice: a strip 22 points wide, 2 points from its side and 30% short at each end,
/// that holds the button of the side and is shown while the content area of the stage is hovered: a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct SidebarEdge {
    side: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarEdge {
    /// new returns the edge of a hidden window side with a choice: a strip 22 points wide, 2 points from its side and 30% short at each end, that holds the button of the side and is shown while the content area of the stage is hovered.
    pub fn new(side: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            side: crate::components::choice_or(
                "sidebarEdge",
                "side",
                side.into(),
                "left",
                &["left", "right", "top", "bottom"],
            ),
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

impl ParentElement for SidebarEdge {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarEdge {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_center()
            .absolute()
            .map(|row| {
                if &*self.side == "left" {
                    row.left(self.look.length("sidebar-edge-inset"))
                        .top(gpui_kit::relative(0.3))
                        .w(self.look.length("sidebar-edge-w"))
                        .bottom(gpui_kit::relative(0.3))
                } else if &*self.side == "right" {
                    row.top(gpui_kit::relative(0.3))
                        .w(self.look.length("sidebar-edge-w"))
                        .right(self.look.length("sidebar-edge-inset"))
                        .bottom(gpui_kit::relative(0.3))
                } else if &*self.side == "top" {
                    row.left(gpui_kit::relative(0.3))
                        .top(self.look.length("sidebar-edge-inset"))
                        .h(self.look.length("sidebar-edge-w"))
                        .right(gpui_kit::relative(0.3))
                } else if &*self.side == "bottom" {
                    row.left(gpui_kit::relative(0.3))
                        .h(self.look.length("sidebar-edge-w"))
                        .right(gpui_kit::relative(0.3))
                        .bottom(self.look.length("sidebar-edge-inset"))
                } else {
                    row
                }
            })
            .opacity(0.)
            .group_hover("stage", |style| {
                style
                    .opacity(1.)
                    .border(self.look.palette.bw)
                    .border_dashed()
                    .border_color(self.look.palette.line2)
                    .bg(self.look.palette.bg2)
            })
            .children(self.children)
    }
}

// generated:end sidebarEdge
// generated:begin sidebarEdgeButton by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

use gpui_kit::base::TestTextExt as _;
/// SidebarEdgeButton is the button of the edge of a hidden window side: the plus icon, then the side name, which runs the side switch on in
/// one line and takes the focus; its name stands fg3 at rest and fg on hover, showing label in the color fg3, which the hover draws in fg
/// and the background in acc-soft and the border in rail. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct SidebarEdgeButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    icon: SharedString,
    item: SharedString,
    side: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl SidebarEdgeButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        side: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            icon: icon.into(),
            item: item.into(),
            side: crate::components::choice_or(
                "sidebarEdgeButton",
                "side",
                side.into(),
                "top",
                &["left", "right", "top", "bottom"],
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

impl SidebarEdgeButton {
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
        let hover_background = self.look.palette.acc_soft;
        let hover_border = self.look.palette.rail;
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/hover", self.name).into()),
            window,
            cx,
        );
        let hover = hovered;
        let mut color = self.look.palette.fg3;
        if hover {
            color = self.look.palette.fg;
        }
        let icon_hover = Some(fg);
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .on_hover(on_hover)
            .flex()
            .when(&*self.side == "left", |row| row.flex_col())
            .when(&*self.side == "right", |row| row.flex_col())
            .items_center()
            .gap(self.look.step("u-2"))
            .group("sidebarEdgeButton")
            .text_color(self.look.palette.fg3)
            .pr(self.look.step("u-4"))
            .pl(self.look.step("u-4"))
            .rounded(self.look.step("r-2"))
            .border(self.look.palette.bw)
            .border_color(crate::components::transparent())
            .when(hover, |button| button.border_dashed())
            .hover(move |style| {
                style
                    .text_color(fg)
                    .bg(hover_background)
                    .border_color(hover_border)
            })
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                crate::components::Icon::new(
                    self.icon.clone(),
                    declarations().length("card-icon"),
                    color,
                )
                .drawn("design")
                .group_hover("sidebarEdgeButton", icon_hover),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-caption-at-base"))
                    .when(&*self.side == "left", |text| {
                        text.children(self.label.chars().map(|c| div().child(c.to_string())))
                    })
                    .when(&*self.side == "right", |text| {
                        text.children(self.label.chars().map(|c| div().child(c.to_string())))
                    })
                    .when(!(&*self.side == "left" || &*self.side == "right"), |text| {
                        text.child(self.label.clone())
                    })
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

impl RenderOnce for SidebarEdgeButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end sidebarEdgeButton

// generated:begin sidebarSectionName by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarSectionName is the name of a section in its caption, in one line that ends in an ellipsis where the caption cuts it, showing text
/// in the color fg3. It is the element of its name.
#[derive(IntoElement)]
pub struct SidebarSectionName {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    item: SharedString,
    look: FrameLook,
}

impl SidebarSectionName {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        item: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            item: item.into(),
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl SidebarSectionName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("sidebar-section-at-base"))
            .line_height(self.look.line_up(
                self.look.text("sidebar-section-at-base"),
                "sidebar-section-line",
            ))
            .font_weight(FontWeight(declarations().number("sidebar-section-weight")))
            .stack_font(&FontStack::declared(
                declarations().font_stack("mono-system"),
            ))
            .text_color(self.look.palette.fg3)
            .child(self.text.clone());
        Bound::new(self.binder, self.name, text)
            .item(self.item.clone())
            .text(self.text)
    }
}

impl RenderOnce for SidebarSectionName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end sidebarSectionName
// generated:begin sidebarTabStrip by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarTabStrip is the strip of section chips of a tabs set, wrapping at the width: a row, recorded as the element of its name keyed by
/// its item with the role tablist. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarTabStrip {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarTabStrip {
    /// new returns the strip of section chips of a tabs set, wrapping at the width of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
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

impl ParentElement for SidebarTabStrip {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarTabStrip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let row = gpui_kit::base::Tabs::new(id)
            .flex()
            .flex_wrap()
            .gap(self.look.step("u-2"))
            .mb(self.look.length("sidebar-tabs-mb"))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.key.clone())
            .role("tablist")
    }
}

// generated:end sidebarTabStrip
// generated:begin sidebarTab by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarTab is a tab of a set of the tab layout (.sb-tab): the name of its section in mono on bg4, on chip-on in fg with the rail ring
/// while it is selected, and dimmed and struck through while its plugin is missing, showing label in the color fg2. It is the element of
/// its name with the role tab.
#[derive(IntoElement)]
pub struct SidebarTab {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    selected: bool,
    missing: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl SidebarTab {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        selected: bool,
        missing: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            selected,
            missing,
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

impl SidebarTab {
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
        let button = crate::components::accessible(div().id(id), "tab", self.label.clone())
            .aria_selected(self.selected)
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .flex_none()
            .text_color(self.look.palette.fg2)
            .pt(declarations().length("sidebar-tab-pad-y"))
            .pr(declarations().length("sidebar-tab-pad-x"))
            .pb(declarations().length("sidebar-tab-pad-y"))
            .pl(declarations().length("sidebar-tab-pad-x"))
            .rounded(declarations().length("sidebar-tab-r"))
            .bg(self.look.palette.bg4)
            .when(self.selected, |button| {
                button
                    .text_color(self.look.palette.fg)
                    .bg(self.look.alpha(self.look.palette.rail, "alpha-3"))
                    .font_weight(self.look.weight("weight-strong"))
                    .shadow(vec![gpui_kit::BoxShadow {
                        color: crate::components::mix(
                            self.look.palette.rail,
                            declarations().share("set-tab-ring-mix"),
                            crate::components::transparent(),
                        )
                        .into(),
                        offset: gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)),
                        blur_radius: gpui_kit::px(0.),
                        spread_radius: self.look.palette.bw,
                        inset: true,
                    }])
            })
            .when(self.missing, |button| {
                button
                    .opacity(declarations().number("sidebar-tab-miss-opacity"))
                    .line_through()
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
                    .text_size(declarations().length("sidebar-tab-text"))
                    .line_height(self.look.line_of(
                        declarations().length("sidebar-tab-text"),
                        "sidebar-section-line",
                    ))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("tab")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for SidebarTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end sidebarTab

/// sidebar_edge_button draws the button at the edge of a hidden side in its place (element `core.sidebar.edge`), the design `.edge`:
/// the card background and the line2 border, the focus border on the soft accent under the pointer, and the plus icon with the side
/// name, whose characters stand one per line on a left or right edge. The side name identifies the button, one for each side.
pub fn sidebar_edge_button(
    binder: &Rc<Binder>,
    place: Bounds<Pixels>,
    label: &str,
    vertical: bool,
    look: &SidebarLook,
    press: Press,
    icon: impl IntoElement,
) -> impl IntoElement {
    let (focus, soft) = (look.focus, look.acc_soft);
    let icon = div().size(px(look.edge_icon)).flex_shrink_0().child(icon);
    let text = |text: SharedString| {
        div()
            .whitespace_nowrap()
            .text_size(px(look.edge_text))
            .text_color(look.fg3)
            .child(text)
    };
    let content = if vertical {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(look.edge_gap))
            .child(icon)
            .children(label.chars().map(|c| text(c.to_string().into())))
    } else {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(look.edge_gap))
            .child(icon)
            .child(text(SharedString::from(label.to_string())))
    };
    Bound::new(
        binder.clone(),
        "core.sidebar.edge",
        div()
            .absolute()
            .left(place.origin.x)
            .top(place.origin.y)
            .child(
                Button::new(ElementId::Name(format!("sidebar-edge-{label}").into()))
                    .accessibility_label(SharedString::from(label.to_string()))
                    .w(place.size.width)
                    .h(place.size.height)
                    .p(px(look.edge_gap))
                    .border(px(look.border_width))
                    .border_color(look.line2)
                    .rounded(px(look.edge_radius))
                    .bg(look.card)
                    .hover(move |style| style.border_color(focus).bg(soft))
                    .on_click(pressed(&press))
                    .child(content),
            ),
    )
    .role("button")
    .text(label)
    .disabled(false)
    .on_press(press)
}

/// sidebar_edge_absent is the button of a hidden side while the pointer is outside the content area, which keeps it out of the layout.
pub fn sidebar_edge_absent(binder: &Rc<Binder>, press: Press) -> impl IntoElement {
    Bound::absent(binder.clone(), "core.sidebar.edge")
        .role("button")
        .on_press(press)
}

/// caption_h is the height of the caption of section in a list set: the caption row when the section declares it and none otherwise.
pub fn caption_h(section: &DrawnSection, look: &SidebarLook) -> f32 {
    if section.section.caption {
        look.section_cap_h
    } else {
        0.
    }
}

/// section_heights returns the height of the body of each section of a vertical list in a set of the height room: a section with a
/// height has it, fill sections share what the other sections leave, each keeping its caption and the least height `section-min-h`,
/// and the sections with a height give way together when the set is shorter, because a section view is a native view that no
/// overflow clips ([sections](../../../docs/spec/plugins.md#sections)). The set scrolls what still does not fit.
pub fn section_heights(sections: &[DrawnSection], look: &SidebarLook, room: f32) -> Vec<f32> {
    let (mut fixed, mut fill_caps, mut fills) = (0., 0., 0usize);
    for section in sections {
        let caption = caption_h(section, look);
        match height_of(&section.section) {
            Some(points) => fixed += caption + points,
            None => {
                fills += 1;
                fill_caps += caption;
            }
        }
    }
    let least = look.section_min_h;
    let share = match fills {
        0 => least,
        _ => least.max((room - fixed - fill_caps) / fills as f32),
    };
    let over = if fills > 0 && share > least {
        0.
    } else {
        fixed + fill_caps + fills as f32 * least - room
    };
    let scale = if over > 0. && fixed > 0. {
        (1. - over / fixed).max(0.)
    } else {
        1.
    };
    sections
        .iter()
        .map(|section| {
            let caption = caption_h(section, look);
            match height_of(&section.section) {
                Some(points) => ((caption + points) * scale - caption).max(0.),
                None => share,
            }
        })
        .collect()
}

/// SetCalls are what the set of a sidebar asks of its window: seat returns the native view element of a section surface id, which
/// fills the body of its section and records its slot, and select returns the press that selects a section id of a tabs set with
/// `core.sidebar.section.select`.
pub struct SetCalls<'a> {
    pub seat: &'a dyn Fn(&str) -> AnyElement,
    pub select: &'a dyn Fn(&str) -> Press,
    /// empty draws what a window sidebar of no set shows in place of its sections
    /// ([sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)).
    pub empty: &'a dyn Fn() -> AnyElement,
}

/// section_caption draws the caption of section in a list set when it declares one, its name as the design text line `.sb-sec`.
fn section_caption(
    binder: &Rc<Binder>,
    sidebar: &str,
    section: &DrawnSection,
    look: &SidebarLook,
) -> Option<AnyElement> {
    let name = section.section.name.clone();
    let item = format!("{sidebar}/{}", section.section.id);
    section.section.caption.then(|| {
        SidebarSectionHeader::new(
            binder,
            "core.sidebar.section.header",
            name.clone(),
            item.clone(),
            look.frame,
        )
        .child(SidebarSectionName::new(
            binder,
            "core.sidebar.section.name",
            name,
            item,
            look.frame,
        ))
        .into_any_element()
    })
}

/// sidebar_set draws the set of the sections of sidebar, the one set component of a window sidebar and of a side of a content card,
/// in a set area width wide and room high ([sections](../../../docs/spec/plugins.md#sections)): a vertical list stacks its sections
/// at their heights and scrolls, a horizontal list shares the width among its sections, and a tabs set draws the strip of its chips
/// in the order of the set, a missing section struck through, and the body of the selected section below it. The body of each shown
/// section holds the native view of its section surface, whose slot is its seat
/// ([section seats](../../../docs/spec/native-surfaces.md#section-seats)). The set (element `core.sidebar`) reports the rectangle
/// that it draws in under the sidebar id ([SET_RECT]). A folded side draws its set without a place. An open sidebar without a set draws
/// no element and an empty set area, whose rectangle it reports under the same name, as the page reports the box of its empty set
/// ([external sidebars](../../../docs/spec/external-sidebars.md)). rail
/// is the accent of the chip of the selected section.
pub fn sidebar_set(
    binder: &Rc<Binder>,
    look: &SidebarLook,
    sidebar: &DrawnSidebar,
    (width, room): (f32, f32),
    rail: Hsla,
    calls: SetCalls,
) -> Option<AnyElement> {
    if sidebar.set.is_none() {
        return sidebar.open.then(|| {
            Measured::new(
                binder.clone(),
                SET_RECT,
                sidebar.sidebar.clone(),
                sidebar_plain_set(
                    width.max(0.),
                    room.max(0.),
                    sidebar.window.then(|| (calls.empty)()),
                ),
            )
            .into_any_element()
        });
    }
    if !sidebar.open {
        return Some(folded_set(binder, sidebar, calls.select).into_any_element());
    }
    let (width, room) = (width.max(0.), room.max(0.));
    let content = match (sidebar.tabs(), sidebar.orientation()) {
        (true, _) => tabs_set(binder, look, sidebar, (width, room), &calls),
        (false, "horizontal") => {
            let share = match sidebar.sections.len() {
                0 => 0.,
                count => width / count as f32,
            };
            section_row(
                width,
                room,
                sidebar.sections.iter().map(|section| {
                    let body = room - caption_h(section, look);
                    SidebarSection::new(
                        binder,
                        "core.sidebar.section",
                        section.section.name.clone(),
                        format!("{}/{}", sidebar.sidebar, section.section.id),
                        (SpecLength::Px(share), SpecLength::Px(room)),
                        look.frame,
                    )
                    .children(
                        section_caption(binder, &sidebar.sidebar, section, look)
                            .into_iter()
                            .chain([SidebarSectionBody::new(
                                (SpecLength::Px(share), SpecLength::Px(body.max(0.))),
                                look.frame,
                            )
                            .children([(calls.seat)(&section.surface_id)])
                            .into_any_element()]),
                    )
                }),
            )
            .into_any_element()
        }
        (false, _) => {
            let heights = section_heights(&sidebar.sections, look, room);
            list_column(
                SharedString::from(format!("core.sidebar/{}", sidebar.sidebar)),
                width,
                room,
                sidebar
                    .sections
                    .iter()
                    .zip(heights)
                    .map(|(section, height)| {
                        SidebarSection::new(
                            binder,
                            "core.sidebar.section",
                            section.section.name.clone(),
                            format!("{}/{}", sidebar.sidebar, section.section.id),
                            (SpecLength::Px(width), SpecLength::Content),
                            look.frame,
                        )
                        .children(
                            section_caption(binder, &sidebar.sidebar, section, look)
                                .into_iter()
                                .chain([SidebarSectionBody::new(
                                    (SpecLength::Px(width), SpecLength::Px(height)),
                                    look.frame,
                                )
                                .children([(calls.seat)(&section.surface_id)])
                                .into_any_element()]),
                        )
                    }),
            )
            .into_any_element()
        }
    };
    Some(
        sidebar_named_set(
            binder,
            sidebar.sidebar.clone(),
            width,
            room,
            SetInsets::default(),
            [content],
        )
        .measure(sidebar.sidebar.clone())
        .into_any_element(),
    )
}

/// tabs_set draws the strip of the chips of a tabs set and the body of its selected section; every other section stays without a
/// place.
fn tabs_set(
    binder: &Rc<Binder>,
    look: &SidebarLook,
    sidebar: &DrawnSidebar,
    (width, room): (f32, f32),
    calls: &SetCalls,
) -> AnyElement {
    let loaded = |id: &str| {
        sidebar
            .sections
            .iter()
            .find(|section| section.section.id == id)
    };
    let chips = sidebar.order.iter().map(|id| match loaded(id) {
        Some(section) => SidebarTab::new(
            binder,
            "core.sidebar.section.tab",
            section.section.name.clone(),
            format!("{}/{id}", sidebar.sidebar),
            sidebar.tab.as_deref() == Some(id.as_str()),
            false,
            look.frame,
        )
        .on_press((calls.select)(id))
        .into_any_element(),
        // A tab of a missing section is dimmed and its name struck through; it selects nothing
        // ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
        None => SidebarTab::new(
            binder,
            "core.sidebar.section.tab",
            id.clone(),
            format!("{}/{id}", sidebar.sidebar),
            false,
            true,
            look.frame,
        )
        .into_any_element(),
    });
    // The generated strip is the Tabs of gpui-base (behavior roving), which moves the focus among its chips with the arrows, Home and End.
    let strip = div()
        .flex()
        .flex_col()
        .w(px(width))
        .child(
            SidebarTabStrip::new(
                binder,
                "core.sidebar.tabs",
                sidebar.sidebar.clone(),
                look.frame,
            )
            .children(chips),
        )
        .into_any_element();
    let sections = sidebar.sections.iter().map(|section| {
        if sidebar.tab.as_deref() != Some(section.section.id.as_str()) {
            return absent_section(binder).into_any_element();
        }
        // The section of the selected tab fills the room that the strip leaves, whatever height its plugin declares (sidebarSet).
        let height = SpecLength::Fill;
        SidebarSection::new(
            binder,
            "core.sidebar.section",
            section.section.name.clone(),
            format!("{}/{}", sidebar.sidebar, section.section.id),
            (SpecLength::Content, height),
            look.frame,
        )
        .children([SidebarSectionBody::new((SpecLength::Px(width), SpecLength::Fill), look.frame)
            .children([(calls.seat)(&section.surface_id)])
            .into_any_element()])
        .into_any_element()
    });
    // The column of the tabs stands in the set of its side column, which holds the margin of the side, so it takes none of its own.
    SidebarSet::new(
        (SpecLength::Px(width), SpecLength::Px(room)),
        false,
        false,
        false,
        false,
        false,
        false,
        look.frame,
    )
        .children([strip].into_iter().chain(sections))
        .into_any_element()
}

/// folded_set draws the set of a folded side as the page keeps it under `display: none`: the set, the strip and the chips of a tabs
/// set, and each section with the caption of a list section that declares one, all without a place, so the elements of each name
/// keep the order of the sidebars. No section body is drawn, so the placement keeps every seat of the side hidden.
fn folded_set(
    binder: &Rc<Binder>,
    sidebar: &DrawnSidebar,
    select: &dyn Fn(&str) -> Press,
) -> impl IntoElement {
    let mut parts: Vec<AnyElement> = Vec::new();
    if sidebar.tabs() {
        parts.push(hidden_tab_list(binder, sidebar.sidebar.clone()).into_any_element());
        parts.extend(sidebar.sections.iter().map(|section| {
            hidden_section_tab(
                binder,
                section.section.name.clone(),
                select(&section.section.id),
            )
            .into_any_element()
        }));
    }
    for section in &sidebar.sections {
        parts.push(absent_section(binder).into_any_element());
        if !sidebar.tabs() && section.section.caption {
            // The caption and its name are keyed by the sidebar and the section, as mygo keys them (sectionItem).
            let item = format!("{}/{}", sidebar.sidebar, section.section.id);
            parts.push(hidden_section_header(binder, item.clone()).into_any_element());
            parts.push(hidden_section_name(binder, item).into_any_element());
        }
    }
    hidden_set(binder, sidebar.sidebar.clone(), parts)
}

// generated:begin sidebarWindow by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarWindow is the frame of a window sidebar: a card at one side of the work area that holds the head row and the set, clipped to its
/// rectangle: a row in card, recorded as the element of its name keyed by its item with the role group and the label label. Its children
/// are its items.
#[derive(IntoElement)]
pub struct SidebarWindow {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
    seam: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarWindow {
    /// new returns the frame of a window sidebar: a card at one side of the work area that holds the head row and the set, clipped to its rectangle of the element name name.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        left: Pixels,
        top: Pixels,
        width: Pixels,
        height: Pixels,
        seam: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            left,
            top,
            width,
            height,
            seam,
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

impl ParentElement for SidebarWindow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarWindow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .overflow_hidden()
            .group("sidebar-window")
            .absolute()
            .left(self.left)
            .top(self.top)
            .w(self.width)
            .h(self.height)
            .bg(p.card)
            .border_t(if self.seam { px(0.) } else { p.bw })
            .border_r(if self.seam { px(0.) } else { p.bw })
            .border_b(if self.seam { px(0.) } else { p.bw })
            .border_l(if self.seam { px(0.) } else { p.bw })
            .border_color(p.edge)
            .rounded(if self.seam { px(0.) } else { p.r })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
            .report(self.item.to_string(), serde_json::Value::Null)
    }
}

// generated:end sidebarWindow
// generated:begin sidebarHead by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarHead is the head row of a window sidebar card, a row of head-h that holds the order badge, the title and the layout word of its
/// set and the fold control in one line that is cut at its end, named by its side as <side> 창 사이드바 in every host: a row, recorded as the
/// element of its name keyed by its item with the role status and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarHead {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarHead {
    /// new returns the head row of a window sidebar card, a row of head-h that holds the order badge, the title and the layout word of its set and the fold control in one line that is cut at its end, named by its side as <side> 창 사이드바 in every host of the element name name.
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

impl ParentElement for SidebarHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "status", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .relative()
            .overflow_hidden()
            .h(self.look.length("head-h"))
            .px(self.look.length("card-head-pad"))
            .gap(self.look.length("sidebar-head-gap"))
            .w_full()
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("status")
            .text(self.label)
    }
}

// generated:end sidebarHead

// generated:begin sidebarLineHold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarLineHold is the holder of the notice line of a sidebar, which grows across the free width and which the pointer or the keyboard
/// focus holds: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarLineHold {
    children: Vec<gpui_kit::AnyElement>,
    hold: Option<crate::components::Hold>,
}

impl SidebarLineHold {
    /// new returns the holder of the notice line of a sidebar, which grows across the free width and which the pointer or the keyboard focus holds.
    pub fn new(_look: FrameLook) -> Self {
        Self {
            children: Vec::new(),
            hold: None,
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

impl ParentElement for SidebarLineHold {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl SidebarLineHold {
    fn object(self, _: &mut Window, _: &mut App) -> gpui_kit::Div {
        div()
            .flex()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

impl SidebarLineHold {
    /// hold reports the pointer on the object to the handler of hold and keeps its focus handle, which holds the focus of its items.
    pub fn hold(mut self, hold: crate::components::Hold) -> Self {
        self.hold = Some(hold);
        self
    }
}

impl RenderOnce for SidebarLineHold {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hold = self.hold.take();
        let object = self.object(window, cx);
        crate::components::Hold::on(hold, object)
    }
}

// generated:end sidebarLineHold

// generated:begin sidebarTabsBox by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarTabsBox is the box of the tab strip of a sidebar and the margin below it, at the measured height of the strip: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarTabsBox {
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    children: Vec<gpui_kit::AnyElement>,
}

impl SidebarTabsBox {
    /// new returns the box of the tab strip of a sidebar and the margin below it, at the measured height of the strip.
    pub fn new(
        size: (
            crate::components_spec::SpecLength,
            crate::components_spec::SpecLength,
        ),
        _look: FrameLook,
    ) -> Self {
        Self {
            size,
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

impl ParentElement for SidebarTabsBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarTabsBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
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
            .children(self.children)
    }
}

// generated:end sidebarTabsBox
// generated:begin sidebarSet by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

/// SidebarSet is the set of a sidebar, which fills its size and scrolls its sections in a column, or lays a horizontal list out in a row; a
/// tabs set holds its tab strip and selected section: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SidebarSet {
    size: (
        crate::components_spec::SpecLength,
        crate::components_spec::SpecLength,
    ),
    horizontal_list: bool,
    insidebarcardsideleft: bool,
    insidebarcardsideright: bool,
    insidebarcardsidetop: bool,
    insidebarcardsidebottom: bool,
    insidebarcardfolded: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    scroll: Option<gpui_kit::ScrollHandle>,
}

impl SidebarSet {
    /// new returns the set of a sidebar, which fills its size and scrolls its sections in a column, or lays a horizontal list out in a row; a tabs set holds its tab strip and selected section.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        size: (
            crate::components_spec::SpecLength,
            crate::components_spec::SpecLength,
        ),
        horizontal_list: bool,
        insidebarcardsideleft: bool,
        insidebarcardsideright: bool,
        insidebarcardsidetop: bool,
        insidebarcardsidebottom: bool,
        insidebarcardfolded: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            size,
            horizontal_list,
            insidebarcardsideleft,
            insidebarcardsideright,
            insidebarcardsidetop,
            insidebarcardsidebottom,
            insidebarcardfolded,
            look: look.unframed(),
            children: Vec::new(),
            scroll: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// scrolled_by makes the row scroll by the scroll handle scroll of its caller, which the rows inside it scroll into view.
    pub fn scrolled_by(mut self, scroll: &gpui_kit::ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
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

impl ParentElement for SidebarSet {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarSet {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id("sidebarSet")
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .when_some(self.scroll.clone(), |row, scroll| row.track_scroll(&scroll))
            .when(self.horizontal_list, |row| row.flex_row())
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
            .flex_auto()
            .when(self.insidebarcardsideleft, |row| {
                row.mr(self.look.length("divider"))
            })
            .when(self.insidebarcardsideright, |row| {
                row.ml(self.look.length("divider"))
            })
            .when(self.insidebarcardsidetop, |row| {
                row.mb(self.look.length("divider"))
            })
            .when(self.insidebarcardsidebottom, |row| {
                row.mt(self.look.length("divider"))
            })
            .when(self.insidebarcardfolded, |row| row.hidden())
            .children(self.children)
    }
}

// generated:end sidebarSet
