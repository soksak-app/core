//! The card components of the gpuikit workbench ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)): the
//! frame, the head with its buttons and the status line of a content card, the native view element of a surface in the body of a card,
//! and the body, the header and the frame of a group card ([drawing](../../../docs/spec/groups.md#drawing)). Each component takes its measures from the chrome tokens of `workbench.json` and
//! its colors from the look; the corner radius, the border width and the colors that follow the radius and the gap settings, the seam
//! and the focus come from the caller, which reads those settings.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, Bounds, Div, Element, ElementId,
    EmptyView, FontWeight, GlobalElementId, InspectorElementId, InteractiveElement, IntoElement,
    LayoutId, MouseButton, ParentElement, Pixels, Point, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Style, Styled, Transformation, Window, div, percentage,
    prelude::FluentBuilder, px, relative, svg,
};
use serde_json::{Map, Value, json};

use crate::{
    binder::{Amount, Binder, Press},
    components::{FrameLook, Icon, Look, Palette, Tipped, hovered, mix, transparent},
    components_activity::{ActivityIcon, activity_mark},
    components_binder::{Bound, Reported},
    components_controls::{
        Badge, Choice, ControlsOverlayToggle, ControlsSegmented, Tone, choosing,
    },
    declarations::declarations,
    layout::head::{
        ChoicesFit, HeadWidths, OverlaysFit, TabsFit, ToolsFit, fold, fold_with_choices,
    },
    plane_drag::{DividerDrag, DividerHold, HeaderDrag, HeaderHold, TabDrag, TabHold},
    settings_controls::{Command, Gesture, Gestures},
    surfaces::{Slot, SurfaceSlots},
};

/// radius_xs returns the small radius of the controls of a card head, the radius step r-2 of the radius of the theme (`--r-2`).
fn radius_xs(look: &Look) -> Pixels {
    look.radius_small()
}

/// points returns the chrome length name as a number of points, the unit of the head fold.
fn points(name: &str) -> f64 {
    f64::from(f32::from(declarations().length(name)))
}

/// head_dot_look returns the look of the accent dot of a card head, CardHeadDot: the palette and the size of look at the frame factor 1,
/// as the head of a card draws its lengths without a factor ([rendering](../../../docs/spec/text-size.md#rendering)).
pub(crate) fn head_dot_look(look: Look) -> FrameLook {
    FrameLook {
        palette: look.palette,
        size: look.size,
        frame: 1.,
    }
}

/// HeadTool is a tool of the head of a content card ([card tools](../../../docs/spec/example-model.md#card-tools)): its element name,
/// the declared command that it runs, its member of the `acts` of `core.grid`, its declared icon, its title, which is also its
/// accessible name, whether it is enabled, its pressed state for a switch, the fullscreen toggle and the leader tool, and its press.
#[derive(Clone)]
pub struct HeadTool {
    pub name: &'static str,
    pub command: &'static str,
    pub status: &'static str,
    pub icon: &'static str,
    pub title: SharedString,
    pub enabled: bool,
    pub pressed: Option<bool>,
    pub press: Press,
}

impl HeadTool {
    /// kept returns whether the head keeps the tool beside ⋯ when the other tools fold into the menu: the fullscreen toggle and the
    /// leader mark, the pressed leader tool ([group headers](../../../docs/spec/groups.md#headers)).
    fn kept(&self) -> bool {
        self.status == "fullscreen" || (self.status == "leader" && self.pressed == Some(true))
    }
}

/// head_button composes the button of the element name name of the card key, cardHeadButton of the spec, which runs command with press
/// and draws the declared icon icon under the title title, the tooltip tip in place of the title when it has one. A head that does not
/// show the button keeps it out of the layout with its press, so a request still presses it; a press on a shown button starts no drag
/// of the head that holds it.
#[allow(clippy::too_many_arguments)]
fn head_button(
    binder: &Rc<Binder>,
    (name, command): (&'static str, &'static str),
    key: SharedString,
    (icon, title): (&'static str, SharedString),
    tip: Option<SharedString>,
    (enabled, pressed, shown): (bool, Option<bool>, bool),
    look: Look,
    press: Press,
) -> AnyElement {
    if !shown {
        let absent = Bound::absent(binder.clone(), name)
            .role("button")
            .text("")
            .disabled(!enabled)
            .command(command);
        return match enabled {
            true => absent.on_press(press),
            false => absent,
        }
        .into_any_element();
    }
    div()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            CardHeadButton::new(
                binder,
                name,
                title,
                // default: a button without its own tooltip shows its title.
                tip.unwrap_or_default(),
                icon,
                key,
                // default: a button that names no pressed state is not pressed.
                pressed.unwrap_or(false),
                !enabled,
                head_dot_look(look),
            )
            // The button holds the command that its press runs, which its element states shown or disabled, as the hidden button above
            // states it (docs/spec/exposure.md#window-snapshot).
            .command(Command::new(command, Value::Null))
            .on_press(press),
        )
        .into_any_element()
}

/// head_tool composes the button of the head tool tool of the card key, in the layout while shown.
fn head_tool(
    binder: &Rc<Binder>,
    key: SharedString,
    tool: HeadTool,
    look: Look,
    shown: bool,
) -> AnyElement {
    head_button(
        binder,
        (tool.name, tool.command),
        key,
        (tool.icon, tool.title),
        None,
        (tool.enabled, tool.pressed, shown),
        look,
        tool.press,
    )
}

/// HeadPresses are the presses of the buttons that every card head has: ≡, the space apps button and ⋯.
pub struct HeadPresses {
    pub tab_list: Press,
    pub space_apps: Press,
    pub tools: Press,
}

/// CardHead is the head of a content card, the `.card-h` of the design: a band of width and height named `core.card.header` with the
/// role `group`, with the side padding `card-head-pad`, the gap `card-head-gap` and the line of the theme border width in line under
/// it (edge, and rule at the seam). It draws the accent dot CardHeadDot in the rail color, ≡ (`core.card.tab-list`), the tabs
/// of the card, the toggles of the overlays of its shown tab and its tools, and folds them through the head fold by the widths that
/// it draws: the widths of its tabs and of its toggles as they lay out, and the tool row, the kept tools and ⋯ of `card-button`
/// ([card tabs](../../../docs/spec/example-model.md#card-tabs)). In the stage `bar` the tools stand in their row, the two group split
/// tools in one frame ([headers](../../../docs/spec/groups.md#headers)); in the stage `menu` ⋯ (`core.card.tools`) stands after the
/// kept tools, and in the stage `all` alone. The toggles stand between the tabs and the tools while the overlays stage is `bar`
/// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)). The space apps button, which a fullscreen card shows in place of ≡,
/// and each tab, toggle and tool that the stage does not show are recorded out of the layout. The head reports for its card its
/// stage and the state of each tool, the `acts` of `core.grid`.
#[derive(IntoElement)]
pub struct CardHead {
    binder: Rc<Binder>,
    key: SharedString,
    look: Look,
    line: Rgba,
    size: (Pixels, Pixels),
    presses: HeadPresses,
    tabs: Vec<CardTab>,
    overlays: Vec<OverlayToggle>,
    tools: Vec<HeadTool>,
    fullscreen: bool,
    tab_list_tip: SharedString,
    badge: Option<(SharedString, Tone)>,
    sides: Vec<(SharedString, HeadTool)>,
}

impl CardHead {
    /// new returns the head of the card key, width by height (size) with its line in line, whose ≡, space apps button and ⋯ run
    /// presses.
    pub fn new(
        binder: &Rc<Binder>,
        key: impl Into<SharedString>,
        look: Look,
        line: Rgba,
        size: (Pixels, Pixels),
        presses: HeadPresses,
    ) -> Self {
        Self {
            binder: binder.clone(),
            key: key.into(),
            look,
            line,
            size,
            presses,
            tabs: Vec::new(),
            overlays: Vec::new(),
            tools: Vec::new(),
            fullscreen: false,
            tab_list_tip: TAB_LIST.into(),
            badge: None,
            sides: Vec::new(),
        }
    }

    /// tab_list_tip gives ≡ the tooltip tip in place of its label.
    pub fn tab_list_tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tab_list_tip = tip.into();
        self
    }

    /// sides sets the sidebar controls of the card, `core.card.sidebar.fold`, each with its key `<card>:<side>`: one for each side
    /// that the card shows in the order top, bottom, left, right, before the tools, pressed while the side is open
    /// ([example model](../../../docs/spec/example-model.md#example-model)).
    pub fn sides(mut self, sides: Vec<(SharedString, HeadTool)>) -> Self {
        self.sides = sides;
        self
    }

    /// badge sets the badge that the owner of the group of the card put on its head, which stands at the end of the head, after the
    /// tabs and the toggles and before the tools ([owned groups](../../../docs/spec/groups.md#owned-groups)).
    pub fn badge(mut self, badge: Option<(SharedString, Tone)>) -> Self {
        self.badge = badge;
        self
    }

    /// overlays sets the toggles of the overlays of the shown tab of the card in their order
    /// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    pub fn overlays(mut self, overlays: Vec<OverlayToggle>) -> Self {
        self.overlays = overlays;
        self
    }

    /// fullscreen shows the space apps button in place of ≡ when fullscreen is true, for the head of a fullscreen card
    /// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// tabs sets the tabs of the card in their order; the tab marked on is the active tab.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = CardTab>) -> Self {
        self.tabs = tabs.into_iter().collect();
        self
    }

    /// tools sets the tools of the card in the order of the head.
    pub fn tools(mut self, tools: Vec<HeadTool>) -> Self {
        self.tools = tools;
        self
    }

    /// widths returns the widths of the head that the fold reads: the tabs as they lay out in window, the toggles of the overlays as
    /// they lay out with `card-acts-gap` between them, the tool row with its border, its padding, its gaps and the frame of the group
    /// split tools, and the kept tools, each with the head gap before ⋯.
    fn widths(&self, window: &Window) -> HeadWidths {
        let button = points("card-button");
        let gap = points("card-head-gap");
        HeadWidths {
            width: f64::from(f32::from(self.size.0)),
            padding_left: points("card-head-pad"),
            padding_right: points("card-head-pad"),
            // The badge stands in every stage, so it takes its width and the head gap from the room of the tabs.
            // The sidebar controls stand in every stage, so they take their widths and the head gaps from the room of the tabs.
            lead: points("u-3")
                + gap
                + button
                + self.sides.len() as f64 * (button + gap)
                + self
                    .badge
                    .as_ref()
                    .map_or(0., |(text, _)| badge_width(text, window) + gap),
            overlays_width: overlays_width(&self.overlays, window),
            choices_width: 0.,
            gap,
            tools_width: tools_width(&self.look, &self.tools),
            more_width: button,
            kept_width: kept_width(&self.tools),
            tab_gap: points("card-tabs-gap"),
            peek: points("tab-peek-w"),
            min_tab: points("tab-min-w"),
            grab: points("tab-grab-w"),
            tab_widths: self.tabs.iter().map(|tab| tab.width(window)).collect(),
        }
    }
}

impl RenderOnce for CardHead {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The strip keeps its scroll position across frames in the window, under the key of the card.
        let strip = window
            .use_keyed_state(
                SharedString::from(format!("core.card.strip:{}", self.key)),
                cx,
                |_, _| gpui_kit::ScrollHandle::new(),
            )
            .read(cx)
            .clone();
        let (fit, tools_fit, overlays) = fold(&self.widths(window));
        let look = self.look;
        let mut acts = head_acts(&self.tools, tools_fit);
        acts.insert("fit".into(), json!(fit.name()));
        acts.insert("tools".into(), json!(tools_fit.name()));
        acts.insert("overlays".into(), json!(overlays.name()));
        let toggles: Vec<_> = self
            .overlays
            .into_iter()
            .map(|toggle| toggle.in_head(overlays == OverlaysFit::Bar))
            .collect();
        let tabs = self.tabs.into_iter().map(|mut tab| {
            tab.shown = match fit {
                TabsFit::Strip => true,
                TabsFit::One => tab.on,
                TabsFit::Ham => false,
            };
            tab.shrinks = fit == TabsFit::One;
            tab
        });
        let binder = self.binder.clone();
        let key = self.key.clone();
        let button = |names, icon, title: &'static str, tip, shown, press: Press| {
            head_button(
                &binder,
                names,
                key.clone(),
                (icon, title.into()),
                tip,
                (true, None, shown),
                look,
                press,
            )
        };
        let sides: Vec<AnyElement> = self
            .sides
            .into_iter()
            .map(|(side_key, tool)| head_tool(&binder, side_key, tool, look, true))
            .collect();
        // The tool row stands directly after the row of the overlay toggles while the tab has toggles and the head draws no badge
        // between them, as the page draws .chrome__overlays:not([hidden]) + .chrome__acts, which a fold into ⋯ keeps (cardToolRow of
        // the spec, F1987-46.2).
        let after = !toggles.is_empty() && self.badge.is_none();
        let tools = tool_parts(&binder, &key, look, (self.tools, tools_fit), after);
        // The row is cardHead of the spec, with its dot first.
        let row = card_head_row(look, self.size.0, self.size.1, self.line)
            .child(button(
                ("core.card.space-apps", "core.space.apps"),
                "card-tabs",
                SPACE_APPS,
                None,
                self.fullscreen,
                self.presses.space_apps,
            ))
            .child(button(
                ("core.card.tab-list", "core.card.tab-list"),
                "card-tabs",
                TAB_LIST,
                Some(self.tab_list_tip.clone()),
                !self.fullscreen,
                self.presses.tab_list,
            ))
            .child(CardTabStrip::new(&strip, head_dot_look(look)).children(tabs))
            .map(|row| match overlays {
                OverlaysFit::Bar if !toggles.is_empty() => {
                    // The row of the toggles is cardOverlayRow of the spec.
                    row.child(CardOverlayRow::new(head_dot_look(look)).children(toggles))
                }
                _ => row.children(toggles),
            })
            .when_some(self.badge, |row, (text, tone)| {
                row.child(Badge::new(text, tone, look))
            })
            .children(sides)
            .children(tools)
            .child(button(
                ("core.card.tools", "core.card.tools"),
                "card-more",
                CARD_TOOLS,
                None,
                tools_fit != ToolsFit::Bar,
                self.presses.tools,
            ));
        Bound::new(binder, "core.card.header", row)
            .item(key.clone())
            .role("group")
            .report(key, Value::Object(acts))
    }
}

/// The title of the space apps button of a card head.
const SPACE_APPS: &str = "스페이스 앱";

/// The title of ≡ of a card head.
pub const TAB_LIST: &str = "탭 목록";

/// The title of ⋯ of a card head, which is also the title of its menu.
pub const CARD_TOOLS: &str = "카드 도구";

/// paired returns the index of the group split tool toward right in tools when the group split tool toward bottom follows it: one
/// frame holds the two.
fn paired(tools: &[HeadTool]) -> Option<usize> {
    tools
        .windows(2)
        .position(|pair| pair[0].status == "group-x" && pair[1].status == "group-y")
}

/// pair_label is the accessible name of the frame of the group split tools: the names of its two tools in `cardTools`.
fn pair_label() -> String {
    let d = declarations();
    format!("{}, {}", d.card_tool("group-x"), d.card_tool("group-y"))
}

/// tools_width returns the width in points of the tool row of tools: the buttons `card-acts-gap` apart inside the padding
/// `card-acts-pad` and the border of the theme width, with the frame of the group split tools; 0 without a tool.
fn tools_width(look: &Look, tools: &[HeadTool]) -> f64 {
    if tools.is_empty() {
        return 0.;
    }
    let bw = f64::from(f32::from(look.palette.bw));
    let count = tools.len() as f64;
    let frame = match paired(tools) {
        Some(_) => 2. * (points("card-group-frame-pad") + bw),
        None => 0.,
    };
    count * points("card-button")
        + (count - 1.) * points("card-acts-gap")
        + 2. * (points("card-acts-pad") + bw)
        + frame
}

