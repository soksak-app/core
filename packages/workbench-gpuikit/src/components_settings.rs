//! The settings components of the gpuikit workbench ([controls](../../../docs/spec/settings.md#controls)): each draws one section, row,
//! frame part or special part of the settings tab. The settings pages compose these components and the controls of
//! `components_controls`, and draw no part by hand. A component takes its measures and colors from `SettingsPane`, which reads them from
//! the declaration of the workbench, `workbench.json`.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, FontWeight, GlobalElementId, Hsla,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, Point,
    Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window,
    base::{Button, Scrollbar, TestTextExt},
    div,
    prelude::FluentBuilder,
    px, relative, rgba, svg,
};
use serde_json::Value;

use crate::binder::{Binder, Press};

/// SettingsPane holds the measures, the text sizes and the colors of the settings tab, each read from the declaration of the workbench
/// by its token: the chrome metrics, the colors of the theme in the color scheme, and the line width of the theme shape. A text size grows
/// with the size setting, as the text of the design grows with the page.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsPane {
    /// The width of the control column of a row (set-control-w).
    pub control_w: Pixels,
    /// The least height of a row with its padding (set-row-h).
    pub row_h: Pixels,
    /// The padding of a row in the box of its section (set-row-pad-y, set-row-pad-x).
    pub row_pad_y: Pixels,
    pub row_pad_x: Pixels,
    /// The gap between the label area and the control column of a row in a box (set-row-gap).
    pub row_column_gap: Pixels,
    /// The gap between the controls of a row and between the label and the control of a wide row (space-2).
    pub row_gap: Pixels,
    /// The gap between the name and the description of a row (space-1).
    pub name_gap: Pixels,
    /// The corner of the box of a section (set-box-r).
    pub box_r: Pixels,
    /// The space under a section (set-grp-gap).
    pub section_gap: Pixels,
    /// The width within which the description of a section wraps (set-grp-d-w).
    pub section_desc_w: Pixels,
    /// The gaps under the title and the description of a section and their start indent (set-grp-t-gap, set-grp-d-gap, set-grp-indent).
    pub section_title_gap: Pixels,
    pub section_desc_gap: Pixels,
    pub section_indent: Pixels,
    /// The line width of the theme shape (bw).
    pub border: Pixels,
    /// The line height of the text, a share of its size (line-height).
    pub line_height: f32,
    /// The text sizes at the size setting: set-text, set-text-sm, set-text-help.
    pub text: Pixels,
    pub text_sm: Pixels,
    pub text_help: Pixels,
    /// The menu: its width, the gap between its items, its padding, the height of an item, the padding before the icon of an item and
    /// the side of an icon (set-menu-w, set-menu-gap, set-menu-pad-y, set-menu-pad-x, set-menu-item-h, set-menu-item-pad-start,
    /// set-menu-icon).
    pub menu_w: Pixels,
    pub menu_gap: Pixels,
    pub menu_pad_y: Pixels,
    pub menu_pad_x: Pixels,
    pub menu_item_h: Pixels,
    pub menu_item_pad_start: Pixels,
    pub menu_icon: Pixels,
    /// The corner of a menu item (set-r) and the side of the dot of an enabled plugin (set-dot).
    pub menu_item_r: Pixels,
    pub dot: Pixels,
    /// The spaces of the design (space-1, space-2, space-3).
    pub space1: Pixels,
    pub space2: Pixels,
    pub space3: Pixels,
    /// The shares of the text color under the pointer and of the rail color on the chosen item (inset-mix, chip-on-mix).
    pub inset_mix: f32,
    pub chip_on_mix: f32,
    /// The small text and the caption text at the size setting (text-small-at-base, text-caption-at-base).
    pub text_small: Pixels,
    pub text_caption: Pixels,
    /// The head of a page: the space above it and at its sides, the space under it, the gap of the description under the title and the
    /// gap of its side (space-4, set-pad-x, set-head-pad-b, set-head-desc-gap, space-4).
    pub pane_top: Pixels,
    pub pane_x: Pixels,
    pub head_pad_b: Pixels,
    pub head_desc_gap: Pixels,
    pub head_side_gap: Pixels,
    /// The back link of a plugin page: the space above and below it, the gap of its icon and the space under it (set-back-pad-y,
    /// set-back-gap, set-back-space).
    pub back_pad_y: Pixels,
    pub back_gap: Pixels,
    pub back_space: Pixels,
    /// The title size and the extra small text size at the size setting (set-head-title, set-text-xs).
    pub head_title: Pixels,
    pub text_xs: Pixels,
    /// The space under the page in the pane (set-pane-pad-b).
    pub pane_bottom: Pixels,
    /// The foot: its height and the padding at its sides (set-foot-h, space-4).
    pub foot_h: Pixels,
    pub foot_pad_x: Pixels,
    /// The undo toast: its height and its padding at its start and its end (set-toast-h, set-toast-pad-l, space-1).
    pub toast_h: Pixels,
    pub toast_pad_l: Pixels,
    pub toast_pad_r: Pixels,
    /// The key line: its gaps, the corner of a key box and the key text size at the size setting (set-keys-gap-x, set-keys-gap-y,
    /// set-r-in, set-text-kbd).
    pub keys_gap_x: Pixels,
    pub keys_gap_y: Pixels,
    pub kbd_r: Pixels,
    pub text_kbd: Pixels,
    /// The colors of the theme in the color scheme.
    pub fg: Hsla,
    pub line2: Hsla,
    pub bg4: Hsla,
    pub fg2: Hsla,
    pub rail: Hsla,
    pub ok: Hsla,
    pub rule: Hsla,
    pub fg3: Hsla,
    pub muted: Hsla,
    pub edge: Hsla,
    pub card: Hsla,
}

