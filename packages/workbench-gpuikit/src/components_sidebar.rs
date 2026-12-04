//! The components of the sidebars of the gpuikit workbench: the frame of a sidebar, its head, its sections, the tab strip of a tabs
//! set, its status line and the edge buttons of the hidden sides ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set),
//! [sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)). Each component draws one visible object and
//! takes its measures and colors from a [`SidebarLook`], which reads the chrome metrics of the declarations and the theme of the
//! window. Each element of a declared element name records itself in the element tree through [`Named`].

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, Display, Element, ElementId, FontWeight, GlobalElementId,
    Hsla, InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels,
    SharedString, Style, Styled, Window,
    base::{Button, Tab, Tabs},
    div, point, px,
};

use crate::{
    binder::{Binder, Press, Value},
    components::FrameLook,
    declarations::declarations,
};

/// Named records the element that it wraps in the element tree of the frame under its declared element name, with the role that
/// its component reports and the handlers that its component gave it, in the prepaint where GPUI gives the element its bounds
/// ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions), K1). It takes the layout of the element that it wraps. An element
/// that its component keeps out of the layout is recorded without bounds and draws nothing.
pub struct Named {
    binder: Rc<Binder>,
    name: SharedString,
    role: Option<&'static str>,
    press: Option<Press>,
    value: Option<Value>,
    child: Option<AnyElement>,
}

impl Named {
    /// new returns the record of child under the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        child: impl IntoElement,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            role: None,
            press: None,
            value: None,
            child: Some(child.into_any_element()),
        }
    }

    /// absent returns the record of an element of the name name that its component keeps out of the layout.
    pub fn absent(binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            role: None,
            press: None,
            value: None,
            child: None,
        }
    }

    /// role sets the ARIA role that the component of the element reports.
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = Some(role);
        self
    }

    /// on_press sets the handler that a press of the element runs.
    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// on_value sets the handler that an input of a value into the element runs.
    pub fn on_value(mut self, value: Value) -> Self {
        self.value = Some(value);
        self
    }
}

