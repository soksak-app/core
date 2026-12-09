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
    components::{FrameLook, mix, scale_step, transparent},
    components_chrome::PickerGroup,
    components_binder::Bound,
    declarations::declarations,
};

/// PICKER_STEPS names the step of the scale of each length of the layer by its name in the case `docs/spec/cases/picker-lengths.json`,
/// and PICKER_HEIGHTS the chrome metric of each height limit, which stays a metric until the scale has height roles.
const PICKER_STEPS: [(&str, &str); 21] = [
    ("minW", "w-picker-min"),
    ("maxW", "w-picker"),
    ("groupedMaxW", "w-picker-grouped"),
    ("groupedMargin", "u-12"),
    ("anchorGap", "u-3"),
    ("outerPad", "u-2"),
    ("shadowY", "u-6"),
    ("shadowBlur", "u-16"),
    ("headTop", "u-2"),
    ("headX", "u-4"),
    ("headBottom", "u-3"),
    ("gap", "u-4"),
    ("groupTop", "u-3"),
    ("groupBottom", "u-2"),
    ("pad", "u-4"),
    ("indent", "u-6"),
    ("icon", "size-lead"),
    ("iconH", "size-lead"),
    ("groupedIcon", "u-12"),
    ("itemPadY", "u-3"),
    ("noteGap", "u-4"),
];
const PICKER_HEIGHTS: [(&str, &str); 2] = [
    ("maxH", "picker-max-h"),
    ("groupedMaxH", "picker-grouped-max-h"),
];

/// picker_lengths returns the lengths and the texts of the layer by their names in the case `docs/spec/cases/picker-lengths.json` at
/// the text size size, the radius radius and the frame factor frame: the picker is chrome in no card, so each is its step of the
/// scale, its chrome metric or the text size times the chrome ratio of its text, times the frame factor
/// ([rendering](../../../docs/spec/text-size.md#rendering)).
pub fn picker_lengths(size: f32, radius: f32, frame: f32) -> HashMap<&'static str, Pixels> {
    let declared = declarations();
    let steps = declared.scale_steps(size, radius);
    let mut out: HashMap<&'static str, Pixels> = PICKER_STEPS
        .iter()
        .map(|(name, step)| {
            let value = steps.get(*step).unwrap_or_else(|| {
                panic!("the scale has no step {step} of the picker length {name}")
            });
            (*name, px(value * frame))
        })
        .collect();
    for (name, metric) in PICKER_HEIGHTS {
        out.insert(name, declared.length(metric) * frame);
    }
    let text =
        |at_base: &str| px(size * declared.number(at_base) / declared.number("text-base") * frame);
    out.insert("caption", text("text-caption-at-base"));
    out.insert("control", text("text-control-at-base"));
    out
}