impl SettingsPane {
    /// declared reads the pane from the declaration of the workbench for the theme named theme in the color scheme mode (`dark` or
    /// `light`) at the size setting size. A token that the declaration does not hold, or holds in another form, fails with its name.
    pub fn declared(workbench: &Value, theme: &str, mode: &str, size: f32) -> Result<Self, String> {
        let declared = Declared::new(workbench, theme, mode)?;
        let scale = size / declared.number("text-base", "")?;
        let metric = |name: &str| declared.number(name, "px").map(px);
        let text = |name: &str| declared.number(name, "px").map(|value| px(value * scale));
        Ok(Self {
            control_w: metric("set-control-w")?,
            row_h: metric("set-row-h")?,
            row_pad_y: metric("set-row-pad-y")?,
            row_pad_x: metric("set-row-pad-x")?,
            row_column_gap: metric("set-row-gap")?,
            row_gap: metric("space-2")?,
            name_gap: metric("space-1")?,
            box_r: metric("set-box-r")?,
            section_gap: metric("set-grp-gap")?,
            section_desc_w: metric("set-grp-d-w")?,
            section_title_gap: metric("set-grp-t-gap")?,
            section_desc_gap: metric("set-grp-d-gap")?,
            section_indent: metric("set-grp-indent")?,
            border: px(declared.shape("bw")?),
            line_height: declared.number("line-height", "")?,
            text: text("set-text")?,
            text_sm: text("set-text-sm")?,
            text_help: text("set-text-help")?,
            pane_bottom: metric("set-pane-pad-b")?,
            foot_h: metric("set-foot-h")?,
            foot_pad_x: metric("space-4")?,
            toast_h: metric("set-toast-h")?,
            toast_pad_l: metric("set-toast-pad-l")?,
            toast_pad_r: metric("space-1")?,
            keys_gap_x: metric("set-keys-gap-x")?,
            keys_gap_y: metric("set-keys-gap-y")?,
            kbd_r: metric("set-r-in")?,
            text_kbd: text("set-text-kbd")?,
            line2: declared.color("line2")?,
            bg4: declared.color("bg4")?,
            pane_top: metric("space-4")?,
            pane_x: metric("set-pad-x")?,
            head_pad_b: metric("set-head-pad-b")?,
            head_desc_gap: metric("set-head-desc-gap")?,
            head_side_gap: metric("space-4")?,
            back_pad_y: metric("set-back-pad-y")?,
            back_gap: metric("set-back-gap")?,
            back_space: metric("set-back-space")?,
            head_title: text("set-head-title")?,
            text_xs: text("set-text-xs")?,
            menu_w: metric("set-menu-w")?,
            menu_gap: metric("set-menu-gap")?,
            menu_pad_y: metric("set-menu-pad-y")?,
            menu_pad_x: metric("set-menu-pad-x")?,
            menu_item_h: metric("set-menu-item-h")?,
            menu_item_pad_start: metric("set-menu-item-pad-start")?,
            menu_icon: metric("set-menu-icon")?,
            menu_item_r: metric("set-r")?,
            dot: metric("set-dot")?,
            space1: metric("space-1")?,
            space2: metric("space-2")?,
            space3: metric("space-3")?,
            inset_mix: declared.share("inset-mix")?,
            chip_on_mix: declared.share("chip-on-mix")?,
            text_small: px(declared.number("text-small-at-base", "")? * scale),
            text_caption: px(declared.number("text-caption-at-base", "")? * scale),
            fg: declared.color("fg")?,
            fg2: declared.color("fg2")?,
            rail: declared.color("rail")?,
            ok: declared.color("ok")?,
            rule: declared.color("rule")?,
            fg3: declared.color("fg3")?,
            muted: declared.color("muted")?,
            edge: declared.color("edge")?,
            card: declared.color("card")?,
        })
    }

    /// row_min_h is the least height of the content of a row, the row height without its padding.
    fn row_min_h(&self) -> Pixels {
        self.row_h - self.row_pad_y * 2.
    }
}

/// Declared reads the values of the declaration of the workbench that the components take: the chrome metrics, the colors of one theme
/// in one color scheme and the shape of that theme.
pub(crate) struct Declared<'a> {
    chrome: &'a serde_json::Map<String, Value>,
    theme: &'a serde_json::Map<String, Value>,
    colors: &'a serde_json::Map<String, Value>,
    name: &'a str,
    mode: &'a str,
}