impl Element for Named {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        match self.child.take() {
            Some(mut child) => (child.request_layout(window, cx), Some(child)),
            None => {
                let style = Style {
                    display: Display::None,
                    ..Style::default()
                };
                (window.request_layout(style, [], cx), None)
            }
        }
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.binder.record(
            self.name.clone(),
            child.as_ref().map(|_| bounds),
            self.role,
            self.press.clone(),
            self.value.clone(),
        );
        if let Some(child) = child {
            child.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}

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
    /// order_min, order_pad and order_radius are the box, the side padding and the radius of the order badge (`order-badge-*`), and
    /// order_text, order_weight and order_font its text.
    pub order_min: f32,
    pub order_pad: f32,
    pub order_radius: f32,
    pub order_text: f32,
    pub order_weight: f32,
    pub order_font: SharedString,
    pub order_bg: Hsla,
    /// head_text and head_desc are the sizes of the name and of the layout badge of a head, head_weight and head_font their weight and
    /// font, and head_name_color and head_desc_color their colors.
    pub head_text: f32,
    pub head_desc: f32,
    pub head_weight: f32,
    pub head_font: SharedString,
    pub head_name_color: Hsla,
    pub head_desc_color: Hsla,
    /// The caption of a section (`sidebar-section-*`): its size, its margins above and below, its line height as a share of the size,
    /// its weight, its font and its color.
    pub section_cap_text: f32,
    pub section_cap_top: f32,
    pub section_cap_bottom: f32,
    pub section_cap_line: f32,
    pub section_cap_weight: f32,
    pub section_cap_font: SharedString,
    pub section_cap_color: Hsla,
    /// section_head_gap and section_head_pad are the gap and the side padding of a section header (`section-head-*`).
    pub section_head_gap: f32,
    pub section_head_pad: f32,
    /// The chips of a tabs set (`sidebar-tab-*`, `tab-gap`, `sidebar-tabs-mb`): the text size and font, the padding, the radius, the
    /// background, the gap, the margin below the strip and the opacity of the chip of a missing section.
    pub tab_text: f32,
    pub tab_font: SharedString,
    pub tab_pad_y: f32,
    pub tab_pad_x: f32,
    pub tab_radius: f32,
    pub tab_bg: Hsla,
    pub tab_gap: f32,
    pub tabs_mb: f32,
    pub tab_miss_opacity: f32,
    /// tab_ring_w and tab_ring_mix are the width and the accent share of the ring of the selected chip (`set-tab-ring-*`), chip_on_mix
    /// the accent share of its background, and section_head_hover_mix the text share of the background of a chip under the pointer.
    pub tab_ring_w: f32,
    pub tab_ring_mix: f32,
    pub chip_on_mix: f32,
    pub section_head_hover_mix: f32,
    /// section_head_line is the line height of the text of a chip as a share of its size, and section_head_weight the weight of an
    /// unselected chip.
    pub section_head_line: f32,
    pub section_head_weight: f32,
    /// section_tab_text is the label color of an unselected chip.
    pub section_tab_text: Hsla,
    /// The status line of a card sidebar: its height (`foot-h`), its gap and side padding (`sidebar-status-gap`), the width of its
    /// top line and its text size.
    pub foot_h: f32,
    pub status_gap: f32,
    pub status_pad: f32,
    pub border_width: f32,
    pub status_text: f32,
    /// fold_button and fold_icon are the sizes of the fold control of a head and of its icon (`fold-button`), fold_radius its corner
    /// radius and fold_hover_mix the text share of its background under the pointer.
    pub fold_button: f32,
    pub fold_icon: f32,
    pub fold_radius: f32,
    pub fold_hover_mix: f32,
    /// edge_gap is the gap and the padding of the button at the edge of a hidden side (`space-2`), edge_radius its radius and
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
        let mono = SharedString::from(declared.font_stack("mono-system").to_string());
        let font =
            |name: &str| SharedString::from(declared.font_stack(declared.token(name)).to_string());
        let palette = &look.palette;
        let radius_small = f32::from(look.radius_small());
        Self {
            head_h: length("head-h"),
            sidebar_head_gap: length("sidebar-head-gap"),
            card_head_pad: length("card-head-pad"),
            order_min: length("order-badge-min"),
            order_pad: length("order-badge-pad"),
            order_radius: length("order-badge-radius"),
            order_text: text("order-badge-at-base"),
            order_weight: declared.number("order-badge-weight"),
            order_font: font("order-badge-font"),
            order_bg: palette.acc_soft.into(),
            head_text: text("sidebar-head-at-base"),
            head_desc: text("sidebar-head-desc-at-base"),
            head_weight: declared.number("sidebar-head-weight"),
            head_font: font("sidebar-head-font"),
            head_name_color: palette.fg2.into(),
            head_desc_color: palette.fg3.into(),
            section_cap_text: text("sidebar-section-at-base"),
            section_cap_top: length("sidebar-section-mt"),
            section_cap_bottom: length("sidebar-section-mb"),
            section_cap_line: declared.number("sidebar-section-line"),
            section_cap_weight: declared.number("sidebar-section-weight"),
            section_cap_font: font("sidebar-section-font"),
            section_cap_color: palette.fg3.into(),
            section_head_gap: length("section-head-gap"),
            section_head_pad: length("section-head-pad"),
            tab_text: length("sidebar-tab-text"),
            tab_font: mono,
            tab_pad_y: length("sidebar-tab-pad-y"),
            tab_pad_x: length("sidebar-tab-pad-x"),
            tab_radius: length("sidebar-tab-r"),
            tab_bg: palette.bg4.into(),
            tab_gap: length("space-1"),
            tabs_mb: length("sidebar-tabs-mb"),
            tab_miss_opacity: declared.number("sidebar-tab-miss-opacity"),
            tab_ring_w: length("set-tab-ring-w"),
            tab_ring_mix: declared.share("set-tab-ring-mix"),
            chip_on_mix: declared.share("chip-on-mix"),
            section_head_hover_mix: declared.share("section-head-hover-mix"),
            section_head_line: declared.number("line-height"),
            section_head_weight: declared.number("section-head-weight"),
            section_tab_text: palette.fg2.into(),
            foot_h: length("foot-h"),
            status_gap: length("sidebar-status-gap"),
            status_pad: length("space-2"),
            border_width: f32::from(palette.bw),
            status_text: text("text-caption-at-base"),
            fold_button: length("fold-button"),
            fold_icon: length("card-icon"),
            fold_radius: radius_small,
            fold_hover_mix: declared.share("inset-mix"),
            edge_gap: f32::from(look.length("space-2")),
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

/// card_surface draws the surface of the card id in its rectangle with the card background, the card line and the card radius, and
/// clips its children (element `core.card`).
pub fn card_surface(
    binder: &Rc<Binder>,
    rect: Bounds<Pixels>,
    inset: f32,
    border: f32,
    radius: f32,
    look: &SidebarLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.card",
        div()
            .absolute()
            .left(rect.origin.x + px(inset))
            .top(rect.origin.y + px(inset))
            .w(rect.size.width)
            .h(rect.size.height)
            .bg(look.card)
            .border(px(border))
            .border_color(look.edge)
            .rounded(px(radius))
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(children),
    )
}

/// sidebar_content draws the box in which the frame of a sidebar is drawn.
pub fn sidebar_content(
    width: f32,
    height: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div().w(px(width)).h(px(height)).children(children)
}

/// side_surface draws the surface of a side of a card in its place, with the card background.
pub fn side_surface(
    place: Bounds<Pixels>,
    look: &SidebarLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .absolute()
        .left(place.origin.x)
        .top(place.origin.y)
        .w(place.size.width)
        .h(place.size.height)
        .bg(look.card)
        .children(children)
}

/// sidebar_whole draws the whole of a sidebar at its size, clipped to it.
pub fn sidebar_whole(
    width: f32,
    height: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .children(children)
}

/// SetInsets are the insets of the set of a sidebar inside its column, which keep the room of a card line and a grip.
#[derive(Clone, Copy, Default)]
pub struct SetInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// sidebar_named_set draws the set of a named sidebar in its size with its insets (element `core.sidebar`).
pub fn sidebar_named_set(
    binder: &Rc<Binder>,
    width: f32,
    room: f32,
    inset: SetInsets,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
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
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div()
        .absolute()
        .size_0()
        .child(Named::absent(binder, "core.sidebar"))
        .children(children)
}

/// hidden_tab_list is the tab strip of a folded sidebar without a place (element `core.sidebar.tabs`).
pub fn hidden_tab_list(binder: &Rc<Binder>) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.tabs").role("tablist")
}