/// kept_width returns the width in points of the tools of tools that a folded head keeps beside ⋯, each with the head gap.
fn kept_width(tools: &[HeadTool]) -> f64 {
    let kept = tools.iter().filter(|tool| tool.kept()).count() as f64;
    kept * (points("card-button") + points("card-head-gap"))
}

/// head_acts returns the state of each tool of tools in the stage tools_fit, the `acts` of a head: whether it is enabled, whether
/// the head hides it and its title.
fn head_acts(tools: &[HeadTool], tools_fit: ToolsFit) -> Map<String, Value> {
    tools
        .iter()
        .map(|tool| {
            let hidden = match tools_fit {
                ToolsFit::Bar => false,
                ToolsFit::Menu => !tool.kept(),
                ToolsFit::All => true,
            };
            (
                tool.status.to_string(),
                json!({"enabled": tool.enabled, "hidden": hidden, "title": tool.title}),
            )
        })
        .collect()
}

/// tool_parts draws the tools of the head of key in the stage tools_fit: in the stage `bar` the tool row with the two group split
/// tools in one frame, in the stage `menu` the kept tools, and each tool that the stage does not show out of the layout. after tells
/// that the tool row stands directly after the shown row of the overlay toggles, where it takes no free room of the head (F1987-46.2).
fn tool_parts(
    binder: &Rc<Binder>,
    key: &SharedString,
    look: Look,
    (tools, tools_fit): (Vec<HeadTool>, ToolsFit),
    after: bool,
) -> Vec<AnyElement> {
    let pair = paired(&tools);
    let tool_button =
        |tool: HeadTool, shown: bool| head_tool(binder, key.clone(), tool, look, shown);
    match tools_fit {
        ToolsFit::Bar => {
            let mut row = Vec::new();
            let mut tools = tools.into_iter().enumerate().peekable();
            while let Some((index, tool)) = tools.next() {
                match tools.next_if(|_| Some(index) == pair) {
                    Some((_, next)) => row.push(
                        // The frame is cardToolPair of the spec, a group named by the names of its two tools.
                        CardToolPair::new(pair_label(), head_dot_look(look))
                            .children([tool_button(tool, true), tool_button(next, true)])
                            .into_any_element(),
                    ),
                    None => row.push(tool_button(tool, true).into_any_element()),
                }
            }
            // The row is cardToolRow of the spec: the tools inside its framed padding at the end of the head.
            vec![
                CardToolRow::new(after, head_dot_look(look))
                    .children(row)
                    .into_any_element(),
            ]
        }
        stage => tools
            .into_iter()
            .map(|tool| {
                let shown = stage == ToolsFit::Menu && tool.kept();
                tool_button(tool, shown).into_any_element()
            })
            .collect(),
    }
}

/// badge_width returns the width in points of the Badge with text as it lays out in window: the text at `set-text-xs` in the semibold
/// weight and `set-badge-pad` at each side.
fn badge_width(text: &str, window: &Window) -> f64 {
    let mut run = window.text_style().to_run(text.len());
    run.font.weight = FontWeight::SEMIBOLD;
    let line =
        window
            .text_system()
            .layout_line(text, declarations().length("set-text-xs"), &[run], None);
    // A text element lays out at the whole points above the width of its line.
    f64::from(f32::from(line.width.ceil())) + 2. * points("set-badge-pad")
}

/// overlays_width returns the width in points that the toggles of overlays lay out in window with `card-acts-gap` between them, 0
/// without one.
fn overlays_width(overlays: &[OverlayToggle], window: &Window) -> f64 {
    if overlays.is_empty() {
        return 0.;
    }
    let gaps = (overlays.len() - 1) as f64 * points("card-acts-gap");
    gaps + overlays
        .iter()
        .map(|toggle| toggle.width(window))
        .sum::<f64>()
}

/// OverlayToggle is the toggle of a tab overlay of the shown tab of a card head: the part `controlsOverlayToggle` of
/// docs/spec/components/controls.json ([ControlsOverlayToggle]), keyed by `<tab id>/<overlay>` and pressed while its overlay is
/// shown. It runs `core.tab.overlay` with its press, and its title names what a press shows. A toggle that the head folds into ⋯
/// is recorded out of the layout with its press ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[derive(IntoElement)]
pub struct OverlayToggle {
    binder: Rc<Binder>,
    key: SharedString,
    label: SharedString,
    shown: bool,
    look: Look,
    press: Press,
    in_head: bool,
}

impl OverlayToggle {
    /// new returns the toggle key, `<tab id>/<overlay>`, of the overlay with the label label, pressed while shown is true, which
    /// runs press.
    pub fn new(
        binder: &Rc<Binder>,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        shown: bool,
        look: Look,
        press: Press,
    ) -> Self {
        Self {
            binder: binder.clone(),
            key: key.into(),
            label: label.into(),
            shown,
            look,
            press,
            in_head: true,
        }
    }

    /// in_head keeps the toggle in the layout of the head when in_head is true and out of it otherwise.
    fn in_head(mut self, in_head: bool) -> Self {
        self.in_head = in_head;
        self
    }

    /// width returns the width in points that the toggle lays out in window: its label at the small text size, the padding
    /// `u-4` and the border on each side. The label takes the font of the text style of window, which the head reads where it
    /// draws the toggle.
    fn width(&self, window: &Window) -> f64 {
        let size = self.look.text("text-small-at-base");
        let run = window.text_style().to_run(self.label.len());
        let line = window
            .text_system()
            .layout_line(&self.label, size, &[run], None);
        // A text element lays out at the whole points above the width of its line.
        f64::from(f32::from(line.width.ceil()))
            + 2. * points("u-4")
            + 2. * f64::from(f32::from(self.look.palette.bw))
    }
}

impl RenderOnce for OverlayToggle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        if self.in_head {
            return ControlsOverlayToggle::new(
                &self.binder,
                "core.tab.overlay",
                self.label,
                self.key,
                self.shown,
                self.look.unframed(),
            )
            .on_press(self.press)
            .into_any_element();
        }
        Bound::absent(self.binder, "core.tab.overlay")
            .role("button")
            .text(self.label)
            .disabled(false)
            .command("core.tab.overlay")
            .on_press(self.press)
            .into_any_element()
    }
}

// generated:begin cardBody by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardBody is the body of a content card, which holds the surface of its active tab: a box that fills the width of its column and grows
/// into its height, which holds its children.
#[derive(IntoElement, Default)]
pub struct CardBody {
    children: Vec<gpui_kit::AnyElement>,
}

impl CardBody {
    /// new returns the body of a content card, which holds the surface of its active tab of no child.
    pub fn new() -> Self {
        Self::default()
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

impl ParentElement for CardBody {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardBody {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .relative()
            .w_full()
            .flex_grow(1.)
            .min_h(px(0.))
            .children(self.children)
    }
}

// generated:end cardBody
// generated:begin cardStatus by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardStatus is the status line of a content card under its top line in edge, rule at the seam: a row, recorded as the element of its name
/// keyed by its item with the role status. Its children are its items.
#[derive(IntoElement)]
pub struct CardStatus {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    height: Pixels,
    seam: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardStatus {
    /// new returns the status line of a content card under its top line in edge, rule at the seam of the element name name.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        height: Pixels,
        seam: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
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

impl ParentElement for CardStatus {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardStatus {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "status", self.name.clone())
            .flex()
            .items_center()
            .flex_none()
            .relative()
            .overflow_hidden()
            .h(self.height)
            .px(self.look.step("u-4"))
            .w_full()
            .border_t(p.bw)
            .border_color(if self.seam { p.rule } else { p.edge })
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("status")
    }
}

// generated:end cardStatus
// generated:begin cardStatusText by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

use crate::components::StackFont as _;
/// CardStatusText is the text of the status line of a card, in one line at the caption size that ends in an ellipsis where the line cuts
/// it, showing text in the color color. It is no element.
#[derive(IntoElement)]
pub struct CardStatusText {
    text: SharedString,
    color: Rgba,
    look: FrameLook,
}

impl CardStatusText {
    pub fn new(text: impl Into<SharedString>, color: Rgba, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            color,
            look: look.unframed(),
        }
    }
}

impl CardStatusText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(
                self.look.text("text-caption-at-base")
                    * declarations().unit("letter-spacing", "em"),
            )
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.color)
            .child(self.text)
    }
}

impl RenderOnce for CardStatusText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end cardStatusText
// generated:begin cardSurfaceStatus by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardSurfaceStatus is the state of the shown surface at the start of the status line of a card: its mark, its label and, once it failed,
/// its reload button: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardSurfaceStatus {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardSurfaceStatus {
    /// new returns the state of the shown surface at the start of the status line of a card: its mark, its label and, once it failed, its reload button.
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

impl ParentElement for CardSurfaceStatus {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardSurfaceStatus {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .relative()
            .overflow_hidden()
            .gap(self.look.length("surface-status-gap"))
            .mr(self.look.length("surface-status-margin"))
            .children(self.children)
    }
}

// generated:end cardSurfaceStatus
// generated:begin cardSurfaceMark by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardSurfaceMark is the mark of the state of the shown surface: a ring with its top quarter clear that turns while the surface loads, a
/// dot once it failed, drawing the declared icon icon in muted, which turns while turning is set.
#[derive(IntoElement)]
pub struct CardSurfaceMark {
    icon: SharedString,
    turning: bool,
    look: FrameLook,
}

impl CardSurfaceMark {
    pub fn new(icon: impl Into<SharedString>, turning: bool, look: FrameLook) -> Self {
        Self {
            icon: icon.into(),
            turning,
            look: look.unframed(),
        }
    }
}

impl RenderOnce for CardSurfaceMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.look.palette.muted;
        let size = declarations().length("spinner");
        let icon = crate::components::Icon::new(self.icon.clone(), size)
            .text_color(color)
            .drawn("spinner");
        if !self.turning || crate::components::reduce_motion(window, cx) {
            return div().flex_none().child(icon).into_any_element();
        }
        let turn = Duration::from_secs_f32(declarations().unit("spinner-turn", "s"));
        svg()
            .path(icon.path())
            .flex_none()
            .size(size)
            .text_color(color)
            .with_animation(
                ElementId::Name(format!("cardSurfaceMark/{}", self.icon).into()),
                Animation::new(turn).repeat(),
                |mark, delta| mark.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    }
}

// generated:end cardSurfaceMark
// generated:begin tabRenameField by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// TabRenameField is the rename field that replaces a space or project tab or a group name while it is renamed: the field over an input state, the element of its name with the role textbox, whose value handler sets the text
/// and runs the change handler. It takes the focus with its whole text selected when it appears, runs its change handler with each typed
/// text, commits on Enter and on the loss of the focus, and cancels on Escape.
#[derive(IntoElement)]
pub struct TabRenameField {
    binder: Rc<Binder>,
    name: SharedString,
    state: gpui_kit::Entity<gpui_kit::base::input::InputState>,
    width: Pixels,
    text: Pixels,
    grow: bool,
    look: FrameLook,
    change: Option<crate::binder::Text>,
    commit: Option<Press>,
    cancel: Option<Press>,
}

/// TabRenameFieldEvents is the subscription of a TabRenameField to its input, with the handlers of the last frame that drew it.
struct TabRenameFieldEvents {
    handlers: Rc<std::cell::RefCell<(Option<crate::binder::Text>, Option<Press>)>>,
    _subscription: gpui_kit::Subscription,
}

impl TabRenameField {
    /// new returns the field of the element name name over the input state state, width wide with the text size text, or growing into
    /// the room of the name that it replaces while grow is set.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        state: &gpui_kit::Entity<gpui_kit::base::input::InputState>,
        (width, text): (Pixels, Pixels),
        grow: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            state: state.clone(),
            width,
            text,
            grow,
            look,
            change: None,
            commit: None,
            cancel: None,
        }
    }

    /// on_change sets the handler that each typed text runs.
    pub fn on_change(mut self, change: crate::binder::Text) -> Self {
        self.change = Some(change);
        self
    }

    /// on_commit sets the handler that Enter and the loss of the focus run.
    pub fn on_commit(mut self, commit: Press) -> Self {
        self.commit = Some(commit);
        self
    }

    /// on_cancel sets the handler that Escape runs.
    pub fn on_cancel(mut self, cancel: Press) -> Self {
        self.cancel = Some(cancel);
        self
    }
}

impl RenderOnce for TabRenameField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::{
            Focusable,
            base::input::{Input, InputEditorStyle, InputEvent},
        };
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/rename", self.name).into());
        let state = self.state.clone();
        let fresh = window.use_keyed_state(id.clone(), cx, |_, _| true);
        let events = window.use_keyed_state(
            ElementId::Name(format!("{}/rename/events", self.name).into()),
            cx,
            move |window, cx| {
                let handlers: Rc<std::cell::RefCell<(Option<crate::binder::Text>, Option<Press>)>> =
                    Rc::default();
                // The input also reports a change for a key that leaves the text as it was, such as Enter, so the field runs the
                // change handler only for a text that differs from the last one.
                let last = std::cell::RefCell::new(state.read(cx).value());
                let subscription = cx.subscribe_in(&state, window, {
                    let handlers = handlers.clone();
                    move |_, state, event: &InputEvent, window, cx| {
                        let (change, commit) = handlers.borrow().clone();
                        match event {
                            InputEvent::Change => {
                                let text = state.read(cx).value();
                                if *last.borrow() != text {
                                    last.replace(text.clone());
                                    if let Some(change) = change {
                                        change(text, window, cx);
                                    }
                                }
                            }
                            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                                if let Some(commit) = commit {
                                    commit(window, cx);
                                }
                            }
                            InputEvent::Focus => {}
                        }
                    }
                });
                TabRenameFieldEvents {
                    handlers,
                    _subscription: subscription,
                }
            },
        );
        *events.read(cx).handlers.borrow_mut() = (self.change.clone(), self.commit.clone());
        let look = self.look;
        let selection = crate::components::mix(
            self.look.palette.focus,
            declarations().share("rename-selection-mix"),
            self.look.palette.bg,
        );
        self.state.update(cx, |state, _| {
            state.set_editor_style(InputEditorStyle {
                foreground: self.look.palette.fg.into(),
                muted_foreground: p.muted.into(),
                caret: self.look.palette.fg.into(),
                selection: selection.into(),
                ..InputEditorStyle::default()
            })
        });
        // The field takes the focus with its whole text selected when it appears.
        if *fresh.read(cx) {
            fresh.update(cx, |fresh, _| *fresh = false);
            self.state.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
        }
        let cancel = self.cancel.clone();
        let start = declarations().length("tab-pad-x") - p.bw - look.length("bar-tab-root-pad");
        let field = div()
            .id(ElementId::Name(format!("{}/rename/box", self.name).into()))
            .flex()
            .items_center()
            .when(self.grow, |field| {
                field.flex_grow(1.).flex_shrink(1.).min_w(px(0.)).ml(start)
            })
            .when(!self.grow, |field| field.flex_none().w(self.width))
            .h(look.length("bar-tab-root-h"))
            .px(look.length("bar-tab-root-pad"))
            .border(p.bw)
            .border_color(self.look.palette.focus)
            .rounded(look.radius_small())
            .bg(self.look.palette.bg)
            .text_color(self.look.palette.fg)
            .text_size(self.text)
            .line_height(look.line(self.text))
            .on_key_down(move |event: &gpui_kit::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(cancel) = cancel.as_ref()
                {
                    cx.stop_propagation();
                    cancel(window, cx);
                }
            })
            .child(Input::new(&self.state));
        let focus = self.state.focus_handle(cx);
        let (state, change) = (self.state.clone(), self.change.clone());
        // The Input of gpui-base gives its editor no role, so the box of the field takes the role of the spec and its value as its name.
        let field = crate::components::accessible(field, "textbox", state.read(cx).value());
        crate::components_binder::Bound::new(self.binder, self.name, field)
            .role("textbox")
            .focus(&focus)
            .disabled(false)
            .on_value(Rc::new(
                move |value: &str, window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| {
                        state.set_value(value.to_string(), window, cx)
                    });
                    focus.focus(window, cx);
                    if let Some(change) = change.as_ref() {
                        change(value.to_string().into(), window, cx);
                    }
                },
            ))
    }
}