impl<'a> Declared<'a> {
    /// new returns the reader of the declaration workbench for the theme named theme in the color scheme mode.
    pub(crate) fn new(workbench: &'a Value, name: &'a str, mode: &'a str) -> Result<Self, String> {
        let chrome = workbench
            .get("chrome")
            .and_then(Value::as_object)
            .ok_or("workbench.json declares no chrome object")?;
        let theme = workbench
            .get("themes")
            .and_then(Value::as_array)
            .ok_or("workbench.json declares no themes list")?
            .iter()
            .filter_map(Value::as_object)
            .find(|theme| theme.get("name").and_then(Value::as_str) == Some(name))
            .ok_or_else(|| format!("workbench.json declares no theme {name}"))?;
        if mode != "dark" && mode != "light" {
            return Err(format!(
                "the color scheme {mode:?} is neither dark nor light"
            ));
        }
        let colors = theme
            .get(mode)
            .and_then(Value::as_object)
            .ok_or_else(|| format!("workbench.json theme {name} declares no {mode} colors"))?;
        Ok(Self {
            chrome,
            theme,
            colors,
            name,
            mode,
        })
    }

    /// number is the chrome metric name, a number that ends with unit; an empty unit takes a number without a unit.
    pub(crate) fn number(&self, name: &str, unit: &str) -> Result<f32, String> {
        let value = self
            .chrome
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("workbench.json declares no chrome metric {name}"))?;
        number(value, unit).ok_or_else(|| {
            format!("workbench.json chrome metric {name} is {value:?}, not a number of the unit {unit:?}")
        })
    }

    /// share is the chrome metric name, a percentage, as a share of 1.
    pub(crate) fn share(&self, name: &str) -> Result<f32, String> {
        self.number(name, "%").map(|value| value / 100.)
    }

    /// shape is the length name of the shape of the theme in points.
    pub(crate) fn shape(&self, name: &str) -> Result<f32, String> {
        let value = self
            .theme
            .get("shape")
            .and_then(|shape| shape.get(name))
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!(
                    "workbench.json theme {} declares no shape {name}",
                    self.name
                )
            })?;
        number(value, "px").ok_or_else(|| {
            format!(
                "workbench.json theme {} shape {name} is {value:?}, not a length in px",
                self.name
            )
        })
    }

    /// color is the color token of the theme in its color scheme, written `#rrggbb` or `#rrggbbaa`.
    pub(crate) fn color(&self, token: &str) -> Result<Hsla, String> {
        let text = self
            .colors
            .get(token)
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!(
                    "workbench.json theme {} has no color {token} in {} mode",
                    self.name, self.mode
                )
            })?;
        let digits = text
            .strip_prefix('#')
            .filter(|digits| digits.len() == 6 || digits.len() == 8);
        let value = digits
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .ok_or_else(|| {
                format!(
                    "workbench.json theme {} color {token} is {text:?}, not #rrggbb or #rrggbbaa",
                    self.name
                )
            })?;
        let value = if text.len() == 7 {
            (value << 8) | 0xff
        } else {
            value
        };
        Ok(rgba(value).into())
    }
}

/// number reads a declared value that ends with unit, or a plain number when unit is empty.
fn number(value: &str, unit: &str) -> Option<f32> {
    value
        .strip_suffix(unit)?
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
}

/// faded is color at share of its opacity, as color-mix in srgb with transparent.
pub(crate) fn faded(color: Hsla, share: f32) -> Hsla {
    Hsla {
        a: color.a * share,
        ..color
    }
}

/// Named is the element of a declared element name: it takes the layout of the element that it wraps and records it in the element
/// tree of the frame in its prepaint, with its bounds in window points, the role of its component and the handlers that its component
/// gave it ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions), K1).
pub(crate) struct Named {
    binder: Rc<Binder>,
    name: SharedString,
    role: Option<&'static str>,
    press: Option<Press>,
    child: Option<AnyElement>,
}

impl Named {
    /// new returns the element of the name name that child draws.
    pub(crate) fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        child: impl IntoElement,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            role: None,
            press: None,
            child: Some(child.into_any_element()),
        }
    }

    /// role sets the role that the component of the element reports.
    pub(crate) fn role(mut self, role: &'static str) -> Self {
        self.role = Some(role);
        self
    }

    /// press sets the handler of a press of the element.
    pub(crate) fn press(mut self, press: Option<Press>) -> Self {
        self.press = press;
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
        let mut child = self
            .child
            .take()
            .unwrap_or_else(|| div().into_any_element());
        (child.request_layout(window, cx), Some(child))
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
            Some(bounds),
            self.role,
            self.press.clone(),
            None,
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

/// shown is text as the shared text that an element shows.
fn shown(text: &str) -> SharedString {
    SharedString::from(text.to_string())
}

/// label_area draws the label area of a row, which takes the width that the control column leaves: the name on one line that ends with
/// an ellipsis, set-text at weight 550 in the text color (.c-lab), and under it the description that wraps, set-text-help in fg3 (.c-desc)
/// ([rows](../../../docs/spec/settings.md#rows)). A row without a name and a description keeps the area empty.
fn label_area(pane: &SettingsPane, name: &str, description: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_grow(1.)
        .flex_basis(px(0.))
        .min_w(px(0.))
        .gap(pane.name_gap)
        .when(!name.is_empty(), |area| {
            area.child(
                div()
                    .truncate()
                    .text_size(pane.text)
                    .font_weight(FontWeight(550.))
                    .text_color(pane.fg)
                    .child(shown(name))
                    .test_text(shown(name)),
            )
        })
        .when(!description.is_empty(), |area| {
            area.child(
                div()
                    .text_size(pane.text_help)
                    .text_color(pane.fg3)
                    .child(shown(description))
                    .test_text(shown(description)),
            )
        })
}

/// settings_row draws a row of a section: the label area, and the control column of set-control-w at the end of the row, whose controls
/// stand at its end, space-2 apart; the row is at least set-row-h high with its padding ([rows](../../../docs/spec/settings.md#rows)).
pub fn settings_row(
    pane: &SettingsPane,
    name: &str,
    description: &str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .w_full()
        .min_h(pane.row_min_h())
        .gap(pane.row_column_gap)
        .items_center()
        .child(label_area(pane, name, description))
        .child(
            div()
                .flex()
                .flex_row()
                .w(pane.control_w)
                .flex_shrink_0()
                .gap(pane.row_gap)
                .items_center()
                .justify_end()
                .child(control),
        )
}

/// wide_row draws a row of a wide component, the design's .c-row.wide: the label area over the control, space-2 apart, and the control
/// across the whole row ([rows](../../../docs/spec/settings.md#rows)).
pub fn wide_row(
    pane: &SettingsPane,
    name: &str,
    description: &str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(pane.row_gap)
        .when(!name.is_empty() || !description.is_empty(), |row| {
            row.child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .child(label_area(pane, name, description)),
            )
        })
        .child(div().w_full().child(control))
}

