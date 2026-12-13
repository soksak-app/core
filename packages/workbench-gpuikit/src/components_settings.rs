//! The settings components of the gpuikit workbench ([controls](../../../docs/spec/settings.md#controls)): each draws one section, row,
//! frame part or special part of the settings tab. The settings pages compose these components and the controls of
//! `components_controls`, and draw no part by hand. A component takes its measures and colors from `SettingsPane`, which reads them from
//! the declaration of the workbench, `workbench.json`.

use std::{cell::RefCell, rc::Rc};

use crate::{
    binder::{Binder, Press},
    components::{FrameLook, Palette, Tipped},
    components_binder::Bound,
    components_cards::CardHeadDot,
    components_controls::MapPress,
    declarations::declarations,
    settings_controls::{Command, Control},
};
use gpui_kit::{
    AnyElement, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    Pixels, Point, RenderOnce, Rgba, Role, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled,
    base::{TestSupportExt, TestTextExt},
    div,
    prelude::FluentBuilder,
    px, relative,
};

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
    /// The gap between the controls of a row and between the label and the control of a wide row (u-4).
    pub row_gap: Pixels,
    /// The gap between the name and the description of a row (u-2).
    pub name_gap: Pixels,
    /// The gap between a state and the caption under it, such as the file of a setup part (set-caption-gap).
    pub caption_gap: Pixels,
    /// The corner of the box of a section (set-box-r).
    pub box_r: Pixels,
    /// The space under a section (set-grp-gap).
    pub section_gap: Pixels,
    /// The line width of the theme shape (bw).
    pub border: Pixels,
    /// The line height of the text, a share of its size (line-height).
    pub line_height: f32,
    /// The text sizes, chrome metrics: set-text, set-text-sm, set-text-help.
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
    /// The corner of a menu item (set-r).
    pub menu_item_r: Pixels,
    /// The look of the parts of the spec that the settings tab draws, as SettingsMenuDot and SettingsPageTitle: the palette and the size
    /// setting at the frame factor 1, as the settings tab draws its lengths without a factor.
    pub parts: FrameLook,
    /// The spaces of the design (u-2, u-4, u-6).
    pub space1: Pixels,
    pub space2: Pixels,
    pub space3: Pixels,
    /// The small text and the caption text at the size setting (text-small-at-base, text-caption-at-base).
    pub text_small: Pixels,
    pub text_caption: Pixels,
    /// The head of a page: the space above it and at its sides, the space under it, the gap of the description under the title and the
    /// gap of its side (u-8, set-pad-x, set-head-pad-b, set-head-desc-gap, u-8).
    pub pane_top: Pixels,
    pub pane_x: Pixels,
    pub head_pad_b: Pixels,
    pub head_desc_gap: Pixels,
    pub head_side_gap: Pixels,
    /// The back link of a plugin page: the space above and below it and the space under it (set-back-pad-y, set-back-space); the gap
    /// of its icon is the step u-4 of the generated settingsBack.
    pub back_pad_y: Pixels,
    pub back_space: Pixels,
    /// The title size and the extra small text size, chrome metrics (set-head-title, set-text-xs).
    pub head_title: Pixels,
    pub text_xs: Pixels,
    /// The space under the page in the pane (set-pane-pad-b).
    pub pane_bottom: Pixels,
    /// The foot: its height and the padding at its sides (set-foot-h, u-8).
    pub foot_h: Pixels,
    pub foot_pad_x: Pixels,
    /// The undo toast: its height and its padding at its start and its end (set-toast-h, set-toast-pad-l, u-2).
    pub toast_h: Pixels,
    pub toast_pad_l: Pixels,
    pub toast_pad_r: Pixels,
    /// The key line: its gaps, the corner of a key box and the key text size (set-keys-gap-x, set-keys-gap-y,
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
    pub bg1: Hsla,
    pub acc_soft: Hsla,
    /// sub says that the rows drawn with this pane are sub rows (.c-row.sub), which start set-row-sub-pad inside the box at every
    /// width; [SettingsPane::sub] sets it for the row of a dependent item.
    pub sub: bool,
}

impl SettingsPane {
    /// declared reads the pane from the declaration of the workbench for the theme named theme in the color scheme mode (`dark` or
    /// `light`) at the size setting size. A token that the declaration does not hold, or holds in another form, fails with its name.
    pub fn declared(theme: &str, mode: &str, size: f32) -> Result<Self, String> {
        let declared = declarations();
        let palette = Palette::declared(theme, mode)?;
        // A text at the base size follows the size setting, and a chrome metric is the same length at every size
        // ([rendering](../../../docs/spec/text-size.md#rendering)).
        let scale = size / declared.number("text-base");
        Ok(Self {
            control_w: declared.length("set-control-w"),
            row_h: declared.length("set-row-h"),
            row_pad_y: declared.length("set-row-pad-y"),
            row_pad_x: declared.length("set-row-pad-x"),
            row_column_gap: declared.length("set-row-gap"),
            row_gap: declared.length("u-4"),
            name_gap: declared.length("u-2"),
            caption_gap: declared.length("set-caption-gap"),
            box_r: declared.length("set-box-r"),
            section_gap: declared.length("set-grp-gap"),
            border: px(f32::from(palette.bw)),
            line_height: declared.number("line-height"),
            text: declared.length("set-text"),
            text_sm: declared.length("set-text-sm"),
            text_help: declared.length("set-text-help"),
            pane_bottom: declared.length("set-pane-pad-b"),
            foot_h: declared.length("set-foot-h"),
            foot_pad_x: declared.length("u-8"),
            toast_h: declared.length("set-toast-h"),
            toast_pad_l: declared.length("set-toast-pad-l"),
            toast_pad_r: declared.length("u-2"),
            keys_gap_x: declared.length("set-keys-gap-x"),
            keys_gap_y: declared.length("set-keys-gap-y"),
            kbd_r: declared.length("set-r-in"),
            text_kbd: declared.length("set-text-kbd"),
            line2: palette.line2.into(),
            bg4: palette.bg4.into(),
            pane_top: declared.length("u-8"),
            pane_x: declared.length("set-pad-x"),
            head_pad_b: declared.length("set-head-pad-b"),
            head_desc_gap: declared.length("set-head-desc-gap"),
            head_side_gap: declared.length("u-8"),
            back_pad_y: declared.length("set-back-pad-y"),
            back_space: declared.length("set-back-space"),
            head_title: declared.length("set-head-title"),
            text_xs: declared.length("set-text-xs"),
            menu_w: declared.length("set-menu-w"),
            menu_gap: declared.length("set-menu-gap"),
            menu_pad_y: declared.length("set-menu-pad-y"),
            menu_pad_x: declared.length("set-menu-pad-x"),
            menu_item_h: declared.length("set-menu-item-h"),
            menu_item_pad_start: declared.length("set-menu-item-pad-start"),
            menu_icon: declared.length("set-menu-icon"),
            menu_item_r: declared.length("set-r"),
            parts: FrameLook {
                palette,
                size,
                frame: 1.,
            },
            space1: declared.length("u-2"),
            space2: declared.length("u-4"),
            space3: declared.length("u-6"),
            text_small: px(declared.number("text-small-at-base") * scale),
            text_caption: px(declared.number("text-caption-at-base") * scale),
            fg: palette.fg.into(),
            fg2: palette.fg2.into(),
            rail: palette.rail.into(),
            ok: palette.ok.into(),
            rule: palette.rule.into(),
            fg3: palette.fg3.into(),
            muted: palette.muted.into(),
            edge: palette.edge.into(),
            card: palette.card.into(),
            bg1: palette.bg1.into(),
            acc_soft: palette.acc_soft.into(),
            sub: false,
        })
    }

    /// sub is the pane whose rows are sub rows when sub holds, as the row of an item that depends on a switch.
    pub fn sub(&self, sub: bool) -> Self {
        Self {
            sub,
            ..self.clone()
        }
    }

    /// row_min_h is the least height of the content of a row, the row height without its padding.
    pub fn row_min_h(&self) -> Pixels {
        self.row_h - self.row_pad_y * 2.
    }
}

/// shown is text as the shared text that an element shows.
fn shown(text: &str) -> SharedString {
    SharedString::from(text.to_string())
}

/// label_parts are the parts of the label area of a row: the name, the text ControlsRowName of the spec (.c-lab), and the description
/// under it, the paragraph ControlsRowDescription (.c-desc) ([rows](../../../docs/spec/settings.md#rows)). A row without a name and a
/// description keeps the area empty.
fn label_parts(pane: &SettingsPane, name: &str, description: &str) -> Vec<AnyElement> {
    let mut parts = Vec::new();
    if !name.is_empty() {
        parts.push(controls::ControlsRowName::new(shown(name), pane.parts).into_any_element());
    }
    if !description.is_empty() {
        parts.push(
            controls::ControlsRowDescription::new(shown(description), pane.parts)
                .into_any_element(),
        );
    }
    parts
}

/// warn_row draws a row of a section whose description is a warning, SettingsPluginWarn of the spec: under the name the warn mark and
/// the text in the warn color, u-2 apart, and the control at the end of the row, as the row Requires of an installed plugin that lacks a
/// required plugin ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn warn_row(
    pane: &SettingsPane,
    name: &str,
    warning: &str,
    control: impl IntoElement,
) -> impl IntoElement {
    let look = pane.parts;
    let warn = SettingsPluginWarn::new(look)
        .part(SettingsPluginWarnMark::new("badge-warn", look))
        .part(SettingsPluginWarnText::new(shown(warning), look));
    let mut label = label_parts(pane, name, "");
    label.push(warn.into_any_element());
    settings_row_of(name, pane, label, control, Vec::<AnyElement>::new())
}

/// settings_row draws a row of a section, SettingsRow of the spec: the label area, and the control column of set-control-w at the end
/// of the row, whose control and the scope marks after it stand at its end, u-4 apart and wrapping; the row is at least set-row-h high,
/// and a narrow box lays it out by its breakpoints ([rows](../../../docs/spec/settings.md#rows),
/// [scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
pub fn settings_row(
    pane: &SettingsPane,
    name: &str,
    description: &str,
    control: impl IntoElement,
    marks: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    settings_row_of(
        name,
        pane,
        label_parts(pane, name, description),
        control,
        marks,
    )
}

/// settings_row_of draws SettingsRow of the parts of the label area label, placed by place among its siblings, with the control and the
/// scope marks after it in its control column.
fn settings_row_of(
    place: &str,
    pane: &SettingsPane,
    label: Vec<AnyElement>,
    control: impl IntoElement,
    marks: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let mut row = SettingsRow::new(place.to_string(), pane.sub, pane.parts).control(control);
    for part in label {
        row = row.label(part);
    }
    for mark in marks {
        row = row.control(mark);
    }
    row
}

/// result_row draws a row of a search result: the group name of its setting above the row, settingsSearchCrumb of the spec, as the
/// row of a result names its group above itself ([search](../../../docs/spec/settings.md#search)).
pub fn result_row(pane: &SettingsPane, group: &str, row: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(pane.name_gap)
        .when(!group.is_empty(), |column| {
            column.child(SettingsSearchCrumb::new(shown(group), pane.parts))
        })
        .child(row)
}

/// wide_row draws a row of a wide component, SettingsRowWide of the spec, the design's .c-row.wide: the label area over the control,
/// u-4 apart, the control across the whole row, and the scope marks after it in one line that wraps, u-4 apart
/// ([rows](../../../docs/spec/settings.md#rows), [scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
pub fn wide_row(
    pane: &SettingsPane,
    name: &str,
    description: &str,
    control: impl IntoElement,
    marks: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let mut row = SettingsRowWide::new(name.to_string(), pane.sub, pane.parts).control(control);
    for part in label_parts(pane, name, description) {
        row = row.label(part);
    }
    for mark in marks {
        row = row.marks(mark);
    }
    row
}

/// ScopeMark is a scope mark of the row of a setting in the scope that the settings tab shows
/// ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
pub enum ScopeMark {
    /// Override is the badge `<project>` value (acc) of a project value in the project scope, the element `core.settings-tab.override`.
    Override { project: SharedString },
    /// Reset is the reset control of a project value in the project scope, the element `core.settings-tab.reset`: the small ghost
    /// icon-only Button with the icon `settings-reset`, titled Reset `<label>` to the global value, whose press runs the reset of the value.
    Reset { label: SharedString, press: Press },
    /// Global is the badge Global only (neutral) of a global setting in the project scope, the element `core.settings-tab.badge`.
    Global,
    /// Applied is the chip `<project>: <value>` (warn badge) of a project value in the common scope, the element
    /// `core.settings-tab.applied`, whose press opens the project scope.
    Applied {
        project: SharedString,
        value: SharedString,
        key: SharedString,
        press: Press,
    },
}

/// scope_mark draws mark with the controls of the component set at look.
pub fn scope_mark(binder: &Rc<Binder>, look: &Look, mark: ScopeMark) -> AnyElement {
    match mark {
        ScopeMark::Override { project } => {
            controls::Badge::new(format!("{project} 값"), controls::Tone::Acc, *look)
                .named(binder, "core.settings-tab.override")
                .into_any_element()
        }
        ScopeMark::Reset { label, press } => controls::ControlsButton::new(
            binder,
            "core.settings-tab.reset",
            format!("{label} 전역 값으로 되돌리기"),
            label,
            "",
            Some("settings-reset".into()),
            true,
            false,
            false,
            "ghost",
            "sm",
            look.unframed(),
        )
        .on_press(press)
        .into_any_element(),
        ScopeMark::Global => controls::Badge::new("전역 전용", controls::Tone::Neutral, *look)
            .named(binder, "core.settings-tab.badge")
            .into_any_element(),
        // The applied mark is ControlsAppliedMark of the spec, keyed applied:<setting> (docs/spec/settings.md#scope-of-a-control).
        ScopeMark::Applied {
            project,
            value,
            key,
            press,
        } => controls::ControlsAppliedMark::new(
            binder,
            "core.settings-tab.applied",
            format!("applied:{key}"),
            format!("{project}: {value}"),
            look.unframed(),
        )
        .on_press(press)
        .into_any_element(),
    }
}

/// Line is a row in the box of a section: a row of the spec, SettingsRow or SettingsRowWide, which carries the padding of a row and is a
/// sub row when the pane that drew it was [SettingsPane::sub], or a row of its own kind, such as a caption, a list or a plugin card, which
/// stands in SettingsRowPad.
pub enum Line {
    Row(AnyElement),
    Own(AnyElement),
}

impl Line {
    /// row is the line of a row of the spec.
    pub fn row(row: impl IntoElement) -> Self {
        Self::Row(row.into_any_element())
    }

    /// own is the line of a row of its own kind.
    pub fn own(row: impl IntoElement) -> Self {
        Self::Own(row.into_any_element())
    }
}

/// section draws a section of a page as the group of the design (.c-grp, .c-grp-t, .c-grp-d): the title, the heading
/// core.settings-tab.section-title of ControlsSectionTitle, the description, the paragraph of ControlsSectionDescription, and the rows in one box on the card color with
/// the rule line around it and one rule line between two rows (.c-card, .c-row); the parts that the design draws under the box follow it
/// ([controls](../../../docs/spec/settings.md#controls)). A section without rows draws no box, as the section of the look preview,
/// whose preview is its own box ([look](../../../docs/spec/settings.md#look)). A section is SettingsSection of the spec, set-grp-gap above
/// the next one, as the page draws it. A section without a title is the plugin information box under the page head; key, the id of the section, tells its box apart from
/// the box of another section without a title. Each row comes with whether it is a sub row, the
/// row of an item that depends on a switch, which the design draws as .c-row.sub: the row starts at set-row-sub-pad, and a branch line
/// in the edge color runs from the line above the row down to its middle, set-row-sub-branch-x inside the row, and turns toward the
/// row in a corner of set-row-sub-branch-r, set-row-sub-branch-w wide
/// ([dependency and validation rules](../../../docs/spec/settings.md#dependency-and-validation-rules)).
pub fn section(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    key: &str,
    title: &str,
    description: &str,
    rows: impl IntoIterator<Item = (bool, Line)>,
    after: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let rows: Vec<_> = rows
        .into_iter()
        .enumerate()
        .map(|(index, (sub, line))| {
            // A row of the spec carries its padding, so the width of the box decides both its layout and its padding; a row of its own
            // kind stands in SettingsRowPad, the padding of a row. A sub row stands in the line SettingsRowBranch of the spec, which
            // draws its branch; the box draws the line between two lines.
            let row = match line {
                Line::Row(row) => row,
                Line::Own(row) => SettingsRowPad::new(format!("{key}:{index}"), sub, pane.parts)
                    .child(row)
                    .into_any_element(),
            };
            if sub {
                SettingsRowBranch::new(pane.parts)
                    .child(row)
                    .into_any_element()
            } else {
                row
            }
        })
        .collect();
    // The box of the rows is ControlsBox of the spec, a group named after the section.
    let label = if title.is_empty() {
        String::new()
    } else {
        format!("{title} 카드")
    };
    // A section without a title gives its box the key of the section, so two such boxes are two elements.
    let boxed = (!rows.is_empty()).then(|| {
        controls::ControlsBox::new(label, pane.parts)
            .keyed(format!("section:{key}"))
            .children(rows)
            .into_any_element()
    });
    group(binder, pane, key, title, description, boxed, after)
}

/// list_section draws a section whose box holds list, such as the side list of a sidebar group, with no padding of a row around it:
/// the box, the title, the description and the parts under the box are those of [section]
/// ([order rows](../../../docs/spec/settings.md#order-rows)).
pub fn list_section(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    title: &str,
    description: &str,
    list: impl IntoElement,
    after: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    // The section's rows are controlsBox of the spec; the list keeps the side-row style without its own border.
    let boxed = controls::ControlsBox::new(format!("{title} 카드"), pane.parts)
        .children([list])
        .into_any_element();
    group(binder, pane, title, title, description, Some(boxed), after)
}

/// group draws the title and the description of a section, its box when it has one, and the parts under the box.
fn group(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    key: &str,
    title: &str,
    description: &str,
    boxed: Option<AnyElement>,
    after: impl IntoIterator<Item = impl IntoElement>,
) -> SettingsSection {
    // The section is SettingsSection of the spec, a group named after its title and keyed by the section, so two sections of no
    // title are two elements.
    let mut parts: Vec<AnyElement> = Vec::new();
    if !title.is_empty() {
        parts.push(
            controls::ControlsSectionTitle::new(shown(title), pane.parts)
                .named(binder, "core.settings-tab.section-title")
                .into_any_element(),
        );
    }
    if !description.is_empty() {
        parts.push(
            controls::ControlsSectionDescription::new(shown(description), pane.parts)
                .into_any_element(),
        );
    }
    SettingsSection::new(shown(title), pane.parts)
        .keyed(format!("group:{key}"))
        .children(parts)
        .children(boxed)
        .children(after)
}

/// MenuItem is the MenuItem of the component set, one item of the menu: its element name, the identity of its button among the items,
/// its label, the name of its declared icon, whether it is the shown page, the count at its end, whether it ends with the dot of an
/// enabled plugin, the badge at its end, and the handler of its press ([menu](../../../docs/spec/settings.md#menu)).
pub struct MenuItem {
    name: SharedString,
    id: SharedString,
    label: SharedString,
    icon: SharedString,
    command: Command,
    selected: bool,
    count: Option<SharedString>,
    dot: bool,
    badge: Option<SharedString>,
}