// generated:end tabRenameField
// generated:begin spaceTab by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// SpaceTab is a space tab chip in the row of the spaces: its activity icon, its title and its close control: the whole chip is the element
/// of its name with the role button, whose press picks it and whose double press runs its rename. The icon of its activity stands before
/// its title, and its close control, a button of its own (SpaceTabClose), after it.
#[derive(IntoElement)]
pub struct SpaceTab {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    title: SharedString,
    on: bool,
    activity: Option<(SharedString, SharedString)>,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    rename: Option<Press>,
    close: Option<SpaceTabClose>,
}

impl SpaceTab {
    /// new returns the chip key of the element name name with the title title.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            title: title.into(),
            on: false,
            activity: None,
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            rename: None,
            close: None,
        }
    }

    /// on marks the chip in front.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// activity shows the icon of the activity activity as the element name, and none for None.
    pub fn activity(
        mut self,
        name: impl Into<SharedString>,
        activity: Option<impl Into<SharedString>>,
    ) -> Self {
        let name = name.into();
        self.activity = activity.map(|activity| (name, activity.into()));
        self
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

    /// on_rename sets the handler that a double press runs.
    pub fn on_rename(mut self, rename: Press) -> Self {
        self.rename = Some(rename);
        self
    }

    /// close sets the close control of the chip.
    pub fn close(mut self, close: SpaceTabClose) -> Self {
        self.close = Some(close);
        self
    }
}

impl RenderOnce for SpaceTab {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let look = self.look;
        let p = look.palette;
        let d = declarations();
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.key).into()),
            window,
            cx,
        );
        let (color, fill) = match (self.on, hover) {
            (true, _) => (self.look.palette.fg, self.look.palette.acc_soft),
            (false, true) => (
                self.look.palette.fg3,
                crate::components::mix(p.fg, d.number("alpha-2"), crate::components::transparent()),
            ),
            (false, false) => (self.look.palette.fg3, crate::components::transparent()),
        };
        let (high, pad) = (look.length("space-tab-h"), look.length("space-tab-pad"));
        let size = look.text("text-control-at-base");
        let (icon, gap) = crate::components_activity::activity_mark(size);
        let key = self.key.clone();
        let close = self
            .close
            .map(|close| close.drawn(key, color, size, window, cx));
        let press = self.press.clone();
        let rename = self.rename.clone();
        let chip = crate::components::accessible(div().id(id), "button", self.title.clone())
            .flex()
            .items_center()
            .flex_none()
            .h(high)
            .pl(pad)
            .pr(pad)
            .rounded(d.length("bar-tab-radius") * look.frame)
            .bg(fill)
            .on_hover(on_hover)
            .on_click(move |event, window, cx| {
                if event.click_count() == 2 {
                    if let Some(rename) = rename.as_ref() {
                        rename(window, cx);
                    }
                } else if let Some(press) = press.as_ref() {
                    press(window, cx);
                }
            })
            .when_some(self.activity, |chip, (name, activity)| {
                chip.child(div().flex_none().mr(gap).child(
                    crate::components_activity::ActivityIcon::new(
                        &self.binder,
                        (name, self.key.clone()),
                        activity.clone(),
                        declarations().activity_name(&activity).to_string(),
                        size,
                        crate::components::Look {
                            palette: look.palette,
                            size: look.size,
                        },
                    ),
                ))
            })
            .child(
                div()
                    .min_w_0()
                    .max_w(look.length("bar-tab-max-w"))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(look.text("bar-tab-at-base"))
                    .text_color(color)
                    .child(self.title.clone()),
            )
            .children(close);
        let bound = crate::components_binder::Bound::new(self.binder, self.name, chip)
            .role("button")
            .text(self.title)
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end spaceTab
// generated:begin spaceTabClose by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// SpaceTabClose is the close control of a space tab, shown while the project has more than one space: the element of its name with the
/// role button and the text ✕, whose press runs its handler and does not reach its chip, with the padding bar-tab-x-pad on each side and
/// the opacity bar-tab-x-opacity until the pointer stands on it.
pub struct SpaceTabClose {
    binder: Rc<Binder>,
    name: SharedString,
    press: Press,
    look: FrameLook,
}

impl SpaceTabClose {
    /// new returns the close control of the element name name whose press runs press.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        press: Press,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            press,
            look,
        }
    }

    /// drawn returns the control of the chip key, its mark in color at the text size size.
    pub fn drawn(
        self,
        key: SharedString,
        color: Rgba,
        size: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let look = self.look;
        let (hover, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, key).into()),
            window,
            cx,
        );
        let press = self.press.clone();
        let mark = crate::components::accessible(
            div().id(ElementId::Name(format!("{}/{}", self.name, key).into())),
            "button",
            "✕",
        )
        .flex()
        .items_center()
        .flex_none()
        .h(look.line(size))
        .ml(look.length("bar-tab-gap"))
        .px(look.length("bar-tab-x-pad"))
        .text_size(size)
        .text_color(color)
        .when(!hover, |mark| {
            mark.opacity(declarations().number("bar-tab-x-opacity"))
        })
        .on_hover(on_hover)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            press(window, cx)
        })
        .child("✕");
        crate::components_binder::Bound::new(self.binder, self.name, mark)
            .role("button")
            .text("✕")
            .disabled(false)
            .on_press(self.press)
    }
}

// generated:end spaceTabClose
// generated:begin cardHead by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// card_head_row returns the head row of a content card of width by height in the colors of look: a row with the padding card-head-pad and
/// the gap card-head-gap, clipped, with its line under it in line, the line of its seam, and the dot CardHeadDot first; CardHead adds its
/// buttons and tabs.
pub fn card_head_row(look: Look, width: Pixels, height: Pixels, line: Rgba) -> Div {
    let d = declarations();
    div()
        .w(width)
        .h(height)
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .px(d.length("card-head-pad"))
        .gap(d.length("card-head-gap"))
        .overflow_hidden()
        .border_b(look.palette.bw)
        .border_color(line)
        .child(CardHeadDot::new(head_dot_look(look)))
}

// generated:end cardHead

// generated:begin groupCard by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// GroupTokens are the tokens of a theme and mode that the colors of a group card follow: the stage bg, the card, the edge, the rule
/// and the rail.
#[derive(Clone, Copy, Debug)]
pub struct GroupTokens {
    pub bg: Rgba,
    pub card: Rgba,
    pub edge: Rgba,
    pub rule: Rgba,
    pub rail: Rgba,
}

/// GroupColors are the colors of a group card at its level (`groupLook` of the page): its header, the line under its header, its body
/// and the line of its frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupColors {
    pub head: Rgba,
    pub line: Rgba,
    pub body: Rgba,
    pub frame: Rgba,
}

impl GroupColors {
    /// of returns the colors of the frame and the body of a group card whose members stand on level, from tokens, whether the cards share
    /// one line (seam) and the chrome value group-fill-fade (fade): the header in card; the line under it in edge with a gap and in rule at
    /// the seam; the body bg mixed into card by fade to the power of level, each channel of eight bits rounded, as the shared cases of
    /// `docs/spec/cases/group-look.json` state; the frame in rail for a group that a plugin owns (owned) and in edge otherwise.
    pub fn of(tokens: GroupTokens, level: i32, seam: bool, fade: f64, owned: bool) -> GroupColors {
        let share = fade.powi(level);
        let eight = |channel: f32| (f64::from(channel) * 255.).round();
        let channel =
            |a: f32, b: f32| ((eight(a) * share + eight(b) * (1. - share)).round() / 255.) as f32;
        let (bg, card) = (tokens.bg, tokens.card);
        GroupColors {
            head: tokens.card,
            line: if seam { tokens.rule } else { tokens.edge },
            body: Rgba {
                r: channel(bg.r, card.r),
                g: channel(bg.g, card.g),
                b: channel(bg.b, card.b),
                a: 1.,
            },
            frame: if owned { tokens.rail } else { tokens.edge },
        }
    }

    /// level returns the colors of a group card whose members stand on level in the colors of look, owned when a plugin owns it, with
    /// the chrome value group-fill-fade.
    pub fn level(look: &Look, level: i32, seam: bool, owned: bool) -> GroupColors {
        let p = look.palette;
        let tokens = GroupTokens {
            bg: p.bg,
            card: p.card,
            edge: p.edge,
            rule: p.rule,
            rail: p.rail,
        };
        GroupColors::of(
            tokens,
            level,
            seam,
            f64::from(declarations().number("group-fill-fade")),
            owned,
        )
    }
}

/// group_focus_color returns the color of the frame line of a group card that holds the focused card depth levels below it, 1 for the group
/// card that holds the card directly: focus mixed into edge by the chrome value group-focus-fade to the power of depth.
pub fn group_focus_color(palette: &Palette, depth: usize) -> Rgba {
    let fade = declarations().number("group-focus-fade");
    // default: a depth beyond i32 fades as the deepest depth.
    let depth = i32::try_from(depth).unwrap_or(i32::MAX);
    mix(palette.focus, fade.powi(depth), palette.edge)
}

/// group_card draws the frame and the body of a group card key at its rectangle rect in the stage, the element `core.group` with the role
/// `group`, which runs press when the binder presses it: its body in the body color of colors, clipped to the radius of frame, with its
/// header at its top, and its frame over the body. At the seam it draws no frame of its own, except the mark of the focus, which colors the
/// line of the plane around it. The element reports for key `focus`, the number of levels from the focused card up to the group card, or
/// null.
pub fn group_card(
    binder: &Rc<Binder>,
    look: &Look,
    (key, rect): (SharedString, Bounds<Pixels>),
    press: Press,
    (colors, frame): (GroupColors, Frame),
    focus: Option<usize>,
    header: impl IntoElement,
) -> impl IntoElement {
    let (width, height) = (rect.size.width, rect.size.height);
    let framed = frame.border > Pixels::ZERO || frame.color != look.palette.edge;
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .w(width)
        .h(height)
        .child(
            Bound::new(
                binder.clone(),
                "core.group",
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .size_full()
                            .rounded(frame.radius)
                            .overflow_hidden()
                            .bg(colors.body)
                            .child(header),
                    )
                    .when(framed, |card| {
                        card.child(group_frame(look, frame, px(0.), px(0.), width, height))
                    }),
            )
            .role("group")
            .on_press(press)
            .report(key, json!({ "focus": focus })),
        )
}

/// group_frame draws the frame of a group card at left and top in its parent, width by height, over the header, so the line runs
/// around the whole card. With a border, frame draws the border and the radius of a card; at the seam the card has no border of its
/// own, and the frame draws the line of the theme border width one line outside the rectangle, square, so the mark of the focus
/// colors that line.
pub fn group_frame(
    look: &Look,
    frame: Frame,
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
) -> impl IntoElement {
    let line = look.palette.bw;
    let seam = frame.border == Pixels::ZERO;
    div()
        .absolute()
        .when(seam, |outline| {
            outline
                .left(left - line)
                .top(top - line)
                .w(width + line * 2.)
                .h(height + line * 2.)
                .border(line)
        })
        .when(!seam, |outline| {
            outline
                .left(left)
                .top(top)
                .w(width)
                .h(height)
                .border(frame.border)
                .rounded(frame.radius)
        })
        .border_color(frame.color)
}

// generated:end groupCard

// generated:begin cardTab by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// TabMenu is the handler that a right click on a tab button runs with the point of the click in the window. It is a type of the component
/// set, so the component file exports no alias of a GPUI type (F1987-37.06).
#[derive(Clone)]
pub struct TabMenu(Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>);

impl TabMenu {
    /// new returns the handler that runs menu with the point of the click in the window.
    pub fn new(menu: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static) -> Self {
        Self(Rc::new(menu))
    }
}

/// CardTab is a tab of a card head: the whole tab is the button `core.card.tab`, which shows the tab, with its name in card-tab-at-base
/// inside the padding tab-pad-y and tab-pad-x, cut at tab-max-w, and the close control CardTabClose after the name; it shows its whole name
/// or its tip as its tooltip. The tab in front takes bg as its fill and fg as its text; a tab behind has fg2, and fg while the pointer
/// stands on it. The icon of its activity stands before the name. The tab in front draws its border, the border width of the theme in rule,
/// over the tab, so it takes no room from the name, on every card: only the card shows the focus. A press and drag of the tab carries its
/// drag command as a TabDrag, which its hold starts, and the release completes the command with the target of the drop; a dragged tab
/// stands at tab-dragging-opacity. A tab that its head does not show is recorded out of the layout with its close control, and the active
/// tab of a head that shows one tab shrinks to the room of the head.
#[derive(IntoElement)]
pub struct CardTab {
    binder: Rc<Binder>,
    key: SharedString,
    title: SharedString,
    tip: Option<SharedString>,
    activity: Option<SharedString>,
    on: bool,
    look: Look,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
    close: Option<Press>,
    menu: Option<TabMenu>,
    hold: Option<TabHold>,
    dragging: bool,
    shown: bool,
    shrinks: bool,
}

impl CardTab {
    /// new returns the tab key of a card with the title title.
    pub fn new(
        binder: &Rc<Binder>,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        look: Look,
    ) -> Self {
        Self {
            binder: binder.clone(),
            key: key.into(),
            title: title.into(),
            tip: None,
            activity: None,
            on: false,
            look,
            press: None,
            commands: crate::settings_controls::Gestures::default(),
            close: None,
            menu: None,
            hold: None,
            dragging: false,
            shown: true,
            shrinks: false,
        }
    }

    /// width returns the width in points that the tab lays out in window when it does not shrink: its padding, its name and its
    /// close control at their text widths, at most tab-max-w.
    fn width(&self, window: &Window) -> f64 {
        let size = self.look.text("card-tab-at-base");
        let font = crate::components::FontStack::declared(
            declarations().font_stack(declarations().token("card-tab-font")),
        );
        let text = |text: &str| {
            let run = crate::components::stack_run(&font, window, text.len());
            let line = window.text_system().layout_line(text, size, &[run], None);
            // A text element lays out at the whole points above the width of its line.
            f64::from(f32::from(line.width.ceil()))
        };
        let close = match self.close {
            Some(_) => points("tab-gap") + 2. * points("tab-x-pad") + text(TAB_CLOSE_MARK),
            None => 0.,
        };
        let activity = match self.activity {
            Some(_) => {
                let (icon, gap) = activity_mark(size);
                f64::from(f32::from(icon + gap))
            }
            None => 0.,
        };
        (2. * points("tab-pad-x") + activity + text(&self.title) + close).min(points("tab-max-w"))
    }

    /// activity shows the icon of the activity activity of the tab before the name, and none for None.
    pub fn activity(mut self, activity: Option<impl Into<SharedString>>) -> Self {
        self.activity = activity.map(Into::into);
        self
    }