/// section draws a section of a page as the group of the design (.c-grp, .c-grp-t, .c-grp-d): the title at set-text-sm and weight 650
/// in the text color, the description in the muted color that wraps within set-grp-d-w, and the rows in one box on the card color with
/// the edge line around it and one edge line between two rows; the parts that the design draws under the box follow it
/// ([controls](../../../docs/spec/settings.md#controls)). A section stands set-grp-gap above the next one; the last one has no space under
/// it. A section without a title is the plugin information box under the page head.
pub fn section(
    pane: &SettingsPane,
    title: &str,
    description: &str,
    rows: impl IntoIterator<Item = impl IntoElement>,
    after: impl IntoIterator<Item = impl IntoElement>,
    last: bool,
) -> impl IntoElement {
    let rows = rows.into_iter().enumerate().map(|(index, row)| {
        div()
            .flex()
            .flex_col()
            .w_full()
            .when(index > 0, |line| {
                line.border_t(pane.border).border_color(pane.edge)
            })
            .px(pane.row_pad_x)
            .py(pane.row_pad_y)
            .child(row)
    });
    div()
        .flex()
        .flex_col()
        .w_full()
        .line_height(relative(pane.line_height))
        .when(!last, |column| column.mb(pane.section_gap))
        .when(!title.is_empty(), |column| {
            column.child(
                div()
                    .mb(pane.section_title_gap)
                    .ml(pane.section_indent)
                    .text_size(pane.text_sm)
                    .font_weight(FontWeight(650.))
                    .text_color(pane.fg)
                    .child(shown(title))
                    .test_text(shown(title)),
            )
        })
        .when(!description.is_empty(), |column| {
            column.child(
                div()
                    .max_w(pane.section_desc_w)
                    .mb(pane.section_desc_gap)
                    .ml(pane.section_indent)
                    .text_size(pane.text_help)
                    .text_color(pane.muted)
                    .child(shown(description))
                    .test_text(shown(description)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .border(pane.border)
                .border_color(pane.edge)
                .rounded(pane.box_r)
                .bg(pane.card)
                .overflow_hidden()
                .children(rows),
        )
        .children(after)
}

/// MenuItem is one item of the menu: its element name, the identity of its button among the items, its label, the asset path of its
/// icon, whether it is the shown page, the count at its end, whether it ends with the dot of an enabled plugin, the badge at its end, and
/// the handler of its press ([menu](../../../docs/spec/settings.md#menu)).
pub struct MenuItem {
    name: SharedString,
    id: SharedString,
    label: SharedString,
    icon: SharedString,
    press: Press,
    selected: bool,
    count: Option<SharedString>,
    dot: bool,
    badge: Option<AnyElement>,
}

impl MenuItem {
    /// new returns the item of the element name name whose button has the identity id among the items, with its label, the asset
    /// path of its icon and the handler of its press.
    pub fn new(
        name: impl Into<SharedString>,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        press: Press,
    ) -> Self {
        Self {
            name: name.into(),
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            press,
            selected: false,
            count: None,
            dot: false,
            badge: None,
        }
    }

    /// selected marks the item of the shown page.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// count ends the item with a count without a tone, plain muted text.
    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    /// dot ends the item with the dot of an enabled plugin.
    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }

    /// badge ends the item with a count with a tone, the Badge of the component set.
    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        self.badge = Some(badge.into_any_element());
        self
    }
}

/// menu_item draws an item of the menu, the .set-button--nav of the design: a button of the role menuitem, set-menu-item-h high, with
/// its icon, its label at set-text and its end, space-2 apart; the label and the icon are fg2, and fg under the pointer on the text color
/// at inset-mix; the shown page is bold in fg on the rail color at chip-on-mix. The dot of an enabled plugin is the element
/// core.settings-tab.dot in the ok color ([menu](../../../docs/spec/settings.md#menu)).
fn menu_item(binder: &Rc<Binder>, pane: &SettingsPane, item: MenuItem) -> impl IntoElement {
    let hovered = SharedString::from(format!("menu-item-{}", item.id));
    let color = if item.selected { pane.fg } else { pane.fg2 };
    let hover = pane.fg;
    let press = item.press.clone();
    let button = Button::new(ElementId::Name(item.id.clone()))
        .role(Role::MenuItem)
        .accessibility_label(item.label.clone())
        .on_click(move |_, window, cx| press(window, cx))
        .group(hovered.clone())
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(pane.menu_item_h)
        .flex_shrink_0()
        .pl(pane.menu_item_pad_start)
        .pr(pane.space2)
        .gap(pane.space2)
        .rounded(pane.menu_item_r)
        .text_color(color)
        .when(item.selected, |button| {
            button.bg(faded(pane.rail, pane.chip_on_mix))
        })
        .when(!item.selected, |button| {
            button.hover(|style| style.bg(faded(pane.fg, pane.inset_mix)).text_color(hover))
        })
        .child(
            svg()
                .path(item.icon.clone())
                .size(pane.menu_icon)
                .flex_shrink_0()
                .text_color(color)
                .group_hover(hovered.clone(), |style| style.text_color(hover)),
        )
        .child(
            div()
                .whitespace_nowrap()
                .text_size(pane.text)
                .when(item.selected, |label| label.font_weight(FontWeight::BOLD))
                .child(item.label.clone())
                .test_text(item.label.clone()),
        )
        .child(div().flex_grow(1.))
        .when(item.dot, |button| {
            button.child(
                Named::new(
                    binder,
                    "core.settings-tab.dot",
                    div().size(pane.dot).rounded(pane.dot / 2.).bg(pane.ok),
                )
                .role("img"),
            )
        })
        .children(item.badge)
        .when_some(item.count.clone(), |button, count| {
            button.child(
                div()
                    .whitespace_nowrap()
                    .text_size(pane.text_caption)
                    .text_color(pane.muted)
                    .child(count.clone())
                    .test_text(count),
            )
        });
    Named::new(binder, item.name, button)
        .role("menuitem")
        .press(Some(item.press))
}

/// MenuGroup is a group of the menu: its label and its items.
pub struct MenuGroup {
    pub label: SharedString,
    pub items: Vec<MenuItem>,
}

/// menu draws the menu at the start of the tab, the .set-menu of the design: a column of set-menu-w with the rule line at its end, its
/// search field on top, and each group with its label, bold at the small text size in the muted color, and its items
/// ([menu](../../../docs/spec/settings.md#menu)).
pub fn menu(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    search: impl IntoElement,
    groups: Vec<MenuGroup>,
) -> impl IntoElement {
    let mut column = div()
        .flex()
        .flex_col()
        .w(pane.menu_w)
        .flex_shrink_0()
        .h_full()
        .gap(pane.menu_gap)
        .px(pane.menu_pad_x)
        .py(pane.menu_pad_y)
        .border_r(pane.border)
        .border_color(pane.rule)
        .child(search);
    for group in groups {
        column = column.child(
            div()
                .pt(pane.space3)
                .pb(pane.space1)
                .px(pane.menu_item_pad_start)
                .font_weight(FontWeight::BOLD)
                .text_size(pane.text_small)
                .text_color(pane.muted)
                .child(group.label.clone())
                .test_text(group.label),
        );
        for item in group.items {
            column = column.child(menu_item(binder, pane, item));
        }
    }
    column
}

/// BackLink is the back link of a plugin page: its label, the asset path of its icon and the handler of its press.
pub struct BackLink {
    pub label: SharedString,
    pub icon: SharedString,
    pub press: Press,
}

/// PageHead is the head of a page: the title and the description of a core page, or the back link, the name and the description lines
/// of a plugin page, and at its side the badge of the head, the scope control and the folder caption of the project scope
/// ([page head](../../../docs/spec/settings.md#page-head)).
pub struct PageHead {
    title: SharedString,
    description: Vec<SharedString>,
    back: Option<BackLink>,
    badge: Option<AnyElement>,
    scope: Option<AnyElement>,
    folder: Option<SharedString>,
}

impl PageHead {
    /// page returns the head of a core page with its title and its description, empty when the page has none.
    pub fn page(title: impl Into<SharedString>, description: impl Into<SharedString>) -> Self {
        let description: SharedString = description.into();
        Self {
            title: title.into(),
            description: if description.is_empty() {
                Vec::new()
            } else {
                vec![description]
            },
            back: None,
            badge: None,
            scope: None,
            folder: None,
        }
    }

    /// plugin returns the head of a plugin page: its back link, the name of the plugin and its description lines, each the element
    /// core.settings-tab.plugins.about.
    pub fn plugin(back: BackLink, name: impl Into<SharedString>, about: Vec<SharedString>) -> Self {
        Self {
            title: name.into(),
            description: about,
            back: Some(back),
            badge: None,
            scope: None,
            folder: None,
        }
    }

    /// badge puts the badge of the head at its side.
    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        self.badge = Some(badge.into_any_element());
        self
    }

    /// scope puts the scope control, the Segmented of the scopes, at its side.
    pub fn scope(mut self, scope: impl IntoElement) -> Self {
        self.scope = Some(scope.into_any_element());
        self
    }

    /// folder puts the folder caption of the project scope at its side, under the scope control.
    pub fn folder(mut self, folder: impl Into<SharedString>) -> Self {
        self.folder = Some(folder.into());
        self
    }
}

