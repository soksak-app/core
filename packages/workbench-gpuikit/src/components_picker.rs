//! The picker components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! layer of the picker at its anchor or its position, its question, its list, the heading of a group and an item. The layer takes its
//! place from the `Positioner` of `gpui_base`, which anchors it below its trigger, flips it when no room is below and keeps it in the
//! window; the open state and the dismissal belong to the picker model of the workbench, which runs `core.picker.close` for a press
//! outside the layer and the commands of the keys of the shortcut table, which the layer takes while it holds the keyboard. Each
//! component takes its measures from the chrome tokens of `workbench.json` and its colors from the look; the radius setting comes
//! from the caller.

use std::{collections::HashMap, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, App, Bounds, BoxShadow, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, Keystroke, ParentElement, Pixels, Point, RenderOnce, SharedString, Size,
    StatefulInteractiveElement, Styled, Window,
    base::{Align, Button, POPUP_PRIORITY, Placement, Positioner},
    deferred, div, point,
    prelude::FluentBuilder,
    px, relative, rgba, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{Look, mix, transparent},
    components_binder::Bound,
    declarations::declarations,
};

/// metric returns the picker chrome token `picker-<name>`, a length in points.
fn metric(name: &str) -> Pixels {
    declarations().length(&format!("picker-{name}"))
}

/// PICKER_CHROME names the chrome metric `picker-<metric>` of each length of the layer by its name in the case
/// `docs/spec/cases/picker-lengths.json`.
const PICKER_CHROME: [(&str, &str); 23] = [
    ("minW", "min-w"),
    ("maxW", "max-w"),
    ("groupedMaxW", "grouped-max-w"),
    ("maxH", "max-h"),
    ("groupedMaxH", "grouped-max-h"),
    ("groupedMargin", "grouped-margin"),
    ("anchorGap", "anchor-gap"),
    ("outerPad", "outer-pad"),
    ("shadowY", "shadow-y"),
    ("shadowBlur", "shadow-blur"),
    ("headTop", "head-pad-top"),
    ("headX", "head-pad-x"),
    ("headBottom", "head-pad-bottom"),
    ("gap", "gap"),
    ("groupTop", "group-pad-top"),
    ("groupBottom", "group-pad-bottom"),
    ("pad", "pad"),
    ("indent", "indent"),
    ("icon", "icon"),
    ("iconH", "icon-h"),
    ("groupedIcon", "grouped-icon"),
    ("itemPadY", "item-pad-y"),
    ("noteGap", "item-note-gap"),
];

/// picker_lengths returns the lengths and the texts of the layer by their names in the case `docs/spec/cases/picker-lengths.json` at
/// the text size size, the radius radius and the frame factor frame: the chrome metric `picker-<name>` of each length, and the text
/// size times the chrome ratio of the caption and of the control text.
pub fn picker_lengths(size: f32, _radius: f32, frame: f32) -> HashMap<&'static str, Pixels> {
    let declared = declarations();
    let mut out: HashMap<&'static str, Pixels> = PICKER_CHROME
        .iter()
        .map(|(name, name_of)| (*name, metric(name_of)))
        .collect();
    let text =
        |at_base: &str| px(size * frame * declared.number(at_base) / declared.number("text-base"));
    out.insert("caption", text("text-caption-at-base"));
    out.insert("control", text("text-control-at-base"));
    out
}

/// rounded returns the radius setting radius by the chrome ratio ratio, rounded to a point (`--r-sm` and `--r-xs`).
fn rounded(radius: Pixels, ratio: &str) -> Pixels {
    px((f32::from(radius) * declarations().number(ratio)).round())
}

/// PickerPlace is where the layer stands: below its anchor, the bounds of the element that opened it in the last frame, with its
/// start or its end edge on the edge of the anchor, or at a position in the window when the anchor is not drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickerPlace {
    Below { anchor: Bounds<Pixels>, start: bool },
    At(Point<Pixels>),
}

/// picker_size returns the largest size of the layer: `picker-max-w` by `picker-max-h`, or, for a layer whose items stand in groups,
/// `picker-grouped-max-w` by the smaller of `picker-grouped-max-h` and the window height less `picker-grouped-margin`.
pub fn picker_size(grouped: bool, window_height: Pixels) -> Size<Pixels> {
    if grouped {
        Size {
            width: metric("grouped-max-w"),
            height: metric("grouped-max-h").min(window_height - metric("grouped-margin")),
        }
    } else {
        Size {
            width: metric("max-w"),
            height: metric("max-h"),
        }
    }
}

