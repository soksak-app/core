//! The picker components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! layer of the picker at its anchor or its position, its question, its list, the heading of a group and an item. The layer takes its
//! place from the `Positioner` of `gpui_base`, which anchors it below its trigger, flips it when no room is below and keeps it in the
//! window; the open state and the dismissal belong to the picker model of the workbench, which runs `core.picker.close` for a press
//! outside the layer and the commands of the keys of the shortcut table, which the layer takes while it holds the keyboard. Each
//! component takes its measures from the chrome tokens of `workbench.json` and its colors from the look; the radius setting comes
//! from the caller.

use std::{collections::HashMap, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, App, Bounds, BoxShadow, InteractiveElement, IntoElement, KeyDownEvent,
    Keystroke, ParentElement, Pixels, Point, RenderOnce, SharedString, Size,
    StatefulInteractiveElement, Styled, Window,
    base::{Align, POPUP_PRIORITY, Placement, Positioner},
    deferred, div, point, px, relative, rgba, svg,
};

use crate::{
    binder::{Binder, Press},
    components::{FrameLook, mix, transparent},
    components_binder::Bound,
    components_chrome::{PickerGroup, PickerItem},
    declarations::declarations,
    surfaces::SurfaceSlots,
    top_layer::TopShape,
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
/// The panel is the object `picker` of the top layer of the window of the slots layer, its box with its radius; inside the deferred
/// draw, so the item is the panel and not the positioner ([top layer](crate::top_layer)).
#[allow(clippy::too_many_arguments)]
pub fn picker_layer(
    look: &FrameLook,
    radius: Pixels,
    place: PickerPlace,
    max: Size<Pixels>,
    close: Press,
    keys: Vec<(String, Press)>,
    content: impl IntoElement,
    layer: Option<&Rc<SurfaceSlots>>,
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
    let corner = rounded(radius, "r-sm-ratio");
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
        .rounded(corner)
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
    let panel = TopShape::new(layer, "picker", corner, panel);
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
                run_key(&keys, event, window, cx);
            })
            .child(self.content)
    }
}

/// run_key runs the press of the key of keys that event pressed, as [LayerKeys] takes them, and stops the event; it returns whether
/// a key of keys was pressed.
fn run_key(
    keys: &[(String, Press)],
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let os = cx.platform_info().os;
    let pressed = &event.keystroke;
    let Some((_, press)) = keys.iter().find(|(key, _)| {
        let key = match Keystroke::parse_with_os(key, os) {
            Ok(key) => key,
            Err(error) => panic!("the key {key} of the layer: {error}"),
        };
        key.modifiers == pressed.modifiers && key.key == pressed.key
    }) else {
        return false;
    };
    cx.stop_propagation();
    press(window, cx);
    true
}

/// picker_relay is the element of the base window while the selection layer lies in the window of the top layer, which takes no
/// keyboard of the platform and no press outside its items ([top layer](crate::top_layer)): it holds the keyboard of the base
/// window and runs the press of each key of keys as [LayerKeys] does, pick for Enter and Space, which pick the item that holds the
/// keyboard focus of the layer as its focused button does in one window, and close for a press anywhere in the base window. GPUI
/// runs a press-outside handler only for the presses of the window that paints it, so the panel in the window of the layer never
/// sees the presses of the base window. It has no size.
pub fn picker_relay(
    close: Press,
    keys: Vec<(String, Press)>,
    pick: Option<Press>,
) -> impl IntoElement {
    PickerRelay { close, keys, pick }
}

/// PickerRelay is the element that [picker_relay] draws.
#[derive(IntoElement)]
struct PickerRelay {
    close: Press,
    keys: Vec<(String, Press)>,
    pick: Option<Press>,
}

impl RenderOnce for PickerRelay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state("core.picker.relay", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        if !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        let PickerRelay { close, keys, pick } = self;
        div()
            .id("core.picker.outside")
            .absolute()
            .size_0()
            .track_focus(&focus)
            .on_mouse_down_out(move |_, window, cx| close(window, cx))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if run_key(&keys, event, window, cx) {
                    return;
                }
                let pressed = &event.keystroke;
                if !event.is_held
                    && !pressed.modifiers.modified()
                    && matches!(pressed.key.as_str(), "enter" | "space")
                    && let Some(pick) = &pick
                {
                    cx.stop_propagation();
                    pick(window, cx);
                }
            })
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
    Item(PickerEntry, Press),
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
    layer: Option<&Rc<SurfaceSlots>>,
) -> impl IntoElement {
    let rows = rows.into_iter().map(|row| match row {
        PickerRow::Group { depth, map, name } => {
            picker_group(binder, look, depth, map, name).into_any_element()
        }
        PickerRow::Item(item, press) => picker_item(binder, look, item, press).into_any_element(),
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
        layer,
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

/// PickerEntry is an item of the layer as its row draws it: the element name of its button, `core.picker.item` unless the item names
/// its own, its key among the items, its name, the asset path of its icon, the mark at its end, its depth under its group, whether
/// it stands in a layer of groups, whether it is the active item, whether a key gave it the keyboard focus of the layer and whether
/// it holds the keyboard focus of the layer.
#[derive(Clone)]
pub struct PickerEntry {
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

/// picker_item draws an item of the layer, the item [PickerItem] of the spec, which runs press when a person or the binder presses
/// it: its icon slot, as wide as the map of a heading in a layer of groups, its name and its mark at the depth of its group, `acc-soft`
/// for the active item, which it keeps under the hover, and `bg4` under the pointer and for the item that holds the keyboard focus of
/// the layer ([structure fields](../../../docs/spec/host-parity.md#structure-fields)). The item that holds the keyboard focus of the
/// layer gives the focus of the window to its button, so Enter and Space press it, as the focused item button of the page and of the
/// mygo workbench takes them and as the WAI-ARIA menu pattern activates the focused item
/// ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)).
pub fn picker_item(
    binder: &Rc<Binder>,
    look: &FrameLook,
    item: PickerEntry,
    press: Press,
) -> impl IntoElement {
    PickerItemButton {
        binder: binder.clone(),
        look: *look,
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
    item: PickerEntry,
    press: Press,
}

impl RenderOnce for PickerItemButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let PickerItemButton {
            binder,
            look,
            item,
            press,
        } = self;
        let focus = window
            .use_keyed_state(
                SharedString::from(format!("core.picker.item:{}:focus", item.key)),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone();
        if item.keyboard && !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        PickerItem::new(
            &binder,
            item.expose,
            item.key,
            item.name,
            item.mark,
            item.icon,
            item.active,
            item.focused,
            item.grouped,
            item.depth as u32,
            look,
        )
        .on_press(press)
        .focus(focus)
    }
}