/// back_link draws the back link of a plugin page, the design's .vs-link.bl-back: a button core.settings-tab.back with the icon and the
/// label in the rail color at set-text-sm, set-back-gap apart, set-back-pad-y above and below and set-back-space under it, without a
/// border or a fill; its label is underlined while the pointer is over it ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn back_link(binder: &Rc<Binder>, pane: &SettingsPane, back: BackLink) -> impl IntoElement {
    let press = back.press.clone();
    let button = Button::new("core.settings-tab.back")
        .accessibility_label(back.label.clone())
        .on_click(move |_, window, cx| press(window, cx))
        .group("core.settings-tab.back")
        .flex()
        .flex_row()
        .items_center()
        .gap(pane.back_gap)
        .py(pane.back_pad_y)
        .mb(pane.back_space)
        .text_size(pane.text_sm)
        .text_color(pane.rail)
        .child(
            svg()
                .path(back.icon)
                .size(pane.menu_icon)
                .flex_shrink_0()
                .text_color(pane.rail),
        )
        .child(
            div()
                .whitespace_nowrap()
                .group_hover("core.settings-tab.back", |style| style.underline())
                .child(back.label.clone())
                .test_text(back.label),
        );
    div().flex().flex_row().child(
        Named::new(binder, "core.settings-tab.back", button)
            .role("button")
            .press(Some(back.press)),
    )
}