/// hidden_section_name is the name of a section of a folded sidebar without a place (element `core.sidebar.section.name`).
pub fn hidden_section_name(binder: &Rc<Binder>) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.section.name")
}

/// hidden_status is the status line of a folded card sidebar without a place (element `core.card.sidebar.status`).
pub fn hidden_status(binder: &Rc<Binder>) -> impl IntoElement {
    Named::absent(binder, CARD_STATUS_NAME).role("status")
}

/// absent_section is a section that the window holds without a place (element `core.sidebar.section`).
pub fn absent_section(binder: &Rc<Binder>) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.section")
}

/// hidden_section_header is the header of a section of a folded sidebar without a place (element `core.sidebar.section.header`).
pub fn hidden_section_header(binder: &Rc<Binder>) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.section.header").role("listitem")
}

/// hidden_section_tab is the chip of a section of a folded tabs set without a place (element `core.sidebar.section.tab`).
pub fn hidden_section_tab(binder: &Rc<Binder>, press: Press) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.section.tab")
        .role("tab")
        .on_press(press)
}

/// section_header draws the caption row of a section, the design text line `.sb-sec`: its margins around one line, with no band and
/// no rule (element `core.sidebar.section.header`).
pub fn section_header(
    binder: &Rc<Binder>,
    look: &SidebarLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.section.header",
        div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(section_cap_h(look)))
            .justify_start()
            .items_center()
            .gap(px(look.section_head_gap))
            .pt(px(look.section_cap_top))
            .pb(px(look.section_cap_bottom))
            .px(px(look.section_head_pad))
            .children(children),
    )
    .role("listitem")
}