    /// tip gives the tab the tooltip tip in place of its title.
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// on marks the active tab of its card.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// on_press sets the handler that a press of the tab runs.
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
            crate::settings_controls::Control::new("core.card.tab", self.title.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }

    /// on_close sets the handler that a press of the close control runs.
    pub fn on_close(mut self, close: Press) -> Self {
        self.close = Some(close);
        self
    }

    /// on_menu sets the handler that a right click on the tab runs with the point of the click.
    pub fn on_menu(mut self, menu: TabMenu) -> Self {
        self.menu = Some(menu);
        self
    }

    /// drag_command makes a drag of the tab run command, with the target of the drop.
    pub fn drag_command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self
            .commands
            .on(crate::settings_controls::Gesture::Drag, command);
        self
    }

    /// on_hold makes the start of a drag of the tab run hold with the drag.
    pub fn on_hold(mut self, hold: TabHold) -> Self {
        self.hold = Some(hold);
        self
    }

    /// dragging marks the tab that a drag carries, which stands at tab-dragging-opacity.
    pub fn dragging(mut self, dragging: bool) -> Self {
        self.dragging = dragging;
        self
    }
}

impl RenderOnce for CardTab {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        if !self.shown {
            let mut tab = Bound::absent(self.binder.clone(), "core.card.tab")
                .role("button")
                .text(self.title)
                .disabled(self.press.is_none());
            if let Some(press) = self.press {
                tab = tab.on_press(press);
            }
            if let Some(close) = self.close {
                tab = tab.part(
                    Bound::absent(self.binder, "core.card.tab-close")
                        .role("button")
                        .text(TAB_CLOSE_MARK)
                        .disabled(false)
                        .on_press(close),
                );
            }
            return tab;
        }
        let d = declarations();
        let p = self.look.palette;
        let size = self.look.text("card-tab-at-base");
        let font = crate::components::FontStack::declared(
            declarations().font_stack(declarations().token("card-tab-font")),
        );
        let (hover, on_hover) = hovered(
            ElementId::Name(format!("core.card.tab/{}/hover", self.key).into()),
            window,
            cx,
        );
        let color = if self.on {
            p.fg
        } else if hover {
            p.fg
        } else {
            p.fg2
        };
        let radius = self.look.radius_small();
        let line = px((f32::from(size) * d.number("line-height") + 1e-3).floor());
        let closing = self.close.clone().map(|close| {
            CardTabClose::new(
                &self.binder,
                "core.card.tab-close",
                TAB_CLOSE_MARK,
                self.key.clone(),
                TAB_CLOSE_TIP,
                TAB_CLOSE_TIP,
                color,
                self.look.unframed(),
            )
            .on_press(close)
        });
        let press = self.press.clone();
        let drag = self
            .commands
            .get(crate::settings_controls::Gesture::Drag)
            .cloned()
            .zip(self.hold.clone());
        // GPUI starts a drag only past its threshold: the tab keeps where the pointer went down, from frame to frame, for the hold.
        let pressed = window.use_keyed_state(
            ElementId::Name(format!("core.card.tab/{}/pressed", self.key).into()),
            cx,
            |_, _| std::cell::Cell::new(Point::<Pixels>::default()),
        );
        let down = pressed.clone();
        let tab = div()
            .id(ElementId::Name(
                format!("core.card.tab/{}", self.key).into(),
            ))
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .map(|tab| {
                if self.shrinks {
                    tab.flex_shrink(1.).min_w(px(0.))
                } else {
                    tab.flex_none()
                }
            })
            .max_w(d.length("tab-max-w"))
            .py(d.length("tab-pad-y"))
            .px(d.length("tab-pad-x"))
            .rounded(radius)
            .when(self.on, |tab| tab.bg(p.bg))
            .when(self.dragging, |tab| {
                tab.opacity(d.number("tab-dragging-opacity"))
            })
            .on_hover(on_hover)
            .tipped(
                // default: a tab without its own tooltip shows its title.
                self.tip.clone().unwrap_or_else(|| self.title.clone()),
                self.look,
            )
            .when_some(press, |tab, press| {
                tab.on_click(move |_, window, cx| {
                    // The release of a drag is no press of the tab.
                    if cx.has_active_drag() {
                        return;
                    }
                    press(window, cx)
                })
            })
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                down.read(cx).set(event.position)
            })
            .when_some(drag, |tab, (command, hold)| {
                tab.on_drag(TabDrag { command }, move |drag, _, window, cx| {
                    let at = pressed.read(cx).get();
                    hold(drag, at, window, cx);
                    // The tab stays at its place while it is dragged, and the drop preview shows where it goes, so the pointer
                    // carries no view.
                    cx.new(|_| EmptyView)
                })
            })
            .when_some(self.menu, |tab, menu| {
                tab.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    (menu.0)(event.position, window, cx)
                })
            })
            .when_some(self.activity, |tab, activity| {
                let (_, gap) = activity_mark(size);
                tab.child(div().flex_none().mr(gap).child(ActivityIcon::new(
                    &self.binder,
                    ("core.activity.tab", self.key.clone()),
                    activity.clone(),
                    declarations().activity_name(&activity).to_string(),
                    size,
                    self.look,
                )))
            })
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .stack_font(&font)
                    .text_size(size)
                    .line_height(line)
                    .text_color(color)
                    .child(self.title.clone()),
            )
            .children(closing.map(|close| div().flex_none().ml(d.length("tab-gap")).child(close)))
            .when(self.on, |tab| {
                tab.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded(radius)
                        .border(p.bw)
                        .border_color(p.rule),
                )
            });
        let bound = Bound::new(self.binder, "core.card.tab", tab)
            .role("button")
            .text(self.title)
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end cardTab

// generated:begin cardFrame by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// Frame is the frame of a card as the settings of the window give it: the width of its border and its corner radius, both 0 at the seam
/// (`cardBorder` and `cardRadius` of `settings.js`), and the color of its border, edge or the mark of the focus.
#[derive(Clone, Copy)]
pub struct Frame {
    pub border: Pixels,
    pub radius: Pixels,
    pub color: Rgba,
}

impl Frame {
    /// content returns the frame of a content card in the colors of palette: the border width and the radius of the theme, both 0 at the
    /// seam, in edge, or in focus while the card draws the focus ring (ring).
    pub fn content(palette: &Palette, seam: bool, ring: bool) -> Frame {
        Frame {
            border: if seam { px(0.) } else { palette.bw },
            radius: if seam { px(0.) } else { palette.r },
            color: if ring { palette.focus } else { palette.edge },
        }
    }
}

/// card_frame draws the frame of a content card of width by height: the fill card, the border and the radius of frame, clipped to the card,
/// with the parts of the card inside in a column: its header, its body and its status line. At the seam the card has no border of its own,
/// and a frame whose color is not edge, the focus ring, draws the line of the theme border width one line outside the card in that color.
pub fn card_frame(
    look: &Look,
    frame: Frame,
    width: Pixels,
    height: Pixels,
    parts: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let palette = &look.palette;
    let outline = frame.border == Pixels::ZERO && frame.color != palette.edge;
    let line = palette.bw;
    div()
        .relative()
        .w(width)
        .h(height)
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .bg(palette.card)
                .border(frame.border)
                .border_color(frame.color)
                .rounded(frame.radius)
                .children(parts),
        )
        .when(outline, |card| {
            card.child(
                div()
                    .absolute()
                    .left(-line)
                    .top(-line)
                    .w(width + line * 2.)
                    .h(height + line * 2.)
                    .border(line)
                    .border_color(frame.color),
            )
        })
}

// generated:end cardFrame

// generated:begin cardMiddle by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardMiddle is the room of a card under its head: the side at the left, the column of the content and the side at the right: a row of no
/// element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardMiddle {
    children: Vec<gpui_kit::AnyElement>,
}

impl CardMiddle {
    /// new returns the room of a card under its head: the side at the left, the column of the content and the side at the right.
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

impl ParentElement for CardMiddle {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardMiddle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end cardMiddle

// generated:begin cardColumn by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardColumn is the column of the content of a card between its sides: the side at the top, the body, the side at the bottom and the
/// status line: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardColumn {
    children: Vec<gpui_kit::AnyElement>,
}

impl CardColumn {
    /// new returns the column of the content of a card between its sides: the side at the top, the body, the side at the bottom and the status line.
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

impl ParentElement for CardColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            .children(self.children)
    }
}

// generated:end cardColumn