/// page_head draws the head of a page, the .set-head of the design: the title block and the side, set-head-side-gap apart, the side
/// beside the title with its top at the top of the title and below it when the width is short; the head is padded by space-4 above,
/// set-pad-x at each side and set-head-pad-b below, and ends with the rule line. The title is set-head-title at weight 650 in the text
/// color and each description line set-text-sm in fg2, the first set-head-desc-gap under the title. The side stacks the badge, the
/// scope control and the folder caption, the element core.settings-tab.folder at set-text-xs in the muted color
/// ([page head](../../../docs/spec/settings.md#page-head)).
pub fn page_head(binder: &Rc<Binder>, pane: &SettingsPane, head: PageHead) -> impl IntoElement {
    let plugin = head.back.is_some();
    let lines = head
        .description
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            let text = div()
                .when(index == 0, |text| text.mt(pane.head_desc_gap))
                .text_size(pane.text_sm)
                .text_color(pane.fg2)
                .child(line.clone())
                .test_text(line);
            if plugin {
                Named::new(binder, "core.settings-tab.plugins.about", text).into_any_element()
            } else {
                text.into_any_element()
            }
        });
    let title = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .when_some(head.back, |column, back| {
            column.child(back_link(binder, pane, back))
        })
        .child(
            div()
                .text_size(pane.head_title)
                .font_weight(FontWeight(650.))
                .text_color(pane.fg)
                .child(head.title.clone())
                .test_text(head.title),
        )
        .children(lines);
    let side = div()
        .flex()
        .flex_col()
        .flex_shrink(1.)
        .min_w(px(0.))
        .children(
            head.badge
                .map(|badge| div().flex().flex_row().w_full().child(badge)),
        )
        .children(
            head.scope
                .map(|scope| div().flex().flex_row().w_full().child(scope)),
        )
        .children(head.folder.map(|folder| {
            Named::new(
                binder,
                "core.settings-tab.folder",
                div()
                    .text_size(pane.text_xs)
                    .text_color(pane.muted)
                    .child(folder.clone())
                    .test_text(folder),
            )
        }));
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .w_full()
        .flex_shrink_0()
        .justify_between()
        .items_start()
        .gap(pane.head_side_gap)
        .pt(pane.pane_top)
        .px(pane.pane_x)
        .pb(pane.head_pad_b)
        .border_b(pane.border)
        .border_color(pane.rule)
        .line_height(relative(pane.line_height))
        .child(title)
        .child(side)
}

/// PaneScroll is the scroll of the pane and the scroll key of the page that it shows: the page, the scope, the chosen plugin and the
/// edited set of the tab ([pages](../../../docs/spec/settings.md#pages)). The page of the tab holds it across frames.
#[derive(Default)]
pub struct PaneScroll {
    handle: ScrollHandle,
    key: RefCell<SharedString>,
}

impl PaneScroll {
    /// handle is the scroll handle of the pane.
    pub fn handle(&self) -> &ScrollHandle {
        &self.handle
    }

    /// show takes the scroll key of the shown page and returns the pane to its top when the key changed since the last frame.
    fn show(&self, key: &SharedString) {
        if *self.key.borrow() != *key {
            self.handle.set_offset(Point::default());
            *self.key.borrow_mut() = key.clone();
        }
    }
}

/// pane draws the pane of the tab, the element core.settings-tab.pane: the box below the head that takes the room above the foot and
/// scrolls the page or the search result inside the padding of space-4 above, set-pad-x at each side and set-pane-pad-b below, with the
/// scrollbar of gpui_base. It returns to its top when the scroll key of its page changes
/// ([frame components](../../../docs/spec/settings.md#frame-components)).
pub fn pane(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    scroll: &PaneScroll,
    key: impl Into<SharedString>,
    page: impl IntoElement,
) -> impl IntoElement {
    scroll.show(&key.into());
    let content = div()
        .id("core.settings-tab.pane")
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&scroll.handle)
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .pt(pane.pane_top)
                .px(pane.pane_x)
                .pb(pane.pane_bottom)
                .child(page),
        );
    Named::new(
        binder,
        "core.settings-tab.pane",
        div()
            .relative()
            .w_full()
            .flex_grow(1.)
            .flex_basis(px(0.))
            .min_h(px(0.))
            .child(content)
            .child(Scrollbar::vertical(&scroll.handle)),
    )
}

