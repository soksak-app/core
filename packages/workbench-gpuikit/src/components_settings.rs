//! The settings components of the gpuikit workbench ([controls](../../../docs/spec/settings.md#controls)): each draws one section, row,
//! frame part or special part of the settings tab. The settings pages compose these components and the controls of
//! `components_controls`, and draw no part by hand. A component takes its measures and colors from `SettingsPane`, which reads them from
//! the declaration of the workbench, `workbench.json`.

use gpui_kit::{
    FontWeight, Hsla, IntoElement, ParentElement, Pixels, SharedString, Styled, base::TestTextExt,
    div, prelude::FluentBuilder, px, relative, rgba,
};
use serde_json::Value;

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
    /// The colors of the theme in the color scheme.
    pub fg: Hsla,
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
            fg: declared.color("fg")?,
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