// generated:begin cardSideColumn by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardSideColumn is the place of a side at the left or the right of a card, in the width that the host gives: a row of no element name.
/// Its children are its items.
#[derive(IntoElement)]
pub struct CardSideColumn {
    width: Pixels,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardSideColumn {
    /// new returns the place of a side at the left or the right of a card, in the width that the host gives.
    pub fn new(width: Pixels, _look: FrameLook) -> Self {
        Self {
            width,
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

impl ParentElement for CardSideColumn {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardSideColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .w(self.width)
            .children(self.children)
    }
}

// generated:end cardSideColumn

// generated:begin cardSideRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardSideRow is the place of a side at the top or the bottom of a card, in the height that the host gives: a row of no element name. Its
/// children are its items.
#[derive(IntoElement)]
pub struct CardSideRow {
    height: Pixels,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardSideRow {
    /// new returns the place of a side at the top or the bottom of a card, in the height that the host gives.
    pub fn new(height: Pixels, _look: FrameLook) -> Self {
        Self {
            height,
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

impl ParentElement for CardSideRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardSideRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .h(self.height)
            .children(self.children)
    }
}

// generated:end cardSideRow

// generated:begin planeGutter by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneGutter is the gutter of the stage around the plane: the stage that holds the plane at its inset.
pub struct PlaneGutter;

impl PlaneGutter {
    /// stage returns the stage width by height that lies on the lines of its neighbours by share, its top, right, bottom and left, which it
    /// reaches over, with the edge edge and the parts parts (F1987-62.02).
    pub fn stage(
        edge: impl IntoElement,
        share: [Pixels; 4],
        width: Pixels,
        height: Pixels,
        parts: impl IntoIterator<Item = impl IntoElement>,
    ) -> Div {
        div()
            .relative()
            .flex_shrink_0()
            .mt(-share[0])
            .mr(-share[1])
            .mb(-share[2])
            .ml(-share[3])
            .w(width)
            .h(height)
            .overflow_hidden()
            .child(edge)
            .children(parts)
    }

    /// inset returns the inset of the plane in its stage: the gap gap, which holds the line of the stage, and the line of palette alone at
    /// the seam.
    pub fn inset(gap: f32, palette: &Palette) -> f32 {
        match gap {
            0. => f32::from(palette.bw),
            gap => gap,
        }
    }

    /// plane returns the element of the plane at inset in its stage, width by height, of the role group and the element name name.
    pub fn plane(
        binder: &Rc<Binder>,
        name: &'static str,
        inset: Pixels,
        width: Pixels,
        height: Pixels,
    ) -> impl IntoElement {
        div().absolute().left(inset).top(inset).child(
            crate::components_binder::Bound::new(binder.clone(), name, div().w(width).h(height))
                .role("group"),
        )
    }
}

// generated:end planeGutter

// generated:begin planeSeat by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneSeat is the place of one part of the plane at the rect that the card grid gives: a card, a group card, a window sidebar, a rule, a
/// divider, the rail or the drop preview, which fills it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct PlaneSeat {
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
    children: Vec<gpui_kit::AnyElement>,
}

impl PlaneSeat {
    /// new returns the place of one part of the plane at the rect that the card grid gives: a card, a group card, a window sidebar, a rule, a divider, the rail or the drop preview, which fills it.
    pub fn new(left: Pixels, top: Pixels, width: Pixels, height: Pixels, _look: FrameLook) -> Self {
        Self {
            left,
            top,
            width,
            height,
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

impl ParentElement for PlaneSeat {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PlaneSeat {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .absolute()
            .left(self.left)
            .top(self.top)
            .w(self.width)
            .h(self.height)
            .children(self.children)
    }
}

// generated:end planeSeat

/// card_status composes the content of the status line of a card: the status text in color and, before it, the failed state of the
/// surface of the shown tab when failed holds that tab and the press of its control: cardSurfaceStatus of the spec with its dot, the
/// state label Surface error in color, whose reason the error display shows, and the Reload button of the element `core.tab.reload`
/// with the key of the tab ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
pub fn card_status(
    binder: &Rc<Binder>,
    look: &Look,
    status: String,
    color: Rgba,
    failed: Option<(&str, Press)>,
) -> impl IntoElement {
    let failure = failed.map(|(tab, press)| {
        CardSurfaceStatus::new(look.unframed())
            .child(CardSurfaceMark::new(
                "surface-failed",
                false,
                look.unframed(),
            ))
            .child(CardStatusText::new("표면 오류", color, look.unframed()))
            .child(
                CardButton::new(
                    binder,
                    "core.tab.reload",
                    "다시 불러오기",
                    tab.to_string(),
                    "",
                    "",
                    false,
                    false,
                    false,
                    look.unframed(),
                )
                .on_press(press),
            )
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .children(failure)
        .child(CardStatusText::new(status, color, look.unframed()))
}

/// GroupPresses are the presses of a group header that run no head tool and no gesture of its name: ⋯.
pub struct GroupPresses {
    pub tools: Press,
}

/// GroupChoices are the choices that the owner of a group offers in its header, the chosen one and the handler that the press of a
/// segment runs with its choice ([owned groups](../../../docs/spec/groups.md#owned-groups)).
pub struct GroupChoices {
    pub choices: Vec<SharedString>,
    pub choice: SharedString,
    pub choose: Rc<dyn Fn(SharedString, &mut Window, &mut App)>,
}

/// choices_width returns the width of the Segmented of the choices offered as [ControlsSegmented] draws it in the text style of window: its border
/// and its padding `set-seg-pad`, each segment with its text at `set-text-sm`, semibold for the chosen one, and `set-seg-b-pad` on each
/// side, and `set-seg-pad` between the segments.
fn choices_width(look: &Look, offered: &GroupChoices, window: &Window) -> Pixels {
    let d = declarations();
    let size = d.length("set-text-sm");
    let (pad, side) = (d.length("set-seg-pad"), d.length("set-seg-b-pad"));
    let count = offered.choices.len() as f32;
    let segments = offered.choices.iter().fold(px(0.), |sum, choice| {
        let mut style = window.text_style();
        if *choice == offered.choice {
            style.font_weight = FontWeight::SEMIBOLD;
        }
        let run = style.to_run(choice.len());
        let line = window.text_system().layout_line(choice, size, &[run], None);
        // A text element lays out at the whole points above the width of its line.
        sum + line.width.ceil() + side * 2.
    });
    look.palette.bw * 2. + pad * 2. + pad * (count - 1.) + segments
}

/// GroupHeader composes the header of a group card ([headers](../../../docs/spec/groups.md#headers)): the generated [GroupHead] of
/// width and height in the head color of its colors with the line color under it, which starts its content inside the line of the
/// frame, none at the seam, holds its parts and is named `core.group.header`. In the
/// place of the tab strip it shows the name of the group, `core.group.name`, in fg2 at the small text size inside the padding
/// `tab-pad-x` of a tab, cut with an ellipsis, and then its tools; it folds through the head fold with the name as its one tab and no
/// leading button, so in the stage `menu` it keeps the fullscreen toggle and the leader mark beside ⋯ (`core.card.tools`), and in the
/// stage `all` shows ⋯ alone. The choices that the owner of the group offers stand after the name as the Segmented
/// `core.group.choices` of the accessible name of the placement label, whose segments `core.group.choice` run its handler with their choice
/// ([owned groups](../../../docs/spec/groups.md#owned-groups)). The icon of the activity of its group card, `core.activity.group`, stands immediately before the name,
/// `activity-icon-em` of the name size wide and `activity-gap-em` of it before the name, which drops its start padding beside the icon,
/// and the fold counts it with the name ([drawing](../../../docs/spec/activity.md#drawing)). The head reports for its group card the
/// state of each tool, as the head of a content card reports its `acts`. The name is the generated [GroupName], which fills the room
/// of the header outside its controls and runs the gestures of the header: a press clears the focus, a double press renames the group
/// and a drag carries its drag command as a [HeaderDrag], which runs its hold handler
/// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
#[derive(IntoElement)]
pub struct GroupHeader {
    binder: Rc<Binder>,
    key: SharedString,
    look: Look,
    colors: GroupColors,
    size: (Pixels, Pixels),
    seam: bool,
    name: SharedString,
    presses: GroupPresses,
    tools: Vec<HeadTool>,
    activity: Option<SharedString>,
    gestures: Gestures,
    hold: Option<HeaderHold>,
    field: Option<TabRenameField>,
    choices: Option<GroupChoices>,
}

impl GroupHeader {
    /// new returns the header of the group card key named name, width by height (size), in colors, at the seam or not (seam),
    /// whose ⋯ runs presses.
    pub fn new(
        binder: &Rc<Binder>,
        key: impl Into<SharedString>,
        (look, colors): (Look, GroupColors),
        (size, seam): ((Pixels, Pixels), bool),
        name: impl Into<SharedString>,
        presses: GroupPresses,
    ) -> Self {
        Self {
            binder: binder.clone(),
            key: key.into(),
            look,
            colors,
            size,
            seam,
            name: name.into(),
            presses,
            tools: Vec::new(),
            activity: None,
            gestures: Gestures::default(),
            hold: None,
            field: None,
            choices: None,
        }
    }

    /// choices shows the choices that the owner of the group offers after the name.
    pub fn choices(mut self, choices: GroupChoices) -> Self {
        self.choices = Some(choices);
        self
    }

    /// gestures sets the commands of the gestures of the name: its press, its double press and its drag.
    pub fn gestures(mut self, gestures: Gestures) -> Self {
        self.gestures = gestures;
        self
    }

    /// on_hold sets the handler that the start of a drag of the name runs with the drag.
    pub fn on_hold(mut self, hold: HeaderHold) -> Self {
        self.hold = Some(hold);
        self
    }

    /// renaming shows the rename field field in the place of the name ([headers](../../../docs/spec/groups.md#headers)).
    pub fn renaming(mut self, field: TabRenameField) -> Self {
        self.field = Some(field);
        self
    }

    /// activity shows the icon of the activity activity of the group card, which `workbench.json` declares, before the name.
    pub fn activity(mut self, activity: impl Into<SharedString>) -> Self {
        self.activity = Some(activity.into());
        self
    }

    /// tools sets the tools of the group card in the order of the header.
    pub fn tools(mut self, tools: Vec<HeadTool>) -> Self {
        self.tools = tools;
        self
    }

    /// widths returns the widths of the header that the fold reads: the name at the small text size in the font of the text style of
    /// window with the padding `tab-pad-x` on each side as its one tab, no lead, and the tool row and the kept tools.
    fn widths(&self, window: &Window) -> HeadWidths {
        let size = self.look.text("text-small-at-base");
        let run = window.text_style().to_run(self.name.len());
        let line = window
            .text_system()
            .layout_line(&self.name, size, &[run], None);
        // A text element lays out at the whole points above the width of its line.
        let mut name = f64::from(f32::from(line.width.ceil())) + 2. * points("tab-pad-x");
        if self.activity.is_some() {
            // The name drops its start padding beside the icon of the activity, which stands with its gap before it.
            let (icon, gap) = activity_mark(size);
            name += f64::from(f32::from(icon + gap)) - points("tab-pad-x");
        }
        // The content starts card-head-pad inside the line of the frame, which a card at the seam does not draw.
        let border = if self.seam {
            px(0.)
        } else {
            self.look.palette.bw
        };
        let pad = f64::from(f32::from(declarations().length("card-head-pad") + border));
        // The choices of the owner take their width and the head gap from the room of the name, as the elements that lead it do,
        // and fold into the ⋯ menu when the grab width of the name and ⋯ no longer fit beside them
        // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        let choices_width = match &self.choices {
            Some(offered) => f64::from(f32::from(choices_width(&self.look, offered, window))),
            None => 0.,
        };
        HeadWidths {
            width: f64::from(f32::from(self.size.0)),
            padding_left: pad,
            padding_right: pad,
            lead: 0.,
            overlays_width: 0.,
            choices_width,
            gap: points("card-head-gap"),
            tools_width: tools_width(&self.look, &self.tools),
            more_width: points("card-button"),
            kept_width: kept_width(&self.tools),
            tab_gap: points("card-tabs-gap"),
            peek: points("tab-peek-w"),
            min_tab: points("tab-min-w"),
            grab: points("tab-grab-w"),
            tab_widths: vec![name],
        }
    }
}

impl RenderOnce for GroupHeader {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let (tabs_fit, tools_fit, _, choices_fit) = fold_with_choices(&self.widths(window));
        // In the ham stage the name folds with its padding, so the choices and the head buttons keep their places
        // (docs/spec/groups.md#headers).
        let folded = tabs_fit == TabsFit::Ham;
        let look = self.look;
        let mut acts = head_acts(&self.tools, tools_fit);
        acts.insert("tools".into(), json!(tools_fit.name()));
        acts.insert("choices".into(), json!(choices_fit.name()));
        let size = look.text("text-small-at-base");
        let (_, gap) = activity_mark(size);
        let activity = self.activity.map(|activity| {
            div()
                .flex_none()
                .mr(gap - d.length("card-head-gap"))
                .child(ActivityIcon::new(
                    &self.binder,
                    ("core.activity.group", self.key.clone()),
                    activity.clone(),
                    d.activity_name(&activity).to_string(),
                    size,
                    look,
                ))
        });
        let lead = activity.is_some();
        let name = GroupName::new(
            &self.binder,
            "core.group.name",
            self.key.clone(),
            self.name,
            lead,
            folded,
            head_dot_look(look),
        )
        .commands(self.gestures);
        let name = match self.hold {
            Some(hold) => name.on_hold(hold),
            None => name,
        };
        let name = match self.field {
            Some(field) => field.into_any_element(),
            None => name.into_any_element(),
        };
        let more = head_button(
            &self.binder,
            ("core.card.tools", "core.card.tools"),
            self.key.clone(),
            ("card-more", CARD_TOOLS.into()),
            None,
            (true, None, tools_fit != ToolsFit::Bar),
            look,
            self.presses.tools,
        );
        let choices = self
            .choices
            .filter(|_| choices_fit == ChoicesFit::Bar)
            .map(|offered| {
                let choices = offered
                    .choices
                    .into_iter()
                    .map(|choice| Choice {
                        value: choice.clone(),
                        text: choice,
                        icon: None,
                        count: None,
                        disabled: false,
                    })
                    .collect();
                ControlsSegmented::new(
                    &self.binder,
                    "core.group.choices",
                    "core.group.choice",
                    choices,
                    look.unframed(),
                )
                .item(self.key.clone())
                .now(offered.choice)
                .label("배치")
                .on_choose(choosing(offered.choose))
            });
        // A group header has no overlay toggles, so its tool row stands after none (F1987-46.2).
        let tools = tool_parts(&self.binder, &self.key, look, (self.tools, tools_fit), false);
        // The header reports for its group card the state of each tool, as the head of a content card reports its acts.
        // The report is an element, which reports in the prepaint of the frame.
        let report = Reported::new(
            self.binder.clone(),
            "core.group.header",
            self.key.clone(),
            Value::Object(acts),
        );
        let row = GroupHead::new(
            &self.binder,
            "core.group.header",
            self.key,
            self.size.1,
            self.colors.head,
            self.colors.line,
            self.seam,
            look.unframed(),
        )
        .children(activity)
        .child(name)
        .children(choices)
        .children(tools)
        .child(more);
        div().w(self.size.0).flex_none().child(row).child(report)
    }
}

/// StageDrag holds the handlers of the drag of a group header over the stage
/// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)): to takes each point of the drag in plane points, the
/// plane standing at inset in the stage, and release takes the end of the drag, a release on the stage (true) or outside it (false).
/// along takes each point of the drag of a divider along its axis in the stage ([drawing](../../../docs/spec/groups.md#drawing)),
/// whose release is release too.
pub struct StageDrag {
    pub inset: Pixels,
    pub to: DragPoint,
    pub along: DragAlong,
    pub release: DragRelease,
}

/// DragAlong takes a point of the drag of a divider along its axis in the stage.
type DragAlong = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// DragPoint takes a point of the drag of a group header in plane points.
type DragPoint = Rc<dyn Fn(f64, f64, &mut Window, &mut App)>;

/// DragRelease takes the end of the drag of a group header: a release on the stage (true) or outside it (false).
type DragRelease = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// dragged gives the stage the handlers of the drag of a group header, of a tab and of a divider: each move of the pointer while a
/// [HeaderDrag] or a [TabDrag] is active runs to with the point in plane points, and while a [DividerDrag] is active along with the point along its axis in the
/// stage, wherever the pointer is, and the release of the left button runs release.
pub fn dragged(stage: Div, drag: StageDrag) -> Div {
    let StageDrag {
        inset,
        to,
        along,
        release,
    } = drag;
    let outside = release.clone();
    let number = |pixels: Pixels| f64::from(f32::from(pixels));
    stage
        .on_drag_move::<HeaderDrag>({
            let to = to.clone();
            move |event, window, cx| {
                let point = event.event.position - event.bounds.origin;
                to(number(point.x - inset), number(point.y - inset), window, cx);
            }
        })
        .on_drag_move::<TabDrag>(move |event, window, cx| {
            let point = event.event.position - event.bounds.origin;
            to(number(point.x - inset), number(point.y - inset), window, cx);
        })
        .on_drag_move::<DividerDrag>(move |event, window, cx| {
            let point = event.event.position - event.bounds.origin;
            let at = match event.drag(cx).across_y {
                true => point.y,
                false => point.x,
            };
            along(number(at), window, cx);
        })
        .capture_any_mouse_up(move |_, window, cx| release(true, window, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            outside(false, window, cx)
        })
}

/// card_place draws a content card at its rectangle rect in the stage, the element `core.card` of the key key with the role `group`,
/// which runs press when a person or the binder presses it and down when the pointer goes down on it, before the elements of
/// the card handle it; the card, the frame of [card_frame], fills the rectangle. The element
/// reports for key `ring`, whether the frame of the card draws the focus ring, as the page marks the focused card with
/// `data-focused`, and `mark`, the rectangle of the focus mark of the card in plane points or null without one, as `core.rail` reports
/// `focusMark` ([focus](../../../docs/spec/groups.md#focus)).
pub fn card_place(
    binder: &Rc<Binder>,
    (key, rect): (impl Into<SharedString>, Bounds<Pixels>),
    (press, down): (Press, Press),
    (ring, mark, card): (bool, Option<Bounds<Pixels>>, impl IntoElement),
) -> impl IntoElement {
    let key: SharedString = key.into();
    let number = |pixels: Pixels| f64::from(f32::from(pixels));
    let mark = mark.map(|mark| {
        json!({
            "x": number(mark.origin.x),
            "y": number(mark.origin.y),
            "w": number(mark.size.width),
            "h": number(mark.size.height),
        })
    });
    let click = press.clone();
    div()
        .absolute()
        .left(rect.origin.x)
        .top(rect.origin.y)
        .w(rect.size.width)
        .h(rect.size.height)
        .child(
            Bound::new(
                binder.clone(),
                "core.card",
                div()
                    .id(ElementId::Name(format!("core.card/{key}").into()))
                    .size_full()
                    .capture_any_mouse_down(move |_, window, cx| down(window, cx))
                    .on_click(move |_, window, cx| click(window, cx))
                    .child(card),
            )
            .item(key.clone())
            .role("group")
            .on_press(press)
            .report(key, json!({ "ring": ring, "mark": mark })),
        )
}

/// NativeView is the native view element of a surface: it fills the box that its parent gives it and records that box as the slot of
/// the surface in the prepaint of each frame, so the root element places the surface host there in the frame that draws the card
/// (K3 of [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)). It paints nothing: the window composition with the
/// surface hosts lies above the GPUI view (K2).
pub struct NativeView {
    slots: Rc<SurfaceSlots>,
    surface: SharedString,
}

impl NativeView {
    /// new returns the native view element of the surface surface, whose slot records into slots.
    pub fn new(slots: Rc<SurfaceSlots>, surface: impl Into<SharedString>) -> Self {
        Self {
            slots,
            surface: surface.into(),
        }
    }
}

impl Element for NativeView {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        self.slots.record(Slot {
            surface: self.surface.clone(),
            bounds,
            scale: window.scale_factor(),
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// The mark of the close control of a card tab.
const TAB_CLOSE_MARK: &str = "✕";

/// The tooltip of the close control of a card tab, the `title` of `.tab__x` of the page.
const TAB_CLOSE_TIP: &str = "닫기";

// generated:begin cardHeadDot by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardHeadDot is the accent dot at the start of a card head.
#[derive(IntoElement)]
pub struct CardHeadDot {
    look: FrameLook,
}

impl CardHeadDot {
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
        }
    }
}

impl RenderOnce for CardHeadDot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = self.look.palette.rail;
        let diameter = self.look.step("u-3");
        div().flex_none().size(diameter).rounded_full().bg(fill)
    }
}

// generated:end cardHeadDot

// generated:begin cardButton by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

use gpui_kit::base::TestTextExt as _;
/// CardButton is the workbench button of a card body, of the status of a surface and of the debug view, its label in an edged box, showing
/// label in the color fg, which the hover draws the border in rail. It is the element of its name with the role button.
#[derive(IntoElement)]
pub struct CardButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    title: SharedString,
    accessible: SharedString,
    disabled: bool,
    fill: bool,
    indebugtimelinerow: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl CardButton {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        title: impl Into<SharedString>,
        accessible: impl Into<SharedString>,
        disabled: bool,
        fill: bool,
        indebugtimelinerow: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            title: title.into(),
            accessible: accessible.into(),
            disabled,
            fill,
            indebugtimelinerow,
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
        control.disabled =
            self.disabled || (self.press.is_none() && self.commands.press().is_none());
        vec![control]
    }
}

impl CardButton {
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
        let hover_border = self.look.palette.rail;
        let spoken = if self.accessible.is_empty() {
            self.label.clone()
        } else {
            self.accessible.clone()
        };
        let button = crate::components::accessible(div().id(id), "button", spoken)
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .cursor_pointer()
            .when(!self.title.is_empty(), |button| {
                button.tipped(self.title.clone(), self.look.look())
            })
            .flex()
            .items_center()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.fg)
            .pt(declarations().length("field-pad-y"))
            .pr(self.look.step("u-6"))
            .pb(declarations().length("field-pad-y"))
            .pl(self.look.step("u-6"))
            .rounded(self.look.step("r-2"))
            .justify_center()
            .border(self.look.palette.bw)
            .border_color(self.look.palette.edge)
            .bg(self.look.palette.bg)
            .when(!self.disabled, |button| {
                button.hover(move |style| style.border_color(hover_border))
            })
            .when(self.fill, |button| button.w_full())
            .when(self.indebugtimelinerow, |button| button.flex_none())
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
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-control-at-base"))
                    .letter_spacing(
                        self.look.text("text-control-at-base")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(self.look.text("text-control-at-base")))
                    .font_weight(self.look.weight("weight-regular"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .child(self.label.clone())
                    .test_text(self.label.clone()),
            );
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

impl RenderOnce for CardButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end cardButton

// ---- the sidebars of a card ([example model](../../../docs/spec/example-model.md#example-model)) ------------------------------
//
// The room below the card header holds the left and the right sidebar, which run to the bottom edge of the card, and between them
// the content column of the top sidebar, the content, the bottom sidebar and the content footer. An open side draws its set area
// to the bottom edge of the card with no status line, and every side draws its grip `core.card.sidebar.grip` on its inner edge, which a
// press folds or opens and a drag sizes; a folded side keeps only the divider width and draws three dots at its centre. The measures
// and colours are the tokens of the page workbench (`.card-sidebar` and `.card-sidebar__grip` of
// packages/workbench/app.css).

/// SideColumn is one side of a content card as it draws: the card and the side, whether it is folded and whether for lack of space,
/// its extent in the card, the press that folds or opens it, the handler that sizes it and the minimum
/// and maximum size of a side, and the set of the sections that it shows.
#[derive(IntoElement)]
pub struct SideColumn {
    binder: Rc<Binder>,
    look: Look,
    card: SharedString,
    side: &'static str,
    folded: bool,
    auto: bool,
    extent: Pixels,
    toggle: Press,
    size: Amount,
    limits: (f64, f64),
    set: Option<AnyElement>,
}

impl SideColumn {
    /// new returns the side side of the card card, folded or open at the extent extent in points, whose press runs toggle and whose drag runs size with a size within limits.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        look: Look,
        (card, side): (impl Into<SharedString>, &'static str),
        (folded, auto): (bool, bool),
        extent: f64,
        (toggle, size): (Press, Amount),
        limits: (f64, f64),
    ) -> Self {
        Self {
            binder: binder.clone(),
            look,
            card: card.into(),
            side,
            folded,
            auto,
            extent: px(extent as f32),
            toggle,
            size,
            limits,
            set: None,
        }
    }

    /// set gives the set of the sections that the side shows, which an open side draws in its set area and a folded side keeps
    /// without a place ([sections](../../../docs/spec/plugins.md#sections)).
    pub fn set(mut self, set: Option<AnyElement>) -> Self {
        self.set = set;
        self
    }

    /// title returns the title of the grip, as the page titles `.card-sidebar__grip`.
    fn title(&self) -> String {
        let name = match self.side {
            "top" => "위",
            "bottom" => "아래",
            "left" => "왼쪽",
            _ => "오른쪽",
        };
        match (self.auto, self.folded) {
            (true, _) => format!("공간 부족으로 {name} 사이드바 자동 접힘"),
            (false, true) => format!("눌러 {name} 사이드바 펼치기"),
            (false, false) => format!("끌어 크기 바꾸기 · 눌러 {name} 사이드바 접기"),
        }
    }

    /// grip draws the grip of the side on its inner edge, the generated sidebarGrip keyed by the side `<card>:<side>`: a press folds or
    /// opens the side and a drag sizes it (F1987-42.15).
    fn grip(&self) -> impl IntoElement {
        let key = format!("{}:{}", self.card, self.side);
        let toggle = self.toggle.clone();
        crate::components_sidebar::SidebarGrip::new(
            &self.binder,
            "core.card.sidebar.grip",
            key,
            self.side,
            self.folded,
            self.title(),
            self.look.unframed(),
        )
        .on_press(toggle)
        .size(
            "core.card.sidebar.size",
            json!({"card": self.card.as_ref(), "side": self.side}),
        )
    }
}

impl RenderOnce for SideColumn {
    fn render(mut self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let key = format!("{}:{}", self.card, self.side);
        let (size, limits, side) = (self.size.clone(), self.limits, self.side);
        let folded = self.folded;
        let number = |pixels: Pixels| f64::from(f32::from(pixels));
        // The set area of an open side stops before the band of the grip, because a section view is a native view above the window
        // and would cover it ([example model](../../../docs/spec/example-model.md#example-model)).
        let content = self.set.take();
        let (content, hidden) = if self.folded {
            (None, content)
        } else {
            (content, None)
        };
        // The set is the generated sidebarSet, which fills the column and takes the divider on the inner edge of its side as the holder
        // margin of sidebarCard (docs/spec/components/sidebar.json).
        let set = (!self.folded).then(|| {
            crate::components_sidebar::SidebarSet::new(
                &self.binder,
                "core.sidebar",
                key.clone(),
                key.clone(),
                (
                    crate::components_spec::SpecLength::Content,
                    crate::components_spec::SpecLength::Fill,
                ),
                false,
                self.side == "left",
                self.side == "right",
                self.side == "top",
                self.side == "bottom",
                self.folded,
                self.look.unframed(),
            )
            .children(content)
            .into_any_element()
        });
        let grip = self.grip().into_any_element();
        // The place of the side is the layout of the card; its look is the generated sidebarCard, which fills it (F1987-42.16).
        let column: Div = div().flex_shrink_0().flex().map(|column| match self.side {
            "top" | "bottom" => column.w_full().h(self.extent),
            _ => column.h_full().w(self.extent),
        });
        column
            .id(SharedString::from(format!("core.card.sidebar/{key}")))
            .on_drag_move::<crate::components_sidebar::SidebarGripDrag>(move |event, window, cx| {
                if event.drag(cx).key != key {
                    return;
                }
                let at = event.event.position;
                let Bounds { origin, size: room } = event.bounds;
                // The size of the side is the distance from its outer edge, the edge of the card, to the pointer.
                let wanted = number(match side {
                    "top" => at.y - origin.y,
                    "bottom" => origin.y + room.height - at.y,
                    "left" => at.x - origin.x,
                    _ => origin.x + room.width - at.x,
                });
                // A folded side opens when the pointer reaches the minimum size, so the boundary does not run ahead of the pointer.
                if folded && wanted < limits.0 {
                    return;
                }
                size(wanted.clamp(limits.0, limits.1), window, cx);
            })
            .child(
                crate::components_sidebar::SidebarCard::new(self.folded, self.side, self.look.unframed())
                    .children(set)
                    .children(hidden)
                    .child(grip),
            )
    }
}

/// sided draws the room of a content card below its header with the sides of the card: the left and the right side run to the bottom
/// edge of the card, and the content column between them holds the top side, the body, the bottom side and the content footer, and no
/// side draws a status line. The element tree holds the
/// body, then the sides in the workbench order top, bottom, left, right whatever order they were shown in, then the footer, as the
/// page holds them ([example model](../../../docs/spec/example-model.md#example-model)): each side and the footer stand in their
/// places out of the flow, and the body keeps the room that they leave.
pub fn sided(
    mut sides: Vec<SideColumn>,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> impl IntoElement {
    let mut take = |side: &str| {
        sides
            .iter()
            .position(|column| column.side == side)
            .map(|at| sides.remove(at))
    };
    let (top, bottom, left, right) = (take("top"), take("bottom"), take("left"), take("right"));
    let extent =
        |column: &Option<SideColumn>| column.as_ref().map_or(px(0.), |column| column.extent);
    let (top_h, bottom_h, left_w, right_w) =
        (extent(&top), extent(&bottom), extent(&left), extent(&right));
    let foot = declarations().length("foot-h");
    let across =
        |column: SideColumn, place: Div| place.absolute().left(left_w).right(right_w).child(column);
    let placed = [
        top.map(|column| across(column, div().top_0().h(top_h))),
        bottom.map(|column| across(column, div().bottom(foot).h(bottom_h))),
        left.map(|column| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(left_w)
                .child(column)
        }),
        right.map(|column| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(right_w)
                .child(column)
        }),
    ];
    div()
        .relative()
        .w_full()
        .flex_grow(1.)
        .min_h(px(0.))
        .flex()
        .flex_col()
        .pl(left_w)
        .pr(right_w)
        .pt(top_h)
        .pb(bottom_h + foot)
        .child(body)
        .children(placed.into_iter().flatten())
        .child(
            div()
                .absolute()
                .bottom_0()
                .left(left_w)
                .right(right_w)
                .h(foot)
                .child(footer),
        )
}

// generated:begin cardToolPair by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardToolPair is the rounded frame around the two group split buttons inside the tool row of a card or group head: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct CardToolPair {
    label: SharedString,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    key: Option<SharedString>,
}

impl CardToolPair {
    /// new returns the rounded frame around the two group split buttons inside the tool row of a card or group head.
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

impl ParentElement for CardToolPair {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardToolPair {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        // default: a row without its own key is keyed by its label, unique in its group.
        let id = ElementId::Name(self.key.unwrap_or_else(|| self.label.clone()));
        crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.length("card-acts-gap"))
            .pt(self.look.length("card-group-frame-pad"))
            .pr(self.look.length("card-group-frame-pad"))
            .pb(self.look.length("card-group-frame-pad"))
            .pl(self.look.length("card-group-frame-pad"))
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("card-group-frame-radius"))
            .children(self.children)
    }
}

// generated:end cardToolPair

// generated:begin cardOverlayRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardOverlayRow is the row of the toggles of the tab overlays in a card head, between the tab strip and the tools, which keeps its width
/// and takes the free room of the head before it: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardOverlayRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardOverlayRow {
    /// new returns the row of the toggles of the tab overlays in a card head, between the tab strip and the tools, which keeps its width and takes the free room of the head before it.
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

impl ParentElement for CardOverlayRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardOverlayRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_none()
            .ml_auto()
            .gap(self.look.length("card-acts-gap"))
            .children(self.children)
    }
}

// generated:end cardOverlayRow

// generated:begin planeRail by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneRail is the rail outline that joins the focused card with its window sidebars: a canvas over its parent that strokes the path of
/// its caller in a line of the theme border width in the color rail.
#[derive(IntoElement)]
pub struct PlaneRail {
    build: Box<dyn Fn(&mut gpui_kit::PathBuilder, Point<Pixels>)>,
    look: FrameLook,
}

impl PlaneRail {
    /// new returns the rail outline that joins the focused card with its window sidebars, whose path build adds its steps to from the
    /// origin of its canvas in the window.
    pub fn new(
        build: impl Fn(&mut gpui_kit::PathBuilder, Point<Pixels>) + 'static,
        look: FrameLook,
    ) -> Self {
        Self {
            build: Box::new(build),
            look,
        }
    }
}

impl RenderOnce for PlaneRail {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let width = self.look.palette.bw;
        let color = self.look.palette.rail;
        let build = self.build;
        gpui_kit::canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window, _| {
                let mut path = gpui_kit::PathBuilder::stroke(width);
                build(&mut path, bounds.origin);
                // A path of no step builds none, and the outline draws nothing.
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

// generated:end planeRail
// generated:begin planeRailBox by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneRailBox is the box that places the rail of the plane at its inset, in its size: an absolute box at the inset inset from the top
/// left of its parent, in the size size, which holds the children that its caller adds.
#[derive(IntoElement)]
pub struct PlaneRailBox {
    inset: Pixels,
    size: (Pixels, Pixels),
    children: Vec<gpui_kit::AnyElement>,
}

impl PlaneRailBox {
    /// new returns the box of the inset inset in the size size, of no child.
    pub fn new(inset: Pixels, size: (Pixels, Pixels)) -> Self {
        Self {
            inset,
            size,
            children: Vec::new(),
        }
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

impl ParentElement for PlaneRailBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PlaneRailBox {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .absolute()
            .left(self.inset)
            .top(self.inset)
            .w(self.size.0)
            .h(self.size.1)
            .children(self.children)
    }
}

// generated:end planeRailBox
// generated:begin planeFocusMark by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneFocusMark is the focus mark at the four corners of the focused card body: at each corner of its rectangle an arm along the top or
/// bottom edge and one along the side, focus-mark-len long and focus-mark-t thick, in the color focus.
#[derive(IntoElement)]
pub struct PlaneFocusMark {
    rect: Bounds<Pixels>,
    look: FrameLook,
}

impl PlaneFocusMark {
    /// new returns the focus mark at the four corners of the focused card body around rect in the stage.
    pub fn new(rect: Bounds<Pixels>, look: FrameLook) -> Self {
        Self { rect, look }
    }
}

impl RenderOnce for PlaneFocusMark {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (length, thick) = (
            self.look.length("focus-mark-len"),
            self.look.length("focus-mark-t"),
        );
        let (left, top) = (self.rect.origin.x, self.rect.origin.y);
        let (right, bottom) = (left + self.rect.size.width, top + self.rect.size.height);
        let arms = [
            (left, top, length, thick),
            (left, top, thick, length),
            (right - length, top, length, thick),
            (right - thick, top, thick, length),
            (left, bottom - thick, length, thick),
            (left, bottom - length, thick, length),
            (right - length, bottom - thick, length, thick),
            (right - thick, bottom - length, thick, length),
        ];
        let color = self.look.palette.focus;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .children(arms.map(|(x, y, width, height)| {
                div().absolute().left(x).top(y).w(width).h(height).bg(color)
            }))
    }
}

// generated:end planeFocusMark

// generated:begin planeRule by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneRule is a stretch of a boundary line of the plane, solid where cards meet and faded where a card crosses the line, placed by its
/// caller at its rectangle in the stage.
#[derive(IntoElement)]
pub struct PlaneRule {
    rect: Bounds<Pixels>,
    r#virtual: bool,
    look: FrameLook,
}

impl PlaneRule {
    /// new returns a stretch of a boundary line of the plane, solid where cards meet and faded where a card crosses the line at rect in the
    /// stage.
    pub fn new(rect: Bounds<Pixels>, r#virtual: bool, look: FrameLook) -> Self {
        Self {
            rect,
            r#virtual,
            look,
        }
    }
}

impl RenderOnce for PlaneRule {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut fill = self.look.palette.rule;
        if self.r#virtual {
            fill = crate::components::mix(
                self.look.palette.rule,
                declarations().share("sp-line-crossing-mix"),
                crate::components::transparent(),
            );
        }
        div()
            .absolute()
            .left(self.rect.origin.x)
            .top(self.rect.origin.y)
            .w(self.rect.size.width)
            .h(self.rect.size.height)
            .bg(fill)
    }
}

// generated:end planeRule

// generated:begin planeDropPreview by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneDropPreview is the drop preview where a dragged tab or group card lands, which takes no pointer so the drag goes on over it, placed
/// by its caller at its rectangle in the stage, the element of its name of the role group.
#[derive(IntoElement)]
pub struct PlaneDropPreview {
    binder: Rc<Binder>,
    surfaces: Rc<SurfaceSlots>,
    rect: Bounds<Pixels>,
    name: SharedString,
    label: SharedString,
    seam: bool,
    look: FrameLook,
}

impl PlaneDropPreview {
    /// LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL.
    pub const LEVEL: u8 = 40;