/// picker_layer draws the layer of the picker at place, at most max in size, above the other objects of the window, the `.picker` of
/// the design: a column at least `picker-min-w` wide with the padding `picker-outer-pad` and the line height `line-height`, on the
/// card fill with the edge line of the theme border width, the middle radius of the radius setting by `r-sm-ratio`, and the shadow
/// `picker-shadow-y`, `picker-shadow-blur` in black at `picker-shadow-alpha`. Below its anchor it stands `picker-anchor-gap` away.
/// The panel takes the pointer over its bounds and runs close for a press outside it, and it holds the keyboard while it is open and
/// runs the press of each key of keys, a keystroke of GPUI with its press ([LayerKeys]).
pub fn picker_layer(
    look: &Look,
    radius: Pixels,
    place: PickerPlace,
    max: Size<Pixels>,
    close: Press,
    keys: Vec<(String, Press)>,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
    let positioner = match place {
        PickerPlace::Below { anchor, start } => Positioner::side(anchor)
            .placement(Placement::Bottom)
            .align(if start { Align::Start } else { Align::End })
            .offset(metric("anchor-gap")),
        PickerPlace::At(position) => Positioner::corner(Anchor::TopLeft, position),
    };
    let shadow = mix(
        rgba(0x000000ff),
        declared.number("picker-shadow-alpha"),
        transparent(),
    );
    let panel = div()
        .id("core.picker")
        .occlude()
        .flex()
        .flex_col()
        .min_w(metric("min-w"))
        .max_w(max.width)
        .max_h(max.height)
        .p(metric("outer-pad"))
        .line_height(relative(declared.number("line-height")))
        .bg(look.palette.card)
        .border(look.palette.bw)
        .border_color(look.palette.edge)
        .rounded(rounded(radius, "r-sm-ratio"))
        .shadow(vec![BoxShadow {
            color: shadow.into(),
            offset: point(px(0.), metric("shadow-y")),
            blur_radius: metric("shadow-blur"),
            spread_radius: px(0.),
            inset: false,
        }])
        .on_mouse_down_out(move |_, window, cx| close(window, cx))
        .child(LayerKeys {
            keys,
            content: content.into_any_element(),
        });
    deferred(positioner.margin(px(0.)).occlude().child(panel)).with_priority(POPUP_PRIORITY)
}

/// LayerKeys holds the keyboard of the window while the layer that draws it is open, as the layer of the page and of the mygo
/// workbench take their keys with their own handler: it takes the focus when neither it nor an item of it holds the focus, and runs
/// the press of each key of keys, the keys of the workbench rows of the shortcut table that the layer takes: Escape, Tab and
/// Shift+Tab run `core.picker.close`, and ArrowUp and ArrowDown run `core.picker.focus`
/// ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)). Enter and Space, which no row of the layer binds, are
/// left to the focused item button. It lays out its content as a column.
#[derive(IntoElement)]
struct LayerKeys {
    keys: Vec<(String, Press)>,
    content: AnyElement,
}

impl RenderOnce for LayerKeys {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state("core.picker.focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        if !focus.contains_focused(window, cx) {
            window.focus(&focus, cx);
        }
        let keys = self.keys;
        div()
            .track_focus(&focus)
            .flex()
            .flex_col()
            .min_h_0()
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let os = cx.platform_info().os;
                let pressed = &event.keystroke;
                if let Some((_, press)) = keys.iter().find(|(key, _)| {
                    let key = match Keystroke::parse_with_os(key, os) {
                        Ok(key) => key,
                        Err(error) => panic!("the key {key} of the layer: {error}"),
                    };
                    key.modifiers == pressed.modifiers && key.key == pressed.key
                }) {
                    cx.stop_propagation();
                    press(window, cx);
                }
            })
            .child(self.content)
    }
}