/// section_cap_h is the height of the caption row of a section: its line and its margins.
pub fn section_cap_h(look: &SidebarLook) -> f32 {
    look.section_cap_top + look.section_cap_text * look.section_cap_line + look.section_cap_bottom
}

/// section_title draws the name of a section in its header on one line (element `core.sidebar.section.name`).
pub fn section_title(
    binder: &Rc<Binder>,
    name: impl Into<SharedString>,
    look: &SidebarLook,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.section.name",
        div()
            .min_w_0()
            .truncate()
            .text_size(px(look.section_cap_text))
            .line_height(px(look.section_cap_text * look.section_cap_line))
            .font_family(look.section_cap_font.clone())
            .font_weight(FontWeight(look.section_cap_weight))
            .text_color(look.section_cap_color)
            .child(name.into()),
    )
}

/// seat_box draws the box of the body of a section, the seat of its section surface, in its size.
pub fn seat_box(
    width: f32,
    height: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div().w(px(width)).h(px(height)).children(children)
}

/// list_column draws the column of the sections of a vertical list at its width.
pub fn list_column(
    width: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div().flex().flex_col().w(px(width)).children(children)
}

/// section_column draws the column of a section in a vertical list, which fills the width (element `core.sidebar.section`).
pub fn section_column(
    binder: &Rc<Binder>,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.section",
        div().flex().flex_col().w_full().children(children),
    )
}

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

/// section_column_wide draws the column of a section in a horizontal list at its width, which fills the height (element
/// `core.sidebar.section`).
pub fn section_column_wide(
    binder: &Rc<Binder>,
    wide: f32,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.section",
        div()
            .flex()
            .flex_col()
            .w(px(wide))
            .h_full()
            .children(children),
    )
}

/// set_tabs draws the column that holds the tab strip and the body of the selected section.
pub fn set_tabs(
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

/// set_tab_strip draws the strip of the section chips of a tabs set, the design `.sb-tabs`: the chips wrap at the width, the tab gap
/// apart, and the strip is height high with the tab margin below it (element `core.sidebar.tabs`). `gpui_base::Tabs` moves the focus
/// between its chips with the arrow keys, Home and End.
pub fn set_tab_strip(
    binder: &Rc<Binder>,
    id: impl Into<ElementId>,
    width: f32,
    height: f32,
    look: &SidebarLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.tabs",
        Tabs::new(id)
            .flex()
            .flex_row()
            .flex_wrap()
            .items_start()
            .w(px(width))
            .h(px(height))
            .mb(px(look.tabs_mb))
            .gap(px(look.tab_gap))
            .children(children),
    )
    .role("tablist")
}

/// section_tab draws the chip of a section of a tabs set (element `core.sidebar.section.tab`): the chip background, and for the
/// selected chip the accent at the chip share with its ring (the design `.sb-tab.on`); an unselected chip under the pointer takes the
/// hover fill. rail is the accent of the sidebar. A press runs press.
pub fn section_tab(
    binder: &Rc<Binder>,
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    selected: bool,
    rail: Hsla,
    look: &SidebarLook,
    press: Press,
) -> impl IntoElement {
    let name = name.into();
    let (color, weight) = if selected {
        (look.text, 600.)
    } else {
        (look.section_tab_text, look.section_head_weight)
    };
    let mut tab = Tab::new(id)
        .selected(selected)
        .accessibility_label(name.clone())
        .flex_shrink_0()
        .py(px(look.tab_pad_y))
        .px(px(look.tab_pad_x))
        .rounded(px(look.tab_radius))
        .bg(look.tab_bg)
        .on_click(pressed(&press));
    if selected {
        tab = tab
            .bg(faded(rail, look.chip_on_mix))
            .shadow(vec![BoxShadow {
                color: faded(rail, look.tab_ring_mix),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(look.tab_ring_w),
                inset: true,
            }]);
    } else {
        let hover = faded(look.text, look.section_head_hover_mix);
        tab = tab.hover(move |style| style.bg(hover));
    }
    Named::new(
        binder,
        "core.sidebar.section.tab",
        tab.child(set_tab_label(name, color, weight, look)),
    )
    .role("tab")
    .on_press(press)
}