/// toast draws the undo toast of the last change, the element core.settings-tab.toast with the role status: one box of set-toast-h on
/// the bg4 color with the line2 edge and the set-r corner, its text on one line at set-text-help in the text color, and the undo button
/// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
pub fn toast(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    text: impl Into<SharedString>,
    undo: impl IntoElement,
) -> impl IntoElement {
    let text: SharedString = text.into();
    Named::new(
        binder,
        "core.settings-tab.toast",
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_shrink(1.)
            .min_w(px(0.))
            .h(pane.toast_h)
            .gap(pane.row_gap)
            .pl(pane.toast_pad_l)
            .pr(pane.toast_pad_r)
            .border(pane.border)
            .border_color(pane.line2)
            .rounded(pane.menu_item_r)
            .bg(pane.bg4)
            .child(
                div()
                    .min_w(px(0.))
                    .flex_shrink(1.)
                    .truncate()
                    .text_size(pane.text_help)
                    .text_color(pane.fg)
                    .child(text.clone())
                    .test_text(text),
            )
            .child(undo),
    )
    .role("status")
}

/// foot draws the foot of the tab, the line of saving: set-foot-h high under the rule line, padded by space-4 at each side, with the ok
/// icon and the saving text at set-text-help in the muted color at its start and the undo toast at its end while the tab holds one
/// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
pub fn foot(
    pane: &SettingsPane,
    icon: impl Into<SharedString>,
    saving: impl Into<SharedString>,
    toast: Option<impl IntoElement>,
) -> impl IntoElement {
    let saving: SharedString = saving.into();
    div()
        .flex()
        .flex_row()
        .w_full()
        .h(pane.foot_h)
        .flex_shrink_0()
        .border_t(pane.border)
        .border_color(pane.rule)
        .px(pane.foot_pad_x)
        .items_center()
        .justify_between()
        .gap(pane.row_gap)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_shrink_0()
                .gap(pane.row_gap)
                .child(
                    svg()
                        .path(icon.into())
                        .size(pane.menu_icon)
                        .flex_shrink_0()
                        .text_color(pane.ok),
                )
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(pane.text_help)
                        .text_color(pane.muted)
                        .child(saving.clone())
                        .test_text(saving),
                ),
        )
        .children(toast)
}

/// main_column draws the column beside the menu: the page head, which takes the height of its content, the pane, which takes the room
/// between the head and the foot, and the foot ([frame components](../../../docs/spec/settings.md#frame-components)).
pub fn main_column(
    head: impl IntoElement,
    pane: impl IntoElement,
    foot: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_grow(1.)
        .min_w(px(0.))
        .h_full()
        .child(head)
        .child(pane)
        .child(foot)
}

/// settings_tab draws the settings tab: the menu and the main column in a row on the card color, with the line height of the text
/// ([pages](../../../docs/spec/settings.md#pages)).
pub fn settings_tab(
    pane: &SettingsPane,
    menu: impl IntoElement,
    column: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .size_full()
        .overflow_hidden()
        .bg(pane.card)
        .line_height(relative(pane.line_height))
        .child(menu)
        .child(column)
}

/// KeyPair is a key of the key line and its label.
pub struct KeyPair {
    pub key: SharedString,
    pub label: SharedString,
}

/// key_line draws a line of keys that wraps, set-keys-gap-x and set-keys-gap-y apart and space-2 under the box above it: each key is in
/// a key box with the edge line and the set-r-in corner, at set-text-kbd in fg2, padded by space-1 at each side, and its label follows
/// it at set-text-help in fg3. It is the shortcut line of the workspace sidebar group ([order rows](../../../docs/spec/settings.md#order-rows)).
pub fn key_line(pane: &SettingsPane, keys: Vec<KeyPair>) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .w_full()
        .items_center()
        .gap_x(pane.keys_gap_x)
        .gap_y(pane.keys_gap_y)
        .mt(pane.space2)
        .children(keys.into_iter().map(|pair| {
            let label = SharedString::from(format!(" {}", pair.label));
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .whitespace_nowrap()
                        .px(pane.space1)
                        .rounded(pane.kbd_r)
                        .border(pane.border)
                        .border_color(pane.edge)
                        .text_size(pane.text_kbd)
                        .text_color(pane.fg2)
                        .child(pair.key.clone())
                        .test_text(pair.key),
                )
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(pane.text_help)
                        .text_color(pane.fg3)
                        .child(label.clone())
                        .test_text(label),
                )
        }))
}

/// PreviewTone is the look of a span of a sample line of the look preview: the body text, the bold text in the text color, or the
/// text in the rail accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewTone {
    Plain,
    Bold,
    Accent,
}

/// PreviewCard is a sample card of the look preview: the name of its head and its lines, each a list of spans with their tones.
pub struct PreviewCard {
    pub name: SharedString,
    pub lines: Vec<Vec<(SharedString, PreviewTone)>>,
}