/// picker_head draws the question of the layer over its items with the padding `picker-head-pad-top`, `picker-head-pad-x` and
/// `picker-head-pad-bottom`, in the caption size and the muted color. GPUI 0.3.15 sets no letter spacing of a text, so the question
/// has no tracking of a section (`section-tracking`).
pub fn picker_head(look: &Look, title: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .pt(metric("head-pad-top"))
        .px(metric("head-pad-x"))
        .pb(metric("head-pad-bottom"))
        .text_size(look.text("text-caption-at-base"))
        .text_color(look.palette.muted)
        .child(title.into())
}

/// picker_list draws the scroll area of the items of the layer, which takes the height that the question leaves.
pub fn picker_list(items: impl IntoElement) -> impl IntoElement {
    div()
        .id("picker-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(items)
}

/// PickerRow is a row of the list of the layer: the heading of a group at its depth with the asset path of its map and its name,
/// or an item with the press that runs it.
pub enum PickerRow {
    Group {
        depth: usize,
        map: SharedString,
        name: SharedString,
    },
    Item(PickerItem, Press),
}

/// picker_menu draws the layer of the picker at place, at most max in size, with the question title over the list of rows, each
/// heading drawn by [picker_group] and each item by [picker_item]; a press outside the layer runs close, and each key of keys runs its
/// press while the layer holds the keyboard.
#[allow(clippy::too_many_arguments)]
pub fn picker_menu(
    binder: &Rc<Binder>,
    look: &Look,
    radius: Pixels,
    place: PickerPlace,
    max: Size<Pixels>,
    close: Press,
    keys: Vec<(String, Press)>,
    title: impl Into<SharedString>,
    rows: Vec<PickerRow>,
) -> impl IntoElement {
    let rows = rows.into_iter().map(|row| match row {
        PickerRow::Group { depth, map, name } => {
            picker_group(binder, look, depth, map, name).into_any_element()
        }
        PickerRow::Item(item, press) => {
            picker_item(binder, look, radius, item, press).into_any_element()
        }
    });
    picker_layer(
        look,
        radius,
        place,
        max,
        close,
        keys,
        div()
            .child(picker_head(look, title))
            .child(picker_list(div().children(rows))),
    )
}

/// picker_group draws the heading of a group at depth, indented by `picker-indent` for each level, with the padding
/// `picker-group-pad-top`, `picker-pad` and `picker-group-pad-bottom` and the gap `picker-gap`: the map of the plane of the group at
/// the asset path map, `picker-grouped-icon` by `picker-icon-h`, named `core.picker.group-icon`, and its name, named
/// `core.picker.group-name`, in the caption size and the muted color. It takes no press.
pub fn picker_group(
    binder: &Rc<Binder>,
    look: &Look,
    depth: usize,
    map: impl Into<SharedString>,
    name: impl Into<SharedString>,
) -> impl IntoElement {
    let (icon, icon_h, pad) = (metric("grouped-icon"), metric("icon-h"), metric("pad"));
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(metric("gap"))
        .pt(metric("group-pad-top"))
        .pr(pad)
        .pb(metric("group-pad-bottom"))
        .pl(pad + metric("indent") * depth as f32)
        .child(Bound::new(
            binder.clone(),
            "core.picker.group-icon",
            div()
                .w(icon)
                .h(icon_h)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(map.into())
                        .w(icon)
                        .h(icon_h)
                        .text_color(look.palette.muted),
                ),
        ))
        .child({
            let name: SharedString = name.into();
            Bound::new(
                binder.clone(),
                "core.picker.group-name",
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(look.text("text-caption-at-base"))
                    .text_color(look.palette.muted)
                    .child(name.clone()),
            )
            .text(name)
        })
}

/// PickerItem is an item of the layer as its row draws it: the element name of its button, `core.picker.item` unless the item names
/// its own, its key among the items, its name, the asset path of its icon, the mark at its end, its depth under its group, whether
/// it stands in a layer of groups, whether it is the active item, whether a key gave it the keyboard focus of the layer and whether
/// it holds the keyboard focus of the layer.
#[derive(Clone)]
pub struct PickerItem {
    pub expose: SharedString,
    pub key: SharedString,
    pub name: SharedString,
    pub icon: Option<SharedString>,
    pub mark: SharedString,
    pub depth: usize,
    pub grouped: bool,
    pub active: bool,
    pub focused: bool,
    pub keyboard: bool,
}