/// set_tab_missing draws the chip of a section id that the frame does not load, at the opacity of a missing chip with its name struck
/// through.
pub fn set_tab_missing(
    id: impl Into<SharedString>,
    look: &SidebarLook,
    color: Hsla,
) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .py(px(look.tab_pad_y))
        .px(px(look.tab_pad_x))
        .rounded(px(look.tab_radius))
        .bg(look.tab_bg)
        .opacity(look.tab_miss_opacity)
        .child(
            div()
                .whitespace_nowrap()
                .line_through()
                .text_size(px(look.tab_text))
                .line_height(px(look.tab_text * look.section_head_line))
                .font_family(look.tab_font.clone())
                .text_color(color)
                .child(id.into()),
        )
}

/// set_section draws the column of the selected section of a tabs set, in which its body is drawn (element `core.sidebar.section`).
pub fn set_section(
    binder: &Rc<Binder>,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.section",
        div().flex().flex_col().children(children),
    )
}

/// set_tab_label draws the name of a section chip in color and weight, one line of the text of the chip.
pub fn set_tab_label(
    name: impl Into<SharedString>,
    color: Hsla,
    weight: f32,
    look: &SidebarLook,
) -> impl IntoElement {
    div()
        .whitespace_nowrap()
        .text_size(px(look.tab_text))
        .line_height(px(look.tab_text * look.section_head_line))
        .font_family(look.tab_font.clone())
        .font_weight(FontWeight(weight))
        .text_color(color)
        .child(name.into())
}

/// CARD_STATUS_NAME is the element name of the status line of a card sidebar; a window sidebar has no status line
/// ([sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)).
pub const CARD_STATUS_NAME: &str = "core.card.sidebar.status";

/// sidebar_status_row draws the status line of a card sidebar under its top line (element `core.card.sidebar.status`).
pub fn sidebar_status_row(
    binder: &Rc<Binder>,
    look: &SidebarLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        CARD_STATUS_NAME,
        div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(look.foot_h))
            .flex_shrink_0()
            .items_center()
            .gap(px(look.status_gap))
            .px(px(look.status_pad))
            .border_t(px(look.border_width))
            .border_color(look.edge)
            .children(children),
    )
    .role("status")
}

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

/// SidebarNotice is the notice that the status line of a sidebar shows in place of its status: its title and text, its first action
/// and the press of its close control ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
pub struct SidebarNotice {
    pub id: SharedString,
    pub title: SharedString,
    pub text: SharedString,
    pub action: Option<(SharedString, Press)>,
    pub close: Press,
}

/// sidebar_notice_line draws a notice in the status line of a sidebar: the mark and the title with the text in the warning color, the
/// first action (element `core.notices.action`) and the close control (element `core.notices.close`).
pub fn sidebar_notice_line(
    binder: &Rc<Binder>,
    notice: &SidebarNotice,
    look: &SidebarLook,
) -> impl IntoElement {
    let mut label = notice.title.to_string();
    if !notice.text.is_empty() {
        label.push_str(" · ");
        label.push_str(&notice.text);
    }
    let size = px(look.status_text);
    let action = notice.action.as_ref().map(|(text, press)| {
        Named::new(
            binder,
            "core.notices.action",
            Button::new(ElementId::Name(
                format!("notice-action-{}", notice.id).into(),
            ))
            .on_click(pressed(press))
            .child(
                div()
                    .whitespace_nowrap()
                    .text_size(size)
                    .text_color(look.text)
                    .child(text.clone()),
            ),
        )
        .role("button")
        .on_press(press.clone())
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(look.status_gap))
        .min_w_0()
        .flex_grow_1()
        .child(
            div()
                .whitespace_nowrap()
                .text_size(size)
                .text_color(look.warn)
                .child("●"),
        )
        .child(status_text(label, look, look.warn))
        .children(action)
        .child(
            Named::new(
                binder,
                "core.notices.close",
                Button::new(ElementId::Name(
                    format!("notice-close-{}", notice.id).into(),
                ))
                .accessibility_label("닫기")
                .on_click(pressed(&notice.close))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(size)
                        .text_color(look.text)
                        .child("×"),
                ),
            )
            .role("button")
            .on_press(notice.close.clone()),
        )
}