    /// new returns the drop preview where a dragged tab or group card lands, which takes no pointer so the drag goes on over it at rect in
    /// the stage.
    pub fn new(
        binder: &Rc<Binder>,
        surfaces: &Rc<SurfaceSlots>,
        rect: Bounds<Pixels>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        seam: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            surfaces: surfaces.clone(),
            rect,
            name: name.into(),
            label: label.into(),
            seam,
            look,
        }
    }
}

impl RenderOnce for PlaneDropPreview {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let fill = crate::components::mix(
            self.look.palette.focus,
            declarations().share("drop-mix"),
            crate::components::transparent(),
        );
        let (border, radius) = match self.seam {
            true => (self.look.palette.bw, Pixels::ZERO),
            false => (declarations().length("drop-border"), self.look.palette.r),
        };
        let line = self.look.palette.focus;
        let surfaces = self.surfaces.clone();
        div()
            .absolute()
            .left(self.rect.origin.x)
            .top(self.rect.origin.y)
            .w(self.rect.size.width)
            .h(self.rect.size.height)
            .child(
                Bound::new(
                    self.binder.clone(),
                    self.name.clone(),
                    crate::components::accessible(
                        div().id(ElementId::Name(self.name.clone())),
                        "group",
                        self.label.clone(),
                    )
                    .w(self.rect.size.width)
                    .h(self.rect.size.height)
                    .bg(fill)
                    .border(border)
                    .border_color(line)
                    .rounded(radius),
                )
                .role("group"),
            )
            // The canvas fills the box of the plate, border included, and records it in its prepaint as the native view element records
            // its slot; it paints nothing.
            .child(
                gpui_kit::canvas(
                    move |bounds, window, _| {
                        surfaces.record_shape(crate::surfaces::Shape {
                            id: "drop".into(),
                            bounds,
                            scale: window.scale_factor(),
                            radius,
                            line_width: border,
                            fill: crate::components_plane::srgb(fill),
                            line: crate::components_plane::srgb(line),
                        });
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .left_0()
                .top_0()
                .size_full(),
            )
    }
}

// generated:end planeDropPreview

// generated:begin layerDropTarget by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// LayerDropTarget is the drop target of a drag of the chip of a layer: a dashed line of rail around the body of the card under the point
/// on acc-soft, which holds the label at its centre and takes no pointer: a row in acc-soft, recorded as the element of its name with the
/// role group and the label label. Its children are its items.
#[derive(IntoElement)]
pub struct LayerDropTarget {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    left: Pixels,
    top: Pixels,
    width: Pixels,
    height: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    top_item: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,
}

impl LayerDropTarget {
    /// LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL.
    pub const LEVEL: u8 = 40;