/// picker_item draws an item of the layer: a button of the role `button` named by the item, which runs press when a person or the
/// binder presses it, a row with the padding `picker-item-pad-y` and `picker-pad`, indented by `picker-indent` for each level, the
/// gap `picker-gap` and the small radius of the radius setting by `r-xs-ratio`. It holds the icon slot, `picker-icon` by
/// `picker-icon-h`, or `picker-grouped-icon` wide in a layer of groups so that the names of the items and of the headings start at
/// one x, named `core.picker.item-icon`, whose icon takes fg as the name does, the name in the control size named `core.picker.item-name`, and the mark at the end
/// of the row after `picker-item-note-gap` in the caption size and the muted color. The row takes fg at the share `chip-hover-mix`
/// under the pointer and for the item that a key gave the focus, as `.picker__item:focus-visible` of the page draws the look of a
/// hovered item, and at the share `chip-sel-mix` for another active item. The item that holds the keyboard focus of the layer gives
/// the focus of the window to its button, so Enter and Space press it, as the focused item button of the page and of the mygo
/// workbench takes them and as the WAI-ARIA menu pattern activates the focused item
/// ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)).
pub fn picker_item(
    binder: &Rc<Binder>,
    look: &Look,
    radius: Pixels,
    item: PickerItem,
    press: Press,
) -> impl IntoElement {
    PickerItemButton {
        binder: binder.clone(),
        look: *look,
        radius,
        item,
        press,
    }
}

/// PickerItemButton is the button of an item that [picker_item] draws. It renders in the frame, where it keeps the focus handle of its
/// button in the keyed state of the window and gives that handle the focus of the window while the item holds the keyboard focus of
/// the layer.
#[derive(IntoElement)]
struct PickerItemButton {
    binder: Rc<Binder>,
    look: Look,
    radius: Pixels,
    item: PickerItem,
    press: Press,
}

impl RenderOnce for PickerItemButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let PickerItemButton {
            binder,
            look,
            radius,
            item,
            press,
        } = self;
        let id = SharedString::from(format!("core.picker.item:{}", item.key));
        let focus = window
            .use_keyed_state(SharedString::from(format!("{id}:focus")), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        if item.keyboard && !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        item_row(&binder, &look, radius, item, press, id, &focus)
    }
}

/// item_row draws the button id of item with the focus handle focus, as [picker_item] describes it.
fn item_row(
    binder: &Rc<Binder>,
    look: &Look,
    radius: Pixels,
    item: PickerItem,
    press: Press,
    id: SharedString,
    focus: &FocusHandle,
) -> impl IntoElement + use<> {
    let declared = declarations();
    let icon = metric(if item.grouped { "grouped-icon" } else { "icon" });
    let (icon_h, pad) = (metric("icon-h"), metric("pad"));
    let fg = look.palette.fg;
    let hover = mix(fg, declared.share("chip-hover-mix"), transparent());
    let active = mix(fg, declared.share("chip-sel-mix"), transparent());
    let click = press.clone();
    let row = Button::new(id)
        .track_focus(focus)
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(metric("gap"))
        .py(metric("item-pad-y"))
        .pr(pad)
        .pl(pad + metric("indent") * item.depth as f32)
        .rounded(rounded(radius, "r-xs-ratio"))
        .cursor_pointer()
        .when(item.focused, |row| row.bg(hover))
        .when(item.active && !item.focused, |row| row.bg(active))
        .hover(move |row| row.bg(hover))
        .on_click(move |_, window, cx| click(window, cx))
        .child(Bound::new(
            binder.clone(),
            "core.picker.item-icon",
            div()
                .w(icon)
                .h(icon_h)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .when_some(item.icon, |slot, path| {
                    slot.child(svg().path(path).w(icon).h(icon_h).text_color(fg))
                }),
        ))
        .child(
            Bound::new(
                binder.clone(),
                "core.picker.item-name",
                div()
                    .whitespace_nowrap()
                    .text_size(look.text("text-control-at-base"))
                    .child(item.name.clone()),
            )
            .text(item.name.clone()),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .justify_end()
                .items_center()
                .pl(metric("item-note-gap"))
                .text_size(look.text("text-caption-at-base"))
                .text_color(look.palette.muted)
                .child(item.mark),
        );
    Bound::new(binder.clone(), item.expose, row)
        .role("button")
        .focus(focus)
        .text(item.name)
        .disabled(false)
        .on_press(press)
}