/// set_header draws the head row of a window sidebar, the design `.sb-h`, head-h high with no line below it (element
/// `core.sidebar.head`).
pub fn set_header(
    binder: &Rc<Binder>,
    look: &SidebarLook,
    children: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    Named::new(
        binder,
        "core.sidebar.head",
        div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(look.head_h))
            .flex_shrink_0()
            .items_center()
            .gap(px(look.sidebar_head_gap))
            .px(px(look.card_head_pad))
            .children(children),
    )
    .role("status")
}

/// head_number draws the place of a sidebar in the set of the window, counted from 1, as the order badge of the design: the text in
/// color on the soft accent box of the declared minimum size, padding and radius.
pub fn head_number(number: usize, look: &SidebarLook, color: Hsla) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .bg(look.order_bg)
        .rounded(px(look.order_radius))
        .min_w(px(look.order_min))
        .h(px(look.order_min))
        .px(px(look.order_pad))
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(look.order_text))
                .font_weight(FontWeight(look.order_weight))
                .font_family(look.order_font.clone())
                .text_color(color)
                .child(SharedString::from(number.to_string())),
        )
}

/// head_title draws the title of a sidebar in its head at its text width: it shrinks with an ellipsis only when the head is too
/// narrow and does not grow, so the free space of the head stays for the spacer.
pub fn head_title(name: impl Into<SharedString>, look: &SidebarLook) -> impl IntoElement {
    div()
        .min_w_0()
        .flex_shrink(1.)
        .truncate()
        .text_size(px(look.head_text))
        .font_weight(FontWeight(look.head_weight))
        .font_family(look.head_font.clone())
        .text_color(look.head_name_color)
        .child(name.into())
}

/// head_badge draws the layout word of a sidebar in its head.
pub fn head_badge(badge: impl Into<SharedString>, look: &SidebarLook) -> impl IntoElement {
    div()
        .whitespace_nowrap()
        .text_size(px(look.head_desc))
        .font_weight(FontWeight(look.head_weight))
        .font_family(look.head_font.clone())
        .text_color(look.head_desc_color)
        .child(badge.into())
}

/// head_spacer takes the free space of a head before its fold control, as the design `.sp` does.
pub fn head_spacer() -> impl IntoElement {
    div().flex_grow_1()
}

/// head_fold draws the fold control of the head of a window sidebar (element `core.sidebar.fold`): a button of the fold size with
/// the fold radius, whose icon slot takes the fold icon size, and the hover fill under the pointer. title is its accessible name.
pub fn head_fold(
    binder: &Rc<Binder>,
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    look: &SidebarLook,
    press: Press,
    icon: impl IntoElement,
) -> impl IntoElement {
    let hover = faded(look.text, look.fold_hover_mix);
    Named::new(
        binder,
        "core.sidebar.fold",
        Button::new(id)
            .accessibility_label(title)
            .flex_shrink_0()
            .size(px(look.fold_button))
            .rounded(px(look.fold_radius))
            .hover(move |style| style.bg(hover))
            .on_click(pressed(&press))
            .child(div().size(px(look.fold_icon)).child(icon)),
    )
    .role("button")
    .on_press(press)
}

/// head_fold_absent is the fold control of a head that the pointer and the focus are not on, which the head keeps out of its layout.
pub fn head_fold_absent(binder: &Rc<Binder>, press: Press) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.fold")
        .role("button")
        .on_press(press)
}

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
    Named::new(
        binder,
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
    .on_press(press)
}

/// sidebar_edge_absent is the button of a hidden side while the pointer is outside the content area, which keeps it out of the layout.
pub fn sidebar_edge_absent(binder: &Rc<Binder>, press: Press) -> impl IntoElement {
    Named::absent(binder, "core.sidebar.edge")
        .role("button")
        .on_press(press)
}