impl MenuItem {
    /// new returns the item of the element name name whose button has the identity id among the items, with its label, the name
    /// of its declared icon and the command that its press runs.
    pub fn new(
        name: impl Into<SharedString>,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        command: Command,
    ) -> Self {
        Self {
            name: name.into(),
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            command,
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

    /// badge ends the item with the neutral badge text, the element core.settings-tab.badge.
    pub fn badge(mut self, text: impl Into<SharedString>) -> Self {
        self.badge = Some(text.into());
        self
    }

    /// controls returns the controls that the item shows in document order: its button, then the dot of an enabled plugin or the
    /// badge of a disabled one.
    pub fn controls(&self) -> Vec<Control> {
        let mut controls =
            vec![Control::new(self.name.clone(), self.label.clone()).command(self.command.clone())];
        if self.dot {
            controls.push(Control::new(MENU_DOT, MENU_DOT_LABEL));
        }
        if let Some(badge) = &self.badge {
            controls.push(Control::new(MENU_BADGE, badge.clone()));
        }
        controls
    }
}

/// MENU_DOT and MENU_DOT_LABEL are the element name and the label of the dot of an enabled plugin, MENU_BADGE the element name of the
/// badge of a menu item.
const MENU_DOT: &str = "core.settings-tab.dot";
const MENU_DOT_LABEL: &str = "사용 중";
const MENU_BADGE: &str = "core.settings-tab.badge";

/// menu_item draws an item of the menu, SettingsMenuItem of the spec: its icon, its label and its end, the dot of an enabled plugin, the
/// badge or the plain count SettingsMenuCount ([menu](../../../docs/spec/settings.md#menu)).
fn menu_item(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    look: Look,
    press: Press,
    item: MenuItem,
) -> impl IntoElement {
    let mut drawn = SettingsMenuItem::new(
        binder,
        item.name,
        item.label,
        item.id,
        item.icon,
        item.selected,
        pane.parts,
    )
    .on_press(press);
    if item.dot {
        drawn = drawn.end(SettingsMenuDot::new(
            binder,
            MENU_DOT,
            MENU_DOT_LABEL,
            pane.parts,
        ));
    }
    if let Some(badge) = item.badge {
        drawn = drawn.end(
            controls::Badge::new(badge, controls::Tone::Neutral, look).named(binder, MENU_BADGE),
        );
    }
    if let Some(count) = item.count {
        drawn = drawn.end(SettingsMenuCount::new(count, pane.parts));
    }
    drawn
}

/// MenuGroup is a group of the menu: its label and its items.
pub struct MenuGroup {
    pub label: SharedString,
    pub items: Vec<MenuItem>,
}

/// menu draws the menu at the start of the tab, the .set-menu of the design: a column of set-menu-w on the card color (.c-nav) with the
/// rule line at its end, its
/// search field on top, and each group with its label, settingsMenuLabel of the spec, and its items
/// ([menu](../../../docs/spec/settings.md#menu)).
pub fn menu(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    look: Look,
    press: &dyn Fn(&Command) -> Press,
    search: impl IntoElement,
    groups: Vec<MenuGroup>,
) -> impl IntoElement {
    // The menu is SettingsMenu of the spec, one column that scrolls in the height of the tab.
    let mut column = SettingsMenu::new(pane.parts).child(search);
    for group in groups {
        column = column.child(SettingsMenuLabel::new(group.label, pane.parts));
        for item in group.items {
            let pressed = press(&item.command);
            column = column.child(menu_item(binder, pane, look, pressed, item));
        }
    }
    column
}

/// BackLink is the back link of a plugin page: its label and the handler of its press.
pub struct BackLink {
    pub label: SharedString,
    pub press: Press,
}

/// PageHead is the head of a page: the title and the description of a core page, or the back link, the name and the description lines
/// of a plugin page, and at its side the badge of the head, the scope control and the folder caption of the project scope
/// ([page head](../../../docs/spec/settings.md#page-head)).
pub struct PageHead {
    title: SharedString,
    description: Option<SharedString>,
    back: Option<BackLink>,
    badge: Option<AnyElement>,
    scope: Option<AnyElement>,
    folder: Option<SharedString>,
}

impl PageHead {
    /// page returns the head of a core page with its title and its description, empty when the page has none.
    pub fn page(title: impl Into<SharedString>, description: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: Some(description.into()).filter(|text: &SharedString| !text.is_empty()),
            back: None,
            badge: None,
            scope: None,
            folder: None,
        }
    }

    /// plugin returns the head of a plugin page: its back link, the name of the plugin and its description, one paragraph, the element
    /// core.settings-tab.plugins.about, whose line breaks stay inside it; empty when the plugin has none.
    pub fn plugin(
        back: BackLink,
        name: impl Into<SharedString>,
        about: impl Into<SharedString>,
    ) -> Self {
        Self {
            title: name.into(),
            description: Some(about.into()).filter(|text: &SharedString| !text.is_empty()),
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

/// back_link draws the back link of a plugin page, SettingsBackLink of the spec, at the start of its line
/// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn back_link(binder: &Rc<Binder>, pane: &SettingsPane, back: BackLink) -> impl IntoElement {
    div().flex().flex_row().child(
        SettingsBackLink::new(
            binder,
            "core.settings-tab.back",
            back.label,
            "",
            "settings-left",
            pane.parts,
        )
        .on_press(back.press),
    )
}

// generated:begin settingsPageTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

use crate::components::StackFont as _;
/// SettingsPageTitle is the title of the head of a settings page, the name of a plugin on its page, showing text in the color fg. It is the
/// element of its name with the role heading.
#[derive(IntoElement)]
pub struct SettingsPageTitle {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
}

impl SettingsPageTitle {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl SettingsPageTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let text = crate::components::accessible(div().id(id), "heading", self.text.clone())
            .aria_level(2)
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-head-title"))
            .letter_spacing(
                declarations().length("set-head-title")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-head-title")))
            .font_weight(FontWeight(declarations().number("set-head-title-weight")))
            .text_color(self.look.palette.fg)
            .child(self.text.clone());
        Bound::new(self.binder, self.name, text)
            .role("heading")
            .level(2)
            .text(self.text)
    }
}

impl RenderOnce for SettingsPageTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPageTitle

// generated:begin settingsPageDescription by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPageDescription is the description of the head of a settings page, one paragraph whose line breaks stay inside it, showing text
/// in the color fg2. A named item is the element of its name, whose text the commands read; an item without a name is no element.
#[derive(IntoElement)]
pub struct SettingsPageDescription {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl SettingsPageDescription {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: crate::components::kept_lines(text.into()),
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

impl SettingsPageDescription {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-sm"))
            .letter_spacing(
                declarations().length("set-text-sm") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-sm")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .pt(declarations().length("set-head-desc-gap"))
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => {
                let text = crate::components::accessible(
                    text.id(ElementId::Name(name.clone())),
                    "paragraph",
                    self.text.clone(),
                );
                Bound::new(binder, name, text)
                    .role("paragraph")
                    .text(self.text)
                    .into_any_element()
            }
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for SettingsPageDescription {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPageDescription

// generated:begin settingsSectionNote by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSectionNote is the note line under the box of a section, one paragraph that stands set-desc-after-gap below the box and wraps
/// within the reading width, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsSectionNote {
    text: SharedString,
    look: FrameLook,
}

impl SettingsSectionNote {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsSectionNote {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .pt(declarations().length("set-desc-after-gap"))
            .pb(declarations().length("set-grp-d-gap"))
            .pl(declarations().length("set-grp-indent"))
            .max_w(self.look.step("w-reading"))
            .child(self.text)
    }
}

impl RenderOnce for SettingsSectionNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsSectionNote

// generated:begin settingsBrowseCount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseCount is the cell of the count line of Browse at the end of its line: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct SettingsBrowseCount {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseCount {
    /// new returns the cell of the count line of Browse at the end of its line.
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

impl ParentElement for SettingsBrowseCount {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseCount {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().ml_auto().children(self.children)
    }
}

// generated:end settingsBrowseCount

// generated:begin settingsBrowseHide by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseHide is the switch Hide installed of Browse with its visible text after it, u-4 apart: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseHide {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseHide {
    /// new returns the switch Hide installed of Browse with its visible text after it, u-4 apart.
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

impl ParentElement for SettingsBrowseHide {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseHide {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end settingsBrowseHide

// generated:begin settingsBrowseHideText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseHideText is the visible text of the switch Hide installed of Browse, at set-text-sm in fg2, showing text in the color fg2.
/// It is no element.
#[derive(IntoElement)]
pub struct SettingsBrowseHideText {
    text: SharedString,
    look: FrameLook,
}

impl SettingsBrowseHideText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsBrowseHideText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-text-sm"))
            .letter_spacing(
                declarations().length("set-text-sm") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-sm")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for SettingsBrowseHideText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsBrowseHideText

// generated:begin settingsBrowseSub by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseSub is the line of the maker, the switch and the count of Browse, set-browse-sub-gap apart on one line that wraps: a row
/// of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseSub {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseSub {
    /// new returns the line of the maker, the switch and the count of Browse, set-browse-sub-gap apart on one line that wraps.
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

impl ParentElement for SettingsBrowseSub {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseSub {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.length("set-browse-sub-gap"))
            .children(self.children)
    }
}

// generated:end settingsBrowseSub

// generated:begin settingsBrowseSort by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseSort is the cell of the select Sort of Browse, set-browse-sort-w wide: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct SettingsBrowseSort {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseSort {
    /// new returns the cell of the select Sort of Browse, set-browse-sort-w wide.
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

impl ParentElement for SettingsBrowseSort {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseSort {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(self.look.length("set-browse-sort-w"))
            .children(self.children)
    }
}

// generated:end settingsBrowseSort

// generated:begin settingsBrowseSearch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseSearch is the cell of the search of Browse, which grows from set-browse-search-min: a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseSearch {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseSearch {
    /// new returns the cell of the search of Browse, which grows from set-browse-search-min.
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

impl ParentElement for SettingsBrowseSearch {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseSearch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .flex_basis(self.look.length("set-browse-search-min"))
            .min_h_0()
            .children(self.children)
    }
}

// generated:end settingsBrowseSearch

// generated:begin settingsBrowseTop by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseTop is the line of the search and the sort of Browse, set-browse-top-gap apart on one line that wraps: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseTop {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseTop {
    /// new returns the line of the search and the sort of Browse, set-browse-top-gap apart on one line that wraps.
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

impl ParentElement for SettingsBrowseTop {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseTop {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.length("set-browse-top-gap"))
            .children(self.children)
    }
}

// generated:end settingsBrowseTop

// generated:begin settingsBrowseHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseHead is the head of Browse, its line of the search and the sort, the category chips and its line of the maker, the switch
/// and the count, u-4 apart: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseHead {
    /// new returns the head of Browse, its line of the search and the sort, the category chips and its line of the maker, the switch and the count, u-4 apart.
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

impl ParentElement for SettingsBrowseHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end settingsBrowseHead

// generated:begin settingsHeadText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsHeadText is the title block of the page head, the back link of a plugin page, the title and the description, one under the other
/// at its start, which wraps inside the head: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsHeadText {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsHeadText {
    /// new returns the title block of the page head, the back link of a plugin page, the title and the description, one under the other at its start, which wraps inside the head.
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

impl ParentElement for SettingsHeadText {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsHeadText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .min_w_0()
            .children(self.children)
    }
}

// generated:end settingsHeadText

// generated:begin settingsHeadScope by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsHeadScope is the side of the page head, the scope control or the badge Global only with the folder caption under it, stacked at
/// its start with no space between them: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsHeadScope {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsHeadScope {
    /// new returns the side of the page head, the scope control or the badge Global only with the folder caption under it, stacked at its start with no space between them.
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

impl ParentElement for SettingsHeadScope {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsHeadScope {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .min_w_0()
            .children(self.children)
    }
}

// generated:end settingsHeadScope
// generated:begin settingsHeadFolder by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsHeadFolder is the folder caption of the project scope under the scope control, the whole path in the UI mono font at set-text-xs
/// in the muted color, breaking after a space, a hyphen and a path separator, showing text in the color muted. It is the element of its
/// name with the role paragraph.
#[derive(IntoElement)]
pub struct SettingsHeadFolder {
    binder: Rc<Binder>,
    name: SharedString,
    text: SharedString,
    look: FrameLook,
}

impl SettingsHeadFolder {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            text: text.into(),
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl SettingsHeadFolder {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.name.clone());
        let text = crate::components::accessible(div().id(id), "paragraph", self.text.clone())
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(crate::components::path_breaks(self.text.clone()));
        Bound::new(self.binder, self.name, text)
            .role("paragraph")
            .text(self.text)
    }
}

impl RenderOnce for SettingsHeadFolder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsHeadFolder
// generated:begin settingsMenuCount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsMenuCount is the plain count at the end of a menu item when no badge tone applies, the description text of the design (.c-desc),
/// showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsMenuCount {
    text: SharedString,
    look: FrameLook,
}

impl SettingsMenuCount {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsMenuCount {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SettingsMenuCount {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsMenuCount

// generated:begin settingsSearchCrumb by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSearchCrumb is the group name above a row of a search result, the page and the group of its setting at set-text-help in fg3 on
/// one line that ends with an ellipsis, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsSearchCrumb {
    text: SharedString,
    look: FrameLook,
}

impl SettingsSearchCrumb {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsSearchCrumb {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SettingsSearchCrumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsSearchCrumb

// generated:begin settingsBrowseTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseTitle is the title of the card that opens Browse, at set-text in the weight set-browse-title-weight, showing text in the
/// color fg. It is no element.
#[derive(IntoElement)]
pub struct SettingsBrowseTitle {
    text: SharedString,
    look: FrameLook,
}

impl SettingsBrowseTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsBrowseTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(FontWeight(declarations().number("set-browse-title-weight")))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for SettingsBrowseTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsBrowseTitle

// generated:begin settingsBrowseText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseText is the text of the card that opens Browse, its title over its caption, which takes the width that the button leaves:
/// a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseText {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseText {
    /// new returns the text of the card that opens Browse, its title over its caption, which takes the width that the button leaves.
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

impl ParentElement for SettingsBrowseText {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseText {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end settingsBrowseText

// generated:begin settingsPluginWarnText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginWarnText is the text of the warning of the row Requires, at set-text-help in the warn color, which wraps, showing text in
/// the color warn. It is no element.
#[derive(IntoElement)]
pub struct SettingsPluginWarnText {
    text: SharedString,
    look: FrameLook,
}

impl SettingsPluginWarnText {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsPluginWarnText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.warn)
            .child(self.text)
    }
}

impl RenderOnce for SettingsPluginWarnText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPluginWarnText

// generated:begin settingsPluginWarnMark by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginWarnMark is the warn mark of the warning of the row Requires, a declared icon set-menu-icon wide in the warn token,
/// drawing the declared icon icon in warn.
#[derive(IntoElement)]
pub struct SettingsPluginWarnMark {
    icon: SharedString,
    look: FrameLook,
}

impl SettingsPluginWarnMark {
    pub fn new(icon: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            icon: icon.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for SettingsPluginWarnMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.look.palette.warn;
        let size = declarations().length("set-menu-icon");
        let icon = crate::components::Icon::new(self.icon.clone(), size)
            .text_color(color)
            .drawn("design");
        div().flex_none().child(icon)
    }
}

// generated:end settingsPluginWarnMark

// generated:begin settingsPluginWarn by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginWarn is the warning of the row Requires of an installed plugin, the warn mark and its text u-2 apart on one line: a row of
/// no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginWarn {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginWarn {
    /// new returns the warning of the row Requires of an installed plugin, the warn mark and its text u-2 apart on one line.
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

impl ParentElement for SettingsPluginWarn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginWarn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsPluginWarn

// generated:begin settingsPluginSections by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginSections is the read-only chips of the sections that a plugin provides, u-2 apart on one line that wraps: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginSections {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginSections {
    /// new returns the read-only chips of the sections that a plugin provides, u-2 apart on one line that wraps.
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

impl ParentElement for SettingsPluginSections {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginSections {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsPluginSections
// generated:begin settingsChips by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsChips is a row of chips and badges in one line, which the page places as one control: u-2 apart, centered across, wrapping at
/// its width: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsChips {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsChips {
    /// new returns a row of chips and badges in one line, which the page places as one control: u-2 apart, centered across, wrapping at its width.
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

impl ParentElement for SettingsChips {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsChips {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsChips

// generated:begin settingsBrowseBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseBox is the dashed box of the card that opens Browse, its text and its button set-browse-card-gap apart at both ends of one
/// line, padded by set-browse-card-pad-y and set-browse-card-pad-x with the corner set-browse-card-r: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseBox {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseBox {
    /// new returns the dashed box of the card that opens Browse, its text and its button set-browse-card-gap apart at both ends of one line, padded by set-browse-card-pad-y and set-browse-card-pad-x with the corner set-browse-card-r.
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

impl ParentElement for SettingsBrowseBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(self.look.length("set-browse-card-gap"))
            .pt(self.look.length("set-browse-card-pad-y"))
            .pr(self.look.length("set-browse-card-pad-x"))
            .pb(self.look.length("set-browse-card-pad-y"))
            .pl(self.look.length("set-browse-card-pad-x"))
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .border_dashed()
            .rounded(self.look.length("set-browse-card-r"))
            .children(self.children)
    }
}

// generated:end settingsBrowseBox

// generated:begin settingsBrowseCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseCard is the card that opens Browse, set-browse-card-mt under what stands above it, holding its dashed box: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseCard {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseCard {
    /// new returns the card that opens Browse, set-browse-card-mt under what stands above it, holding its dashed box.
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

impl ParentElement for SettingsBrowseCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .pt(self.look.length("set-browse-card-mt"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsBrowseCard

// generated:begin settingsToolFill by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsToolFill is the free room of the toolbar of Installed, which moves the items after it to the end of the line.
#[derive(IntoElement)]
pub struct SettingsToolFill;

impl RenderOnce for SettingsToolFill {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}

// generated:end settingsToolFill

// generated:begin settingsToolSearch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsToolSearch is the place of the search in the toolbar of Installed, set-tool-search-w wide: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsToolSearch {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsToolSearch {
    /// new returns the place of the search in the toolbar of Installed, set-tool-search-w wide.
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

impl ParentElement for SettingsToolSearch {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsToolSearch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .w(self.look.length("set-tool-search-w"))
            .children(self.children)
    }
}

// generated:end settingsToolSearch

// generated:begin settingsPluginTool by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginTool is the toolbar of Installed, the search, the filter, the free room and Update all u-4 apart on one line that wraps,
/// with u-6 under it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginTool {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginTool {
    /// new returns the toolbar of Installed, the search, the filter, the free room and Update all u-4 apart on one line that wraps, with u-6 under it.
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

impl ParentElement for SettingsPluginTool {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginTool {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-4"))
            .pb(self.look.step("u-6"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsPluginTool

// generated:begin settingsPluginPage by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginPage is the column of the parts of a plugin page, the tool row, the card of the rows and the card of Browse, or the box
/// and its note, each of which keeps its own space: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginPage {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginPage {
    /// new returns the column of the parts of a plugin page, the tool row, the card of the rows and the card of Browse, or the box and its note, each of which keeps its own space.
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

impl ParentElement for SettingsPluginPage {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginPage {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().w_full().children(self.children)
    }
}

// generated:end settingsPluginPage

// generated:begin settingsFootSaved by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFootSaved is the text of the line of saving, at set-text-help in the muted color on one line, showing text in the color muted.
/// It is no element.
#[derive(IntoElement)]
pub struct SettingsFootSaved {
    text: SharedString,
    look: FrameLook,
}

impl SettingsFootSaved {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsFootSaved {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SettingsFootSaved {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsFootSaved

// generated:begin settingsFootOk by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFootOk is the ok mark of the line of saving, a declared icon set-menu-icon wide in the ok token, drawing the declared icon icon
/// in ok.
#[derive(IntoElement)]
pub struct SettingsFootOk {
    icon: SharedString,
    look: FrameLook,
}

impl SettingsFootOk {
    pub fn new(icon: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            icon: icon.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for SettingsFootOk {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.look.palette.ok;
        let size = declarations().length("set-menu-icon");
        let icon = crate::components::Icon::new(self.icon.clone(), size)
            .text_color(color)
            .drawn("design");
        div().flex_none().child(icon)
    }
}

// generated:end settingsFootOk

// generated:begin settingsFootLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFootLine is the line of saving in the foot, the ok mark and the text u-4 apart on one line: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsFootLine {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsFootLine {
    /// new returns the line of saving in the foot, the ok mark and the text u-4 apart on one line.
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

impl ParentElement for SettingsFootLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsFootLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end settingsFootLine

// generated:begin settingsFoot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFoot is the foot of the settings tab, set-foot-h high on bg1 under a rule line, padded by u-8 at each side, with the line of
/// saving at its start and the undo toast at its end: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsFoot {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsFoot {
    /// new returns the foot of the settings tab, set-foot-h high on bg1 under a rule line, padded by u-8 at each side, with the line of saving at its start and the undo toast at its end.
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

impl ParentElement for SettingsFoot {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsFoot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_none()
            .h(self.look.length("set-foot-h"))
            .px(self.look.step("u-8"))
            .gap(self.look.step("u-4"))
            .w_full()
            .bg(p.bg1)
            .border_t(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end settingsFoot

// generated:begin settingsThemeGrid by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsThemeGrid is the grid of the theme swatches, as many columns of at least theme-swatch-min-w as the pane holds, which share the
/// rest of its width, theme-grid-gap apart, with theme-grid-margin under it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsThemeGrid {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsThemeGrid {
    /// new returns the grid of the theme swatches, as many columns of at least theme-swatch-min-w as the pane holds, which share the rest of its width, theme-grid-gap apart, with theme-grid-margin under it.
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

impl ParentElement for SettingsThemeGrid {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsThemeGrid {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .pb(self.look.length("theme-grid-margin"))
            .w_full()
            .child(crate::components::AutoFillGrid::new(
                self.children,
                self.look.length("theme-swatch-min-w"),
                self.look.length("theme-grid-gap"),
            ))
    }
}

// generated:end settingsThemeGrid

// generated:begin settingsThemeSwatch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsThemeSwatch is one theme swatch, the radio of a theme: its preview over its name in the UI mono font at set-text-xs, fg2, and fg
/// at weight 600 with the rail edge on acc-soft while its theme is the chosen one, showing label in the color fg2, which the hover draws
/// the background in bg4. It is the element of its name with the role radio.
#[derive(IntoElement)]
pub struct SettingsThemeSwatch {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    checked: bool,
    disabled: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsThemeSwatch {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        checked: bool,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            checked,
            disabled,
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            children: Vec::new(),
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
        control.disabled =
            self.disabled || (self.press.is_none() && self.commands.press().is_none());
        vec![control]
    }

    /// children adds part as the next part of the children of the item, after its text.
    pub fn children(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }
}

impl SettingsThemeSwatch {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let hover_background = self.look.palette.bg4;
        let checked_hover_color = self.look.palette.fg;
        let checked_hover_background = self.look.palette.acc_soft;
        let checked_hover_border = self.look.palette.rail;
        let checked_over = self.checked;
        let button = crate::components::accessible(div().id(id), "radio", self.label.clone())
            .aria_toggled(crate::components::toggled(self.checked))
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .gap(self.look.length("theme-swatch-gap"))
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .text_color(self.look.palette.fg2)
            .pt(declarations().length("theme-swatch-pad"))
            .pr(declarations().length("theme-swatch-pad"))
            .pb(declarations().length("theme-swatch-pad"))
            .pl(declarations().length("theme-swatch-pad"))
            .w_full()
            .rounded(declarations().length("theme-swatch-r"))
            .border(self.look.palette.bw)
            .border_color(crate::components::transparent())
            .when(!self.disabled, |button| {
                button.hover(move |mut style| {
                    style = style.bg(hover_background);
                    if checked_over {
                        style = style
                            .text_color(checked_hover_color)
                            .bg(checked_hover_background)
                            .border_color(checked_hover_border);
                    }
                    style
                })
            })
            .when(self.checked, |button| {
                button
                    .text_color(self.look.palette.fg)
                    .bg(self.look.palette.acc_soft)
                    .border_color(self.look.palette.rail)
                    .font_weight(self.look.weight("weight-strong"))
            })
            .when(self.disabled, |button| {
                button
                    .opacity(self.look.opacity("alpha-4"))
                    .cursor_not_allowed()
            })
            .focus_visible(move |style| style.shadow(ring))
            .when_some(
                self.press.clone().filter(|_| !self.disabled),
                |button, press| {
                    button.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        press(window, cx)
                    })
                },
            )
            .child(div().w_full().flex().flex_col().children(self.children))
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
                    .text_size(declarations().length("set-text-xs"))
                    .letter_spacing(
                        declarations().length("set-text-xs")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text-xs")))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("radio")
            .checked(self.checked)
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

impl RenderOnce for SettingsThemeSwatch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end settingsThemeSwatch

// generated:begin settingsThemePreview by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsThemePreview is the preview box of a theme swatch in the bg1 of its theme with its line edge, which holds the rail bar and the
/// two cards: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsThemePreview {
    fill: Rgba,
    edge: Rgba,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsThemePreview {
    /// new returns the preview box of a theme swatch in the bg1 of its theme with its line edge, which holds the rail bar and the two cards.
    pub fn new(fill: Rgba, edge: Rgba, look: FrameLook) -> Self {
        Self {
            fill,
            edge,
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

impl ParentElement for SettingsThemePreview {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsThemePreview {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .relative()
            .overflow_hidden()
            .h(self.look.length("theme-box-h"))
            .gap(self.look.length("theme-pair-gap"))
            .pt(self.look.length("theme-pair-inset"))
            .pr(self.look.length("theme-pair-inset"))
            .pb(self.look.length("theme-pair-inset"))
            .pl(self.look.length("theme-pair-left"))
            .w_full()
            .bg(self.fill)
            .border_t(self.look.length("theme-box-border"))
            .border_r(self.look.length("theme-box-border"))
            .border_b(self.look.length("theme-box-border"))
            .border_l(self.look.length("theme-box-border"))
            .border_color(self.edge)
            .rounded(self.look.length("theme-box-r"))
            .children(self.children)
    }
}

// generated:end settingsThemePreview

// generated:begin settingsThemeRail by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsThemeRail is the rail bar of a theme preview over its start across its height, in the rail of the theme: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsThemeRail {
    fill: Rgba,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsThemeRail {
    /// new returns the rail bar of a theme preview over its start across its height, in the rail of the theme.
    pub fn new(fill: Rgba, look: FrameLook) -> Self {
        Self {
            fill,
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

impl ParentElement for SettingsThemeRail {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsThemeRail {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let placed = div()
            .flex()
            .h_full()
            .w(self.look.length("theme-rail-w"))
            .bg(self.fill)
            .children(self.children);
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_start()
            .items_center()
            .child(placed)
    }
}

// generated:end settingsThemeRail

// generated:begin settingsThemeCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsThemeCard is a card of a theme preview in the bg2 of its theme with its line2 edge, which holds the dot of the first card: a row
/// of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsThemeCard {
    fill: Rgba,
    edge: Rgba,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsThemeCard {
    /// new returns a card of a theme preview in the bg2 of its theme with its line2 edge, which holds the dot of the first card.
    pub fn new(fill: Rgba, edge: Rgba, look: FrameLook) -> Self {
        Self {
            fill,
            edge,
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

impl ParentElement for SettingsThemeCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsThemeCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .h_full()
            .bg(self.fill)
            .border_t(self.look.length("theme-box-border"))
            .border_r(self.look.length("theme-box-border"))
            .border_b(self.look.length("theme-box-border"))
            .border_l(self.look.length("theme-box-border"))
            .border_color(self.edge)
            .rounded(self.look.length("theme-card-r"))
            .children(self.children)
    }
}

// generated:end settingsThemeCard

// generated:begin settingsThemeDot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsThemeDot is the dot of the first card of a theme preview at its bottom end corner, in the rail of the theme: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsThemeDot {
    fill: Rgba,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsThemeDot {
    /// new returns the dot of the first card of a theme preview at its bottom end corner, in the rail of the theme.
    pub fn new(fill: Rgba, look: FrameLook) -> Self {
        Self {
            fill,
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

impl ParentElement for SettingsThemeDot {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsThemeDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .h(self.look.length("theme-dot"))
            .w(self.look.length("theme-dot"))
            .bg(self.fill)
            .rounded(self.look.length("theme-dot") * 0.5)
            .absolute()
            .bottom(self.look.length("theme-dot-inset"))
            .right(self.look.length("theme-dot-inset"))
            .children(self.children)
    }
}

// generated:end settingsThemeDot

// generated:begin settingsPluginRemoval by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginRemoval is the removal control of an installed plugin page, the button Remove… or, while the removal is asked, the buttons
/// Cancel and Remove, u-4 apart on one line: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginRemoval {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginRemoval {
    /// new returns the removal control of an installed plugin page, the button Remove… or, while the removal is asked, the buttons Cancel and Remove, u-4 apart on one line.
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

impl ParentElement for SettingsPluginRemoval {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginRemoval {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end settingsPluginRemoval

// generated:begin settingsPluginNeedName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginNeedName is the name of a required plugin in the row Requires, or the text None, at set-text-sm, showing text in the color
/// fg2. It is no element.
#[derive(IntoElement)]
pub struct SettingsPluginNeedName {
    text: SharedString,
    look: FrameLook,
}

impl SettingsPluginNeedName {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsPluginNeedName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(declarations().length("set-text-sm"))
            .letter_spacing(
                declarations().length("set-text-sm") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-sm")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for SettingsPluginNeedName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPluginNeedName

// generated:begin settingsPluginNeed by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginNeed is one required plugin of the row Requires, its name and after it its badge u-2 apart on one line: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginNeed {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginNeed {
    /// new returns one required plugin of the row Requires, its name and after it its badge u-2 apart on one line.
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

impl ParentElement for SettingsPluginNeed {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginNeed {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsPluginNeed

// generated:begin settingsPluginNeeds by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginNeeds is the value of the row Requires of a plugin page before installation, each required plugin with its badge u-4 apart
/// on one line that wraps, or the name None of a plugin without dependencies: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginNeeds {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginNeeds {
    /// new returns the value of the row Requires of a plugin page before installation, each required plugin with its badge u-4 apart on one line that wraps, or the name None of a plugin without dependencies.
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

impl ParentElement for SettingsPluginNeeds {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginNeeds {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end settingsPluginNeeds

// generated:begin settingsSetNew by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetNew is the line of the button New set under the set cards, which keeps the button at its own width at the start of the line:
/// a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetNew {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetNew {
    /// new returns the line of the button New set under the set cards, which keeps the button at its own width at the start of the line.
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

impl ParentElement for SettingsSetNew {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetNew {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().items_center().children(self.children)
    }
}

// generated:end settingsSetNew

// generated:begin settingsSetList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetList is the list of the sidebar sets of a page, the set cards, the editor of the edited set and the line of the button New
/// set, u-4 apart in one column that fills the width of the page: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetList {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetList {
    /// new returns the list of the sidebar sets of a page, the set cards, the editor of the edited set and the line of the button New set, u-4 apart in one column that fills the width of the page.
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

impl ParentElement for SettingsSetList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsSetList

// generated:begin settingsSetRowsCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetRowsCard is a run of miscellaneous rows on the Sets page, clipped in the card color and rail border: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetRowsCard {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetRowsCard {
    /// new returns a run of miscellaneous rows on the Sets page, clipped in the card color and rail border.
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

impl ParentElement for SettingsSetRowsCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetRowsCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .w_full()
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rail)
            .rounded(self.look.length("r-sm-ratio"))
            .children(self.children.into_iter().enumerate().map(|(at, child)| {
                div()
                    .flex()
                    .flex_col()
                    .when(at > 0, |cell| cell.border_t(p.bw).border_color(p.rule))
                    .child(child)
            }))
    }
}

// generated:end settingsSetRowsCard
// generated:begin settingsSetCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetCard is the card of one sidebar set (.set-row): its body and its actions set-card-gap apart, padded by set-card-pad-y and
/// set-card-pad-x, in the rule edge of the set-card-r corner on the background color, the rail edge while the set is edited, a group named
/// by the set: a row in bg, recorded as the element of its name keyed by its item with the role group and the label label. Its children are
/// its items.
#[derive(IntoElement)]
pub struct SettingsSetCard {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    on: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetCard {
    /// new returns the card of one sidebar set (.set-row): its body and its actions set-card-gap apart, padded by set-card-pad-y and set-card-pad-x, in the rule edge of the set-card-r corner on the background color, the rail edge while the set is edited, a group named by the set of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
            on,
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

impl ParentElement for SettingsSetCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .gap(self.look.length("set-card-gap"))
            .pt(self.look.length("set-card-pad-y"))
            .pr(self.look.length("set-card-pad-x"))
            .pb(self.look.length("set-card-pad-y"))
            .pl(self.look.length("set-card-pad-x"))
            .w_full()
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rule)
            .rounded(self.look.length("set-card-r"))
            .when(self.on, |row| row.border_color(p.rail))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end settingsSetCard

// generated:begin settingsSetBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetBody is the body of a set card, its head over the line of its section chips, set-card-line-gap apart, which takes the rest of
/// the card: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetBody {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetBody {
    /// new returns the body of a set card, its head over the line of its section chips, set-card-line-gap apart, which takes the rest of the card.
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

impl ParentElement for SettingsSetBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .gap(self.look.length("set-card-line-gap"))
            .children(self.children)
    }
}

// generated:end settingsSetBody

// generated:begin settingsSetHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetHead is the head of a set card, its name, its layout badge and its usage line set-card-name-gap apart on a line that wraps: a
/// row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetHead {
    /// new returns the head of a set card, its name, its layout badge and its usage line set-card-name-gap apart on a line that wraps.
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

impl ParentElement for SettingsSetHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.length("set-card-name-gap"))
            .children(self.children)
    }
}

// generated:end settingsSetHead

// generated:begin settingsSetTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetTitle is the name of a set on its card in fg at weight 600, broken anywhere, showing text in the color fg. It is no element.
#[derive(IntoElement)]
pub struct SettingsSetTitle {
    text: SharedString,
    look: FrameLook,
}

impl SettingsSetTitle {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsSetTitle {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-strong"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for SettingsSetTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsSetTitle

// generated:begin settingsSetActions by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetActions is the actions of a set card, its buttons or the confirmation of its removal, u-2 apart at its end: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetActions {
    /// new returns the actions of a set card, its buttons or the confirmation of its removal, u-2 apart at its end.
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

impl ParentElement for SettingsSetActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsSetActions

// generated:begin settingsSetConfirm by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetConfirm is the confirmation of the removal of a set, its line and the buttons Cancel and Delete u-4 apart: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetConfirm {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetConfirm {
    /// new returns the confirmation of the removal of a set, its line and the buttons Cancel and Delete u-4 apart.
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

impl ParentElement for SettingsSetConfirm {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetConfirm {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .children(self.children)
    }
}

// generated:end settingsSetConfirm

// generated:begin settingsSetEditor by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetEditor is the editor of the edited set (.set-edit): its lines u-4 apart in a box padded by u-6 in the rail edge of the small
/// corner of the theme on the card color: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetEditor {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetEditor {
    /// new returns the editor of the edited set (.set-edit): its lines u-4 apart in a box padded by u-6 in the rail edge of the small corner of the theme on the card color.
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

impl ParentElement for SettingsSetEditor {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetEditor {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-4"))
            .pt(self.look.step("u-6"))
            .pr(self.look.step("u-6"))
            .pb(self.look.step("u-6"))
            .pl(self.look.step("u-6"))
            .w_full()
            .bg(p.card)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rail)
            .rounded(self.look.radius_ratio("r-sm-ratio"))
            .children(self.children)
    }
}

// generated:end settingsSetEditor

// generated:begin settingsSetEditorLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetEditorLine is one line of the set editor, its label column and its value column u-6 apart: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsSetEditorLine {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetEditorLine {
    /// new returns one line of the set editor, its label column and its value column u-6 apart.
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

impl ParentElement for SettingsSetEditorLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetEditorLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-6"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsSetEditorLine

// generated:begin settingsSetEditorLabel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetEditorLabel is the label column of a line of the set editor, set-label-w wide: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct SettingsSetEditorLabel {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetEditorLabel {
    /// new returns the label column of a line of the set editor, set-label-w wide.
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

impl ParentElement for SettingsSetEditorLabel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetEditorLabel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .w(self.look.length("set-label-w"))
            .children(self.children)
    }
}

// generated:end settingsSetEditorLabel

// generated:begin settingsSetEditorValue by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetEditorValue is the value column of a line of the set editor, which takes the rest of the line: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsSetEditorValue {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetEditorValue {
    /// new returns the value column of a line of the set editor, which takes the rest of the line.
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

impl ParentElement for SettingsSetEditorValue {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetEditorValue {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end settingsSetEditorValue

// generated:begin settingsSetEditorSections by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetEditorSections is the sections of the set editor, its chips or the line No sections yet over the select Add section…, u-2
/// apart: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSetEditorSections {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSetEditorSections {
    /// new returns the sections of the set editor, its chips or the line No sections yet over the select Add section…, u-2 apart.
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

impl ParentElement for SettingsSetEditorSections {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSetEditorSections {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsSetEditorSections

// generated:begin settingsSetEditorName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSetEditorName is the name of a line of the set editor (.lab) in fg at the caption size and the row name weight, showing text in
/// the color fg. It is no element.
#[derive(IntoElement)]
pub struct SettingsSetEditorName {
    text: SharedString,
    look: FrameLook,
}

impl SettingsSetEditorName {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsSetEditorName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(FontWeight(declarations().number("set-row-name-weight")))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for SettingsSetEditorName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsSetEditorName

// generated:begin settingsAccount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccount is one account of a plugin (.set-account), a group of its lines u-4 apart: its head, its captions, its error, its usage
/// and its buttons: a row, recorded as the element of its name keyed by its item with the role group and the label label. Its children are
/// its items.
#[derive(IntoElement)]
pub struct SettingsAccount {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccount {
    /// new returns one account of a plugin (.set-account), a group of its lines u-4 apart: its head, its captions, its error, its usage and its buttons of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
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

impl ParentElement for SettingsAccount {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccount {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end settingsAccount

// generated:begin settingsAccountHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountHead is the head of an account, its identifier, its kind value and its login badge u-2 apart on a line that wraps: a row
/// of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsAccountHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountHead {
    /// new returns the head of an account, its identifier, its kind value and its login badge u-2 apart on a line that wraps.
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

impl ParentElement for SettingsAccountHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsAccountHead

// generated:begin settingsAccountName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountName is the identifier of an account in the UI mono font at set-text in fg, showing text in the color fg. It is no
/// element.
#[derive(IntoElement)]
pub struct SettingsAccountName {
    text: SharedString,
    look: FrameLook,
}

impl SettingsAccountName {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsAccountName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .text_size(declarations().length("set-text"))
            .letter_spacing(
                declarations().length("set-text") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .child(self.text)
    }
}

impl RenderOnce for SettingsAccountName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsAccountName

// generated:begin settingsAccountKind by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountKind is the kind value of an account in the UI mono font at set-text-help in fg3, set-account-kind-w wide, with the label
/// of the kind as its tooltip, showing text in the color muted. It is the element of its name.
#[derive(IntoElement)]
pub struct SettingsAccountKind {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    text: SharedString,
    tip: SharedString,
    look: FrameLook,
}

impl SettingsAccountKind {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        text: impl Into<SharedString>,
        tip: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            text: text.into(),
            tip: tip.into(),
            look: look.unframed(),
        }
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }
}

impl SettingsAccountKind {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .id(ElementId::Name(self.name.clone()))
            .tipped(self.tip.clone(), self.look.look())
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .w(declarations().length("set-account-kind-w"))
            .child(self.text.clone());
        Bound::new(self.binder, self.name, text)
            .item(self.item.clone())
            .text(self.text)
    }
}

impl RenderOnce for SettingsAccountKind {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsAccountKind

// generated:begin settingsAccountButtons by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountButtons is the buttons of an account u-2 apart on a line that wraps: a row of no element name. Its children are its
/// items.
#[derive(IntoElement)]
pub struct SettingsAccountButtons {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountButtons {
    /// new returns the buttons of an account u-2 apart on a line that wraps.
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

impl ParentElement for SettingsAccountButtons {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountButtons {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(self.look.step("u-2"))
            .children(self.children)
    }
}

// generated:end settingsAccountButtons

// generated:begin settingsAccountNew by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountNew is the form of a new account (.acct-add): the identifier field, the kind select and the button Add u-4 apart, at the
/// start of the column: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsAccountNew {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountNew {
    /// new returns the form of a new account (.acct-add): the identifier field, the kind select and the button Add u-4 apart, at the start of the column.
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

impl ParentElement for SettingsAccountNew {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountNew {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsAccountNew

// generated:begin settingsAccountKindBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountKindBox is the box of the kind select of a new account, set-account-kind-w wide: a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct SettingsAccountKindBox {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountKindBox {
    /// new returns the box of the kind select of a new account, set-account-kind-w wide.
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

impl ParentElement for SettingsAccountKindBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountKindBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(self.look.length("set-account-kind-w"))
            .children(self.children)
    }
}

// generated:end settingsAccountKindBox

// generated:begin settingsAccountKey by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountKey is the key of an account of a custom provider: its masked field, which fills the line, and its buttons Set and Clear
/// u-4 apart, centred on one line: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsAccountKey {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountKey {
    /// new returns the key of an account of a custom provider: its masked field, which fills the line, and its buttons Set and Clear u-4 apart, centred on one line.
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

impl ParentElement for SettingsAccountKey {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountKey {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsAccountKey

// generated:begin settingsAccountModels by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountModels is the model mapping of an account of a custom provider, one column of its rows and the add model button u-2
/// apart, at the start of the column: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsAccountModels {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountModels {
    /// new returns the model mapping of an account of a custom provider, one column of its rows and the add model button u-2 apart, at the start of the column.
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

impl ParentElement for SettingsAccountModels {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountModels {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(self.look.step("u-2"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsAccountModels

// generated:begin settingsAccountModel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountModel is one row of the model mapping of an account (.set-account-model): its alias select or field in
/// settingsAccountKindBox, its model field, which fills the line, and its remove button u-2 apart, centred on one line, named by its
/// element and its row number: a row, recorded as the element of its name keyed by its item with the role group and the label label. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsAccountModel {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountModel {
    /// new returns one row of the model mapping of an account (.set-account-model): its alias select or field in settingsAccountKindBox, its model field, which fills the line, and its remove button u-2 apart, centred on one line, named by its element and its row number of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            label: label.into(),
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

impl ParentElement for SettingsAccountModel {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountModel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .gap(self.look.step("u-2"))
            .w_full()
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
            .text(self.label)
    }
}

// generated:end settingsAccountModel

// generated:begin settingsPluginActions by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginActions is the actions of a plugin row, its buttons and its switch in one line at the start of the action column of the
/// row, set-control-w wide: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginActions {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginActions {
    /// new returns the actions of a plugin row, its buttons and its switch in one line at the start of the action column of the row, set-control-w wide.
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

impl ParentElement for SettingsPluginActions {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginActions {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-4"))
            .w(self.look.length("set-control-w"))
            .children(self.children)
    }
}

// generated:end settingsPluginActions

// generated:begin settingsAccountList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsAccountList is the list of the account rows of a plugin, or of one row for each plugin of the agent page, one column that fills
/// the width of its section: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsAccountList {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsAccountList {
    /// new returns the list of the account rows of a plugin, or of one row for each plugin of the agent page, one column that fills the width of its section.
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

impl ParentElement for SettingsAccountList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsAccountList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().flex_col().w_full().children(self.children)
    }
}

// generated:end settingsAccountList

// generated:begin settingsPluginList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginList is the list of the plugin rows of Installed and of a search result, one column of rows that fills the width of its
/// box: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginList {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginList {
    /// new returns the list of the plugin rows of Installed and of a search result, one column of rows that fills the width of its box.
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

impl ParentElement for SettingsPluginList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(self.children.into_iter().enumerate().map(|(at, child)| {
                div()
                    .flex()
                    .flex_col()
                    .when(at > 0, |cell| cell.border_t(p.bw).border_color(p.rule))
                    .child(child)
            }))
    }
}

// generated:end settingsPluginList
// generated:begin settingsPluginRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginRow is one row of the plugin pages (.c-row of a plugin): a plugin row of Installed, the core update row, the row of an
/// outdated sidecar, a row of Browse or the first row of a plugin page before install, a group named label of its lead and its actions,
/// set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x; the caller gives it its element name: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginRow {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    lead: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
    place: SharedString,
}

impl SettingsPluginRow {
    /// new returns one row of the plugin pages (.c-row of a plugin): a plugin row of Installed, the core update row, the row of an outdated sidecar, a row of Browse or the first row of a plugin page before install, a group named label of its lead and its actions, set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x; the caller gives it its element name.
    pub fn new(
        place: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            lead: Vec::new(),
            key: None,
            place: place.into(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// lead adds part as the next part of the lead of the row.
    pub fn lead(mut self, part: impl IntoElement) -> Self {
        self.lead.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsPluginRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [self.look.step("bp-row-narrow")];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("settingsPluginRow.below.{}", self.place).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .gap(self.look.length("set-plugin-row-gap"))
            .pt(self.look.length("set-plugin-row-pad-y"))
            .pr(self.look.length("set-plugin-row-pad-x"))
            .pb(self.look.length("set-plugin-row-pad-y"))
            .pl(self.look.length("set-plugin-row-pad-x"))
            .w_full()
            .when(below == 1, |row| row.flex_col())
            .when(below == 1, |row| row.items_stretch())
            .when(below == 1, |row| row.gap(self.look.step("u-2")))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .items_center()
                    .gap(self.look.length("set-plugin-lead-gap"))
                    .children(self.lead),
            )
            .children(self.children)
    }
}

// generated:end settingsPluginRow
// generated:begin settingsPluginName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginName is the name of a catalog plugin in its row of Browse (.bl-n), a button of no frame at set-text in weight-strong in fg
/// that opens the page of the plugin, showing label in the color fg. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct SettingsPluginName {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl SettingsPluginName {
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

impl SettingsPluginName {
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
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("set-text"))
                    .letter_spacing(
                        declarations().length("set-text")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text")))
                    .font_weight(self.look.weight("weight-strong"))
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

impl RenderOnce for SettingsPluginName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end settingsPluginName
// generated:begin settingsPluginPreviewRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginPreviewRow is the first row of a plugin page before install (.c-row of pluginPreviewC): a group named label of its lead,
/// the Mark and the head set-lead-gap apart, and its install button, set-plugin-row-gap apart, padded by set-plugin-row-pad-y and
/// set-plugin-row-pad-x: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginPreviewRow {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    lead: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
    place: SharedString,
}

impl SettingsPluginPreviewRow {
    /// new returns the first row of a plugin page before install (.c-row of pluginPreviewC): a group named label of its lead, the Mark and the head set-lead-gap apart, and its install button, set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x.
    pub fn new(
        place: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            lead: Vec::new(),
            key: None,
            place: place.into(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// lead adds part as the next part of the lead of the row.
    pub fn lead(mut self, part: impl IntoElement) -> Self {
        self.lead.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsPluginPreviewRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginPreviewRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [self.look.step("bp-row-narrow")];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("settingsPluginPreviewRow.below.{}", self.place).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .gap(self.look.length("set-plugin-row-gap"))
            .pt(self.look.length("set-plugin-row-pad-y"))
            .pr(self.look.length("set-plugin-row-pad-x"))
            .pb(self.look.length("set-plugin-row-pad-y"))
            .pl(self.look.length("set-plugin-row-pad-x"))
            .w_full()
            .when(below == 1, |row| row.flex_col())
            .when(below == 1, |row| row.items_stretch())
            .when(below == 1, |row| row.gap(self.look.step("u-2")))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .items_center()
                    .gap(self.look.length("set-lead-gap"))
                    .children(self.lead),
            )
            .children(self.children)
    }
}

// generated:end settingsPluginPreviewRow

// generated:begin settingsPluginOperation by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginOperation is the wrapped operation caption of a plugin row in muted help size, showing text in the color muted. It is no
/// element.
#[derive(IntoElement)]
pub struct SettingsPluginOperation {
    text: SharedString,
    look: FrameLook,
}

impl SettingsPluginOperation {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsPluginOperation {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SettingsPluginOperation {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPluginOperation
// generated:begin settingsPluginMeta by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginMeta is the meta line of a plugin row, its category, its package or key and its version in the mono font on one line that
/// the row cuts with an ellipsis, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsPluginMeta {
    text: SharedString,
    look: FrameLook,
}

impl SettingsPluginMeta {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsPluginMeta {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text-xs"))
            .letter_spacing(
                declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-xs")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .pt(declarations().length("set-plugin-meta-gap"))
            .child(self.text)
    }
}

impl RenderOnce for SettingsPluginMeta {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPluginMeta

// generated:begin settingsPluginAbout by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginAbout is the description of a plugin in a row of Browse, one line at set-text-help in the muted color, which ends with an
/// ellipsis, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsPluginAbout {
    text: SharedString,
    look: FrameLook,
}

impl SettingsPluginAbout {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsPluginAbout {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(declarations().length("set-text-help"))
            .letter_spacing(
                declarations().length("set-text-help")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(declarations().length("set-text-help")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SettingsPluginAbout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPluginAbout

// generated:begin settingsMenuLabel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsMenuLabel is the label of a group of the settings menu (the settings, plugins, and plugins-with-settings group names), showing
/// text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsMenuLabel {
    text: SharedString,
    look: FrameLook,
}

impl SettingsMenuLabel {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsMenuLabel {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(self.look.text("text-small-at-base"))
            .letter_spacing(
                self.look.text("text-small-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-small-at-base")))
            .font_weight(self.look.weight("weight-strong"))
            .text_color(self.look.palette.muted)
            .pt(self.look.step("u-6"))
            .pr(declarations().length("set-menu-item-pad-start"))
            .pb(self.look.step("u-2"))
            .pl(declarations().length("set-menu-item-pad-start"))
            .child(self.text)
    }
}

impl RenderOnce for SettingsMenuLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsMenuLabel

/// page_head draws the head of a page, the .set-head of the design: the title block and the side, set-head-side-gap apart, the side
/// beside the title with its top at the top of the title and below it when the width is short; the head is padded by u-8 above,
/// set-pad-x at each side and set-head-pad-b below, and ends with the rule line. The title is set-head-title at weight 650 in the text
/// color and the description one paragraph at set-text-sm in fg2, set-head-desc-gap under the title. The side stacks the badge, the
/// scope control and the folder caption, the element core.settings-tab.folder in the UI mono font at set-text-xs in the muted color
/// ([page head](../../../docs/spec/settings.md#page-head)).
pub fn page_head(binder: &Rc<Binder>, pane: &SettingsPane, head: PageHead) -> impl IntoElement {
    let plugin = head.back.is_some();
    // The description is one paragraph, settingsPageDescription of the spec; on a plugin page it is core.settings-tab.plugins.about.
    let description = head.description.map(|description| {
        let text = SettingsPageDescription::new(description, pane.parts);
        if plugin {
            text.named(binder, "core.settings-tab.plugins.about")
        } else {
            text
        }
    });
    let title = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .when_some(head.back, |column, back| {
            column.child(back_link(binder, pane, back))
        })
        .child(SettingsPageTitle::new(
            binder,
            "core.settings-tab.title",
            head.title,
            pane.parts,
        ))
        .children(description);
    let side = SettingsHeadScope::new(pane.parts)
        .children(
            head.badge
                .map(|badge| div().flex().flex_row().w_full().child(badge)),
        )
        .children(
            head.scope
                .map(|scope| div().flex().flex_row().w_full().child(scope)),
        )
        .children(head.folder.map(|folder| {
            SettingsHeadFolder::new(binder, "core.settings-tab.folder", folder, pane.parts)
        }));
    // The head is SettingsPageHead of the spec, as wide as the pane, in the line height of the pane.
    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .line_height(relative(pane.line_height))
        .child(SettingsPageHead::new(pane.parts).child(title).child(side))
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
/// scrolls the page or the search result inside the padding of u-8 above, set-pad-x at each side and set-pane-pad-b below, with the
/// scrollbar of gpui_base. It returns to its top when the scroll key of its page changes
/// ([frame components](../../../docs/spec/settings.md#frame-components)).
pub fn pane(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    scroll: &PaneScroll,
    key: impl Into<SharedString>,
    page: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    scroll.show(&key.into());
    // The pane is SettingsBody of the spec, which scrolls the page at the handle of the tab and draws the bar of gpui_base over it.
    // SettingsBody is not Styled, so the binder element is a div that takes the room of the pane and holds SettingsBody.
    Bound::new(
        binder.clone(),
        "core.settings-tab.pane",
        div()
            .relative()
            .flex_grow(1.)
            .flex_basis(px(0.))
            .min_w_0()
            .min_h_0()
            .child(SettingsBody::new(&scroll.handle, pane.parts).children(page)),
    )
    // The status core.settings-tab reports the scroll position of the shown content in points from the top, negative while the
    // content is pulled past its start ([status](../../../docs/spec/settings.md#status)).
    .report(
        "scroll",
        serde_json::json!(0. - f32::from(scroll.handle.offset().y)),
    )
}

/// toast draws the undo toast of the last change, the element core.settings-tab.toast with the role status: ToastUndo of the spec, one
/// box of set-toast-h on the bg4 color with the edge line and the set-r corner, with ToastUndoText, its text on one line at
/// set-text-help in the text color, and the undo button (F1987-9.22). Its place in the foot shrinks to the room that the line of saving
/// leaves, as a flex item of the page does ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
pub fn toast(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    text: impl Into<SharedString>,
    undo: impl IntoElement,
) -> impl IntoElement {
    let text: SharedString = text.into();
    div().flex().flex_shrink(1.).min_w(px(0.)).child(
        crate::components_controls::ToastUndo::new(
            binder,
            "core.settings-tab.toast",
            text.clone(),
            pane.parts,
        )
        .part(crate::components_controls::ToastUndoText::new(
            text, pane.parts,
        ))
        .part(undo),
    )
}

/// foot draws the foot of the tab, the line of saving (.c-foot): set-foot-h high on bg1 under the rule line, padded by u-8 at each
/// side, with the ok
/// icon and the saving text at set-text-help in the muted color at its start and the undo toast at its end while the tab holds one
/// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
pub fn foot(
    pane: &SettingsPane,
    saving: impl Into<SharedString>,
    toast: Option<impl IntoElement>,
) -> impl IntoElement {
    let look = pane.parts;
    SettingsFoot::new(look)
        .part(
            SettingsFootLine::new(look)
                .part(SettingsFootOk::new("badge-ok", look))
                .part(SettingsFootSaved::new(saving, look)),
        )
        .children(toast)
}

/// main_column draws the column beside the menu: the page head, which takes the height of its content, the pane, which takes the room
/// between the head and the foot, and the foot ([frame components](../../../docs/spec/settings.md#frame-components)), at the look of
/// the parts of look.
pub fn main_column(
    look: &SettingsPane,
    head: impl IntoElement,
    pane: impl IntoElement,
    foot: impl IntoElement,
) -> impl IntoElement {
    // The column is SettingsMain of the spec.
    SettingsMain::new(look.parts)
        .child(head)
        .child(pane)
        .child(foot)
}

/// settings_tab draws the settings tab, SettingsTab of the spec: the menu and the main column in a row on bg1, the surface of the window
/// of the design (.win), at set-text and the line height of the chrome ([pages](../../../docs/spec/settings.md#pages)).
pub fn settings_tab(
    pane: &SettingsPane,
    menu: impl IntoElement,
    column: impl IntoElement,
) -> impl IntoElement {
    SettingsTab::new(pane.parts).child(menu).child(column)
}

/// KeyPair is a key of the key line and its label.
pub struct KeyPair {
    pub key: SharedString,
    pub label: SharedString,
}

/// key_line draws the key line of the spec (controlsKeyLine) of its keys: each key is an item of its key box and its label, and the parts
/// of after, such as the project badge and the reset button of a list, follow the keys in the same line. It is the shortcut line of the
/// workspace sidebar group ([order rows](../../../docs/spec/settings.md#order-rows)).
pub fn key_line(
    pane: &SettingsPane,
    keys: Vec<KeyPair>,
    after: Vec<AnyElement>,
) -> impl IntoElement {
    controls::ControlsKeyLine::new(pane.parts)
        .children(keys.into_iter().map(|pair| {
            controls::ControlsKeyItem::new(pane.parts)
                .part(controls::ControlsKeyBox::new(pair.key, pane.parts))
                .part(controls::ControlsKeyText::new(
                    format!(" {}", pair.label),
                    pane.parts,
                ))
        }))
        .children(after)
}

/// PreviewTone is the look of a span of a sample line of the look preview: the body text, the bold text in the text color, or the
/// text in the rail accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewTone {
    Plain,
    Bold,
    Accent,
}

// generated:begin settingsPreview by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreview is the box of the look preview, set-preview-height high on bg0 in the rule line at the set-preview-radius corner, which
/// lays its two sample cards side by side the gutter apart and inside its edge, so at the gap 0 the cards share one line; a group named by
/// its label, which no text shows: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPreview {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl SettingsPreview {
    /// new returns the box of the look preview, set-preview-height high on bg0 in the rule line at the set-preview-radius corner, which lays its two sample cards side by side the gutter apart and inside its edge, so at the gap 0 the cards share one line; a group named by its label, which no text shows.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsPreview {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPreview {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .h(self.look.length("set-preview-height"))
            .gap(self.look.palette.gutter())
            .pt(self.look.palette.gutter())
            .pr(self.look.palette.gutter())
            .pb(self.look.palette.gutter())
            .pl(self.look.palette.gutter())
            .bg(p.bg0)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rule)
            .rounded(self.look.length("set-preview-radius"))
            .children(self.children)
    }
}

// generated:end settingsPreview

// generated:begin settingsPreviewCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreviewCard is one sample card of the look preview, which takes an equal share of the width of the box: a column on bg1 in the
/// edge line at the radius of a card, square at the seam, clipped to it, that holds the head and the body; at the seam it stands one line
/// back over the card before it, so the two share one line: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPreviewCard {
    seam: bool,
    aftersettingspreviewcardinrootseamline: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPreviewCard {
    /// new returns one sample card of the look preview, which takes an equal share of the width of the box: a column on bg1 in the edge line at the radius of a card, square at the seam, clipped to it, that holds the head and the body; at the seam it stands one line back over the card before it, so the two share one line.
    pub fn new(seam: bool, aftersettingspreviewcardinrootseamline: bool, look: FrameLook) -> Self {
        Self {
            seam,
            aftersettingspreviewcardinrootseamline,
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

impl ParentElement for SettingsPreviewCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPreviewCard {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .bg(p.bg1)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(if self.seam { px(0.) } else { p.r })
            .when(self.aftersettingspreviewcardinrootseamline, |row| {
                row.ml(self.look.palette.bw_back())
            })
            .children(self.children)
    }
}

// generated:end settingsPreviewCard

// generated:begin settingsPreviewHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreviewHead is the head of a sample card of the look preview, the metrics of a card head: head-h high, padded by card-head-pad
/// at each side, with the dot of a card head and the name card-head-gap apart, which its caller gives, over its rule line, in the mono font
/// of the font setting at card-tab-at-base in fg2: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPreviewHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPreviewHead {
    /// new returns the head of a sample card of the look preview, the metrics of a card head: head-h high, padded by card-head-pad at each side, with the dot of a card head and the name card-head-gap apart, which its caller gives, over its rule line, in the mono font of the font setting at card-tab-at-base in fg2.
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

impl ParentElement for SettingsPreviewHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPreviewHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .h(self.look.length("head-h"))
            .px(self.look.length("card-head-pad"))
            .gap(self.look.length("card-head-gap"))
            .border_b(p.bw)
            .border_color(p.rule)
            .stack_font(&self.look.palette.font_token("set-preview-font"))
            .text_size(self.look.text("card-tab-at-base"))
            .text_color(p.fg2)
            .children(self.children)
    }
}

// generated:end settingsPreviewHead

// generated:begin settingsPreviewBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreviewBody is the body of a sample card of the look preview: its sample lines, which keep their line breaks and break no line,
/// clipped by the card, padded by set-preview-pad-y and u-6, in the font of the font setting at the size setting with the line
/// set-preview-line-height in fg2: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPreviewBody {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPreviewBody {
    /// new returns the body of a sample card of the look preview: its sample lines, which keep their line breaks and break no line, clipped by the card, padded by set-preview-pad-y and u-6, in the font of the font setting at the size setting with the line set-preview-line-height in fg2.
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

impl ParentElement for SettingsPreviewBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPreviewBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .pt(self.look.length("set-preview-pad-y"))
            .pr(self.look.step("u-6"))
            .pb(self.look.length("set-preview-pad-y"))
            .pl(self.look.step("u-6"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_size(px(self.look.size))
            .line_height(gpui_kit::relative(
                declarations().number("set-preview-line-height"),
            ))
            .text_color(p.fg2)
            .children(self.children)
    }
}

// generated:end settingsPreviewBody

// generated:begin settingsPreviewName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreviewName is the name in the head of a sample card of the look preview, on one line in the mono font of the font setting at
/// card-tab-at-base in fg2, showing text in the color fg2. It is no element.
#[derive(IntoElement)]
pub struct SettingsPreviewName {
    text: SharedString,
    look: FrameLook,
}

impl SettingsPreviewName {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsPreviewName {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.text("card-tab-at-base"))
            .letter_spacing(
                self.look.text("card-tab-at-base") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("card-tab-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("set-preview-font"))
            .text_color(self.look.palette.fg2)
            .child(self.text)
    }
}

impl RenderOnce for SettingsPreviewName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPreviewName

// generated:begin settingsPreviewLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreviewLine is one sample line of the look preview, its spans next to each other with no space between them: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPreviewLine {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPreviewLine {
    /// new returns one sample line of the look preview, its spans next to each other with no space between them.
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

impl ParentElement for SettingsPreviewLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPreviewLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().children(self.children)
    }
}

// generated:end settingsPreviewLine

// generated:begin settingsPreviewSpan by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPreviewSpan is one span of a sample line of the look preview by its tone: plain in fg2, the color of its body, bold in fg at
/// weight-strong, and accent in rail, showing text in the color fg2. It is no element.
#[derive(IntoElement)]
pub struct SettingsPreviewSpan {
    text: SharedString,
    tone: SharedString,
    look: FrameLook,
}

impl SettingsPreviewSpan {
    pub fn new(
        text: impl Into<SharedString>,
        tone: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            text: text.into(),
            tone: crate::components::choice_or(
                "settingsPreviewSpan",
                "tone",
                tone.into(),
                "plain",
                &["plain", "bold", "accent"],
            ),
            look: look.unframed(),
        }
    }
}

impl SettingsPreviewSpan {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(
                self.look
                    .line_of(px(self.look.size), "set-preview-line-height"),
            )
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg2)
            .when(&*self.tone == "bold", |text| {
                text.text_color(self.look.palette.fg)
                    .font_weight(self.look.weight("weight-strong"))
            })
            .when(&*self.tone == "accent", |text| {
                text.text_color(self.look.palette.rail)
            })
            .child(self.text)
    }
}

impl RenderOnce for SettingsPreviewSpan {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsPreviewSpan

/// PreviewCard is a sample card of the look preview: the name of its head and its lines, each a list of spans with their tones.
pub struct PreviewCard {
    pub name: SharedString,
    pub lines: Vec<Vec<(SharedString, PreviewTone)>>,
}

/// PreviewLook is the look of the look preview: the frame look of the applied theme in its mode with the applied radius, gap and font
/// on its palette and the applied size, at the frame factor 1, which the parts of the preview read
/// ([look](../../../docs/spec/settings.md#look), F1987-61.06).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewLook {
    pub look: FrameLook,
}

impl PreviewLook {
    /// declared reads the look of the preview for the applied theme in the color scheme mode, at the applied radius, gap, font and size
    /// settings. A token that the declaration does not hold fails with its name.
    pub fn declared(
        theme: &str,
        mode: &str,
        radius: f32,
        gap: f32,
        font: &str,
        size: f32,
    ) -> Result<Self, String> {
        let palette = Palette::declared(theme, mode)?;
        Ok(Self {
            look: FrameLook {
                palette: Palette {
                    r: px(radius),
                    gap: px(gap),
                    font: declarations().font_id(font)?,
                    ..palette
                },
                size,
                frame: 1.,
            },
        })
    }
}

/// preview_card draws a sample card of the look preview by the parts of the spec: settingsPreviewCard, which after the first card
/// stands one line over the card before it at the seam, its head settingsPreviewHead of the dot of a card head and its name, and its body
/// settingsPreviewBody of its lines, a row of settingsPreviewSpan of each span.
fn preview_card(look: FrameLook, card: PreviewCard, after: bool) -> impl IntoElement {
    let seam = look.palette.gap == Pixels::ZERO;
    let lines = card.lines.into_iter().map(move |spans| {
        div()
            .flex()
            .flex_row()
            .children(spans.into_iter().map(move |(text, tone)| {
                let tone = match tone {
                    PreviewTone::Plain => "plain",
                    PreviewTone::Bold => "bold",
                    PreviewTone::Accent => "accent",
                };
                SettingsPreviewSpan::new(text, tone, look)
            }))
    });
    SettingsPreviewCard::new(seam, after && seam, look)
        .child(
            SettingsPreviewHead::new(look)
                .child(CardHeadDot::new(look))
                .child(
                    div()
                        .whitespace_nowrap()
                        .child(card.name.clone())
                        .test_text(card.name),
                ),
        )
        .child(SettingsPreviewBody::new(look).children(lines))
}

/// look_preview draws the LookPreview of the page `look` by the parts of the spec: the box settingsPreview, a group whose accessible
/// name is label, the label of its section, which no text of the page shows, and its two sample cards side by side
/// ([look](../../../docs/spec/settings.md#look)).
pub fn look_preview(
    look: &PreviewLook,
    label: impl Into<SharedString>,
    cards: [PreviewCard; 2],
) -> impl IntoElement {
    let [first, second] = cards;
    SettingsPreview::new(label, look.look)
        .child(preview_card(look.look, first, false))
        .child(preview_card(look.look, second, true))
}

// The special components of the settings tab ([special components](../../../docs/spec/settings.md#special-components)) and the order
// rows ([order rows](../../../docs/spec/settings.md#order-rows)). Each draws its part from the values that the page gives and runs the
// handlers of its rows; it composes the controls of `components_controls`, takes its measures from the chrome tokens of
// `workbench.json` and its colors from the look, and records each named element through the binder element Bound.

use crate::{
    components::{FontStack, Icon, Look, StackFont, mono_font, transparent},
    components_controls::{self as controls, Choice},
    declarations::declarations as chrome,
};
use gpui_kit::{
    App, Axis, FocusHandle, KeyDownEvent, Window,
    base::{Radio, RadioGroup},
};

/// Change is the handler of a part that changes a value: it runs with the new value.
type Change<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// move_buttons draws the buttons ↑ and ↓ of a row of an Order, the small ghost icon buttons core.settings-tab.order with the icons
/// settings-up and settings-down, next to each other with no gap. A move without a handler is disabled: the first row cannot move up
/// and the last row cannot move down.
fn move_buttons(
    binder: &Rc<Binder>,
    look: &Look,
    key: &SharedString,
    label: &SharedString,
    up: Option<Press>,
    down: Option<Press>,
) -> impl IntoElement {
    let button = |direction: &str, icon: &'static str, title: &str, press: Option<Press>| {
        let button = controls::ControlsButton::new(
            binder,
            "core.settings-tab.order",
            format!("{label} {title}"),
            format!("{key}:{direction}"),
            "",
            Some(icon.into()),
            true,
            press.is_none(),
            false,
            "ghost",
            "sm",
            look.unframed(),
        );
        match press {
            Some(press) => button.on_press(press),
            None => button,
        }
    };
    div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .child(button("up", "settings-up", "위로", up))
        .child(button("down", "settings-down", "아래로", down))
}

/// OrderItem is one row of an Order or of a side list: its label, the note after it, the badges of its overrides, the controls of a
/// side list row and the handlers of its moves, absent at the bound that the row cannot pass or while the Order is disabled.
pub struct OrderItem {
    label: SharedString,
    item: Option<SharedString>,
    note: Option<SharedString>,
    marks: Vec<AnyElement>,
    select: Option<AnyElement>,
    controls: Vec<AnyElement>,
    up: Option<Press>,
    down: Option<Press>,
}

impl OrderItem {
    /// new returns the row of the label label with the handlers of its moves.
    pub fn new(label: impl Into<SharedString>, up: Option<Press>, down: Option<Press>) -> Self {
        Self {
            label: label.into(),
            item: None,
            note: None,
            marks: Vec::new(),
            select: None,
            controls: Vec::new(),
            up,
            down,
        }
    }

    /// item names the item of the row, such as its side, which keys a side list row <key>:<item> as the page keys it.
    pub fn item(mut self, item: impl Into<SharedString>) -> Self {
        self.item = Some(item.into());
        self
    }

    /// note shows the note text after the label, such as the note that a side shows only while its plugin has the focus.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// mark adds a badge of the row, such as the badge of a project override.
    pub fn mark(mut self, mark: impl IntoElement) -> Self {
        self.marks.push(mark.into_any_element());
        self
    }

    /// select puts the set select of a side list row in its column of set-order-select-w.
    pub fn select(mut self, select: impl IntoElement) -> Self {
        self.select = Some(select.into_any_element());
        self
    }

    /// control adds a further row control of a side list row, such as the switch of the side.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.controls.push(control.into_any_element());
        self
    }
}

/// order draws an Order without row controls, the design's .c-order: one box with the edge line2 and the set-r corner on the card
/// color, whose rows of set-order-row-h follow each other with no gap; the separator of each row after the first is the line width at
/// its top in the rule color, inside the height of the row. A row holds its number in set-order-n in the UI mono font at set-text-xs in
/// the muted color, its label that fills the row at set-text in the text color with its note and its badges, and its buttons ↑ and ↓,
/// u-4 apart, padded by set-order-pad-start and set-order-pad-end. key is the key of the Order, which the buttons of its rows carry
/// ([order rows](../../../docs/spec/settings.md#order-rows)).
pub fn order(
    binder: &Rc<Binder>,
    look: &Look,
    key: impl Into<SharedString>,
    rows: Vec<OrderItem>,
) -> impl IntoElement {
    let key: SharedString = key.into();
    let list_key = key.clone();
    // The box is settingsOrderList of the spec and each row settingsOrderRow (F1987-31.03).
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let key = SharedString::from(format!("{key}:{index}"));
            let mut line = SettingsOrderRow::new(
                binder,
                "core.settings-tab.order-row",
                key.clone(),
                SharedString::from((index + 1).to_string()),
                row.label.clone(),
                // The first row draws no rule line, as the page's :first-child does (F1987-63.01).
                if index == 0 { px(0.) } else { look.palette.bw },
                look.unframed(),
            );
            if let Some(note) = row.note {
                line = line.marks(controls::Caption::new(note, *look).help());
            }
            for mark in row.marks {
                line = line.marks(mark);
            }
            line.moves(move_buttons(
                binder, look, &key, &row.label, row.up, row.down,
            ))
        })
        .collect::<Vec<_>>();
    SettingsOrderList::new("순서", look.unframed())
        .keyed(list_key)
        .children(rows)
}

// generated:begin settingsSideList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSideList is the side list of a sidebar group, a list of its rows that stand directly in the card of the section with no border,
/// the rule line between two rows: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsSideList {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl SettingsSideList {
    /// new returns the side list of a sidebar group, a list of its rows that stand directly in the card of the section with no border, the rule line between two rows.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsSideList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSideList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "list", self.label.clone())
            .flex()
            .flex_col()
            .w_full()
            .children(self.children.into_iter().enumerate().map(|(at, child)| {
                div()
                    .flex()
                    .flex_col()
                    .when(at > 0, |cell| cell.border_t(p.bw).border_color(p.rule))
                    .child(child)
            }))
    }
}

// generated:end settingsSideList
// generated:begin settingsSideRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSideRow is one row of a side list (.sl-r): its number in set-side-n in the mono font, its side name in set-side-name-w at
/// weight-strong, its marks in the width that is left, its controls and then its children, the buttons up and down, u-4 apart, at least
/// set-side-row-min-h high: a row, recorded as the element of its name keyed by its item with the role listitem and the label label. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsSideRow {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    number: SharedString,
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    marks: Vec<gpui_kit::AnyElement>,
    controls: Vec<gpui_kit::AnyElement>,
}

impl SettingsSideRow {
    /// new returns one row of a side list (.sl-r): its number in set-side-n in the mono font, its side name in set-side-name-w at weight-strong, its marks in the width that is left, its controls and then its children, the buttons up and down, u-4 apart, at least set-side-row-min-h high of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        number: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            number: number.into(),
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            marks: Vec::new(),
            controls: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// marks adds part as the next part of the marks of the row.
    pub fn marks(mut self, part: impl IntoElement) -> Self {
        self.marks.push(part.into_any_element());
        self
    }

    /// controls adds part as the next part of the controls of the row.
    pub fn controls(mut self, part: impl IntoElement) -> Self {
        self.controls.push(part.into_any_element());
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

impl ParentElement for SettingsSideRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSideRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "listitem", self.label.clone())
            .flex()
            .items_center()
            .min_h(self.look.length("set-side-row-min-h"))
            .gap(self.look.step("u-4"))
            .pt(self.look.length("set-side-pad-y"))
            .pr(self.look.length("set-side-pad-end"))
            .pb(self.look.length("set-side-pad-y"))
            .pl(self.look.length("set-side-pad-start"))
            .w_full()
            .child(
                div()
                    .flex()
                    .w(self.look.length("set-side-n"))
                    .flex_none()
                    .child(
                        div()
                            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_size(declarations().length("set-text-xs"))
                            .letter_spacing(
                                declarations().length("set-text-xs")
                                    * declarations().unit("letter-spacing", "em"),
                            )
                            .line_height(self.look.line(declarations().length("set-text-xs")))
                            .font_weight(self.look.weight("weight-strong"))
                            .text_color(self.look.palette.muted)
                            .child(self.number.clone())
                            .test_text(self.number.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .w(self.look.length("set-side-name-w"))
                    .flex_none()
                    .child(
                        div()
                            .stack_font(&FontStack::declared(declarations().token("ui-font")))
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(declarations().length("set-text"))
                            .letter_spacing(
                                declarations().length("set-text")
                                    * declarations().unit("letter-spacing", "em"),
                            )
                            .line_height(self.look.line(declarations().length("set-text")))
                            .font_weight(self.look.weight("weight-strong"))
                            .text_color(self.look.palette.fg)
                            .child(self.label.clone())
                            .test_text(self.label.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .items_center()
                    .gap(self.look.step("u-4"))
                    .children(self.marks),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(self.look.step("u-4"))
                    .children(self.controls),
            )
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("listitem")
            .text(self.label)
    }
}

// generated:end settingsSideRow
// generated:begin settingsSideSelect by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSideSelect is the column of the set select of a side row, set-order-select-w wide: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct SettingsSideSelect {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSideSelect {
    /// new returns the column of the set select of a side row, set-order-select-w wide.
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

impl ParentElement for SettingsSideSelect {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSideSelect {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(self.look.length("set-order-select-w"))
            .children(self.children)
    }
}

// generated:end settingsSideSelect
// generated:begin settingsSideNote by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSideNote is the note of a side row, such as the note that a side shows only while its plugin has the focus, in the caption size
/// in muted, showing text in the color muted. It is no element.
#[derive(IntoElement)]
pub struct SettingsSideNote {
    text: SharedString,
    look: FrameLook,
}

impl SettingsSideNote {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SettingsSideNote {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(self.look.step("size-caption"))
            .letter_spacing(
                self.look.step("size-caption") * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.step("line-caption"))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SettingsSideNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end settingsSideNote
// generated:begin settingsSideMoves by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSideMoves is the buttons up and down of a side row, next to each other with no gap (.sl-mv): a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsSideMoves {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSideMoves {
    /// new returns the buttons up and down of a side row, next to each other with no gap (.sl-mv).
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

impl ParentElement for SettingsSideMoves {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSideMoves {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_none()
            .children(self.children)
    }
}

// generated:end settingsSideMoves
/// side_list draws an Order with row controls, the design's side list (.sl) of a sidebar group, as settingsSideList of the spec, which
/// draws the rule line between two rows. Each row is settingsSideRow, the element core.settings-tab.side-row keyed <key>:<index>: its
/// badges and its note (settingsSideNote) as its marks, the set select in settingsSideSelect and each further control as its controls,
/// and the buttons up and down in settingsSideMoves ([order rows](../../../docs/spec/settings.md#order-rows)).
pub fn side_list(
    binder: &Rc<Binder>,
    look: &Look,
    key: impl Into<SharedString>,
    label: impl Into<SharedString>,
    rows: Vec<OrderItem>,
) -> impl IntoElement {
    let order: SharedString = key.into();
    let rows = rows.into_iter().enumerate().map(|(index, row)| {
        let key = SharedString::from(format!("{order}:{index}"));
        let mut line = SettingsSideRow::new(
            binder,
            "core.settings-tab.side-row",
            // default: a row without its item is keyed by its index, as its buttons are.
            row.item
                .as_ref()
                .map_or_else(|| key.clone(), |item| format!("{order}:{item}").into()),
            SharedString::from((index + 1).to_string()),
            row.label.clone(),
            look.unframed(),
        );
        for mark in row.marks {
            line = line.marks(mark);
        }
        if let Some(note) = row.note {
            line = line.marks(SettingsSideNote::new(note, look.unframed()));
        }
        if let Some(select) = row.select {
            line = line.controls(SettingsSideSelect::new(look.unframed()).part(select));
        }
        for control in row.controls {
            line = line.controls(div().flex_shrink_0().child(control));
        }
        line.part(SettingsSideMoves::new(look.unframed()).part(move_buttons(
            binder, look, &key, &row.label, row.up, row.down,
        )))
    });
    SettingsSideList::new(label, look.unframed()).children(rows)
}

/// order_row draws an Order card as one row of a list of rows, such as a search result: the card and the line under its box, such as
/// the shortcut line, u-4 apart ([frame components](../../../docs/spec/settings.md#frame-components)).
pub fn order_row(
    look: &Look,
    card: impl IntoElement,
    after: Option<impl IntoElement>,
) -> impl IntoElement {
    // The block is settingsOrderBlock of the spec (F1987-31.03).
    SettingsOrderBlock::new(look.unframed())
        .child(card)
        .children(after)
}

/// StatusLine is one row of a Status: the label and the tone of its state badge, its label, its path, and its action, the label and
/// the handler of the button that fixes the part, absent while the state is ok.
pub struct StatusLine {
    pub state: SharedString,
    pub tone: controls::Tone,
    pub label: SharedString,
    pub path: SharedString,
    pub action: Option<(SharedString, Press)>,
}

/// status draws a Status, the design's .integ-list: settingsStatusList of the spec, a list named label with the rule edge and the
/// set-status-r corner whose rows stand on the background color with a rule line between two rows (F1987-8.83). A row is the element
/// core.settings-tab.status-row with the role listitem, padded
/// by set-status-pad-y above and below and set-input-pad at its sides, whose columns, set-slider-gap apart, are the state badge
/// core.settings-tab.badge in set-status-badge-w, the label at set-text in weight 550 over the path in the UI mono font at set-text-xs
/// in the muted color, each on one line that ends with an ellipsis, and the small action Button core.settings-tab.button. A Status
/// without rows draws no box. The box is a list of the accessibility tree named by label, the label of the item, as in every host
/// ([controls](../../../docs/spec/settings.md#controls)).
pub fn status(
    binder: &Rc<Binder>,
    look: &Look,
    label: impl Into<SharedString>,
    lines: Vec<StatusLine>,
) -> impl IntoElement {
    let empty = lines.is_empty();
    // Each row is settingsStatusRow of the spec: the badge column, the label over the path, its tooltip, and the action (F1987-31.01).
    let rows = lines.into_iter().enumerate().map(|(index, line)| {
        let key = SharedString::from(index.to_string());
        let row = SettingsStatusRow::new(
            binder,
            "core.settings-tab.status-row",
            key.clone(),
            line.label,
            line.path,
            look.unframed(),
        )
        .badge(
            controls::Badge::new(line.state, line.tone, *look)
                .named(binder, "core.settings-tab.badge"),
        );
        match line.action {
            Some((label, press)) => row.part(
                controls::ControlsButton::new(
                    binder,
                    "core.settings-tab.button",
                    label,
                    key,
                    "",
                    None,
                    false,
                    false,
                    false,
                    "secondary",
                    "sm",
                    look.unframed(),
                )
                .on_press(press),
            ),
            None => row,
        }
    });
    div().w_full().when(!empty, |list| {
        list.child(SettingsStatusList::new(label, look.unframed()).children(rows))
    })
}

/// badge_tone returns the Badge tone of the tone name of a setup part, one of the tones of a Badge ([controls::Tone::NAMED]). A setup
/// part has only ok, warn, err or neutral, so another name is a defect of the caller and stops the frame with the name.
fn badge_tone(tone: &str) -> controls::Tone {
    match controls::Tone::named(tone) {
        Some(named) => named,
        None => crate::components::fell_back(
            format!("a setup badge has no tone {tone:?}"),
            controls::Tone::Neutral,
        ),
    }
}

/// SetupHandlers is what the actions of SetupStatus run: check reads the parts again (`core.setup.check`), install installs the
/// kinds that it takes (`core.setup.install {parts}`) and change switches the path part on or off (`core.setup.change {part: "path",
/// enabled}`).
pub struct SetupHandlers {
    pub check: Press,
    pub install: Change<Vec<String>>,
    pub change: Change<bool>,
}

/// setup_status_rows draws the rows of SetupStatus, the agent setup of the agent page, as rows of its section: first the wide row
/// with the title Integration status and the summary badge, the small Button core.settings-tab.setup-check labeled Check again with the refresh icon and the small
/// primary Button core.settings-tab.setup-install-all labeled Install all, disabled while no skill or mcp part needs an install; then the row of
/// each part, core.settings-tab.status-row, with its state badge over its file and its action, core.settings-tab.setup-change of the path
/// part or core.settings-tab.setup-install of a skill or mcp part; or, without a part, the line that no part applies
/// ([agents](../../../docs/spec/settings.md#agents)).
pub fn setup_status_rows(
    binder: &Rc<Binder>,
    pane: &SettingsPane,
    look: &Look,
    state: &crate::components_setup::SetupStatus,
    handlers: SetupHandlers,
) -> Vec<AnyElement> {
    use crate::components_setup::{SETUP_EMPTY, SetupAction, setup_row};
    let install = handlers.install.clone();
    let kinds = state.install_kinds.clone();
    let summary = crate::components_home::SetupSummary::new(pane.parts)
        .child(
            controls::Badge::new(state.summary.clone(), badge_tone(state.summary_tone), *look)
                .named(binder, "core.settings-tab.badge")
                .when_some(state.summary_icon, |badge, icon| badge.icon(icon)),
        )
        .child(
            controls::ControlsButton::new(
                binder,
                "core.settings-tab.setup-check",
                "다시 확인",
                "",
                "",
                Some("settings-refresh".into()),
                false,
                false,
                false,
                "secondary",
                "sm",
                look.unframed(),
            )
            .on_press(handlers.check.clone()),
        )
        .child(
            controls::ControlsButton::new(
                binder,
                "core.settings-tab.setup-install-all",
                "모두 설치",
                "",
                "",
                None,
                false,
                kinds.is_empty(),
                false,
                "primary",
                "sm",
                look.unframed(),
            )
            .on_press(Rc::new(move |window, cx| {
                install(kinds.clone(), window, cx)
            })),
        );
    let mut rows =
        vec![wide_row(pane, "연동 상태", "", summary, None::<AnyElement>).into_any_element()];
    if state.rows.is_empty() {
        rows.push(
            controls::ControlsCaption::new(SETUP_EMPTY, true, false, false, pane.parts)
                .into_any_element(),
        );
        return setup_status_group(pane, rows);
    }
    for (index, row) in state.rows.iter().enumerate() {
        let badge = (!row.state.is_empty()).then(|| {
            controls::Badge::new(row.state.clone(), badge_tone(row.tone), *look)
                .named(binder, "core.settings-tab.badge")
        });
        let action = row.action.clone().map(|action| {
            let (name, label, press): (&str, &str, Press) = match action {
                SetupAction::Change { label, enabled } => {
                    let change = handlers.change.clone();
                    (
                        "core.settings-tab.setup-change",
                        label,
                        Rc::new(move |window, cx| change(enabled, window, cx)),
                    )
                }
                SetupAction::Install { label, parts } => {
                    let install = handlers.install.clone();
                    (
                        "core.settings-tab.setup-install",
                        label,
                        Rc::new(move |window, cx| install(parts.clone(), window, cx)),
                    )
                }
            };
            controls::ControlsButton::new(
                binder,
                name,
                label,
                SharedString::from(index.to_string()),
                "",
                None,
                false,
                false,
                false,
                "secondary",
                "sm",
                look.unframed(),
            )
            .on_press(press)
        });
        rows.push(
            setup_row(
                binder,
                row.file.clone(),
                pane,
                label_parts(pane, row.name, ""),
                badge,
                action,
            )
            .into_any_element(),
        );
        // The error of a failed part and the line of an absent part stand under its row, the inline form of the error display
        // ([agents](../../../docs/spec/settings.md#agents)).
        let line = match (&row.error, row.absent) {
            (Some(error), _) => Some(error.clone()),
            (None, true) => Some(format!("{} 없음", row.name)),
            (None, false) => None,
        };
        rows.extend(
            line.map(|line| field_error(binder, look, row.key.clone(), line).into_any_element()),
        );
    }
    setup_status_group(pane, rows)
}

/// setup_status_group holds the rows of the setup group in the generated SetupStatus, the column `.set-setups` of the page.
fn setup_status_group(pane: &SettingsPane, rows: Vec<AnyElement>) -> Vec<AnyElement> {
    vec![
        crate::components_home::SetupStatus::new(pane.parts)
            .children(rows)
            .into_any_element(),
    ]
}

/// secret_control draws the control of a secret row in one line, u-4 apart: the masked field, which takes the rest of the line,
/// the badge of the stored state while it is known, and the buttons set and clear
/// ([secret settings](../../../docs/spec/settings.md#secret-settings)).
pub fn secret_control(
    field: impl IntoElement,
    state: Option<impl IntoElement>,
    set: impl IntoElement,
    clear: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .gap(chrome().length("u-4"))
        .child(div().flex_1().min_w_0().child(field))
        .children(state)
        .child(set)
        .child(clear)
}

/// field_error draws the error line of a field whose message the page computes, the design's .set-help--err: the element
/// core.settings-tab.text-error with the role status, u-2 under the field, holding the icon badge-warn and the message at
/// set-text-help in the no color, u-2 apart ([controls](../../../docs/spec/settings.md#controls)). The line is keyed by item, the key of
/// its field, as mygo keys it and the page sets data-key. The line states its message as its text, the text content of the element
/// (docs/spec/exposure.md#window-snapshot).
pub fn field_error(
    binder: &Rc<Binder>,
    look: &Look,
    item: impl Into<SharedString>,
    message: impl Into<SharedString>,
) -> impl IntoElement {
    // The error line is the generated controlsHelpLine with its warn icon and its message (docs/spec/components/controls.json).
    let look = look.unframed();
    let message: SharedString = message.into();
    crate::components_controls::ControlsHelpLine::new(
        binder,
        "core.settings-tab.text-error",
        item,
        message.clone(),
        true,
        look,
    )
    .children(vec![
        crate::components_controls::ControlsHelpIcon::new("badge-warn", "no", look)
            .into_any_element(),
        crate::components_controls::ControlsHelpText::new(message, false, look).into_any_element(),
    ])
}

/// SetCard is the row of one sidebar set in SetList: its id, its name, the label of its layout, the list of what uses it, its section
/// chips, whether it is edited, the handlers of its buttons, the confirmation of its removal and the editor under it.
pub struct SetCard {
    id: SharedString,
    name: SharedString,
    layout: SharedString,
    usage: Option<SharedString>,
    sections: Vec<(SharedString, Option<SharedString>)>,
    editing: bool,
    edit: Press,
    delete: Press,
    confirm: Option<(SharedString, Press, Press)>,
    editor: Option<AnyElement>,
}

impl SetCard {
    /// new returns the row of the set id with the name name and the layout label layout (Tabs or List), whose button Edit runs edit
    /// and whose button Delete runs delete, the question of the confirmation.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        layout: impl Into<SharedString>,
        edit: Press,
        delete: Press,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            layout: layout.into(),
            usage: None,
            sections: Vec::new(),
            editing: false,
            edit,
            delete,
            confirm: None,
            editor: None,
        }
    }

    /// usage shows the line · Used by: <users> after the badge.
    pub fn usage(mut self, users: impl Into<SharedString>) -> Self {
        self.usage = Some(users.into());
        self
    }

    /// section adds the chip of a section; a section of a plugin that is not loaded takes the missing form with its tip.
    pub fn section(mut self, name: impl Into<SharedString>, missing: Option<SharedString>) -> Self {
        self.sections.push((name.into(), missing));
        self
    }

    /// editing marks the set as the edited set: the rail edge, and the button Done in place of Edit.
    pub fn editing(mut self) -> Self {
        self.editing = true;
        self
    }

    /// confirm shows the confirmation of the removal with the line line in place of the buttons: Cancel runs no and Delete runs yes.
    pub fn confirm(mut self, line: impl Into<SharedString>, no: Press, yes: Press) -> Self {
        self.confirm = Some((line.into(), no, yes));
        self
    }

    /// editor puts the editor of the set, which set_editor draws, under the row.
    pub fn editor(mut self, editor: impl IntoElement) -> Self {
        self.editor = Some(editor.into_any_element());
        self
    }
}

/// value_chips draws the read-only chips of a row, the elements core.settings-tab.value-chip, each with its key and its text, in a line
/// that wraps with the gap space-1, as the chips of a set card stand: the group Sections of a plugin page
/// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn value_chips(
    binder: &Rc<Binder>,
    look: Look,
    chips: impl IntoIterator<Item = (String, String)>,
) -> impl IntoElement {
    SettingsPluginSections::new(look.unframed()).children(chips.into_iter().map(|(key, text)| {
        controls::Chip::new(binder, "core.settings-tab.value-chip", text, look).key(key)
    }))
}

/// set_card draws the row of a set, the design's .set-set: the element core.settings-tab.set-card with the role group, padded by
/// set-card-pad-y and set-card-pad-x, with the line width in the rule color, or in the rail color while the set is edited, the
/// set-card-r corner on the background color, whose body and actions stand set-card-gap apart. The body holds the head, the name in
/// weight 600, the layout badge and the usage line set-card-name-gap apart, and the line of the chips set-card-line-gap under it, or
/// the line No sections; the actions, u-2 apart, are Edit (secondary) or Done (primary) and Delete (ghost), or the confirmation.
fn set_card(binder: &Rc<Binder>, look: &Look, card: SetCard) -> impl IntoElement {
    let d = chrome();
    let name = if card.name.trim().is_empty() {
        SharedString::from("(이름 없음)")
    } else {
        card.name
    };
    let id = card.id;
    let frame = look.unframed();
    let head = SettingsSetHead::new(frame)
        .part(SettingsSetTitle::new(name.clone(), frame))
        .part(
            controls::Badge::new(card.layout, controls::Tone::Neutral, *look)
                .named(binder, "core.settings-tab.badge"),
        )
        .when_some(card.usage, |head, users| {
            head.part(controls::Caption::new(format!("· 쓰는 곳: {users}"), *look).help())
        });
    let chips = SettingsPluginSections::new(frame)
        .when(card.sections.is_empty(), |chips| {
            chips.child(controls::Caption::new("섹션 없음", *look).help())
        })
        .children(
            card.sections
                .into_iter()
                .enumerate()
                .map(|(index, (section, missing))| {
                    let chip =
                        controls::Chip::new(binder, "core.settings-tab.value-chip", section, *look)
                            .key(format!("chip:{id}:{index}"));
                    match missing {
                        Some(tip) => chip.missing(tip),
                        None => chip,
                    }
                }),
        );
    let actions = SettingsSetActions::new(frame);
    let actions = match card.confirm {
        Some((line, no, yes)) => actions.child(
            SettingsSetConfirm::new(frame)
                .child(controls::Caption::new(line, *look).help())
                .child(
                    controls::ControlsButton::new(
                        binder,
                        "core.settings-tab.confirm-no",
                        "취소",
                        id.clone(),
                        "",
                        None,
                        false,
                        false,
                        false,
                        "ghost",
                        "sm",
                        look.unframed(),
                    )
                    .on_press(no),
                )
                .child(
                    controls::ControlsButton::new(
                        binder,
                        "core.settings-tab.confirm-yes",
                        "삭제",
                        id.clone(),
                        "",
                        None,
                        false,
                        false,
                        false,
                        "danger",
                        "sm",
                        look.unframed(),
                    )
                    .on_press(yes),
                ),
        ),
        None => actions
            .child(
                controls::ControlsButton::new(
                    binder,
                    "core.settings-tab.edit",
                    if card.editing { "완료" } else { "편집" },
                    id.clone(),
                    "",
                    None,
                    false,
                    false,
                    false,
                    if card.editing { "primary" } else { "secondary" },
                    "sm",
                    look.unframed(),
                )
                .on_press(card.edit),
            )
            .child(
                controls::ControlsButton::new(
                    binder,
                    "core.settings-tab.delete",
                    "삭제",
                    id.clone(),
                    "",
                    None,
                    false,
                    false,
                    false,
                    "ghost",
                    "sm",
                    look.unframed(),
                )
                .on_press(card.delete),
            ),
    };
    let row = SettingsSetCard::new(
        binder,
        "core.settings-tab.set-card",
        id.clone(),
        name,
        card.editing,
        frame,
    )
    .part(SettingsSetBody::new(frame).part(head).part(chips))
    .part(actions);
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(d.length("u-4"))
        .child(row)
        .children(card.editor)
}

/// set_list draws SetList, the design's .sets: the row of each set with the editor of the edited set under it, u-4 apart, and the
/// button core.settings-tab.create labeled New set with the icon settings-plus at its own width at the start of the line under them, which
/// runs create, and the scope marks of the setting `sets`, marks, u-2 apart on the line after it
/// ([sidebar sets](../../../docs/spec/settings.md#sidebar-sets), [set editor](../../../docs/spec/settings.md#set-editor),
/// [scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
pub fn set_list(
    binder: &Rc<Binder>,
    look: &Look,
    cards: Vec<SetCard>,
    create: Press,
    marks: Vec<AnyElement>,
) -> impl IntoElement {
    let d = chrome();
    SettingsSetList::new(look.unframed())
        .children(cards.into_iter().map(|card| set_card(binder, look, card)))
        .child(
            SettingsSetNew::new(look.unframed()).child(
                controls::ControlsButton::new(
                    binder,
                    "core.settings-tab.create",
                    "새 세트",
                    "",
                    "",
                    Some("settings-plus".into()),
                    false,
                    false,
                    false,
                    "secondary",
                    "md",
                    look.unframed(),
                )
                .on_press(create),
            ),
        )
        .when(!marks.is_empty(), |list| {
            list.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(d.length("u-2"))
                    .children(marks),
            )
        })
}

/// SetEditor is the editor of the edited set: the name field, which the page owns with its input state, the error of the name, the
/// layout and its handler, the chips of the sections with their removals, the sections that the set does not contain and the
/// handlers of an added section and of Done.
pub struct SetEditor {
    id: SharedString,
    name: AnyElement,
    error: Option<SharedString>,
    layout: SharedString,
    on_layout: Change<SharedString>,
    sections: Vec<(SharedString, Option<SharedString>, Press)>,
    remaining: Vec<controls::SelectOption>,
    on_add: Change<SharedString>,
    done: Press,
}

impl SetEditor {
    /// new returns the editor of the set id with the name field name and the layout layout (`list` or `tabs`), whose segment runs
    /// on_layout with the chosen layout, whose select runs on_add with the chosen section and whose button Done runs done.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl IntoElement,
        layout: impl Into<SharedString>,
        on_layout: Change<SharedString>,
        on_add: Change<SharedString>,
        done: Press,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into_any_element(),
            error: None,
            layout: layout.into(),
            on_layout,
            sections: Vec::new(),
            remaining: Vec::new(),
            on_add,
            done,
        }
    }

    /// error shows the line message under the name field.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// section adds the chip of a section of the set, whose × runs remove; a section of a plugin that is not loaded takes the missing
    /// form with its tip.
    pub fn section(
        mut self,
        name: impl Into<SharedString>,
        missing: Option<SharedString>,
        remove: Press,
    ) -> Self {
        self.sections.push((name.into(), missing, remove));
        self
    }

    /// option adds a registered section that the set does not contain to the select Add section…, with its plugin id as its hint.
    pub fn option(mut self, option: controls::SelectOption) -> Self {
        self.remaining.push(option);
        self
    }
}

/// set_editor draws SetEditor, the design's .set-edit: a grid of a label column of set-label-w and a value column, u-6 apart,
/// whose lines stand u-4 apart in a box padded by u-6 with the line width in the focus color, the small corner of the theme
/// and the card color. The lines are Name with the field and its error line, Layout with the Segmented core.settings-tab.layout in the
/// box core.settings-tab.segmented, Sections with the chips core.settings-tab.value-chip and their removals core.settings-tab.row-act, or
/// the line No sections yet, and the select core.settings-tab.add Add section…, disabled while no section remains, then the line on saving
/// and the primary button Done ([set editor](../../../docs/spec/settings.md#set-editor)).
pub fn set_editor(binder: &Rc<Binder>, look: &Look, editor: SetEditor) -> impl IntoElement {
    let frame = look.unframed();
    let id = editor.id;
    let line = |label: AnyElement, value: AnyElement| {
        SettingsSetEditorLine::new(frame)
            .part(SettingsSetEditorLabel::new(frame).part(label))
            .part(SettingsSetEditorValue::new(frame).part(value))
    };
    let label = |text: &'static str| SettingsSetEditorName::new(text, frame).into_any_element();
    let name = div()
        .flex()
        .flex_col()
        .child(editor.name)
        .when_some(editor.error, |name, message| {
            name.child(field_error(binder, look, id.clone(), message))
        });
    let layout = controls::ControlsSegmented::new(
        binder,
        "core.settings-tab.segmented",
        "core.settings-tab.layout",
        vec![
            controls::Choice {
                value: "list".into(),
                text: "목록".into(),
                icon: None,
                count: None,
                disabled: false,
            },
            controls::Choice {
                value: "tabs".into(),
                text: "탭".into(),
                icon: None,
                count: None,
                disabled: false,
            },
        ],
        look.unframed(),
    )
    .item(format!("layout:{id}"))
    .now(editor.layout)
    .label("배치")
    .on_choose(controls::choosing(editor.on_layout));
    let empty = editor.sections.is_empty();
    let chips =
        SettingsPluginSections::new(frame).children(editor.sections.into_iter().enumerate().map(
            |(index, (section, missing, remove))| {
                let chip = controls::Chip::new(
                    binder,
                    "core.settings-tab.value-chip",
                    section.clone(),
                    *look,
                )
                .key(format!("chip:{id}:{index}"))
                .remove(controls::ChipRemove {
                    name: "core.settings-tab.row-act".into(),
                    label: format!("{section} 빼기").into(),
                    press: remove,
                });
                match missing {
                    Some(tip) => chip.missing(tip),
                    None => chip,
                }
            },
        ));
    let none = editor.remaining.is_empty();
    let mut options = vec![controls::SelectOption {
        value: SharedString::default(),
        text: "섹션 추가…".into(),
        hint: None,
    }];
    options.extend(editor.remaining);
    let add = editor.on_add;
    // The first option is the prompt of the select and names no section, so its choice adds none.
    let adder = controls::ControlsSelect::new(
        binder,
        "core.settings-tab.add",
        "core.settings-tab.add",
        "core.settings-tab.select-value",
        options,
        look.unframed(),
    )
    .item(format!("add:{id}"))
    .now(SharedString::default())
    .label("섹션 추가")
    .disabled(none)
    .on_choose(controls::choosing(Rc::new(
        move |section: SharedString, window: &mut Window, cx: &mut App| {
            if !section.is_empty() {
                add(section, window, cx)
            }
        },
    )));
    let sections = SettingsSetEditorSections::new(frame)
        .when(empty, |sections| {
            sections.child(controls::Caption::new("아직 섹션이 없다.", *look))
        })
        .when(!empty, |sections| sections.child(chips))
        .child(adder);
    SettingsSetEditor::new(frame)
        .child(line(label("이름"), name.into_any_element()))
        .child(line(label("배치"), layout.into_any_element()))
        .child(line(label("섹션"), sections.into_any_element()))
        .child(line(
            controls::Caption::new(
                "바꾼 값은 바로 저장된다. 같은 섹션은 한 세트에 한 번만 들어간다.",
                *look,
            )
            .into_any_element(),
            div()
                .flex()
                .child(
                    controls::ControlsButton::new(
                        binder,
                        "core.settings-tab.edit",
                        "완료",
                        format!("done:{id}"),
                        "",
                        None,
                        false,
                        false,
                        false,
                        "primary",
                        "sm",
                        look.unframed(),
                    )
                    .on_press(editor.done),
                )
                .into_any_element(),
        ))
}

/// PluginAction is one action of a plugin row, in the order in which the row adds it.
enum PluginAction {
    /// The install of a required plugin that is missing, Install <dependency>.
    Install(SharedString, Press),
    /// The update of the plugin, Update.
    Update(Press),
    /// The action of a held operation, which ends the sessions of the sidecars of the plugin.
    Held(SharedString, Press),
    /// The switch Use <name>, with its state and the handler of the other state.
    Switch(bool, Change<bool>),
    /// The icon button <name> info and settings, which opens the plugin page.
    Open(Press),
    /// The link of the core update row to the release page.
    Release(Press),
    /// The button Update of the core update row.
    AppUpdate(Press),
    /// The button of an outdated sidecar row, which ends its sessions and applies or ends the service.
    Replace(SharedString, Press),
    /// The install button of a catalog plugin that is not installed: Install, or `Install with <names>` on the page before installation.
    Add(SharedString, Press),
    /// The badge of the install state of a catalog plugin that is installed.
    State(AnyElement),
}

/// PluginRow is one row of the plugin pages: a plugin row of Installed, the core update row, the row of an outdated sidecar or a row
/// of Browse. It holds the element name of the row, its key, the Mark that the page draws, the name, the badges, the description, the
/// meta line, the line of a running operation, the actions and the notices under the row.
pub struct PluginRow {
    element: Option<&'static str>,
    key: SharedString,
    name: SharedString,
    mark: AnyElement,
    open: Option<Press>,
    badges: Vec<controls::Badge>,
    about: Option<SharedString>,
    meta: Option<SharedString>,
    operation: Option<SharedString>,
    actions: Vec<PluginAction>,
    notices: Vec<SharedString>,
    busy: bool,
    preview: bool,
}

impl PluginRow {
    fn new(
        element: Option<&'static str>,
        key: SharedString,
        name: SharedString,
        mark: AnyElement,
    ) -> Self {
        Self {
            element,
            key,
            name,
            mark,
            open: None,
            badges: Vec::new(),
            about: None,
            meta: None,
            operation: None,
            actions: Vec::new(),
            notices: Vec::new(),
            busy: false,
            preview: false,
        }
    }

    /// installed returns the row of an installed plugin, the element core.settings-tab.plugin-row with the plugin id as its key.
    pub fn installed(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        mark: impl IntoElement,
    ) -> Self {
        Self::new(
            Some("core.settings-tab.plugin-row"),
            id.into(),
            name.into(),
            mark.into_any_element(),
        )
    }

    /// app returns the core update row, the element core.settings-tab.plugins.app with the name `core`.
    pub fn app(mark: impl IntoElement) -> Self {
        Self::new(
            Some("core.settings-tab.plugins.app"),
            "core".into(),
            "core".into(),
            mark.into_any_element(),
        )
    }

    /// outdated returns the row of the outdated sidecar sidecar, the element core.settings-tab.plugins.outdated with the sidecar id
    /// as its name.
    pub fn outdated(sidecar: impl Into<SharedString>, mark: impl IntoElement) -> Self {
        let sidecar: SharedString = sidecar.into();
        Self::new(
            Some("core.settings-tab.plugins.outdated"),
            sidecar.clone(),
            sidecar,
            mark.into_any_element(),
        )
    }

    /// catalog returns a row of Browse, whose name is the button core.settings-tab.browse-row that runs open.
    pub fn catalog(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        mark: impl IntoElement,
        open: Press,
    ) -> Self {
        let mut row = Self::new(None, id.into(), name.into(), mark.into_any_element());
        row.open = Some(open);
        row
    }

    /// preview returns the card row of the page before installation of a catalog plugin, whose name is no button
    /// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    pub fn preview(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        mark: impl IntoElement,
    ) -> Self {
        let mut row = Self::new(None, id.into(), name.into(), mark.into_any_element());
        row.preview = true;
        row
    }

    /// badge adds a badge after the name.
    pub fn badge(mut self, badge: controls::Badge) -> Self {
        self.badges.push(badge);
        self
    }

    /// about shows the description of the plugin on one line, the element core.settings-tab.plugins.about.
    pub fn about(mut self, text: impl Into<SharedString>) -> Self {
        self.about = Some(text.into());
        self
    }

    /// meta shows the meta line.
    pub fn meta(mut self, text: impl Into<SharedString>) -> Self {
        self.meta = Some(text.into());
        self
    }

    /// operation shows the line of the operation that runs for the plugin.
    pub fn operation(mut self, text: impl Into<SharedString>) -> Self {
        self.operation = Some(text.into());
        self
    }

    /// notice adds a notice under the row, the element core.settings-tab.plugins.incompatible.
    pub fn notice(mut self, text: impl Into<SharedString>) -> Self {
        self.notices.push(text.into());
        self
    }

    /// busy disables every action of the row while an operation runs.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// install adds the button Install <dependency> for the required plugin dependency, which runs press.
    pub fn install(mut self, dependency: impl Into<SharedString>, press: Press) -> Self {
        self.actions
            .push(PluginAction::Install(dependency.into(), press));
        self
    }

    /// update adds the button Update.
    pub fn update(mut self, press: Press) -> Self {
        self.actions.push(PluginAction::Update(press));
        self
    }

    /// held adds the action label of a held operation.
    pub fn held(mut self, label: impl Into<SharedString>, press: Press) -> Self {
        self.actions.push(PluginAction::Held(label.into(), press));
        self
    }

    /// switch adds the switch of the plugin in the state on, whose press runs change with the other state.
    pub fn switch(mut self, on: bool, change: Change<bool>) -> Self {
        self.actions.push(PluginAction::Switch(on, change));
        self
    }

    /// open adds the icon button that opens the plugin page.
    pub fn open(mut self, press: Press) -> Self {
        self.actions.push(PluginAction::Open(press));
        self
    }

    /// release adds the link Release page of the core update row.
    pub fn release(mut self, press: Press) -> Self {
        self.actions.push(PluginAction::Release(press));
        self
    }

    /// app_update adds the button Update of the core update row.
    pub fn app_update(mut self, press: Press) -> Self {
        self.actions.push(PluginAction::AppUpdate(press));
        self
    }

    /// replace adds the button label of an outdated sidecar row.
    pub fn replace(mut self, label: impl Into<SharedString>, press: Press) -> Self {
        self.actions
            .push(PluginAction::Replace(label.into(), press));
        self
    }

    /// install_plugin adds the install button Install of a catalog plugin that is not installed.
    pub fn install_plugin(mut self, press: Press) -> Self {
        self.actions.push(PluginAction::Add("설치".into(), press));
        self
    }

    /// install_with adds the install button of a catalog plugin with label, which names the required plugins that install with it
    /// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    pub fn install_with(mut self, label: impl Into<SharedString>, press: Press) -> Self {
        self.actions.push(PluginAction::Add(label.into(), press));
        self
    }

    /// state shows the badge of the install state of an installed catalog plugin in place of its install.
    pub fn state(mut self, badge: controls::Badge) -> Self {
        self.actions
            .push(PluginAction::State(badge.into_any_element()));
        self
    }
}

/// plugin_action draws one action of the row of the plugin key with the name name: each button is small and secondary, except the
/// ghost link of the release page, the primary install of a catalog plugin with the icon settings-plus and the small ghost icon button
/// that opens the plugin page; a busy row disables every button and the switch.
fn plugin_action(
    binder: &Rc<Binder>,
    look: &Look,
    key: &SharedString,
    name: &SharedString,
    busy: bool,
    action: PluginAction,
) -> AnyElement {
    // Each button is small and secondary unless its action names another variant, size or icon.
    let styled = |element: &str,
                  label: SharedString,
                  key: String,
                  icon: Option<&str>,
                  variant: &str,
                  size: &str,
                  press: Press| {
        controls::ControlsButton::new(
            binder,
            element,
            label,
            key,
            "",
            icon.map(|icon| SharedString::from(icon.to_string())),
            false,
            busy,
            false,
            variant.to_string(),
            size.to_string(),
            look.unframed(),
        )
        .on_press(press)
    };
    let button = |element: &str, label: SharedString, key: String, press: Press| {
        styled(element, label, key, None, "secondary", "sm", press)
    };
    match action {
        PluginAction::Install(dependency, press) => button(
            "core.settings-tab.plugins.action",
            format!("{dependency} 설치").into(),
            format!("{key}:install-dependency"),
            press,
        )
        .into_any_element(),
        PluginAction::Update(press) => button(
            "core.settings-tab.plugins.action",
            "업데이트".into(),
            format!("{key}:update"),
            press,
        )
        .into_any_element(),
        PluginAction::Held(label, press) => button(
            "core.settings-tab.plugins.end",
            label,
            format!("{key}:end"),
            press,
        )
        .into_any_element(),
        PluginAction::Switch(on, change) => controls::ControlsToggle::new(
            binder,
            "core.settings-tab.plugins.switch",
            format!("{name} 사용"),
            on,
            look.unframed(),
        )
        .key(format!("plugin:{key}"))
        .disabled(busy)
        .on_change(change)
        .into_any_element(),
        PluginAction::Open(press) => controls::ControlsButton::new(
            binder,
            "core.settings-tab.plugin",
            format!("{name} 정보와 설정"),
            format!("plugin:{key}"),
            "",
            Some("settings-right".into()),
            true,
            busy,
            false,
            "ghost",
            "sm",
            look.unframed(),
        )
        .on_press(press)
        .into_any_element(),
        PluginAction::Release(press) => styled(
            "core.settings-tab.plugins.app-release",
            "릴리스 페이지".into(),
            key.to_string(),
            None,
            "ghost",
            "md",
            press,
        )
        .into_any_element(),
        PluginAction::AppUpdate(press) => button(
            "core.settings-tab.plugins.app-update",
            "업데이트".into(),
            key.to_string(),
            press,
        )
        .into_any_element(),
        PluginAction::Replace(label, press) => button(
            "core.settings-tab.plugins.replace",
            label,
            key.to_string(),
            press,
        )
        .into_any_element(),
        PluginAction::Add(label, press) => styled(
            "core.settings-tab.plugins.action",
            label,
            format!("{key}:install"),
            Some("settings-plus"),
            "primary",
            "md",
            press,
        )
        .into_any_element(),
        PluginAction::State(badge) => badge,
    }
}

/// plugin_row_lines draws a plugin row, the design's .set-plugin-row, and the notices under it. The row has two columns
/// set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x; the list that holds it draws the rule line between
/// two rows (settingsPluginList, look between). The lead, which holds the Mark and the head set-plugin-lead-gap apart, and the actions in set-control-w, u-4
/// apart from its start. The head holds the name line, at least set-plugin-lab-min-h high, with the name at set-text in weight 550, or
/// the name button core.settings-tab.browse-row of a catalog row in weight 600, and the badges set-plugin-lab-gap apart; under it the
/// description core.settings-tab.plugins.about, the meta line set-plugin-meta-gap below in the UI mono font at set-text-xs in fg3, and
/// the line of the running operation, each on one line ([installed](../../../docs/spec/settings.md#installed),
/// [browse](../../../docs/spec/settings.md#browse)).
fn plugin_row_lines(
    binder: &Rc<Binder>,
    look: &Look,
    row: PluginRow,
) -> Vec<AnyElement> {
    let d = chrome();
    let PluginRow {
        element,
        key,
        name,
        mark,
        open,
        badges,
        about,
        meta,
        operation,
        actions,
        notices,
        busy,
        preview,
    } = row;
    let title = match open {
        // The name of a row of Browse is settingsPluginName of the spec, the button that opens the page of the plugin.
        Some(press) => SettingsPluginName::new(
            binder,
            "core.settings-tab.browse-row",
            name.clone(),
            format!("plugin:{key}"),
            look.unframed(),
        )
        .on_press(press)
        .into_any_element(),
        // The name is the name of every settings row, ControlsRowName of the spec.
        None => controls::ControlsRowName::new(name.clone(), look.unframed()).into_any_element(),
    };
    // The head is SettingsPluginHead of the spec and its name line SettingsPluginLab.
    let head = SettingsPluginHead::new(look.unframed())
        .child(
            SettingsPluginLab::new(look.unframed())
                .child(title)
                .children(badges),
        )
        // The about line is controlsCaption of the spec, the element core.settings-tab.plugins.about, as the page draws it with
        // plugCaption (F1987-70.14).
        .when_some(about, |head, about| {
            head.child(
                controls::Caption::new(about, *look)
                    .bound(binder, "core.settings-tab.plugins.about"),
            )
        })
        .when_some(meta, |head, meta| {
            head.child(SettingsPluginMeta::new(meta, look.unframed()))
        })
        .when_some(operation, |head, operation| {
            head.child(SettingsPluginOperation::new(operation, look.unframed()))
        });
    // The row is settingsPluginRow of the spec, named by the name of the row; the rule line between two rows of the list stands at the
    // top of each row after the first, as the page draws it.
    let actions = SettingsPluginActions::new(look.unframed()).children(
        actions
            .into_iter()
            .map(|action| plugin_action(binder, look, &key, &name, busy, action)),
    );
    let mark = div().flex_shrink_0().child(mark);
    // The first row of a plugin page before install is settingsPluginPreviewRow, whose lead keeps set-lead-gap.
    let row = if preview {
        SettingsPluginPreviewRow::new(name.clone(), look.unframed())
            .keyed(key.clone())
            .lead(mark)
            .lead(head)
            .child(actions)
            .into_any_element()
    } else {
        SettingsPluginRow::new(name.clone(), look.unframed())
            .keyed(key.clone())
            .lead(mark)
            .lead(head)
            .child(actions)
            .into_any_element()
    };
    let line = div().w_full().child(row);
    let mut lines = vec![match element {
        Some(element) => Bound::new(binder.clone(), element, line)
            .item(key.clone())
            .into_any_element(),
        None => line.into_any_element(),
    }];
    lines.extend(notices.into_iter().map(|notice| {
        controls::Caption::new(notice, *look)
            .bound(binder, "core.settings-tab.plugins.incompatible")
            .into_any_element()
    }));
    lines
}

/// contribution_line draws one contribution line of the info card of a plugin page, the Caption text as the element
/// core.settings-tab.plugins.contribution ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn contribution_line(
    binder: &Rc<Binder>,
    look: &Look,
    text: impl Into<SharedString>,
) -> impl IntoElement {
    controls::Caption::new(text, *look).bound(binder, "core.settings-tab.plugins.contribution")
}

/// plugin_row draws PluginRow, one plugin row standing alone, with the notices under it.
pub fn plugin_row(binder: &Rc<Binder>, look: &Look, row: PluginRow) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .children(plugin_row_lines(binder, look, row))
}

/// plugin_list draws the list of the plugin rows of Installed or of Browse, the design's .set-plugin-list: the head rows, the core
/// update row and the rows of the outdated sidecars that PluginHead gives, then the rows that InstalledList or BrowseRow keeps, one
/// under another, each with its notices in one item of the list, which draws the rule line between two items. When no row is kept the
/// list shows the line No plugin matches.
/// ([installed](../../../docs/spec/settings.md#installed), [browse](../../../docs/spec/settings.md#browse)).
pub fn plugin_list(
    binder: &Rc<Binder>,
    look: &Look,
    head: Vec<PluginRow>,
    rows: Vec<PluginRow>,
) -> impl IntoElement {
    let empty = rows.is_empty();
    // A row and its notices are one item, so the line between two items stands above a row and never above a notice.
    let lines: Vec<AnyElement> = head
        .into_iter()
        .chain(rows)
        .map(|row| {
            div()
                .flex()
                .flex_col()
                .w_full()
                .children(plugin_row_lines(binder, look, row))
                .into_any_element()
        })
        .collect();
    SettingsPluginList::new(look.unframed())
        .children(lines)
        .when(empty, |list| {
            list.child(controls::Caption::new("맞는 플러그인이 없다.", *look))
        })
}

/// PluginTool is the tool row of PluginHead: the search field, which the page owns with its input state, the chosen filter with the
/// counts of its five choices and its handler, the count of the plugin rows with an update and the handler of their update, and
/// whether an operation runs.
pub struct PluginTool {
    search: AnyElement,
    filter: SharedString,
    counts: [usize; 5],
    on_filter: Change<SharedString>,
    update_all: Option<(usize, Press)>,
    busy: bool,
}

impl PluginTool {
    /// new returns the tool row with the search field search and the filter filter, one of all, active, disabled, updates and
    /// problems, whose rows counts are in that order and whose choice runs on_filter.
    pub fn new(
        search: impl IntoElement,
        filter: impl Into<SharedString>,
        counts: [usize; 5],
        on_filter: Change<SharedString>,
    ) -> Self {
        Self {
            search: search.into_any_element(),
            filter: filter.into(),
            counts,
            on_filter,
            update_all: None,
            busy: false,
        }
    }

    /// update_all shows the button Update all (<count>), which runs press.
    pub fn update_all(mut self, count: usize, press: Press) -> Self {
        self.update_all = Some((count, press));
        self
    }

    /// busy disables the update of all rows while an operation runs.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
}

/// plugin_tool draws the tool row of PluginHead, the design's .set-tool: one line that wraps, u-4 apart with u-6 under it,
/// holding the search in set-tool-search-w, the filter, the Segmented core.settings-tab.filter in the box
/// core.settings-tab.segmented with the accessible label Filter, the free room of the line and the small button
/// core.settings-tab.plugins.update-all ([installed](../../../docs/spec/settings.md#installed)).
pub fn plugin_tool(binder: &Rc<Binder>, look: &Look, tool: PluginTool) -> impl IntoElement {
    let labels = ["전체", "사용 중", "꺼짐", "업데이트", "문제"];
    let values = ["all", "active", "disabled", "updates", "problems"];
    let choices = values
        .iter()
        .zip(labels)
        .zip(tool.counts)
        .map(|((value, label), count)| controls::Choice {
            value: (*value).into(),
            text: format!("{label} {count}").into(),
            icon: None,
            count: None,
            disabled: false,
        })
        .collect();
    let busy = tool.busy;
    let parts = look.unframed();
    SettingsPluginTool::new(parts)
        .part(SettingsToolSearch::new(parts).part(tool.search))
        .part(
            controls::ControlsSegmented::new(
                binder,
                "core.settings-tab.segmented",
                "core.settings-tab.filter",
                choices,
                look.unframed(),
            )
            .item("filter")
            .now(tool.filter)
            .label("거르기")
            .on_choose(controls::choosing(tool.on_filter)),
        )
        .part(SettingsToolFill)
        .when_some(tool.update_all, |line, (count, press)| {
            line.part(
                controls::ControlsButton::new(
                    binder,
                    "core.settings-tab.plugins.update-all",
                    format!("모두 업데이트 ({count})"),
                    "",
                    "",
                    None,
                    false,
                    busy,
                    false,
                    "secondary",
                    "sm",
                    look.unframed(),
                )
                .on_press(press),
            )
        })
}

/// browse_card draws the card of InstalledList that opens Browse, the design's .set-browse-card: one line of the text and the button,
/// set-browse-card-gap apart, set-browse-card-mt under the rows, padded by set-browse-card-pad-y and set-browse-card-pad-x, with the
/// dashed line width in line2 and the set-browse-card-r corner. The text is the title Browse plugins at set-text in weight 700
/// over the caption of the counts catalog and available; the button is the primary core.settings-tab.nav Browse with the icon
/// search ([installed](../../../docs/spec/settings.md#installed)).
pub fn browse_card(
    binder: &Rc<Binder>,
    look: &Look,
    catalog: usize,
    available: usize,
    browse: Press,
) -> impl IntoElement {
    let parts = look.unframed();
    let caption = format!(
        "카탈로그 {catalog}개 중 {available}개를 더 설치할 수 있다. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다."
    );
    SettingsBrowseCard::new(parts).part(
        SettingsBrowseBox::new(parts)
            .part(
                SettingsBrowseText::new(parts)
                    .part(SettingsBrowseTitle::new("플러그인 찾아보기", parts))
                    .part(controls::Caption::new(caption, *look)),
            )
            .part(
                controls::ControlsButton::new(
                    binder,
                    "core.settings-tab.nav",
                    "찾아보기",
                    "browse",
                    "",
                    Some("search".into()),
                    false,
                    false,
                    false,
                    "primary",
                    "md",
                    look.unframed(),
                )
                .on_press(browse),
            ),
    )
}

/// find_card draws the card of a search result that names the catalog plugins that are not installed, the design's .set-browse-card
/// in the measures of browse_card: the line of the browse_card title that counts the more matches, at set-text in weight 700 over the caption of names, and
/// the secondary sm button core.settings-tab.browse-find (its label is the browse-find label), which runs browse
/// ([search](../../../docs/spec/settings.md#search)).
pub fn find_card(
    binder: &Rc<Binder>,
    look: &Look,
    count: usize,
    names: impl Into<SharedString>,
    browse: Press,
) -> impl IntoElement {
    let parts = look.unframed();
    let title = format!("찾아보기에 {count}개 더 있다");
    SettingsBrowseCard::new(parts).part(
        SettingsBrowseBox::new(parts)
            .part(
                SettingsBrowseText::new(parts)
                    .part(SettingsBrowseTitle::new(title, parts))
                    .part(controls::Caption::new(names, *look)),
            )
            .part(
                controls::Button::new(
                    binder,
                    "core.settings-tab.browse-find",
                    "찾아보기에서 보기",
                    *look,
                )
                .small()
                .on_press(browse),
            ),
    )
}

/// BrowseHead is the state of the catalog head of Browse and the handlers of its controls: the sort, the categories with the chosen
/// one, the maker, the switch that hides the installed plugins, the catalog count and, while a filter applies, the count of the rows
/// that the filter keeps.
pub struct BrowseHead {
    pub sort: SharedString,
    pub on_sort: Change<SharedString>,
    /// The chips of the categories: each a choice with its count, disabled when no plugin of its category is kept, except All.
    pub categories: Vec<Choice>,
    pub category: SharedString,
    pub on_category: Change<SharedString>,
    pub maker: SharedString,
    pub on_maker: Change<SharedString>,
    pub hide: bool,
    pub on_hide: Change<bool>,
    pub total: usize,
    pub matched: Option<usize>,
}

// generated:begin settingsBrowseCategory by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseCategory draws the category chips of Browse, each a pill with its label and count: the box of the role radiogroup under
/// the element name name and a radio under the element name choice per choice of options, the one of now checked; item tells the radios of
/// one group apart, and on_choose gives the press of a radio by its value. The arrows move the focus and choose (the RadioGroup of
/// gpui-base), and Home and End move it to the first and the last radio and choose. A now that is no value and an empty list are reported
/// once through Binder::fail, and the group is then disabled with no radio checked.
#[derive(IntoElement)]
pub struct SettingsBrowseCategory {
    binder: Rc<Binder>,
    name: SharedString,
    choice: SharedString,
    label: Option<SharedString>,
    item: SharedString,
    options: Vec<Choice>,
    now: Option<SharedString>,
    look: FrameLook,
    choose: Option<Rc<dyn Fn(&SharedString) -> Press>>,
}

impl SettingsBrowseCategory {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        choice: impl Into<SharedString>,
        options: Vec<Choice>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            choice: choice.into(),
            label: None,
            item: SharedString::default(),
            options,
            now: None,
            look,
            choose: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn item(mut self, item: impl Into<SharedString>) -> Self {
        self.item = item.into();
        self
    }

    pub fn now(mut self, now: impl Into<SharedString>) -> Self {
        self.now = Some(now.into());
        self
    }

    pub fn on_choose(mut self, choose: impl Fn(&SharedString) -> Press + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl RenderOnce for SettingsBrowseCategory {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let known = self
            .now
            .as_ref()
            .is_some_and(|now| self.options.iter().any(|option| option.value == *now));
        let error = if self.options.is_empty() {
            Some("settingsBrowseCategory: the options are empty".to_string())
        } else {
            self.now
                .as_ref()
                .filter(|_| !known)
                .map(|now| format!("settingsBrowseCategory: now {now} is no value of the options"))
        };
        let failed = error.is_some();
        if let Some(error) = error {
            self.binder.fail("workbench", error);
        }
        let off = failed;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let count = self.options.len();
        let handles: Vec<FocusHandle> = (0..count)
            .map(|index| {
                window
                    .use_keyed_state(
                        ElementId::Name(format!("{id}/{index}").into()),
                        cx,
                        |_, cx| cx.focus_handle(),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let checks: Vec<bool> = self
            .options
            .iter()
            .map(|option| !failed && self.now.as_ref() == Some(&option.value))
            .collect();
        let presses: Vec<Option<Press>> = self
            .options
            .iter()
            .map(|option| {
                self.choose
                    .as_ref()
                    .filter(|_| !off && !option.disabled)
                    .map(|choose| choose(&option.value))
            })
            .collect();
        // A choice of its own field disabled takes no focus of Home and End (F1987-17.01).
        let lives: Vec<usize> = self
            .options
            .iter()
            .enumerate()
            .filter(|(_, option)| !option.disabled)
            .map(|(index, _)| index)
            .collect();
        // Home and End move the focus to the first and the last radio and choose it, as the arrows of the group do.
        let (keys, chosen, pressed) = (handles.clone(), checks.clone(), presses.clone());
        let mut group = RadioGroup::new(id.clone())
            .axis(Axis::Horizontal)
            .flex()
            .flex_wrap()
            .gap(d.length("set-browse-cats-gap"))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() || keys.is_empty() {
                    return;
                }
                let to = match event.keystroke.key.as_str() {
                    "home" => lives.first(),
                    "end" => lives.last(),
                    _ => return,
                };
                let Some(&to) = to else {
                    return;
                };
                cx.stop_propagation();
                window.focus(&keys[to], cx);
                if let Some(press) = pressed[to].as_ref().filter(|_| !chosen[to]) {
                    press(window, cx);
                }
            })
            .when_some(self.label.clone(), |group, label| group.aria_label(label));
        for (index, option) in self.options.into_iter().enumerate() {
            let on = checks[index];
            let dead = off || option.disabled;
            let press = presses[index].clone();
            let ink = if on { p.fg } else { p.fg2 };
            let line = if on {
                crate::components::mix(
                    p.rail,
                    declarations().share("set-cat-on-border-mix"),
                    crate::components::transparent(),
                )
            } else {
                p.edge
            };
            let count_ink = if on { p.fg2 } else { p.muted };
            let radio = Radio::new(ElementId::Name(format!("{id}/{index}/radio").into()))
                .checked(on)
                .disabled(dead)
                .set_position(index + 1, count)
                .accessibility_label(option.text.clone())
                .track_focus(&handles[index])
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(d.length("set-cat-gap"))
                .px(d.length("set-cat-pad-x"))
                .rounded(d.length("set-cat-r"))
                .stack_font(&FontStack::declared(d.token("ui-font")))
                .text_size(d.length("set-text-sm"))
                .text_color(ink)
                .whitespace_nowrap()
                .h(d.length("set-cat-h"))
                .border(p.bw)
                .border_color(line)
                .bg(p.bg)
                .when(dead, |radio| {
                    radio.opacity(d.number("set-cat-disabled-opacity"))
                })
                .when(!dead, |radio| {
                    radio.hover(move |style| {
                        style.text_color(p.fg).border_color(crate::components::mix(
                            p.fg,
                            declarations().share("set-hover-edge-mix"),
                            p.edge,
                        ))
                    })
                })
                .when(on, |radio| {
                    radio
                        .bg(p.acc_soft)
                        .font_weight(self.look.weight("weight-strong"))
                })
                .when_some(option.icon, |radio, icon| {
                    radio.child(Icon::new(icon, d.length("set-menu-icon")).text_color(ink))
                })
                .child(
                    div()
                        .child(option.text.clone())
                        .test_text(option.text.clone()),
                )
                .when_some(option.count, |radio, count| {
                    radio.child(
                        div()
                            .stack_font(&FontStack::declared(d.token("ui-mono-font")))
                            .text_size(d.length("set-cat-count-size"))
                            .text_color(count_ink)
                            .child(count.to_string()),
                    )
                })
                .when_some(press.clone(), |radio, press| {
                    radio.on_change(move |_, _, window, cx| press(window, cx))
                });
            group = group.child(
                Bound::new(self.binder.clone(), self.choice.clone(), radio)
                    .item(format!("{}:{}", self.item, option.value))
                    .role("radio")
                    .text(option.text)
                    .map_press(press),
            );
        }
        Bound::new(self.binder, self.name, group)
            .item(self.item.clone())
            .role("radiogroup")
    }
}

// generated:end settingsBrowseCategory

/// browse_head draws BrowseHead, the design's .set-browse-head: three lines u-4 apart. The first holds the search field, which the
/// page owns with its input state, growing from set-browse-search-min, and the Select core.settings-tab.browse-sort Sort in
/// set-browse-sort-w, set-browse-top-gap apart; the second the chips of the categories; the third the Segmented
/// core.settings-tab.browse-maker Maker in the box core.settings-tab.segmented, the switch core.settings-tab.browse-hide
/// Hide installed and, at the end of the line, the count line <N> items or <matched> items / <N>, set-browse-sub-gap apart
/// ([browse](../../../docs/spec/settings.md#browse)).
pub fn browse_head(
    binder: &Rc<Binder>,
    look: &Look,
    search: impl IntoElement,
    head: BrowseHead,
) -> impl IntoElement {
    let option = |value: &str, text: &str| controls::SelectOption {
        value: value.to_string().into(),
        text: text.to_string().into(),
        hint: None,
    };
    let choice = |value: &str, text: &str| controls::Choice {
        value: value.to_string().into(),
        text: text.to_string().into(),
        icon: None,
        count: None,
        disabled: false,
    };
    let count = match head.matched {
        Some(matched) => format!("{matched}개 / {}", head.total),
        None => format!("{}개", head.total),
    };
    SettingsBrowseHead::new(look.unframed())
        .child(
            SettingsBrowseTop::new(look.unframed())
                .child(SettingsBrowseSearch::new(look.unframed()).child(search))
                .child(
                    SettingsBrowseSort::new(look.unframed()).child(
                        controls::ControlsSelect::new(
                            binder,
                            "core.settings-tab.browse-sort",
                            "core.settings-tab.browse-sort",
                            "core.settings-tab.select-value",
                            vec![
                                option("installs", "설치 많은 순"),
                                option("updated", "최근 업데이트 순"),
                                option("name", "이름 순"),
                            ],
                            look.unframed(),
                        )
                        .item("browse-sort")
                        .now(head.sort)
                        .label("정렬")
                        .on_choose(controls::choosing(head.on_sort)),
                    ),
                ),
        )
        .child(
            SettingsBrowseCategory::new(
                binder,
                "core.settings-tab.browse-categories",
                "core.settings-tab.browse-category",
                head.categories,
                look.unframed(),
            )
            .item("browse-category")
            .now(head.category)
            .label("분류")
            .on_choose(controls::choosing(head.on_category)),
        )
        .child(
            SettingsBrowseSub::new(look.unframed())
                .child(
                    controls::ControlsSegmented::new(
                        binder,
                        "core.settings-tab.segmented",
                        "core.settings-tab.browse-maker",
                        vec![
                            choice("all", "모두"),
                            choice("official", "공식"),
                            choice("community", "커뮤니티"),
                        ],
                        look.unframed(),
                    )
                    .item("browse-maker")
                    .now(head.maker)
                    .label("만든 이")
                    .on_choose(controls::choosing(head.on_maker)),
                )
                .child(
                    controls::ControlsToggle::new(
                        binder,
                        "core.settings-tab.browse-hide",
                        "설치한 것 숨기기",
                        head.hide,
                        look.unframed(),
                    )
                    .key("hideInstalled")
                    .on_change(head.on_hide),
                )
                .child(
                    SettingsBrowseCount::new(look.unframed())
                        .child(controls::Caption::new(count, *look)),
                ),
        )
}

/// browse_more draws the button core.settings-tab.browse-more Show <next> more (sm) under the rows of Browse, which runs more
/// ([browse](../../../docs/spec/settings.md#browse)).
pub fn browse_more(binder: &Rc<Binder>, look: &Look, next: usize, more: Press) -> impl IntoElement {
    controls::ControlsButton::new(
        binder,
        "core.settings-tab.browse-more",
        format!("{next}개 더 보기"),
        "",
        "",
        None,
        false,
        false,
        false,
        "secondary",
        "sm",
        look.unframed(),
    )
    .on_press(more)
}

/// Account is one row of AccountList: the identifier, the kind value with its label, the login state (`None` while unknown), whether a login runs,
/// the day until which the login holds, the source of the account, the usage lines, the error of the last status run, which the page
/// draws through the error display path, and the handlers of its buttons.
pub struct Account {
    id: SharedString,
    kind: SharedString,
    kind_label: SharedString,
    login: Option<bool>,
    running: bool,
    until: Option<SharedString>,
    source: Option<SharedString>,
    usage: Vec<SharedString>,
    error: Option<AnyElement>,
    provided: Option<Provided>,
    on_login: Press,
    on_cancel: Press,
    on_logout: Press,
    on_remove: Press,
}

/// Provided is what the row of an account of a custom provider draws in place of its login: whether the keychain holds its key (None
/// before the first read), its masked key field with the handlers of Set and Clear, the rows of its model mapping and the handler of the add model
/// button ([plugin page](../../../docs/spec/plugins.md#model-mapping)).
pub struct Provided {
    pub key: Option<bool>,
    pub field: AnyElement,
    pub on_set: Press,
    pub on_clear: Press,
    pub models: Vec<ModelRow>,
    pub on_add: Press,
}

/// ModelRow is one row of a model mapping: its row number from 1, its alias control (a select or a field), its model field, the handler
/// of its remove button and the error line under it.
pub struct ModelRow {
    pub row: usize,
    pub alias: AnyElement,
    pub model: AnyElement,
    pub on_remove: Press,
    pub error: Option<AnyElement>,
}

impl Account {
    /// new returns the row of the account id of the kind value kind with the label kind_label in the login state login, whose
    /// buttons run on_login, on_cancel, on_logout and on_remove.
    pub fn new(
        id: impl Into<SharedString>,
        (kind, kind_label): (impl Into<SharedString>, impl Into<SharedString>),
        login: Option<bool>,
        on_login: Press,
        on_cancel: Press,
        on_logout: Press,
        on_remove: Press,
    ) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            kind_label: kind_label.into(),
            login,
            running: false,
            until: None,
            source: None,
            usage: Vec::new(),
            error: None,
            provided: None,
            on_login,
            on_cancel,
            on_logout,
            on_remove,
        }
    }

    /// running marks the login of the account as running.
    pub fn running(mut self) -> Self {
        self.running = true;
        self
    }

    /// until shows the line until <day> while the account is logged in.
    pub fn until(mut self, day: impl Into<SharedString>) -> Self {
        self.until = Some(day.into());
        self
    }

    /// source shows the source line of the account, the element core.settings-tab.account-source.
    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// usage adds a usage line.
    pub fn usage(mut self, line: impl Into<SharedString>) -> Self {
        self.usage.push(line.into());
        self
    }

    /// error shows the error of the last status run, drawn by the error display path, under the head.
    pub fn error(mut self, error: impl IntoElement) -> Self {
        self.error = Some(error.into_any_element());
        self
    }

    /// provided makes the row the row of an account of a custom provider, which shows its key and its model mapping in place of its login.
    pub fn provided(mut self, provided: Provided) -> Self {
        self.provided = Some(provided);
        self
    }
}

/// provider_parts draws the key and the model mapping of an account of a custom provider: the generated SettingsAccountKey with the
/// masked field and the buttons Set (primary, sm, core.settings-tab.account-key-set) and Clear (sm, core.settings-tab.account-key-clear),
/// then the generated SettingsAccountModels with one generated SettingsAccountModel per row (core.settings-tab.account-model, item the row
/// number), whose alias stands in SettingsAccountKindBox, then its model field and its icon-only ghost close button titled the remove label of row n
/// (core.settings-tab.account-model-remove), each followed by its error line, and last the add model button (sm, icon settings-plus,
/// core.settings-tab.account-model-add) ([plugin page](../../../docs/spec/plugins.md#model-mapping)).
fn provider_parts(
    binder: &Rc<Binder>,
    look: &Look,
    id: &SharedString,
    provided: Provided,
) -> (AnyElement, AnyElement) {
    let frame = look.unframed();
    let button = |name: &str, label: String, item: SharedString, icon: Option<&str>, variant: &str| {
        controls::ControlsButton::new(
            binder,
            name,
            label,
            item,
            "",
            icon.map(SharedString::from),
            false,
            false,
            false,
            variant.to_string(),
            "sm",
            look.unframed(),
        )
    };
    let key = SettingsAccountKey::new(frame)
        .part(provided.field)
        .part(
            button("core.settings-tab.account-key-set", "설정".into(), id.clone(), None, "primary")
                .on_press(provided.on_set),
        )
        .part(
            button("core.settings-tab.account-key-clear", "지우기".into(), id.clone(), None, "secondary")
                .on_press(provided.on_clear),
        );
    let mut models = SettingsAccountModels::new(frame);
    for row in provided.models {
        let item: SharedString = format!("{id}:{}", row.row).into();
        let remove = controls::ControlsButton::new(
            binder,
            "core.settings-tab.account-model-remove",
            format!("{}번 줄 제거", row.row),
            item.clone(),
            "",
            Some("settings-close".into()),
            true,
            false,
            false,
            "ghost",
            "sm",
            look.unframed(),
        )
        .on_press(row.on_remove);
        models = models.part(
            SettingsAccountModel::new(
                binder,
                "core.settings-tab.account-model",
                item,
                format!("{}번 줄", row.row),
                frame,
            )
            .part(SettingsAccountKindBox::new(frame).part(row.alias))
            .part(row.model)
            .part(remove),
        );
        models = models.children(row.error);
    }
    let models = models.part(
        button(
            "core.settings-tab.account-model-add",
            "+ 모델".into(),
            id.clone(),
            Some("settings-plus"),
            "secondary",
        )
        .on_press(provided.on_add),
    );
    (key.into_any_element(), models.into_any_element())
}

/// account_row draws one account, the design's .set-account: the element core.settings-tab.account with the role group, a column of
/// lines u-4 apart. The head holds, u-2 apart, in the UI mono font the identifier at set-text and the kind value in
/// set-account-kind-w at set-text-help in fg3 with the label of the kind as its Tooltip, and the login badge core.settings-tab.account-state: Logging in (acc) while a login runs,
/// Logged in (ok), Not logged in (neutral) or `-` (neutral) while unknown. The lines under it are until <until> while logged in, the source
/// core.settings-tab.account-source, the error and the usage lines; the buttons, u-2 apart, are Cancel
/// (core.settings-tab.account-login-cancel) while a login runs, Log in (sm, core.settings-tab.account-login) while logged out or Log out
/// (core.settings-tab.account-logout) while logged in, and the small ghost icon button core.settings-tab.account-remove Remove account <id>
/// with the icon settings-close ([plugin page](../../../docs/spec/settings.md#plugin-page)).
fn account_row(binder: &Rc<Binder>, look: &Look, account: Account) -> impl IntoElement {
    let frame = look.unframed();
    let id = account.id;
    // An account of a custom provider shows the key badge in place of the login: the key-set badge (ok) for a stored key and the no-key badge (neutral)
    // otherwise ([plugin page](../../../docs/spec/plugins.md#model-mapping)).
    let (state, tone) = match (&account.provided, account.running, account.login) {
        (Some(provided), _, _) => match provided.key {
            Some(true) => ("키 설정됨", controls::Tone::Ok),
            _ => ("키 없음", controls::Tone::Neutral),
        },
        (None, true, _) => ("로그인 중", controls::Tone::Acc),
        (None, false, Some(true)) => ("로그인됨", controls::Tone::Ok),
        (None, false, Some(false)) => ("로그인 안 됨", controls::Tone::Neutral),
        (None, false, None) => ("-", controls::Tone::Neutral),
    };
    let button = |name: &str, label: &str, size: &str, press: Press| {
        controls::ControlsButton::new(
            binder,
            name,
            label.to_string(),
            id.clone(),
            "",
            None,
            false,
            false,
            false,
            "secondary",
            size.to_string(),
            look.unframed(),
        )
        .on_press(press)
    };
    let parts = account
        .provided
        .map(|provided| provider_parts(binder, look, &id, provided));
    let session = match (account.running, account.login) {
        _ if parts.is_some() => None,
        (true, _) => Some(button(
            "core.settings-tab.account-login-cancel",
            "취소",
            "md",
            account.on_cancel,
        )),
        (false, Some(false)) => Some(button(
            "core.settings-tab.account-login",
            "로그인",
            "sm",
            account.on_login,
        )),
        (false, Some(true)) => Some(button(
            "core.settings-tab.account-logout",
            "로그아웃",
            "md",
            account.on_logout,
        )),
        (false, None) => None,
    };
    let until = account
        .until
        .filter(|_| account.login == Some(true) && !account.running);
    // The row and its parts are the generated SettingsAccount, SettingsAccountHead, SettingsAccountName, SettingsAccountKind and
    // SettingsAccountButtons.
    SettingsAccount::new(
        binder,
        "core.settings-tab.account",
        id.clone(),
        id.clone(),
        frame,
    )
    .part(
        SettingsAccountHead::new(frame)
            .part(SettingsAccountName::new(id.clone(), frame))
            .part(
                SettingsAccountKind::new(
                    binder,
                    "core.settings-tab.account-kind-value",
                    id.clone(),
                    account.kind,
                    account.kind_label,
                    frame,
                ),
            )
            .part(
                controls::Badge::new(state, tone, *look)
                    .named(binder, "core.settings-tab.account-state"),
            ),
    )
    .when_some(until, |row, until| {
        row.part(controls::Caption::new(format!("{until}까지"), *look))
    })
    .when_some(account.source, |row, source| {
        row.part(
            controls::Caption::new(source, *look).bound(binder, "core.settings-tab.account-source"),
        )
    })
    .children(account.error)
    .children(
        account
            .usage
            .into_iter()
            .map(|line| controls::Caption::new(line, *look)),
    )
    .children(parts.map(|(key, models)| [key, models]).into_iter().flatten())
    .part(
        SettingsAccountButtons::new(frame).children(session).part(
            controls::ControlsButton::new(
                binder,
                "core.settings-tab.account-remove",
                format!("{id} 계정 제거"),
                id.clone(),
                "",
                Some("settings-close".into()),
                true,
                false,
                false,
                "ghost",
                "sm",
                look.unframed(),
            )
            .on_press(account.on_remove),
        ),
    )
}

/// account_list draws AccountList, the design's .set-accounts-list: the row of each account one under another, and under them its
/// last row new, the row New account that account_new draws ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn account_list(
    binder: &Rc<Binder>,
    look: &Look,
    accounts: Vec<Account>,
    new: impl IntoElement,
) -> impl IntoElement {
    SettingsAccountList::new(look.unframed())
        .children(
            accounts
                .into_iter()
                .map(|account| account_row(binder, look, account)),
        )
        .child(new)
}

/// NewAccount is the form of a new account of AccountList: the plugin of the account, the kinds of the plugin with the chosen one and its handler, the error of
/// the typed identifier and the handler of the add, absent while the identifier is empty or refused.
pub struct NewAccount {
    pub plugin: SharedString,
    pub kinds: Vec<controls::SelectOption>,
    pub kind: SharedString,
    pub on_kind: Change<SharedString>,
    pub error: Option<SharedString>,
    pub add: Option<Press>,
    /// key is the masked key field core.settings-tab.account-new-key, shown while the select names a custom provider.
    pub key: Option<AnyElement>,
}

/// account_new draws the form of a new account, the design's .set-account--new: u-4 apart, the identifier field, which the page
/// owns with its input state, the Select core.settings-tab.account-kind in set-account-kind-w and the primary button
/// core.settings-tab.account-add Add with the icon settings-plus, disabled without its handler; then the error line of the
/// identifier ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn account_new(
    binder: &Rc<Binder>,
    look: &Look,
    id: impl IntoElement,
    form: NewAccount,
) -> impl IntoElement {
    let frame = look.unframed();
    // The error line of the identifier is keyed as mygo keys it and the page sets data-key.
    let item = format!("account-id:{}", form.plugin);
    let add = controls::ControlsButton::new(
        binder,
        "core.settings-tab.account-add",
        "추가",
        "",
        "",
        Some("settings-plus".into()),
        false,
        form.add.is_none(),
        false,
        "primary",
        "md",
        look.unframed(),
    );
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(
            SettingsAccountNew::new(frame)
                .part(div().flex().flex_col().w_full().child(id))
                .part(
                    SettingsAccountKindBox::new(frame).part(
                        controls::ControlsSelect::new(
                            binder,
                            "core.settings-tab.account-kind",
                            "core.settings-tab.account-kind",
                            "core.settings-tab.select-value",
                            form.kinds,
                            look.unframed(),
                        )
                        .item("account-kind")
                        .now(form.kind)
                        .label("종류")
                        .on_choose(controls::choosing(form.on_kind)),
                    ),
                )
                .children(form.key)
                .part(match form.add {
                    Some(press) => add.on_press(press),
                    None => add,
                }),
        )
        .when_some(form.error, |form, message| {
            form.child(field_error(binder, look, item, message))
        })
}

/// ThemeSwatch is a swatch of the Theme of the component set: the name of its theme, the colors of that theme in the color scheme of
/// the shown mode, whether its theme is the theme of the shown scope, and the handler of its press ([theme](../../../docs/spec/settings.md#theme)).
pub struct ThemeSwatch {
    pub name: SharedString,
    pub palette: Palette,
    pub on: bool,
    pub press: Press,
}

/// theme_swatches draws the Theme of the component set, the design's .c-themes: the radio group Theme whose swatches stand in as many
/// columns of at least theme-swatch-min-w as its width holds, theme-grid-gap apart, with theme-grid-margin under it. Each swatch is the
/// element core.settings-tab.theme with the role radio and the name of its theme, which runs core.settings.theme through its press
/// ([theme](../../../docs/spec/settings.md#theme)).
pub fn theme_swatches(
    binder: &Rc<Binder>,
    look: &Look,
    swatches: Vec<ThemeSwatch>,
) -> impl IntoElement {
    let swatches: Vec<AnyElement> = swatches
        .into_iter()
        .map(|swatch| theme_swatch(binder, look, swatch).into_any_element())
        .collect();
    // The swatches stand in the grid SettingsThemeGrid of the spec ([theme](../../../docs/spec/settings.md#theme)).
    RadioGroup::new("settings-tab-themes")
        .axis(Axis::Horizontal)
        .aria_label("테마")
        .w_full()
        .child(SettingsThemeGrid::new(look.unframed()).children(swatches))
}

/// SwatchColors is the color of each part of a theme swatch ([theme](../../../docs/spec/settings.md#theme),
/// `docs/spec/cases/settings-theme-swatch-tokens.json`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwatchColors {
    pub preview: gpui_kit::Rgba,
    pub preview_edge: gpui_kit::Rgba,
    pub rail: gpui_kit::Rgba,
    pub card: gpui_kit::Rgba,
    pub card_edge: gpui_kit::Rgba,
    pub dot: gpui_kit::Rgba,
    pub chosen_edge: gpui_kit::Rgba,
    pub chosen_fill: gpui_kit::Rgba,
}

/// swatch_colors gives the colors of a swatch whose theme has the palette theme in the shown scheme, in a window of the palette window:
/// the preview box in bg1 with the line edge, the rail bar, the two cards in bg2 with the line2 edge and the dot in rail, from the theme
/// of the swatch, and the edge rail and the fill acc-soft of the chosen swatch, from the theme of the window.
pub fn swatch_colors(window: &Palette, theme: &Palette) -> SwatchColors {
    SwatchColors {
        preview: theme.bg1,
        preview_edge: theme.line,
        rail: theme.rail,
        card: theme.bg2,
        card_edge: theme.line2,
        dot: theme.rail,
        chosen_edge: window.rail,
        chosen_fill: window.acc_soft,
    }
}

/// theme_swatch draws a swatch as the generated SettingsThemeSwatch of the spec, the design's .c-theme: the radio
/// core.settings-tab.theme of its theme that holds the preview SettingsThemePreview over its name, the rail bar SettingsThemeRail
/// and two SettingsThemeCard, the first with SettingsThemeDot, in the colors of swatch_colors
/// ([theme](../../../docs/spec/settings.md#theme)).
fn theme_swatch(binder: &Rc<Binder>, look: &Look, swatch: ThemeSwatch) -> impl IntoElement {
    let colors = swatch_colors(&look.palette, &swatch.palette);
    let frame = look.unframed();
    let preview = SettingsThemePreview::new(colors.preview, colors.preview_edge, frame)
        .part(SettingsThemeRail::new(colors.rail, frame))
        .part(
            SettingsThemeCard::new(colors.card, colors.card_edge, frame)
                .part(SettingsThemeDot::new(colors.dot, frame)),
        )
        .part(SettingsThemeCard::new(colors.card, colors.card_edge, frame));
    let item = format!("theme:{}", swatch.name);
    // A press of a swatch runs core.settings.theme, which its element states; the press of the shell states the params of the theme and
    // the scope with it ([theme](../../../docs/spec/settings.md#theme)).
    let command = Command::new("core.settings.theme", serde_json::Value::Null);
    SettingsThemeSwatch::new(
        binder,
        "core.settings-tab.theme",
        swatch.name,
        item,
        swatch.on,
        false,
        frame,
    )
    .command(command)
    .on_press(swatch.press)
    .children(preview)
}

/// page_column draws the sections of a page in the pane, one under the other across its width.
pub fn page_column(sections: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    div().flex().flex_col().w_full().children(sections)
}

// generated:begin settingsMenuDot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsMenuDot is the ok dot at the end of a menu item of an enabled plugin, recorded as the element of its name with the role img and
/// its label.
#[derive(IntoElement)]
pub struct SettingsMenuDot {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    look: FrameLook,
}

impl SettingsMenuDot {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            look: look.unframed(),
        }
    }
}

impl RenderOnce for SettingsMenuDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = self.look.palette.ok;
        let diameter = self.look.step("u-3");
        let id = ElementId::Name(self.name.clone());
        let dot = crate::components::accessible(div().id(id), "img", self.label.clone())
            .flex_none()
            .size(diameter)
            .rounded_full()
            .bg(fill)
            .tipped(self.label.clone(), self.look.look());
        Bound::new(self.binder, self.name, dot)
            .role("img")
            .text(self.label)
    }
}

// generated:end settingsMenuDot
// generated:begin settingsBackLink by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBackLink is the back link above the title of a plugin page, the arrow and the name of the page it returns to in the accent,
/// underlined under the pointer (.vs-link, .bl-back), showing label in the color rail, which the hover draws underlines it. It is the
/// element of its name with the role button.
#[derive(IntoElement)]
pub struct SettingsBackLink {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    icon: SharedString,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl SettingsBackLink {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            icon: icon.into(),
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

impl SettingsBackLink {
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
        let color = self.look.palette.rail;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(self.look.step("u-4"))
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.rail)
            .pt(declarations().length("set-back-pad-y"))
            .pb(declarations().length("set-back-pad-y"))
            .mb(declarations().length("set-back-space"))
            .hover(move |style| style.underline())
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
                    declarations().length("set-menu-icon"),
                )
                .text_color(color)
                .drawn("design"),
            )
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("set-text-sm"))
                    .letter_spacing(
                        declarations().length("set-text-sm")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text-sm")))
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

impl RenderOnce for SettingsBackLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end settingsBackLink
// generated:begin settingsMenu by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsMenu is the side menu of the settings tab (.c-nav): the search field on top, then the label and the items of each group, in one
/// column that scrolls: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsMenu {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    scroll: Option<gpui_kit::ScrollHandle>,
}

impl SettingsMenu {
    /// new returns the side menu of the settings tab (.c-nav): the search field on top, then the label and the items of each group, in one column that scrolls.
    pub fn new(look: FrameLook) -> Self {
        Self {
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

impl ParentElement for SettingsMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsMenu {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .id("settingsMenu")
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .when_some(self.scroll.clone(), |row, scroll| row.track_scroll(&scroll))
            .gap(self.look.length("set-menu-gap"))
            .pt(self.look.length("set-menu-pad-y"))
            .pr(self.look.length("set-menu-pad-x"))
            .pb(self.look.length("set-menu-pad-y"))
            .pl(self.look.length("set-menu-pad-x"))
            .w(self.look.length("set-menu-w"))
            .bg(p.card)
            .border_r(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end settingsMenu
// generated:begin settingsMenuItem by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsMenuItem is one item of the settings menu (.c-nav-i): its icon, its page name and its end, a badge, a count or a dot; on bg4 in
/// fg under the pointer and bold in fg on acc-soft while it is the shown page, showing label in the color fg2, which the hover draws in fg
/// and the background in bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct SettingsMenuItem {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    icon: SharedString,
    selected: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    end: Vec<gpui_kit::AnyElement>,
}

impl SettingsMenuItem {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        selected: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            icon: icon.into(),
            selected,
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            end: Vec::new(),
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

    /// end adds part as the next part of the end of the item, after its text.
    pub fn end(mut self, part: impl IntoElement) -> Self {
        self.end.push(part.into_any_element());
        self
    }
}

impl SettingsMenuItem {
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
        let hover_background = self.look.palette.bg4;
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/hover", self.name).into()),
            window,
            cx,
        );
        let hover = hovered && !self.selected;
        let mut color = self.look.palette.fg2;
        if self.selected {
            color = self.look.palette.fg;
        }
        if hover {
            color = self.look.palette.fg;
        }
        let icon_hover = (!self.selected).then_some(fg);
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .on_hover(on_hover)
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-4"))
            .group("settingsMenuItem")
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .text_color(self.look.palette.fg2)
            .pr(self.look.step("u-4"))
            .pl(declarations().length("set-menu-item-pad-start"))
            .w_full()
            .rounded(declarations().length("set-r"))
            .h(declarations().length("set-menu-item-h"))
            .when(!self.selected, |button| {
                button.hover(move |style| style.text_color(fg).bg(hover_background))
            })
            .when(self.selected, |button| {
                button
                    .text_color(self.look.palette.fg)
                    .bg(self.look.palette.acc_soft)
                    .font_weight(self.look.weight("weight-strong"))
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
                    declarations().length("set-menu-icon"),
                )
                .text_color(color)
                .drawn("design")
                .when_some(icon_hover, |icon, hover| {
                    icon.group_hover("settingsMenuItem", move |style| style.text_color(hover))
                }),
            )
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("set-text"))
                    .letter_spacing(
                        declarations().length("set-text")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text")))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            )
            .child(div().ml_auto().flex().items_center().children(self.end));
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

impl RenderOnce for SettingsMenuItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end settingsMenuItem
// generated:begin settingsTab by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsTab is the settings tab surface: the menu column and the main column side by side on bg1, in the UI font at set-text and the
/// line height of the chrome: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsTab {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsTab {
    /// new returns the settings tab surface: the menu column and the main column side by side on bg1, in the UI font at set-text and the line height of the chrome.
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

impl ParentElement for SettingsTab {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsTab {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .h_full()
            .relative()
            .overflow_hidden()
            .w_full()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .bg(p.bg1)
            .text_size(self.look.length("set-text"))
            .line_height(gpui_kit::relative(d.number("line-height")))
            .text_color(p.fg)
            .children(self.children)
    }
}

// generated:end settingsTab

// generated:begin settingsSurface by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSurface is the surface of the form components in a document of its own, such as a view: a column of the text color, font, size
/// and line height of the settings tab, the container of its rows, in border boxes and whole words: a row of no element name. Its children
/// are its items.
#[derive(IntoElement)]
pub struct SettingsSurface {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsSurface {
    /// new returns the surface of the form components in a document of its own, such as a view: a column of the text color, font, size and line height of the settings tab, the container of its rows, in border boxes and whole words.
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

impl ParentElement for SettingsSurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSurface {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .text_size(self.look.length("set-text"))
            .line_height(gpui_kit::relative(d.number("line-height")))
            .word_break_keep_all()
            .text_color(p.fg)
            .children(self.children)
    }
}

// generated:end settingsSurface

// generated:begin settingsMain by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsMain is the main column beside the menu of the settings tab (.c-main): the page head, the pane and the foot, one under the other
/// in the room beside the menu and the height of the tab: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsMain {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsMain {
    /// new returns the main column beside the menu of the settings tab (.c-main): the page head, the pane and the foot, one under the other in the room beside the menu and the height of the tab.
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

impl ParentElement for SettingsMain {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsMain {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .h_full()
            .children(self.children)
    }
}

// generated:end settingsMain
// generated:begin settingsBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBody is the pane of the settings tab (.c-scroll): the sections of the page or the search result in one column that takes the
/// room between the head and the foot and scrolls them: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBody {
    position: gpui_kit::ScrollHandle,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBody {
    /// new returns the pane of the settings tab (.c-scroll): the sections of the page or the search result in one column that takes the room between the head and the foot and scrolls them.
    pub fn new(position: &gpui_kit::ScrollHandle, look: FrameLook) -> Self {
        Self {
            position: position.clone(),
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

impl ParentElement for SettingsBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .relative()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .id("settingsBody")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.position)
                    .flex()
                    .flex_col()
                    .pt(self.look.step("u-8"))
                    .pr(self.look.length("set-pad-x"))
                    .pb(self.look.length("set-pane-pad-b"))
                    .pl(self.look.length("set-pad-x"))
                    .children(self.children),
            )
            .child(gpui_kit::base::Scrollbar::vertical(&self.position))
    }
}

// generated:end settingsBody
// generated:begin settingsPluginHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginHead is the head of a plugin row (.c-lab-row): the name line, the meta line and the line of its operation, one under the
/// other in the room beside the Mark: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginHead {
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginHead {
    /// new returns the head of a plugin row (.c-lab-row): the name line, the meta line and the line of its operation, one under the other in the room beside the Mark.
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

impl ParentElement for SettingsPluginHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end settingsPluginHead
// generated:begin settingsPluginLab by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPluginLab is the name line of a plugin row (.c-lab): the name and the badges on lines that wrap: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsPluginLab {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPluginLab {
    /// new returns the name line of a plugin row (.c-lab): the name and the badges on lines that wrap.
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

impl ParentElement for SettingsPluginLab {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPluginLab {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .min_h(self.look.length("set-plugin-lab-min-h"))
            .gap(self.look.length("set-plugin-lab-gap"))
            .children(self.children)
    }
}

// generated:end settingsPluginLab
// generated:begin settingsStatusList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsStatusList is the box of the rows of a Status (.integ-list): its rows one under the other, the rule line between two, in the
/// rule border and the set-status-r corner that clips them: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsStatusList {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl SettingsStatusList {
    /// new returns the box of the rows of a Status (.integ-list): its rows one under the other, the rule line between two, in the rule border and the set-status-r corner that clips them.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsStatusList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsStatusList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "list", self.label.clone())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .w_full()
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.rule)
            .rounded(self.look.length("set-status-r"))
            .children(self.children.into_iter().enumerate().map(|(at, child)| {
                div()
                    .flex()
                    .flex_col()
                    .when(at > 0, |cell| cell.border_t(p.bw).border_color(p.rule))
                    .child(child)
            }))
    }
}

// generated:end settingsStatusList
// generated:begin settingsStatusRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsStatusRow is one row of a Status (.integ-row): the badge column set-status-badge-w wide, the label over the path in the mono
/// font, which take the rest of the line, and the action, the parts of the caller, at its end, on the background color; the path is the
/// tooltip of the row: a row in bg, recorded as the element of its name keyed by its item with the role listitem and the label title. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsStatusRow {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    title: SharedString,
    path: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    badge: Vec<gpui_kit::AnyElement>,
}

impl SettingsStatusRow {
    /// new returns one row of a Status (.integ-row): the badge column set-status-badge-w wide, the label over the path in the mono font, which take the rest of the line, and the action, the parts of the caller, at its end, on the background color; the path is the tooltip of the row of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        title: impl Into<SharedString>,
        path: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            title: title.into(),
            path: path.into(),
            look: look.unframed(),
            children: Vec::new(),
            badge: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// badge adds part as the next part of the badge of the row.
    pub fn badge(mut self, part: impl IntoElement) -> Self {
        self.badge.push(part.into_any_element());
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

impl ParentElement for SettingsStatusRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsStatusRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "listitem", self.title.clone())
            .flex()
            .items_center()
            .gap(self.look.length("set-slider-gap"))
            .pt(self.look.length("set-status-pad-y"))
            .pr(self.look.length("set-input-pad"))
            .pb(self.look.length("set-status-pad-y"))
            .pl(self.look.length("set-input-pad"))
            .w_full()
            .bg(p.bg)
            .when(!self.path.is_empty(), |row| {
                row.tipped(self.path.clone(), self.look.look())
            })
            .child(
                div()
                    .flex()
                    .w(self.look.length("set-status-badge-w"))
                    .flex_none()
                    .children(self.badge),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_col()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .child(
                        div()
                            .stack_font(&FontStack::declared(declarations().token("ui-font")))
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(declarations().length("set-text"))
                            .letter_spacing(
                                declarations().length("set-text")
                                    * declarations().unit("letter-spacing", "em"),
                            )
                            .line_height(self.look.line(declarations().length("set-text")))
                            .font_weight(FontWeight(declarations().number("set-row-name-weight")))
                            .text_color(self.look.palette.fg)
                            .child(self.title.clone())
                            .test_text(self.title.clone()),
                    )
                    .child(
                        div()
                            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(declarations().length("set-text-xs"))
                            .letter_spacing(
                                declarations().length("set-text-xs")
                                    * declarations().unit("letter-spacing", "em"),
                            )
                            .line_height(self.look.line(declarations().length("set-text-xs")))
                            .font_weight(self.look.weight("weight-regular"))
                            .text_color(self.look.palette.muted)
                            .child(self.path.clone())
                            .test_text(self.path.clone()),
                    ),
            )
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("listitem")
            .text(self.title)
    }
}

// generated:end settingsStatusRow
// generated:begin settingsOrderRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsOrderRow is one row of an Order (.c-order-row): its top rule line of topLine inside its height, none on the first row, its
/// number in the mono font, its label that fills the row with its marks, its buttons up and down side by side, and the further controls of
/// the caller, u-4 apart: a row whose top line has the width top_line, recorded as the element of its name keyed by its item with the role
/// listitem and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsOrderRow {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    number: SharedString,
    label: SharedString,
    top_line: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    marks: Vec<gpui_kit::AnyElement>,
    moves: Vec<gpui_kit::AnyElement>,
}

impl SettingsOrderRow {
    /// new returns one row of an Order (.c-order-row): its top rule line of topLine inside its height, none on the first row, its number in the mono font, its label that fills the row with its marks, its buttons up and down side by side, and the further controls of the caller, u-4 apart of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        number: impl Into<SharedString>,
        label: impl Into<SharedString>,
        top_line: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            number: number.into(),
            label: label.into(),
            top_line,
            look: look.unframed(),
            children: Vec::new(),
            marks: Vec::new(),
            moves: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// marks adds part as the next part of the marks of the row.
    pub fn marks(mut self, part: impl IntoElement) -> Self {
        self.marks.push(part.into_any_element());
        self
    }

    /// moves adds part as the next part of the moves of the row.
    pub fn moves(mut self, part: impl IntoElement) -> Self {
        self.moves.push(part.into_any_element());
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

impl ParentElement for SettingsOrderRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsOrderRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "listitem", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .h(self.look.length("set-order-row-h"))
            .gap(self.look.step("u-4"))
            .pr(self.look.length("set-order-pad-end"))
            .pl(self.look.length("set-order-pad-start"))
            .w_full()
            .border_t(self.top_line)
            .border_color(p.rule)
            .child(
                div()
                    .flex()
                    .w(self.look.length("set-order-n"))
                    .flex_none()
                    .child(
                        div()
                            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_size(declarations().length("set-text-xs"))
                            .letter_spacing(
                                declarations().length("set-text-xs")
                                    * declarations().unit("letter-spacing", "em"),
                            )
                            .line_height(self.look.line(declarations().length("set-text-xs")))
                            .font_weight(self.look.weight("weight-regular"))
                            .text_color(self.look.palette.muted)
                            .w_full()
                            .child(self.number.clone())
                            .test_text(self.number.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .items_center()
                    .gap(self.look.step("u-2"))
                    .child(
                        div()
                            .stack_font(&FontStack::declared(declarations().token("ui-font")))
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(declarations().length("set-text"))
                            .letter_spacing(
                                declarations().length("set-text")
                                    * declarations().unit("letter-spacing", "em"),
                            )
                            .line_height(self.look.line(declarations().length("set-text")))
                            .font_weight(self.look.weight("weight-regular"))
                            .text_color(self.look.palette.fg)
                            .child(self.label.clone())
                            .test_text(self.label.clone()),
                    )
                    .children(self.marks),
            )
            .child(div().flex().flex_none().children(self.moves))
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("listitem")
            .text(self.label)
    }
}

// generated:end settingsOrderRow
// generated:begin settingsOrderList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsOrderList is the box of the rows of an Order (.c-order): its rows one under the other in the edge border and the set-r corner on
/// the background color, each row after the first with its own top rule line: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsOrderList {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl SettingsOrderList {
    /// new returns the box of the rows of an Order (.c-order): its rows one under the other in the edge border and the set-r corner on the background color, each row after the first with its own top rule line.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsOrderList {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsOrderList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "list", self.label.clone())
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .w_full()
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r"))
            .children(self.children)
    }
}

// generated:end settingsOrderList
// generated:begin settingsOrderBlock by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsOrderBlock is the block of an Order (.set-order-block): the box of the rows over the line under it, such as the shortcut line,
/// u-4 apart: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsOrderBlock {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsOrderBlock {
    /// new returns the block of an Order (.set-order-block): the box of the rows over the line under it, such as the shortcut line, u-4 apart.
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

impl ParentElement for SettingsOrderBlock {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsOrderBlock {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-4"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsOrderBlock
// generated:begin settingsFold by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFold is the head of a folding section (.set-fold): the chevron that turns down while the box shows, the title on one line, and
/// at its end the summary while the box is folded and the end parts, showing label in the color fg, which the hover draws the background in
/// bg4. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct SettingsFold {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    chevron: SharedString,
    summary: SharedString,
    expanded: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    end: Vec<gpui_kit::AnyElement>,
}

impl SettingsFold {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        chevron: impl Into<SharedString>,
        summary: impl Into<SharedString>,
        expanded: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            chevron: chevron.into(),
            summary: summary.into(),
            expanded,
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            end: Vec::new(),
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

    /// end adds part as the next part of the end of the item, after its text.
    pub fn end(mut self, part: impl IntoElement) -> Self {
        self.end.push(part.into_any_element());
        self
    }
}

impl SettingsFold {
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
        let hover_background = self.look.palette.bg4;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_expanded(self.expanded)
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(self.look.step("u-2"))
            .stack_font(&FontStack::declared(declarations().token("ui-font")))
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.look.palette.fg)
            .pr(self.look.step("u-4"))
            .pl(declarations().length("set-grp-indent"))
            .w_full()
            .rounded(declarations().length("set-r"))
            .h(declarations().length("field-h"))
            .hover(move |style| style.bg(hover_background))
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(
                crate::components::Icon::new(
                    self.chevron.clone(),
                    declarations().length("set-menu-icon"),
                )
                .text_color(self.look.palette.muted)
                .drawn("icon")
                .turned(self.expanded, 90.),
            )
            .child(
                div()
                    .stack_font(&FontStack::declared(declarations().token("ui-font")))
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(declarations().length("set-text-sm"))
                    .letter_spacing(
                        declarations().length("set-text-sm")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text-sm")))
                    .font_weight(FontWeight(declarations().number("set-grp-t-weight")))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            )
            .child(
                div()
                    .ml_auto()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(self.look.step("u-4"))
                    .when(!self.expanded && !self.summary.is_empty(), |row| {
                        row.child(
                            div()
                                .stack_font(&FontStack::declared(declarations().token("ui-font")))
                                .flex_none()
                                .whitespace_nowrap()
                                .text_size(declarations().length("set-text-help"))
                                .font_weight(self.look.weight("weight-regular"))
                                .text_color(self.look.palette.muted)
                                .child(self.summary.clone()),
                        )
                    })
                    .children(self.end),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .expanded(self.expanded)
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for SettingsFold {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end settingsFold

// generated:begin settingsSection by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsSection is a section of a settings page (.c-grp): the title or the fold head, the description, the parts before the box, the box
/// of its rows and the parts after it, set-grp-gap above the next section; a group named after its title: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct SettingsSection {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl SettingsSection {
    /// new returns a section of a settings page (.c-grp): the title or the fold head, the description, the parts before the box, the box of its rows and the parts after it, set-grp-gap above the next section; a group named after its title.
    pub fn new(label: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            label: label.into(),
            look: look.unframed(),
            children: Vec::new(),
            key: None,
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// keyed keys the row by key in place of its label, so two rows of one label are two elements.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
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

impl ParentElement for SettingsSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsSection {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .flex_col()
            .mb(self.look.length("set-grp-gap"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsSection

// generated:begin settingsFoldTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFoldTitle is the title heading of a folding section, which holds its fold head across the section from its start
/// (.set-group__name--fold): a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsFoldTitle {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsFoldTitle {
    /// new returns the title heading of a folding section, which holds its fold head across the section from its start (.set-group__name--fold).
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

impl ParentElement for SettingsFoldTitle {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsFoldTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        crate::components::accessible(
            div().id(ElementId::Name("settingsFoldTitle".into())),
            "heading",
            SharedString::default(),
        )
        .aria_level(3)
        .flex()
        .flex_col()
        .pb(self.look.length("set-grp-t-gap"))
        .w_full()
        .children(self.children)
    }
}

// generated:end settingsFoldTitle

// generated:begin settingsFoldBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsFoldBox is the holder of the box of a folding section, which shows while the section is open and takes no place while it is
/// folded (.set-group[data-folded="true"] > .set-box): a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsFoldBox {
    open: bool,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsFoldBox {
    /// new returns the holder of the box of a folding section, which shows while the section is open and takes no place while it is folded (.set-group[data-folded="true"] > .set-box).
    pub fn new(open: bool, _look: FrameLook) -> Self {
        Self {
            open,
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

impl ParentElement for SettingsFoldBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsFoldBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .when(!(self.open), |row| row.absolute().w_0().overflow_hidden())
            .children(self.children)
    }
}

// generated:end settingsFoldBox
// generated:begin settingsPageHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsPageHead is the page head: title block (back link, title, description) and the side block (scope control or badge, folder
/// caption), ruled below: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsPageHead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsPageHead {
    /// new returns the page head: title block (back link, title, description) and the side block (scope control or badge, folder caption), ruled below.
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

impl ParentElement for SettingsPageHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsPageHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_start()
            .justify_between()
            .flex_none()
            .flex_wrap()
            .gap(self.look.step("u-8"))
            .pt(self.look.step("u-8"))
            .pr(self.look.length("set-pad-x"))
            .pb(self.look.length("set-head-pad-b"))
            .pl(self.look.length("set-pad-x"))
            .border_b(p.bw)
            .border_color(p.rule)
            .children(self.children)
    }
}

// generated:end settingsPageHead

// generated:begin settingsRowPad by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsRowPad is the line of a row of its own kind in the box of its section (.c-row in .c-card), such as a caption row, a list row or
/// a plugin card: the row inside the padding of a row, which a narrow box makes smaller; settingsRow and settingsRowWide carry this padding
/// themselves; a sub row of its own kind starts set-row-sub-pad inside the box: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsRowPad {
    sub: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    place: SharedString,
}

impl SettingsRowPad {
    /// new returns the line of a row of its own kind in the box of its section (.c-row in .c-card), such as a caption row, a list row or a plugin card: the row inside the padding of a row, which a narrow box makes smaller; settingsRow and settingsRowWide carry this padding themselves; a sub row of its own kind starts set-row-sub-pad inside the box.
    pub fn new(place: impl Into<SharedString>, sub: bool, look: FrameLook) -> Self {
        Self {
            sub,
            look: look.unframed(),
            children: Vec::new(),
            place: place.into(),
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

impl ParentElement for SettingsRowPad {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsRowPad {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [
            self.look.step("bp-row-narrow"),
            self.look.step("bp-row-stack"),
        ];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("settingsRowPad.below.{}", self.place).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        div()
            .flex()
            .flex_col()
            .pt(self.look.length("set-row-pad-y"))
            .pr(self.look.length("set-row-pad-x"))
            .pb(self.look.length("set-row-pad-y"))
            .pl(self.look.length("set-row-pad-x"))
            .w_full()
            .when(below == 2, |row| row.pt(self.look.step("u-4")))
            .when(below == 2, |row| row.pr(self.look.step("u-6")))
            .when(below == 2, |row| row.pb(self.look.step("u-4")))
            .when(below == 2, |row| row.pl(self.look.step("u-6")))
            .when(below == 1, |row| row.pt(self.look.step("u-2")))
            .when(below == 1, |row| row.pr(self.look.step("u-6")))
            .when(below == 1, |row| row.pb(self.look.step("u-2")))
            .when(below == 1, |row| row.pl(self.look.step("u-6")))
            .when(self.sub, |row| row.pl(self.look.length("set-row-sub-pad")))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(self.children)
    }
}

// generated:end settingsRowPad

// generated:begin settingsRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsRow is a settings row (.c-row): the label area, the name with its description or settingsRowLead, and the control column
/// set-control-w wide at its end (.c-ctl), with the control and the scope marks that wrap at its end; a narrow row gives its label a share
/// of the row and its control the rest, and a narrower one stacks them; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at
/// every width; the row carries the padding of .c-row, so the width of its box decides both its layout and its padding: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsRow {
    sub: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    label: Vec<gpui_kit::AnyElement>,
    control: Vec<gpui_kit::AnyElement>,
    place: SharedString,
}

impl SettingsRow {
    /// new returns a settings row (.c-row): the label area, the name with its description or settingsRowLead, and the control column set-control-w wide at its end (.c-ctl), with the control and the scope marks that wrap at its end; a narrow row gives its label a share of the row and its control the rest, and a narrower one stacks them; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at every width; the row carries the padding of .c-row, so the width of its box decides both its layout and its padding.
    pub fn new(place: impl Into<SharedString>, sub: bool, look: FrameLook) -> Self {
        Self {
            sub,
            look: look.unframed(),
            children: Vec::new(),
            label: Vec::new(),
            control: Vec::new(),
            place: place.into(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// label adds part as the next part of the label of the row.
    pub fn label(mut self, part: impl IntoElement) -> Self {
        self.label.push(part.into_any_element());
        self
    }

    /// control adds part as the next part of the control of the row.
    pub fn control(mut self, part: impl IntoElement) -> Self {
        self.control.push(part.into_any_element());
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

impl ParentElement for SettingsRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [
            self.look.step("bp-row-narrow"),
            self.look.step("bp-row-stack"),
        ];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("settingsRow.below.{}", self.place).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        div()
            .flex()
            .items_center()
            .min_h(self.look.length("set-row-h"))
            .gap(self.look.length("set-row-gap"))
            .pt(self.look.length("set-row-pad-y"))
            .pr(self.look.length("set-row-pad-x"))
            .pb(self.look.length("set-row-pad-y"))
            .pl(self.look.length("set-row-pad-x"))
            .w_full()
            .when(below == 2, |row| row.flex_col())
            .when(below == 2, |row| row.items_stretch())
            .when(below == 2, |row| row.gap(self.look.step("u-2")))
            .when(below == 2, |row| row.pt(self.look.step("u-4")))
            .when(below == 2, |row| row.pr(self.look.step("u-6")))
            .when(below == 2, |row| row.pb(self.look.step("u-4")))
            .when(below == 2, |row| row.pl(self.look.step("u-6")))
            .when(below == 2, |row| row.min_h(gpui_kit::px(0.)))
            .when(below == 1, |row| row.gap(self.look.step("u-6")))
            .when(below == 1, |row| row.pt(self.look.step("u-2")))
            .when(below == 1, |row| row.pr(self.look.step("u-6")))
            .when(below == 1, |row| row.pb(self.look.step("u-2")))
            .when(below == 1, |row| row.pl(self.look.step("u-6")))
            .when(below == 1, |row| row.min_h(gpui_kit::px(0.)))
            .when(self.sub, |row| row.pl(self.look.length("set-row-sub-pad")))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .gap(self.look.step("u-2"))
                    .when(below == 2, |row| row.flex_none())
                    .when(below == 1, |row| row.flex_none())
                    .when(below == 1, |row| {
                        row.max_w(gpui_kit::relative(
                            declarations().share("set-row-label-max"),
                        ))
                    })
                    .children(self.label),
            )
            .child(
                div()
                    .flex()
                    .w(self.look.length("set-control-w"))
                    .flex_none()
                    .items_center()
                    .justify_end()
                    .flex_wrap()
                    .gap(self.look.step("u-4"))
                    .when(below == 2, |row| row.justify_start())
                    .when(below == 2, |row| row.flex_none())
                    .when(below == 2, |row| row.w_full())
                    .when(below == 2, |row| row.min_h(gpui_kit::px(0.)))
                    .when(below == 1, |row| row.justify_start())
                    .when(below == 1, |row| row.flex_grow(1.))
                    .when(below == 1, |row| row.flex_shrink(1.))
                    .when(below == 1, |row| row.flex_basis(gpui_kit::px(0.)))
                    .when(below == 1, |row| row.min_w_0())
                    .when(below == 1, |row| row.min_h(self.look.length("field-h")))
                    .children(self.control),
            )
            .children(self.children)
    }
}

// generated:end settingsRow

// generated:begin settingsRowLead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsRowLead is the label area of a row that leads with a mark (.c-l): the mark, then the name with its description, set-lead-gap
/// apart: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsRowLead {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    lead: Vec<gpui_kit::AnyElement>,
    label: Vec<gpui_kit::AnyElement>,
}

impl SettingsRowLead {
    /// new returns the label area of a row that leads with a mark (.c-l): the mark, then the name with its description, set-lead-gap apart.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
            lead: Vec::new(),
            label: Vec::new(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// lead adds part as the next part of the lead of the row.
    pub fn lead(mut self, part: impl IntoElement) -> Self {
        self.lead.push(part.into_any_element());
        self
    }

    /// label adds part as the next part of the label of the row.
    pub fn label(mut self, part: impl IntoElement) -> Self {
        self.label.push(part.into_any_element());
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

impl ParentElement for SettingsRowLead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsRowLead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("set-lead-gap"))
            .w_full()
            .child(div().flex().flex_none().items_center().children(self.lead))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow(1.)
                    .flex_basis(gpui_kit::px(0.))
                    .min_w_0()
                    .min_h_0()
                    .gap(self.look.step("u-2"))
                    .children(self.label),
            )
            .children(self.children)
    }
}

// generated:end settingsRowLead

// generated:begin settingsRowWide by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsRowWide is a wide settings row (.c-row.wide): the name with its description over the control, which takes the whole row, and the
/// scope marks that wrap after it; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at every width; the row carries the padding
/// of .c-row, so the width of its box decides both its layout and its padding: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsRowWide {
    sub: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    label: Vec<gpui_kit::AnyElement>,
    control: Vec<gpui_kit::AnyElement>,
    marks: Vec<gpui_kit::AnyElement>,
    place: SharedString,
}

impl SettingsRowWide {
    /// new returns a wide settings row (.c-row.wide): the name with its description over the control, which takes the whole row, and the scope marks that wrap after it; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at every width; the row carries the padding of .c-row, so the width of its box decides both its layout and its padding.
    pub fn new(place: impl Into<SharedString>, sub: bool, look: FrameLook) -> Self {
        Self {
            sub,
            look: look.unframed(),
            children: Vec::new(),
            label: Vec::new(),
            control: Vec::new(),
            marks: Vec::new(),
            place: place.into(),
        }
    }

    /// part adds part, an item, as its next child: a page composes the row through it, because a page names no trait that adds a
    /// child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// label adds part as the next part of the label of the row.
    pub fn label(mut self, part: impl IntoElement) -> Self {
        self.label.push(part.into_any_element());
        self
    }

    /// control adds part as the next part of the control of the row.
    pub fn control(mut self, part: impl IntoElement) -> Self {
        self.control.push(part.into_any_element());
        self
    }

    /// marks adds part as the next part of the marks of the row.
    pub fn marks(mut self, part: impl IntoElement) -> Self {
        self.marks.push(part.into_any_element());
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

impl ParentElement for SettingsRowWide {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsRowWide {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let steps = [
            self.look.step("bp-row-narrow"),
            self.look.step("bp-row-stack"),
        ];
        let measured = window.use_keyed_state(
            ElementId::Name(format!("settingsRowWide.below.{}", self.place).into()),
            cx,
            |_, _| 0,
        );
        let below = *measured.read(cx);
        div()
            .flex()
            .flex_col()
            .min_h(self.look.length("set-row-h"))
            .gap(self.look.step("u-4"))
            .pt(self.look.length("set-row-pad-y"))
            .pr(self.look.length("set-row-pad-x"))
            .pb(self.look.length("set-row-pad-y"))
            .pl(self.look.length("set-row-pad-x"))
            .w_full()
            .when(below == 2, |row| row.gap(self.look.step("u-2")))
            .when(below == 2, |row| row.pt(self.look.step("u-4")))
            .when(below == 2, |row| row.pr(self.look.step("u-6")))
            .when(below == 2, |row| row.pb(self.look.step("u-4")))
            .when(below == 2, |row| row.pl(self.look.step("u-6")))
            .when(below == 2, |row| row.min_h(gpui_kit::px(0.)))
            .when(below == 1, |row| row.gap(self.look.step("u-2")))
            .when(below == 1, |row| row.pt(self.look.step("u-2")))
            .when(below == 1, |row| row.pr(self.look.step("u-6")))
            .when(below == 1, |row| row.pb(self.look.step("u-2")))
            .when(below == 1, |row| row.pl(self.look.step("u-6")))
            .when(below == 1, |row| row.min_h(gpui_kit::px(0.)))
            .when(self.sub, |row| row.pl(self.look.length("set-row-sub-pad")))
            .relative()
            .child(
                gpui_kit::canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        let next = steps
                            .iter()
                            .filter(|step| width > gpui_kit::px(0.) && width < **step)
                            .count();
                        measured.update(cx, |below, cx| {
                            if *below != next {
                                *below = next;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(self.look.step("u-2"))
                    .children(self.label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(self.look.step("u-4"))
                    .child(div().flex().w_full().flex_col().children(self.control))
                    .children(self.marks),
            )
            .children(self.children)
    }
}

// generated:end settingsRowWide

// generated:begin settingsBrowseColumn by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsBrowseColumn is the column of the page Browse of the plugin settings: its head, the list of the shown plugins and the row that
/// shows more, u-6 apart across the width of the pane: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsBrowseColumn {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsBrowseColumn {
    /// new returns the column of the page Browse of the plugin settings: its head, the list of the shown plugins and the row that shows more, u-6 apart across the width of the pane.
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

impl ParentElement for SettingsBrowseColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsBrowseColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(self.look.step("u-6"))
            .w_full()
            .children(self.children)
    }
}

// generated:end settingsBrowseColumn

// generated:begin settingsRowBranch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

/// SettingsRowBranch is the line of a sub row in the box of its section (.c-row.sub): the row, which carries its padding and starts
/// set-row-sub-pad inside the box, and a branch line in edge from the line above the row down to its middle, which turns toward the row: a
/// row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct SettingsRowBranch {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SettingsRowBranch {
    /// new returns the line of a sub row in the box of its section (.c-row.sub): the row, which carries its padding and starts set-row-sub-pad inside the box, and a branch line in edge from the line above the row down to its middle, which turns toward the row.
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

impl ParentElement for SettingsRowBranch {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsRowBranch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .flex_col()
            .w_full()
            .relative()
            .child(
                div()
                    .absolute()
                    .left(self.look.length("set-row-sub-branch-x"))
                    .top(-self.look.palette.bw)
                    .bottom(gpui_kit::relative(0.5))
                    .w(self.look.length("set-row-sub-branch-w"))
                    .border_l(self.look.palette.bw)
                    .border_b(self.look.palette.bw)
                    .border_color(p.edge)
                    .rounded_bl(self.look.length("set-row-sub-branch-r")),
            )
            .children(self.children)
    }
}

// generated:end settingsRowBranch