    /// new returns the drop target of a drag of the chip of a layer: a dashed line of rail around the body of the card under the point on acc-soft, which holds the label at its centre and takes no pointer of the element name name.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        left: Pixels,
        top: Pixels,
        width: Pixels,
        height: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            left,
            top,
            width,
            height,
            look: look.unframed(),
            children: Vec::new(),
            top_item: None,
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

impl ParentElement for LayerDropTarget {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl LayerDropTarget {
    fn object(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .justify_center()
            .absolute()
            .left(self.left)
            .top(self.top)
            .w(self.width)
            .h(self.height)
            .bg(p.acc_soft)
            .border_t(self.look.length("drop-border"))
            .border_r(self.look.length("drop-border"))
            .border_b(self.look.length("drop-border"))
            .border_l(self.look.length("drop-border"))
            .border_color(p.rail)
            .border_dashed()
            .rounded(self.look.step("r-1"))
            .children(self.children);
        let layered = Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label);
        gpui_kit::deferred(layered).with_priority(40)
    }
}

impl LayerDropTarget {
    /// top makes the component an object of the top layer of the window of the slots top: its frames record its box with the radius
    /// of its look as the item id of the layer. Without slots it records nothing.
    pub fn top(
        mut self,
        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,
        id: impl Into<SharedString>,
    ) -> Self {
        self.top_item = top.map(|slots| (slots.clone(), id.into()));
        self
    }
}

impl RenderOnce for LayerDropTarget {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let top = self.top_item.take();
        let radius = self.look.step("r-1");
        crate::components_top::TopShape::of(top, radius, self.object(window, cx)).no_input()
    }
}

// generated:end layerDropTarget

// generated:begin planeDropLabel by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneDropLabel is the label at the centre of the drop target of a drag of the chip of a layer: its text in rail on bg in a box of a line
/// of rail, showing text in the color rail. It is no element.
#[derive(IntoElement)]
pub struct PlaneDropLabel {
    text: SharedString,
    look: FrameLook,
}

impl PlaneDropLabel {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl PlaneDropLabel {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-strong"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.rail)
            .pt(self.look.step("u-2"))
            .pr(declarations().length("drop-label-pad-x"))
            .pb(self.look.step("u-2"))
            .pl(declarations().length("drop-label-pad-x"))
            .rounded(self.look.step("r-2"))
            .bg(self.look.palette.bg)
            .border(self.look.palette.bw)
            .border_color(self.look.palette.rail)
            .child(self.text)
    }
}

impl RenderOnce for PlaneDropLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

// generated:end planeDropLabel

// generated:begin layerChipGhost by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// LayerChipGhost is the chip ghost of a drag of the chip of a layer: a copy of the chip, its grip and the title of the layer, at the point
/// of the drag, which takes no pointer: a row in bg, recorded as the element of its name with the role group and the label label. Its
/// children are its items.
#[derive(IntoElement)]
pub struct LayerChipGhost {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    title: SharedString,
    grip: SharedString,
    left: Pixels,
    top: Pixels,
    lifted: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
    top_item: Option<(std::rc::Rc<crate::surfaces::SurfaceSlots>, SharedString)>,
}

impl LayerChipGhost {
    /// LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL.
    pub const LEVEL: u8 = 40;

    /// new returns the chip ghost of a drag of the chip of a layer: a copy of the chip, its grip and the title of the layer, at the point of the drag, which takes no pointer of the element name name.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        title: impl Into<SharedString>,
        grip: impl Into<SharedString>,
        left: Pixels,
        top: Pixels,
        lifted: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            title: title.into(),
            grip: grip.into(),
            left,
            top,
            lifted,
            look: look.unframed(),
            children: Vec::new(),
            top_item: None,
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

impl ParentElement for LayerChipGhost {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl LayerChipGhost {
    fn object(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let d = declarations();
        let p = self.look.palette;
        let id = ElementId::Name(self.name.clone());
        let row = crate::components::accessible(div().id(id), "group", self.label.clone())
            .flex()
            .items_center()
            .gap(self.look.length("set-chip-gap"))
            .absolute()
            .left(self.left)
            .top(self.top)
            .pt(self.look.step("u-1"))
            .pr(self.look.step("u-4"))
            .pb(self.look.step("u-1"))
            .pl(self.look.step("u-3"))
            .bg(p.bg)
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.length("set-r-chip"))
            .shadow(vec![gpui_kit::BoxShadow {
                color: gpui_kit::black().opacity(d.number("ghost-shadow-opacity")),
                offset: gpui_kit::point(gpui_kit::px(0.), self.look.length("ghost-shadow-y")),
                blur_radius: self.look.length("ghost-shadow-blur"),
                spread_radius: gpui_kit::px(0.),
                inset: false,
            }])
            .when(self.lifted, |row| row.opacity(d.number("ghost-opacity")))
            .child(
                crate::components::Icon::new(
                    self.grip.clone(),
                    declarations().length("set-text-help"),
                )
                .text_color(self.look.palette.muted)
                .drawn("design"),
            )
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(declarations().length("set-text-xs"))
                    .letter_spacing(
                        declarations().length("set-text-xs")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(self.look.line(declarations().length("set-text-xs")))
                    .font_weight(self.look.weight("weight-strong"))
                    .stack_font(&self.look.palette.font_token("font"))
                    .text_color(self.look.palette.fg)
                    .child(self.title.clone())
                    .test_text(self.title.clone()),
            )
            .children(self.children);
        let layered = Bound::new(self.binder, self.name, row)
            .role("group")
            .text(self.label);
        gpui_kit::deferred(layered).with_priority(40)
    }
}

impl LayerChipGhost {
    /// top makes the component an object of the top layer of the window of the slots top: its frames record its box with the radius
    /// of its look as the item id of the layer. Without slots it records nothing.
    pub fn top(
        mut self,
        top: Option<&std::rc::Rc<crate::surfaces::SurfaceSlots>>,
        id: impl Into<SharedString>,
    ) -> Self {
        self.top_item = top.map(|slots| (slots.clone(), id.into()));
        self
    }
}

impl RenderOnce for LayerChipGhost {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let top = self.top_item.take();
        let radius = self.look.length("set-r-chip");
        crate::components_top::TopShape::of(top, radius, self.object(window, cx)).no_input()
    }
}

// generated:end layerChipGhost

// generated:begin planeDivider by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneDivider is the grab area of a boundary of the plane over the edges of the cards beside it, with its grip at its center, placed by
/// its caller at its rectangle in the stage, the element of its name of the role separator.
#[derive(IntoElement)]
pub struct PlaneDivider {
    binder: Rc<Binder>,
    rect: Bounds<Pixels>,
    name: SharedString,
    key: SharedString,
    axis: SharedString,
    grip: bool,
    held: bool,
    commands: Gestures,
    hold: Option<DividerHold>,
    look: FrameLook,
}

impl PlaneDivider {
    /// LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL.
    pub const LEVEL: u8 = 4;

    /// new returns the grab area of a boundary of the plane over the edges of the cards beside it, with its grip at its center at rect in
    /// the stage, the element name keyed by key on the axis axis, x or y.
    pub fn new(
        binder: &Rc<Binder>,
        rect: Bounds<Pixels>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        axis: impl Into<SharedString>,
        (grip, held): (bool, bool),
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            rect,
            name: name.into(),
            key: key.into(),
            axis: crate::components::choice_or(
                "planeDivider",
                "axis",
                axis.into(),
                "x",
                &["x", "y"],
            ),
            grip,
            held,
            commands: Gestures::default(),
            hold: None,
            look,
        }
    }

    /// command makes a press of the binder on the divider run command.
    pub fn command(mut self, command: Command) -> Self {
        self.commands = self.commands.on(Gesture::Press, command);
        self
    }

    /// double_command makes a double press of the divider run command.
    pub fn double_command(mut self, command: Command) -> Self {
        self.commands = self.commands.on(Gesture::DoublePress, command);
        self
    }

    /// drag_command makes a drag of the divider run command, with the position where the drag leaves the line.
    pub fn drag_command(mut self, command: Command) -> Self {
        self.commands = self.commands.on(Gesture::Drag, command);
        self
    }

    /// on_hold makes the start of a drag run hold with the drag and the point of the pointer along the axis in the stage.
    pub fn on_hold(mut self, hold: DividerHold) -> Self {
        self.hold = Some(hold);
        self
    }
}

impl RenderOnce for PlaneDivider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (thick, length) = (
            declarations().length("sp-grip-thickness"),
            declarations().length("sp-grip-length"),
        );
        let rest = crate::components::mix(
            self.look.palette.muted,
            declarations().share("sp-grip-mix"),
            crate::components::transparent(),
        );
        let active = self.look.palette.focus;
        let (rect, across_y) = (self.rect, self.axis.as_ref() == "y");
        let (across, along) = match across_y {
            true => (length, thick),
            false => (thick, length),
        };
        let group = SharedString::from(format!("{}:{}", self.name, self.key));
        let press = self
            .commands
            .press()
            .and_then(|command| self.binder.press(command));
        let double = self
            .commands
            .get(Gesture::DoublePress)
            .and_then(|command| self.binder.press(command));
        let drag = self.commands.get(Gesture::Drag).cloned().zip(self.hold);
        // GPUI starts a drag only past its threshold: the area keeps where the pointer went down, from frame to frame, for the hold.
        let pressed = window.use_keyed_state(
            ElementId::Name(format!("{group}:pressed").into()),
            cx,
            |_, _| std::cell::Cell::new(Point::<Pixels>::default()),
        );
        let down = pressed.clone();
        // The element has no accessible name of its own, as the separator of the page has none.
        let area = crate::components::accessible(
            div().id(ElementId::Name(group.clone())),
            "separator",
            SharedString::default(),
        )
        .group(group.clone())
        .w(rect.size.width)
        .h(rect.size.height)
        .map(|area| match across_y {
            true => area.cursor_row_resize(),
            false => area.cursor_col_resize(),
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            down.read(cx).set(event.position);
            if let Some(double) = double.as_ref().filter(|_| event.click_count == 2) {
                double(window, cx);
            }
        })
        .when_some(drag, |area, (command, hold)| {
            // The point of the press along the axis in the stage starts the drag: the area stands at rect in the stage, and the pointer
            // has moved from the press past the threshold when GPUI starts the drag at offset.
            let start = match across_y {
                true => rect.origin.y,
                false => rect.origin.x,
            };
            area.on_drag(
                DividerDrag { command, across_y },
                move |drag, offset, window, cx| {
                    let offset = offset - (window.mouse_position() - pressed.read(cx).get());
                    let along = start + if across_y { offset.y } else { offset.x };
                    hold(drag, f64::from(f32::from(along)), window, cx);
                    // The line follows the pointer, so the pointer carries no view.
                    cx.new(|_| EmptyView)
                },
            )
        })
        .when(self.grip, |area| {
            area.child(
                div()
                    .absolute()
                    .left((rect.size.width - across) / 2.)
                    .top((rect.size.height - along) / 2.)
                    .w(across)
                    .h(along)
                    .rounded(across.min(along) / 2.)
                    .bg(if self.held { active } else { rest })
                    .group_hover(group, |grip| grip.bg(active)),
            )
        });
        let bound = Bound::new(self.binder.clone(), self.name.clone(), area).role("separator");
        div()
            .absolute()
            .left(rect.origin.x)
            .top(rect.origin.y)
            .child(match press {
                Some(press) => bound.on_press(press),
                None => bound,
            })
    }
}

// generated:end planeDivider

// generated:begin planeStage by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// PlaneStage is the edge of the stage around the plane: a line of the border width in rule along the edge of the box that holds it, with
/// the radius r-rail, none at the seam, the gap 0.
#[derive(IntoElement)]
pub struct PlaneStage {
    gap: Pixels,
    look: FrameLook,
}

impl PlaneStage {
    /// new returns the edge of the stage around the plane at the gap of the plane gap.
    pub fn new(gap: Pixels, look: FrameLook) -> Self {
        Self { gap, look }
    }

    /// share returns how far the edge of the stage around the plane lies on the line of its neighbour on each side, top, right, bottom and
    /// left: bw on top, left while inworkscreenafterprojectcolumn while seam, and none with a gap.
    pub fn share(seam: bool, bw: Pixels, inworkscreenafterprojectcolumn: bool) -> [Pixels; 4] {
        let mut share = [Pixels::ZERO; 4];
        if !seam {
            return share;
        }
        share[0] = bw;
        if inworkscreenafterprojectcolumn {
            share[3] = bw;
        }
        share
    }
}

impl RenderOnce for PlaneStage {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let radius = match self.gap == Pixels::ZERO {
            true => Pixels::ZERO,
            false => self.look.palette.r + self.gap / 2.,
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .border(self.look.palette.bw)
            .border_color(self.look.palette.rule)
            .rounded(radius)
    }
}

// generated:end planeStage

// generated:begin groupHead by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// GroupHead is the header band of a group card in the head color of its group with the line under it: a row in head, recorded as the
/// element of its name keyed by its item with the role group. Its children are its items.
#[derive(IntoElement)]
pub struct GroupHead {
    binder: Rc<Binder>,
    name: SharedString,
    item: SharedString,
    height: Pixels,
    head: Rgba,
    line: Rgba,
    seam: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl GroupHead {
    /// new returns the header band of a group card in the head color of its group with the line under it of the element name name.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        item: impl Into<SharedString>,
        height: Pixels,
        head: Rgba,
        line: Rgba,
        seam: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            item: item.into(),
            height,
            head,
            line,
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

impl ParentElement for GroupHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for GroupHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let row = crate::components::accessible(div().id(id), "group", self.name.clone())
            .flex()
            .items_center()
            .flex_none()
            .relative()
            .overflow_hidden()
            .h(self.height)
            .px(self.look.length("card-head-pad") + if self.seam { px(0.) } else { p.bw })
            .gap(self.look.length("card-head-gap"))
            .bg(self.head)
            .border_b(p.bw)
            .border_color(self.line)
            .children(self.children);
        Bound::new(self.binder, self.name, row)
            .item(self.item.clone())
            .role("group")
    }
}