/// PreviewLook holds the measures and colors of the look preview, read from the declaration of the workbench, and the applied values of
/// the settings that the preview draws: the radius and the gap of the cards and the text size ([look](../../../docs/spec/settings.md#look)).
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewLook {
    /// The height and the corner of the preview box (set-preview-height, set-preview-radius).
    pub height: Pixels,
    pub radius: Pixels,
    /// The head of a card: its height, its padding, its gap and its dot (head-h, card-head-pad, card-head-gap, card-head-dot).
    pub head_h: Pixels,
    pub head_pad: Pixels,
    pub head_gap: Pixels,
    pub dot: Pixels,
    /// The padding of the body of a card and the line height of its text (set-preview-pad-y, space-3, set-preview-line-height).
    pub pad_y: Pixels,
    pub pad_x: Pixels,
    pub line_height: f32,
    /// The head text size, card-tab-at-base at the size setting, and the body text size, the size setting.
    pub head_size: Pixels,
    pub body_size: Pixels,
    /// The applied radius of a card, the half gap between two cards, at the seam half the line width, and the line width.
    pub card_radius: Pixels,
    pub half_gap: Pixels,
    pub border: Pixels,
    /// The colors of the applied theme: the box bg0 with the line edge, each card bg1 with the line2 edge, the head rule line, the dot
    /// rail, the head and body text fg2 and the bold text fg.
    pub background: Hsla,
    pub edge: Hsla,
    pub card: Hsla,
    pub card_edge: Hsla,
    pub rule: Hsla,
    pub rail: Hsla,
    pub text: Hsla,
    pub bold: Hsla,
}

impl PreviewLook {
    /// declared reads the look of the preview from the declaration of the workbench for the applied theme in the color scheme mode, at
    /// the applied radius, gap and size settings. A token that the declaration does not hold fails with its name.
    pub fn declared(
        workbench: &Value,
        theme: &str,
        mode: &str,
        radius: f32,
        gap: f32,
        size: f32,
    ) -> Result<Self, String> {
        let declared = Declared::new(workbench, theme, mode)?;
        let metric = |name: &str| declared.number(name, "px").map(px);
        let border = declared.shape("bw")?;
        Ok(Self {
            height: metric("set-preview-height")?,
            radius: metric("set-preview-radius")?,
            head_h: metric("head-h")?,
            head_pad: metric("card-head-pad")?,
            head_gap: metric("card-head-gap")?,
            dot: metric("card-head-dot")?,
            pad_y: metric("set-preview-pad-y")?,
            pad_x: metric("space-3")?,
            line_height: declared.number("set-preview-line-height", "")?,
            head_size: px(size * declared.number("card-tab-at-base", "")?
                / declared.number("text-base", "")?),
            body_size: px(size),
            card_radius: px(radius),
            half_gap: px(if gap == 0. { border / 2. } else { gap / 2. }),
            border: px(border),
            background: declared.color("bg0")?,
            edge: declared.color("line")?,
            card: declared.color("bg1")?,
            card_edge: declared.color("line2")?,
            rule: declared.color("line")?,
            rail: declared.color("rail")?,
            text: declared.color("fg2")?,
            bold: declared.color("fg")?,
        })
    }
}

/// preview_card draws a sample card of the look preview: the card bg1 with the line2 edge at the applied radius, its head of head-h
/// with the rail dot and its name, the head rule, and its lines at the applied size.
fn preview_card(look: &PreviewLook, card: PreviewCard) -> impl IntoElement {
    let lines = card.lines.into_iter().map(|spans| {
        div()
            .flex()
            .flex_row()
            .children(spans.into_iter().map(|(text, tone)| {
                div()
                    .whitespace_nowrap()
                    .text_size(look.body_size)
                    .line_height(relative(look.line_height))
                    .text_color(if tone == PreviewTone::Plain {
                        look.text
                    } else if tone == PreviewTone::Bold {
                        look.bold
                    } else {
                        look.rail
                    })
                    .when(tone == PreviewTone::Bold, |span| {
                        span.font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(text.clone())
                    .test_text(text)
            }))
    });
    div()
        .flex()
        .flex_col()
        .flex_grow(1.)
        .min_w(px(0.))
        .border(look.border)
        .border_color(look.card_edge)
        .rounded(look.card_radius)
        .bg(look.card)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .h(look.head_h)
                .flex_shrink_0()
                .gap(look.head_gap)
                .px(look.head_pad)
                .child(div().size(look.dot).rounded(look.dot / 2.).bg(look.rail))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_size(look.head_size)
                        .text_color(look.text)
                        .child(card.name.clone())
                        .test_text(card.name),
                ),
        )
        .child(div().w_full().h(look.border).flex_shrink_0().bg(look.rule))
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .py(look.pad_y)
                .px(look.pad_x)
                .children(lines),
        )
}

/// look_preview draws the LookPreview of the 모양 page: the two sample cards side by side in the box of set-preview-height on bg0 with
/// the line edge and the set-preview-radius corner, the applied gap between them and around them, so a gap of 0 makes the cards share one
/// line ([look](../../../docs/spec/settings.md#look)).
pub fn look_preview(look: &PreviewLook, cards: [PreviewCard; 2]) -> impl IntoElement {
    let [first, second] = cards;
    div()
        .flex()
        .flex_row()
        .w_full()
        .h(look.height)
        .flex_shrink_0()
        .gap(look.half_gap * 2.)
        .p(look.half_gap * 2.)
        .bg(look.background)
        .border(look.border)
        .border_color(look.edge)
        .rounded(look.radius)
        .child(preview_card(look, first))
        .child(preview_card(look, second))
}