/// Lengths are the lengths and the texts of the layer at a frame look, read by their names in the case.
struct Lengths(HashMap<&'static str, Pixels>);

impl Lengths {
    fn of(look: &FrameLook) -> Self {
        Self(picker_lengths(
            look.size,
            f32::from(look.palette.r),
            look.frame,
        ))
    }

    fn get(&self, name: &str) -> Pixels {
        *self
            .0
            .get(name)
            .unwrap_or_else(|| panic!("the picker has no length {name}"))
    }
}

/// rounded returns the radius setting radius by the chrome ratio ratio, rounded to a point (`--r-sm`).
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

/// picker_size returns the largest size of the layer at look, by the lengths of the case `docs/spec/cases/picker-lengths.json`, as each
/// picker component names them: `maxW` by `maxH`, or, for a layer whose items stand in groups, `groupedMaxW` by the smaller of
/// `groupedMaxH` and the window height less `groupedMargin`.
pub fn picker_size(look: &FrameLook, grouped: bool, window_height: Pixels) -> Size<Pixels> {
    let l = Lengths::of(look);
    if grouped {
        Size {
            width: l.get("groupedMaxW"),
            height: l
                .get("groupedMaxH")
                .min(window_height - l.get("groupedMargin")),
        }
    } else {
        Size {
            width: l.get("maxW"),
            height: l.get("maxH"),
        }
    }
}

/// picker_layer draws the layer of the picker at place, at most max in size, above the other objects of the window, the `.picker` of
/// the design: a column at least `minW` wide with the padding `outerPad` and the line height `line-height`, on the
/// card fill with the edge line of the theme border width, the middle radius of the radius setting by `r-sm-ratio`, and the shadow
/// `shadowY`, `shadowBlur` in black at `picker-shadow-alpha`. Below its anchor it stands `anchorGap` away.
/// The panel takes the pointer over its bounds and runs close for a press outside it, and it holds the keyboard while it is open and
/// runs the press of each key of keys, a keystroke of GPUI with its press ([LayerKeys]).
pub fn picker_layer(
    look: &FrameLook,
    radius: Pixels,
    place: PickerPlace,
    max: Size<Pixels>,
    close: Press,
    keys: Vec<(String, Press)>,
    content: impl IntoElement,
) -> impl IntoElement {
    let declared = declarations();
    let l = Lengths::of(look);
    let positioner = match place {
        PickerPlace::Below { anchor, start } => Positioner::side(anchor)
            .placement(Placement::Bottom)
            .align(if start { Align::Start } else { Align::End })
            .offset(l.get("anchorGap")),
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
        .min_w(l.get("minW"))
        .max_w(max.width)
        .max_h(max.height)
        .p(l.get("outerPad"))
        .line_height(relative(declared.number("line-height")))
        .bg(look.palette.card)
        .border(look.palette.bw)
        .border_color(look.palette.edge)
        .rounded(rounded(radius, "r-sm-ratio"))
        .shadow(vec![BoxShadow {
            color: shadow.into(),
            offset: point(px(0.), l.get("shadowY")),
            blur_radius: l.get("shadowBlur"),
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

/// picker_head draws the question of the layer over its items with the padding `headTop`, `headX` and
/// `headBottom`, in the caption size and the muted color. GPUI 0.3.15 sets no letter spacing of a text, so the question
/// has no tracking of a section (`section-tracking`).
pub fn picker_head(look: &FrameLook, title: impl Into<SharedString>) -> impl IntoElement {
    let l = Lengths::of(look);
    div()
        .flex_shrink_0()
        .pt(l.get("headTop"))
        .px(l.get("headX"))
        .pb(l.get("headBottom"))
        .text_size(l.get("caption"))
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
    look: &FrameLook,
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

/// picker_group draws the heading of a group at depth, the row [PickerGroup] of the spec, which fills the layer and stands at the
/// depth of the group: the map of the plane of the group at the asset path map, `groupedIcon` by `iconH`, named
/// `core.picker.group-icon`, and its name, named `core.picker.group-name`, in the text of the heading, the step `size-small` in the
/// muted color ([structure fields](../../../docs/spec/host-parity.md#structure-fields)). It takes no press.
pub fn picker_group(
    binder: &Rc<Binder>,
    look: &FrameLook,
    depth: usize,
    map: impl Into<SharedString>,
    name: impl Into<SharedString>,
) -> impl IntoElement {
    let l = Lengths::of(look);
    let (icon, icon_h) = (l.get("groupedIcon"), l.get("iconH"));
    PickerGroup::new(depth as u32, *look)
        .part(Bound::new(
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
        .part({
            let name: SharedString = name.into();
            Bound::new(
                binder.clone(),
                "core.picker.group-name",
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(look.step("size-small"))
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
/// binder presses it, a row with the padding `itemPadY` and `pad`, indented by `indent` for each level, the
/// gap `gap` and the radius step `r-2` of the radius setting. It holds the icon slot, `icon` by
/// `iconH`, or `groupedIcon` wide in a layer of groups so that the names of the items and of the headings start at
/// one x, named `core.picker.item-icon`, whose icon takes fg as the name does, the name in the control size named `core.picker.item-name`,
/// one line that ends in an ellipsis where the row cuts it, and the mark at the end
/// of the row after `noteGap` in the caption size and the muted color. The row takes fg at the alpha step `alpha-2`
/// under the pointer and for the item that a key gave the focus, as `.picker__item:focus-visible` of the page draws the look of a
/// hovered item, and `acc-soft` of the design for another active item. The item that holds the keyboard focus of the layer gives
/// the focus of the window to its button, so Enter and Space press it, as the focused item button of the page and of the mygo
/// workbench takes them and as the WAI-ARIA menu pattern activates the focused item
/// ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)).
pub fn picker_item(
    binder: &Rc<Binder>,
    look: &FrameLook,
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
    look: FrameLook,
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
    look: &FrameLook,
    radius: Pixels,
    item: PickerItem,
    press: Press,
    id: SharedString,
    focus: &FocusHandle,
) -> impl IntoElement + use<> {
    let declared = declarations();
    let l = Lengths::of(look);
    let icon = l.get(if item.grouped { "groupedIcon" } else { "icon" });
    let (icon_h, pad) = (l.get("iconH"), l.get("pad"));
    let fg = look.palette.fg;
    let hover = mix(fg, declared.number("alpha-2"), transparent());
    // The active item draws acc-soft of the quick pick of the design
    // ([structure fields](../../../docs/spec/host-parity.md#structure-fields)).
    let active = look.palette.acc_soft;
    let click = press.clone();
    let row = Button::new(id)
        .track_focus(focus)
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(l.get("gap"))
        .py(l.get("itemPadY"))
        .pr(pad)
        .pl(pad + l.get("indent") * item.depth as f32)
        .rounded(px(scale_step(look.size, f32::from(radius), "r-2")))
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
                    .min_w_0()
                    .truncate()
                    .text_size(l.get("control"))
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
                .pl(l.get("noteGap"))
                .text_size(l.get("caption"))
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