// generated:end groupHead
// generated:begin groupName by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// GroupName is the name of a group card in its header, which fills the room of the header outside its controls: a press clears the focus,
/// a double press renames the group card and a drag moves it, the element of its name of the role button.
#[derive(IntoElement)]
pub struct GroupName {
    binder: Rc<Binder>,
    name: SharedString,
    key: SharedString,
    text: SharedString,
    lead: bool,
    fold: bool,
    commands: Gestures,
    hold: Option<HeaderHold>,
    look: FrameLook,
}

impl GroupName {
    /// new returns the name of a group card in its header, which fills the room of the header outside its controls: a press clears the
    /// focus, a double press renames the group card and a drag moves it, the element name keyed by key showing text, with no padding at its
    /// start while lead is set.
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        key: impl Into<SharedString>,
        text: impl Into<SharedString>,
        lead: bool,
        fold: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            key: key.into(),
            text: text.into(),
            lead,
            fold,
            commands: Gestures::default(),
            hold: None,
            look,
        }
    }

    /// command makes a press of the binder on the handle run command.
    pub fn command(mut self, command: Command) -> Self {
        self.commands = self.commands.on(Gesture::Press, command);
        self
    }

    /// double_command makes a double press of the handle run command.
    pub fn double_command(mut self, command: Command) -> Self {
        self.commands = self.commands.on(Gesture::DoublePress, command);
        self
    }

    /// drag_command makes a drag of the handle run command, with the target of the drop.
    pub fn drag_command(mut self, command: Command) -> Self {
        self.commands = self.commands.on(Gesture::Drag, command);
        self
    }

    /// commands sets the commands of all gestures at once.
    pub fn commands(mut self, commands: Gestures) -> Self {
        self.commands = commands;
        self
    }

    /// on_hold makes the start of a drag run hold with the drag.
    pub fn on_hold(mut self, hold: HeaderHold) -> Self {
        self.hold = Some(hold);
        self
    }
}

impl RenderOnce for GroupName {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let pad = declarations().length("tab-pad-x");
        let press = self
            .commands
            .press()
            .and_then(|command| self.binder.press(command));
        let double = self
            .commands
            .get(Gesture::DoublePress)
            .and_then(|command| self.binder.press(command));
        let drag = self.commands.get(Gesture::Drag).cloned().zip(self.hold);
        let clicked = press.clone();
        let id = ElementId::Name(format!("{}/{}", self.name, self.key).into());
        let handle = crate::components::accessible(div().id(id), "button", self.text.clone())
            .flex_grow(1.)
            .flex_shrink(1.)
            .min_w(px(0.))
            .pl(if self.lead || self.fold { px(0.) } else { pad })
            .pr(if self.fold { px(0.) } else { pad })
            .truncate()
            .text_size(self.look.text("text-small-at-base"))
            .text_color(self.look.palette.fg2)
            .cursor_grab()
            .on_click(move |event, window, cx| {
                // The release of a drag is no press of the handle.
                if cx.has_active_drag() {
                    return;
                }
                match (event.click_count(), double.as_ref(), clicked.as_ref()) {
                    (2, Some(double), _) => double(window, cx),
                    (_, _, Some(press)) => press(window, cx),
                    _ => {}
                }
            })
            .when_some(drag, |handle, (command, hold)| {
                handle.on_drag(HeaderDrag { command }, move |drag, _, window, cx| {
                    hold(drag, window, cx);
                    // The holder stays at its place while it is dragged, and the drop preview shows where it goes, so the pointer
                    // carries no view.
                    cx.new(|_| EmptyView)
                })
            })
            .child(self.text.clone());
        let bound = Bound::new(self.binder.clone(), self.name.clone(), handle)
            .role("button")
            .text(self.text);
        match press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

// generated:end groupName

// generated:begin cardToolRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardToolRow is the framed row of the tools of a card or group head, which keeps its width at the end of the head: a row of no element
/// name. Its children are its items.
#[derive(IntoElement)]
pub struct CardToolRow {
    aftercardoverlayrow: bool,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardToolRow {
    /// new returns the framed row of the tools of a card or group head, which keeps its width at the end of the head.
    pub fn new(aftercardoverlayrow: bool, look: FrameLook) -> Self {
        Self {
            aftercardoverlayrow,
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

impl ParentElement for CardToolRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardToolRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .ml_auto()
            .gap(self.look.length("card-acts-gap"))
            .pt(self.look.length("card-acts-pad"))
            .pr(self.look.length("card-acts-pad"))
            .pb(self.look.length("card-acts-pad"))
            .pl(self.look.length("card-acts-pad"))
            .border_t(p.bw)
            .border_r(p.bw)
            .border_b(p.bw)
            .border_l(p.bw)
            .border_color(p.edge)
            .rounded(self.look.step("r-2"))
            .when(self.aftercardoverlayrow, |row| row.ml(gpui_kit::px(0.)))
            .children(self.children)
    }
}

// generated:end cardToolRow

// generated:begin cardTabStrip by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardTabStrip is the strip of the tabs of a card head, which takes the room that the head leaves and scrolls its tabs along its line with
/// no bar: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardTabStrip {
    strip: gpui_kit::ScrollHandle,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl CardTabStrip {
    /// new returns the strip of the tabs of a card head, which takes the room that the head leaves and scrolls its tabs along its line with no bar.
    pub fn new(strip: &gpui_kit::ScrollHandle, look: FrameLook) -> Self {
        Self {
            strip: strip.clone(),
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

impl ParentElement for CardTabStrip {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardTabStrip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id("cardTabStrip")
            .flex()
            .items_center()
            .flex_grow(1.)
            .flex_basis(gpui_kit::px(0.))
            .min_w_0()
            .min_h_0()
            .overflow_x_scroll()
            .track_scroll(&self.strip)
            .gap(self.look.length("card-tabs-gap"))
            .children(self.children)
    }
}

// generated:end cardTabStrip

// generated:begin spaceRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// SpaceRow is the row of the space tabs above the plane, a band of bg1 with the line under it: a row of no element name. Its children are
/// its items.
#[derive(IntoElement)]
pub struct SpaceRow {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SpaceRow {
    /// new returns the row of the space tabs above the plane, a band of bg1 with the line under it.
    pub fn new(look: FrameLook) -> Self {
        Self {
            look,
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

impl ParentElement for SpaceRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SpaceRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        div()
            .flex()
            .items_center()
            .flex_none()
            .relative()
            .overflow_hidden()
            .gap(self.look.length("space-tabs-gap"))
            .pt(self.look.length("space-tabs-pad-y"))
            .pr(self.look.length("space-tabs-pad-x"))
            .pb(self.look.length("space-tabs-pad-y"))
            .pl(self.look.length("space-tabs-pad-x"))
            .h(space_row_height(&self.look))
            .bg(p.bg1)
            .border_b(p.bw)
            .border_color(p.line)
            .children(self.children)
    }
}

/// space_row_height is the height of the row of the space tabs above the plane, a band of bg1 with the line under it: the chrome height
/// space-tab-h and the line bw between the top and the bottom side of its padding, which a layout reads.
pub fn space_row_height(look: &FrameLook) -> Pixels {
    look.length("space-tab-h")
        + look.length("space-tabs-pad-y")
        + look.length("space-tabs-pad-y")
        + look.palette.bw
}

// generated:end spaceRow

// generated:begin cardHeadButton by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardHeadButton is a button of a card or group head, the declared icon in the box of card-button: the declared icon icon at the named
/// stroke icon in the color muted, which the hover draws in fg and the background in inset. It is the element of its name with the role
/// button, and label is its name and its tooltip.
#[derive(IntoElement)]
pub struct CardHeadButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    tip: SharedString,
    icon: SharedString,
    item: SharedString,
    pressed: bool,
    disabled: bool,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl CardHeadButton {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tip: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        item: impl Into<SharedString>,
        pressed: bool,
        disabled: bool,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            tip: tip.into(),
            icon: icon.into(),
            item: item.into(),
            pressed,
            disabled,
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
        control.disabled =
            self.disabled || (self.press.is_none() && self.commands.press().is_none());
        vec![control]
    }
}

impl RenderOnce for CardHeadButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());
        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let (hovered, on_hover) = crate::components::hovered(
            ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),
            window,
            cx,
        );
        let hover = hovered && !self.disabled;
        let color = if self.pressed {
            self.look.palette.focus
        } else if hover {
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
        let icon = crate::components::Icon::new(self.icon, size)
            .text_color(color)
            .head("icon");
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .aria_toggled(crate::components::toggled(self.pressed))
            .aria_disabled(self.disabled)
            .track_focus(&focus)
            .cursor_pointer()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.look.length("card-button"))
            .h(self.look.length("card-button"))
            .rounded(self.look.step("r-2"))
            .tipped(
                if self.tip.is_empty() {
                    self.label.clone()
                } else {
                    self.tip.clone()
                },
                self.look.look(),
            )
            .when(self.disabled, |button| {
                button
                    .opacity(declarations().number("disabled-opacity"))
                    .cursor_not_allowed()
            })
            .when(hover, |button| button.bg(background))
            .on_hover(on_hover)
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
            .child(icon);
        let bound = Bound::new(self.binder, self.name, button)
            .item(self.item.clone())
            .focus(&focus)
            .role("button")
            .checked(self.pressed)
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.disabled || self.press.is_none());
        match self.press {
            Some(press) if !self.disabled => bound.on_press(press),
            _ => bound,
        }
    }
}

// generated:end cardHeadButton

// generated:begin cardTabClose by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardTabClose is the ✕ close mark of a card tab: a button of the small text in the color of the tab, faint at rest and opaque under the
/// pointer, showing label in the color color, which the hover draws the background in no at tab-x-hover-mix. It is the element of its name
/// with the role button.
#[derive(IntoElement)]
pub struct CardTabClose {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    item: SharedString,
    title: SharedString,
    accessible: SharedString,
    color: Rgba,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl CardTabClose {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        item: impl Into<SharedString>,
        title: impl Into<SharedString>,
        accessible: impl Into<SharedString>,
        color: Rgba,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            item: item.into(),
            title: title.into(),
            accessible: accessible.into(),
            color,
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

impl CardTabClose {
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
        let p = self.look.palette;
        let hover_background = crate::components::mix(
            p.no,
            declarations().share("tab-x-hover-mix"),
            crate::components::transparent(),
        );
        let spoken = if self.accessible.is_empty() {
            self.label.clone()
        } else {
            self.accessible.clone()
        };
        let button = crate::components::accessible(div().id(id), "button", spoken)
            .track_focus(&focus)
            .cursor_pointer()
            .tipped(self.title.clone(), self.look.look())
            .flex()
            .items_center()
            .text_size(px(self.look.size))
            .letter_spacing(px(self.look.size) * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(px(self.look.size)))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.color)
            .pr(declarations().length("tab-x-pad"))
            .pl(declarations().length("tab-x-pad"))
            .opacity(declarations().number("tab-x-opacity"))
            .rounded(self.look.step("r-2"))
            .hover(move |style| {
                style
                    .bg(hover_background)
                    .opacity(declarations().number("opaque"))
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
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(self.look.text("text-small-at-base"))
                    .letter_spacing(
                        self.look.text("text-small-at-base")
                            * declarations().unit("letter-spacing", "em"),
                    )
                    .line_height(
                        self.look.text("text-small-at-base")
                            * declarations().number("line-height-tight"),
                    )
                    .font_weight(self.look.weight("weight-regular"))
                    .stack_font(&self.look.palette.font_token("font"))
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

impl RenderOnce for CardTabClose {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.drawn(window, cx)
    }
}

// generated:end cardTabClose

// generated:begin cardLineHold by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardLineHold is the holder of the notice line of a card status line across its width, which the pointer or the keyboard focus holds: a
/// row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardLineHold {
    children: Vec<gpui_kit::AnyElement>,
    hold: Option<crate::components::Hold>,
}

impl CardLineHold {
    /// new returns the holder of the notice line of a card status line across its width, which the pointer or the keyboard focus holds.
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

impl ParentElement for CardLineHold {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl CardLineHold {
    fn object(self, _: &mut Window, _: &mut App) -> gpui_kit::Div {
        div().flex().flex_none().w_full().children(self.children)
    }
}

impl CardLineHold {
    /// hold reports the pointer on the object to the handler of hold and keeps its focus handle, which holds the focus of its items.
    pub fn hold(mut self, hold: crate::components::Hold) -> Self {
        self.hold = Some(hold);
        self
    }
}

impl RenderOnce for CardLineHold {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hold = self.hold.take();
        let object = self.object(window, cx);
        crate::components::Hold::on(hold, object)
    }
}

// generated:end cardLineHold

// generated:begin cardSpecSurface by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

/// CardSpecSurface is the root of a spec surface of a plugin in its slot, which fills the slot and holds the tree that the renderer draws,
/// so a Column of fill in it takes the height left by its siblings: a row of no element name. Its children are its items.
#[derive(IntoElement)]
pub struct CardSpecSurface {
    children: Vec<gpui_kit::AnyElement>,
}

impl CardSpecSurface {
    /// new returns the root of a spec surface of a plugin in its slot, which fills the slot and holds the tree that the renderer draws, so a Column of fill in it takes the height left by its siblings.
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

impl ParentElement for CardSpecSurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardSpecSurface {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .children(self.children)
    }
}

// generated:end cardSpecSurface

/// plane_rail_from_path returns the rail outline of the plane whose path text is path, with the look look.
pub fn plane_rail_from_path(path: String, look: FrameLook) -> PlaneRail {
    PlaneRail::new(move |builder, origin| rail_steps(&path, builder, origin), look)
}

/// rail_steps adds the steps of the path text path, its moves, lines, arcs and closes in plane points, to builder from origin.
fn rail_steps(path: &str, builder: &mut gpui_kit::PathBuilder, origin: Point<Pixels>) {
    let at = |x: f64, y: f64| Point {
        x: origin.x + px(x as f32),
        y: origin.y + px(y as f32),
    };
    let mut command = ' ';
    let mut numbers: Vec<f64> = Vec::new();
    let flush = |command: char, numbers: &mut Vec<f64>, builder: &mut gpui_kit::PathBuilder| {
        match (command, numbers.as_slice()) {
            ('M', [x, y]) => builder.move_to(at(*x, *y)),
            ('L', [x, y]) => builder.line_to(at(*x, *y)),
            ('A', [rx, ry, rotation, large, sweep, x, y]) => builder.arc_to(
                Point {
                    x: px(*rx as f32),
                    y: px(*ry as f32),
                },
                px(*rotation as f32),
                *large != 0.,
                *sweep != 0.,
                at(*x, *y),
            ),
            ('Z', []) => builder.close(),
            // silent: the outline writes only these steps, so no other step reaches here.
            _ => {}
        }
        numbers.clear();
    };
    let mut word = String::new();
    for ch in path.chars().chain(std::iter::once(' ')) {
        if matches!(ch, 'M' | 'L' | 'A' | 'Z') || ch.is_whitespace() {
            if !word.is_empty() {
                // silent: the outline writes numbers of two places, which parse.
                numbers.push(word.parse().unwrap_or(0.));
                word.clear();
            }
            if !ch.is_whitespace() {
                if command != ' ' {
                    flush(command, &mut numbers, builder);
                }
                command = ch;
            }
        } else {
            word.push(ch);
        }
    }
    if command != ' ' {
        flush(command, &mut numbers, builder);
    }
}
