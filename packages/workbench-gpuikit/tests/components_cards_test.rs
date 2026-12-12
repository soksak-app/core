//! The card components in a window of the GPUI test platform: the header and the status line of a content card and the header of a
//! group card take the declared measures and record their element names and roles over their whole boxes
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)), and the head of a content card draws ≡, its tabs, its
//! tools and ⋯ in the stage that the head fold gives its drawn widths ([card tabs](../../../docs/spec/example-model.md#card-tabs)).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/tooltip.rs"]
mod tooltip_place;
#[path = "support/window.rs"]
mod window;

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

use gpui_kit::{
    Bounds, Context, Hsla, IntoElement, ParentElement, Pixels, Render, Role, ScaledPixels, Styled,
    TestAppContext, VisualTestContext, Window, base::test_support, div, point, px, size,
};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element, Press},
    components::{Look, Palette, read_font_families},
    components_activity::activity_mark,
    components_binder::Root,
    components_cards::{
        CardBody, CardHead, CardStatus, CardStatusText, CardTab, Frame, GroupColors, GroupHeader,
        GroupPresses, HeadPresses, HeadTool, NativeView, OverlayToggle, PlaneGutter, PlaneStage,
        TabRenameField, card_frame, card_place, group_focus_color, group_frame,
    },
    declarations::declarations,
    layout::head::{HeadWidths, fold},
    surfaces::{FrameLayout, Slot, SurfaceSlots},
};
use window::{draw as draw_page, frame_look, named, redraw};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

const WIDTH: f32 = 240.;
const HEIGHT: f32 = 120.;
const HEAD: f32 = 30.;
const STATUS: f32 = 22.;

/// Card draws a content card at the origin of the window, and a group header and a group frame below it.
struct Card {
    binder: Rc<Binder>,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let look = look();
        let palette = look.palette;
        let frame = Frame {
            border: palette.bw,
            radius: px(10.),
            color: palette.edge,
        };
        let colors = GroupColors {
            head: palette.card,
            line: palette.edge,
            body: palette.bg,
            // The group of the sheet is a group of the person, framed in edge.
            frame: palette.edge,
        };
        Root::new(binder.clone()).child(
            div()
                .flex()
                .flex_col()
                .child(card_frame(
                    &look,
                    frame,
                    px(WIDTH),
                    px(HEIGHT),
                    [div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .child(CardHead::new(
                            binder,
                            "a",
                            look,
                            palette.edge,
                            (px(WIDTH), px(HEAD)),
                            presses(&Rc::new(Cell::new(0))),
                        ))
                        .child(div().flex_grow_1())
                        .child(
                            CardStatus::new(
                                binder,
                                "core.card.status",
                                "a",
                                px(STATUS),
                                false,
                                look.unframed(),
                            )
                            .child(CardStatusText::new(
                                "ready",
                                palette.muted,
                                look.unframed(),
                            )),
                        )],
                ))
                .child(GroupHeader::new(
                    binder,
                    "g",
                    (look, colors),
                    ((px(WIDTH), px(HEAD)), true),
                    "그룹 1",
                    GroupPresses {
                        tools: Rc::new(|_, _| {}),
                    },
                ))
                .child(group_frame(
                    &look,
                    frame,
                    px(10.),
                    px(20.),
                    px(100.),
                    px(50.),
                )),
        )
    }
}

fn draw() -> Vec<Element> {
    let binder = Rc::new(Binder::default());
    let mut app = TestAppContext::single();
    // The components draw the declared font stacks, which the families of the text system of this thread resolve.
    app.update(|cx| read_font_families(cx));
    let (_, cx) = app.add_window_view(|_, _| Card {
        binder: binder.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    binder.tree()
}

fn element<'a>(tree: &'a [Element], name: &str) -> &'a Element {
    tree.iter()
        .find(|element| element.name == name)
        .unwrap_or_else(|| panic!("the tree holds no {name}"))
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Option<Bounds<Pixels>> {
    Some(Bounds::new(
        point(px(x), px(y)),
        size(px(width), px(height)),
    ))
}

#[test]
fn the_header_of_a_content_card_records_its_name_and_role_inside_the_border() {
    let tree = draw();
    let border: f32 = look().palette.bw.into();
    let header = element(&tree, "core.card.header");
    assert_eq!(header.role, Some("group"));
    assert_eq!(header.bounds, rect(border, border, WIDTH, HEAD));
    assert!(header.press.is_none());
}

#[test]
fn the_status_line_of_a_content_card_records_the_role_status_at_the_bottom_of_the_card() {
    let tree = draw();
    let border: f32 = look().palette.bw.into();
    let status = element(&tree, "core.card.status");
    assert_eq!(status.role, Some("status"));
    assert_eq!(
        status.bounds,
        rect(
            border,
            HEIGHT - border - STATUS,
            WIDTH - 2. * border,
            STATUS
        )
    );
}

/// A group header draws the icon of the activity of its group card, `core.activity.group`, immediately before its name, which drops
/// its start padding beside the icon, so the icon and its gap are the shares of the text size of the name
/// ([drawing](../../../docs/spec/activity.md#drawing)).
#[gpui_kit::test]
fn a_group_header_draws_the_icon_of_its_activity_before_its_name(app: &mut TestAppContext) {
    let (binder, _, _) = draw_page(app, (0, 400.), |binder, _| {
        let look = look();
        let colors = GroupColors::level(&look, 1, false, false);
        vec![
            GroupHeader::new(
                binder,
                "g",
                (look, colors),
                ((px(400.), px(HEAD)), true),
                "그룹 1",
                GroupPresses {
                    tools: Rc::new(|_, _| {}),
                },
            )
            .activity("running")
            .into_any_element(),
        ]
    });
    let icons = named(&binder, "core.activity.group");
    assert_eq!(icons.len(), 1, "the header draws one activity icon");
    assert_eq!(icons[0].role, Some("img"));
    let icon = icons[0].bounds.expect("the icon is drawn");
    assert_eq!(
        named(&binder, "core.group.name")[0].facts.text.as_deref(),
        Some("그룹 1")
    );
    let name = named(&binder, "core.group.name")[0]
        .bounds
        .expect("the name is drawn");
    let (side, gap) = activity_mark(look().text("text-small-at-base"));
    // The layout rounds an edge to the pixel grid of the window.
    let near = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() <= 0.5;
    assert!(
        near(icon.size.width, side) && near(icon.size.height, side),
        "the icon is activity-icon-em of the name size: {icon:?}"
    );
    assert!(
        near(name.origin.x, icon.origin.x + icon.size.width + gap),
        "the name starts activity-gap-em after the icon: {icon:?} {name:?}"
    );
}

/// The mark of the focus on the frame of a group card mixes the focus color into edge by `group-focus-fade`, 0.6, to the power of the
/// levels up to the focused card, so two levels up the frame still takes 36 percent of the focus color
/// ([focus](../../../docs/spec/groups.md#focus)).
#[test]
fn the_focus_mark_of_a_group_frame_fades_by_the_level_of_the_group_card() {
    let p = look().palette;
    assert_eq!(declarations().number("group-focus-fade"), 0.6);
    for (depth, share) in [(1, 0.6f32), (2, 0.36), (3, 0.216)] {
        let color = group_focus_color(&p, depth);
        for (got, focus, edge) in [
            (color.r, p.focus.r, p.edge.r),
            (color.g, p.focus.g, p.edge.g),
            (color.b, p.focus.b, p.edge.b),
        ] {
            assert!(
                (got - (focus * share + edge * (1. - share))).abs() < 1e-4,
                "level {depth}: {color:?} mixes {share} of the focus color into edge"
            );
        }
    }
}

/// The frame of a content card takes the border width and the radius of the theme in edge, and in the focus color while it draws the
/// focus ring; at the seam it has no border and no radius of its own, and the ring colors the line of the plane around it
/// ([focus](../../../docs/spec/groups.md#focus)).
#[test]
fn the_frame_of_a_content_card_draws_the_focus_ring_in_the_focus_color() {
    let p = look().palette;
    for (seam, ring, border, radius, color) in [
        (false, false, p.bw, p.r, p.edge),
        (false, true, p.bw, p.r, p.focus),
        (true, false, px(0.), px(0.), p.edge),
        (true, true, px(0.), px(0.), p.focus),
    ] {
        let frame = Frame::content(&p, seam, ring);
        assert_eq!(
            (frame.border, frame.radius, frame.color),
            (border, radius, color),
            "the frame of a card at the seam {seam} with the ring {ring}"
        );
    }
}

#[test]
fn the_header_of_a_group_card_records_its_name_after_the_names_of_the_card_above_it() {
    let tree = draw();
    let names: Vec<_> = tree
        .iter()
        .map(|element| element.name.to_string())
        .collect();
    assert_eq!(
        names,
        [
            "core.card.header",
            "core.card.space-apps",
            "core.card.tab-list",
            "core.card.tools",
            "core.card.status",
            "core.group.header",
            "core.group.name",
            "core.card.tools"
        ]
    );
    let group = element(&tree, "core.group.header");
    assert_eq!(group.role, Some("group"));
    assert_eq!(group.bounds, rect(0., HEIGHT, WIDTH, HEAD));
}

#[gpui_kit::test]
fn a_placed_card_records_its_rectangle_in_the_stage_and_its_tabs_run_their_presses(
    app: &mut TestAppContext,
) {
    let pressed = Rc::new(Cell::new(0));
    let (binder, _, cx) = draw_page(app, (0, 400.), {
        let pressed = pressed.clone();
        move |binder, _| {
            let look = look();
            let palette = look.palette;
            let count = |by: u32| {
                let pressed = pressed.clone();
                let press: soksak_workbench_gpuikit::binder::Press =
                    Rc::new(move |_, _| pressed.set(pressed.get() + by));
                press
            };
            let tabs = ["a1", "a2"].map(|key| {
                CardTab::new(binder, key, key, look)
                    .on(key == "a1")
                    .on_press(count(1))
                    .on_close(count(10))
            });
            vec![
                PlaneGutter::stage(
                    PlaneStage::new(px(0.), look.unframed()),
                    [px(0.); 4],
                    px(300.),
                    px(200.),
                    [card_place(
                        binder,
                        (
                            "a",
                            Bounds::new(point(px(20.), px(30.)), size(px(100.), px(60.))),
                        ),
                        (count(100), Rc::new(|_, _| {})),
                        (
                            false,
                            None,
                            card_frame(
                                &look,
                                Frame {
                                    border: palette.bw,
                                    radius: px(10.),
                                    color: palette.edge,
                                },
                                px(100.),
                                px(60.),
                                [
                                    CardHead::new(
                                        binder,
                                        "a",
                                        look,
                                        palette.edge,
                                        (px(100.), px(HEAD)),
                                        presses(&Rc::new(Cell::new(0))),
                                    )
                                    .tabs(tabs)
                                    .into_any_element(),
                                    CardBody::new().into_any_element(),
                                ],
                            ),
                        ),
                    )],
                )
                .into_any_element(),
            ]
        }
    });
    let card = &named(&binder, "core.card")[0];
    assert_eq!(card.role, Some("group"));
    assert_eq!(card.bounds, rect(20., 30., 100., 60.));
    let tabs = named(&binder, "core.card.tab");
    assert_eq!(tabs.len(), 2);
    assert!(tabs.iter().all(|tab| tab.role == Some("button")));
    assert_eq!(named(&binder, "core.card.tab-close").len(), 2);
    for (name, index) in [
        ("core.card.tab", 1),
        ("core.card.tab-close", 0),
        ("core.card", 0),
    ] {
        let pressed = cx.update(|window, cx| {
            soksak_workbench_gpuikit::registry::answer(
                &binder,
                "element.act",
                &serde_json::json!({"name": name, "index": index, "action": "click"}),
                window,
                cx,
            )
        });
        assert!(pressed.is_ok(), "{name}: {pressed:?}");
    }
    assert_eq!(
        pressed.get(),
        111,
        "the tab, the close control and the card ran their presses"
    );
}

/// counted returns the handler that adds by to pressed.
fn counted(pressed: &Rc<Cell<u32>>, by: u32) -> Press {
    let pressed = pressed.clone();
    Rc::new(move |_, _| pressed.set(pressed.get() + by))
}

/// presses returns the presses of ≡, of the space apps button and of ⋯, which add 1000, 2000 and 4000 to pressed.
fn presses(pressed: &Rc<Cell<u32>>) -> HeadPresses {
    HeadPresses {
        tab_list: counted(pressed, 1000),
        space_apps: counted(pressed, 2000),
        tools: counted(pressed, 4000),
    }
}

/// The tools of a content card in the order of the head: the element name, the command, the member of `acts`, the icon and whether
/// the tool is enabled; this card cannot close.
const TOOLS: [(&str, &str, &str, &str, bool); 7] = [
    ("core.card.add", "core.card.menu", "add", "card-add", true),
    (
        "core.card.split-x",
        "core.card.menu",
        "split-x",
        "card-split-x",
        true,
    ),
    (
        "core.card.split-y",
        "core.card.menu",
        "split-y",
        "card-split-y",
        true,
    ),
    (
        "core.card.group-x",
        "core.card.menu",
        "group-x",
        "card-split-x",
        true,
    ),
    (
        "core.card.group-y",
        "core.card.menu",
        "group-y",
        "card-split-y",
        true,
    ),
    (
        "core.card.fullscreen",
        "core.card.fullscreen",
        "fullscreen",
        "card-expand",
        true,
    ),
    (
        "core.card.close",
        "core.card.close",
        "close",
        "card-close",
        false,
    ),
];

/// tools returns the tools of TOOLS, each of which adds 1 << its index to pressed, with the names of `cardTools` and the reason of
/// the refused close.
fn tools(pressed: &Rc<Cell<u32>>) -> Vec<HeadTool> {
    TOOLS
        .iter()
        .enumerate()
        .map(
            |(index, &(name, command, status, icon, enabled))| HeadTool {
                name,
                command,
                status,
                icon,
                title: declarations()
                    .card_tool(if enabled { status } else { "close-refused" })
                    .to_string()
                    .into(),
                enabled,
                pressed: (status == "fullscreen").then_some(false),
                press: counted(pressed, 1 << index),
            },
        )
        .collect()
}

/// The names of the two tabs of the head, the first one active.
const TABS: [&str; 2] = ["a long first tab name", "the second tab"];

/// head draws the head of the content card a, width wide, with the tabs of TABS and the tools of TOOLS, whose presses add to pressed.
fn head(
    app: &mut TestAppContext,
    width: Rc<Cell<f32>>,
    pressed: Rc<Cell<u32>>,
) -> (Rc<Binder>, &mut VisualTestContext) {
    let (binder, _, cx) = draw_page(app, (0, 900.), move |binder, _| {
        let look = look();
        let tabs = TABS.map(|name| {
            CardTab::new(binder, name, name, look)
                .on(name == TABS[0])
                .on_press(counted(&pressed, 100))
                .on_close(counted(&pressed, 200))
        });
        vec![
            CardHead::new(
                binder,
                "a",
                look,
                look.palette.edge,
                (px(width.get()), px(HEAD)),
                presses(&pressed),
            )
            .tabs(tabs)
            .tools(tools(&pressed))
            .into_any_element(),
        ]
    });
    (binder, cx)
}

/// acts returns the stage and the tools that the head of the card a reported in the last frame.
fn acts(binder: &Binder) -> Value {
    binder
        .reported("core.card.header", "a")
        .expect("the head of the card a reported its acts")
}

/// shown returns whether the element of the name name at index has bounds in the last frame.
fn shown(binder: &Binder, name: &str, index: usize) -> bool {
    named(binder, name)[index].bounds.is_some()
}

/// span returns the left and the right edge of the drawn element.
fn span(element: &Element) -> (f64, f64) {
    let bounds = element.bounds.expect("a drawn element");
    (
        f64::from(f32::from(bounds.origin.x)),
        f64::from(f32::from(bounds.origin.x + bounds.size.width)),
    )
}

/// length returns the chrome length name in points.
fn length(name: &str) -> f64 {
    f64::from(f32::from(declarations().length(name)))
}

#[gpui_kit::test]
fn a_card_head_draws_the_tab_list_its_tabs_and_its_tools_while_they_fit(app: &mut TestAppContext) {
    let (binder, _) = head(app, Rc::new(Cell::new(600.)), Rc::new(Cell::new(0)));
    let tab_list = &named(&binder, "core.card.tab-list")[0];
    assert_eq!(tab_list.role, Some("button"));
    assert_eq!(tab_list.command.as_deref(), Some("core.card.tab-list"));
    assert_eq!(
        span(tab_list),
        (
            length("card-head-pad") + length("u-3") + length("card-head-gap"),
            length("card-head-pad")
                + length("u-3")
                + length("card-head-gap")
                + length("card-button")
        ),
        "≡ stands after the accent dot"
    );
    assert!(
        !shown(&binder, "core.card.space-apps", 0),
        "a card that is not fullscreen keeps its space apps button out of the layout"
    );
    assert!(
        !shown(&binder, "core.card.tools", 0),
        "the tools fit, so ⋯ stays out of the layout"
    );
    assert!((0..TABS.len()).all(|index| shown(&binder, "core.card.tab", index)));
    let mut right = 0.;
    for (name, command, ..) in TOOLS {
        let tool = &named(&binder, name)[0];
        assert_eq!(tool.role, Some("button"), "{name}");
        assert_eq!(tool.command.as_deref(), Some(command), "{name}");
        let (left, end) = span(tool);
        assert!(left >= right, "{name} stands after the tool before it");
        assert_eq!(end - left, length("card-button"), "{name}");
        right = end;
    }
    let frame = length("card-acts-pad") + f64::from(f32::from(look().palette.bw));
    assert_eq!(
        right,
        600. - length("card-head-pad") - frame,
        "the tool row ends at the padding of the head"
    );
    let reported = acts(&binder);
    assert_eq!(
        (&reported["fit"], &reported["tools"], &reported["overlays"]),
        (&json!("strip"), &json!("bar"), &json!("bar"))
    );
    assert_eq!(
        reported["add"],
        json!({"enabled": true, "hidden": false, "title": declarations().card_tool("add")})
    );
    assert_eq!(
        reported["close"],
        json!({"enabled": false, "hidden": false, "title": declarations().card_tool("close-refused")})
    );
    assert_eq!(
        reported.as_object().map(|acts| acts.len()),
        Some(TOOLS.len() + 3),
        "acts holds each tool, fit, tools and overlays"
    );
}

#[gpui_kit::test]
fn a_card_head_folds_by_the_widths_that_it_draws(app: &mut TestAppContext) {
    let width = Rc::new(Cell::new(900.));
    let (binder, cx) = head(app, width.clone(), Rc::new(Cell::new(0)));
    let tab_widths: Vec<f64> = named(&binder, "core.card.tab")
        .iter()
        .map(|tab| span(tab).1 - span(tab).0)
        .collect();
    let frame = length("card-acts-pad") + f64::from(f32::from(look().palette.bw));
    let tools_width = span(&named(&binder, "core.card.close")[0]).1
        - span(&named(&binder, "core.card.add")[0]).0
        + 2. * frame;
    let measured = |width: f64| HeadWidths {
        width,
        padding_left: length("card-head-pad"),
        padding_right: length("card-head-pad"),
        lead: length("u-3") + length("card-head-gap") + length("card-button"),
        overlays_width: 0.,
        choices_width: 0.,
        gap: length("card-head-gap"),
        tools_width,
        more_width: length("card-button"),
        kept_width: length("card-button") + length("card-head-gap"),
        tab_gap: length("card-tabs-gap"),
        peek: length("tab-peek-w"),
        min_tab: length("tab-min-w"),
        grab: length("tab-grab-w"),
        tab_widths: tab_widths.clone(),
    };
    let mut stages = BTreeSet::new();
    for head_width in (60..=900).rev() {
        width.set(head_width as f32);
        redraw(cx);
        let (fit, tools, overlays) = fold(&measured(f64::from(head_width)));
        let reported = acts(&binder);
        assert_eq!(
            (&reported["fit"], &reported["tools"], &reported["overlays"]),
            (
                &json!(fit.name()),
                &json!(tools.name()),
                &json!(overlays.name())
            ),
            "the stage of a head {head_width} wide"
        );
        let drawn: Vec<bool> = (0..TABS.len())
            .map(|index| shown(&binder, "core.card.tab", index))
            .collect();
        let expected = match fit.name() {
            "strip" => [true, true],
            "one" => [true, false],
            _ => [false, false],
        };
        assert_eq!(drawn, expected, "the tabs of a head {head_width} wide");
        let bar = tools.name() == "bar";
        let all = tools.name() == "all";
        assert_eq!(
            (
                shown(&binder, "core.card.add", 0),
                shown(&binder, "core.card.fullscreen", 0),
                shown(&binder, "core.card.tools", 0)
            ),
            (bar, !all, !bar),
            "the add tool, the kept fullscreen toggle and ⋯ of a head {head_width} wide"
        );
        assert_eq!(
            (
                &reported["add"]["hidden"],
                &reported["fullscreen"]["hidden"]
            ),
            (&json!(!bar), &json!(all)),
            "the hidden tools of a head {head_width} wide"
        );
        stages.insert((fit.name(), tools.name()));
    }
    assert_eq!(
        stages,
        BTreeSet::from([
            ("ham", "all"),
            ("one", "all"),
            ("one", "bar"),
            ("one", "menu"),
            ("strip", "bar")
        ]),
        "the widths pass every stage of the fold"
    );
}

#[gpui_kit::test]
fn the_head_of_a_card_at_its_minimum_width_keeps_the_grab_width_of_its_active_tab(
    app: &mut TestAppContext,
) {
    // The minimum width of a card less its two borders ([card tabs](../../../docs/spec/example-model.md#card-tabs)).
    let minimum = 126. - 2. * f32::from(look().palette.bw);
    let (binder, _) = head(app, Rc::new(Cell::new(minimum)), Rc::new(Cell::new(0)));
    let reported = acts(&binder);
    assert_eq!(
        (&reported["fit"], &reported["tools"]),
        (&json!("one"), &json!("all"))
    );
    let (left, right) = span(&named(&binder, "core.card.tab")[0]);
    assert!(
        right - left >= length("tab-grab-w"),
        "the active tab keeps {} of tab-grab-w",
        right - left
    );
    assert!(
        span(&named(&binder, "core.card.tools")[0]).1
            <= f64::from(minimum) - length("card-head-pad"),
        "⋯ stands inside the padding of the head"
    );
}

#[gpui_kit::test]
fn the_buttons_of_a_card_head_run_their_presses_and_a_refused_tool_runs_none(
    app: &mut TestAppContext,
) {
    let pressed = Rc::new(Cell::new(0));
    let width = Rc::new(Cell::new(600.));
    let (binder, cx) = head(app, width.clone(), pressed.clone());
    let facts = |name: &str| {
        let element = &named(&binder, name)[0];
        (element.facts.text.clone(), element.facts.disabled)
    };
    assert_eq!(facts("core.card.tab"), (Some(TABS[0].into()), Some(false)));
    assert_eq!(
        facts("core.card.tab-close"),
        (Some("✕".into()), Some(false))
    );
    // An icon button records its label as its text, the text of cardHeadButton of docs/spec/components/card.json (F1987-32.06), as the
    // chrome, notice and sidebar icon buttons do; the label of a tool is its name in cardTools, or the reason of a refused close.
    for (name, _, status, _, enabled) in TOOLS {
        let title = declarations().card_tool(if enabled { status } else { "close-refused" });
        assert_eq!(
            facts(name),
            (Some(title.to_string()), Some(!enabled)),
            "a tool records its label as its text, and a refused tool does not act: {name}"
        );
    }
    let act = |cx: &mut VisualTestContext, name: &str| {
        cx.update(|window, cx| {
            soksak_workbench_gpuikit::registry::answer(
                &binder,
                "element.act",
                &json!({"name": name, "index": 0, "action": "click"}),
                window,
                cx,
            )
        })
    };
    for (name, .., enabled) in TOOLS {
        assert_eq!(act(cx, name).is_ok(), enabled, "{name}");
    }
    assert_eq!(
        pressed.get(),
        0b11_1111,
        "each enabled tool ran its press, and the refused close ran none"
    );
    pressed.set(0);
    assert!(act(cx, "core.card.tab-list").is_ok());
    assert!(
        act(cx, "core.card.tools").is_ok(),
        "⋯ out of the layout still takes a press"
    );
    assert_eq!(pressed.get(), 5000, "≡ and ⋯ ran their presses");
    let folded = (60..600).rev().step_by(10).find(|&points| {
        width.set(points as f32);
        redraw(cx);
        acts(&binder)["tools"] == json!("menu")
    });
    assert!(folded.is_some(), "the head folds its tools into ⋯");
    pressed.set(0);
    assert!(act(cx, "core.card.tools").is_ok());
    assert!(
        act(cx, "core.card.add").is_ok(),
        "a tool folded into ⋯ still takes a press"
    );
    assert_eq!(pressed.get(), 4001);
}

/// The overlays of the shown tab of the card a: the label of each toggle and whether its overlay is shown.
const OVERLAYS: [(&str, bool); 2] = [("GUI", true), ("Log", false)];

/// overlay_head draws the head of head with the toggles of OVERLAYS for the tab t1, each of which adds 10000 << its index to pressed.
fn overlay_head(
    app: &mut TestAppContext,
    width: Rc<Cell<f32>>,
    pressed: Rc<Cell<u32>>,
) -> (Rc<Binder>, &mut VisualTestContext) {
    let (binder, _, cx) = draw_page(app, (0, 900.), move |binder, _| {
        let look = look();
        let tabs = TABS.map(|name| {
            CardTab::new(binder, name, name, look)
                .on(name == TABS[0])
                .on_press(counted(&pressed, 100))
                .on_close(counted(&pressed, 200))
        });
        let toggles = OVERLAYS
            .iter()
            .enumerate()
            .map(|(index, &(label, shown))| {
                OverlayToggle::new(
                    binder,
                    format!("t1/{label}"),
                    label,
                    shown,
                    look,
                    counted(&pressed, 10000 << index),
                )
            })
            .collect();
        vec![
            CardHead::new(
                binder,
                "a",
                look,
                look.palette.edge,
                (px(width.get()), px(HEAD)),
                presses(&pressed),
            )
            .tabs(tabs)
            .overlays(toggles)
            .tools(tools(&pressed))
            .into_any_element(),
        ]
    });
    (binder, cx)
}

/// The head draws a toggle for each overlay of its shown tab after the tab strip and before the tools, the gap `card-acts-gap` apart
/// at the height of a card button: a button that runs `core.tab.overlay`, whose accessible name is its label and which is pressed
/// while its overlay is shown ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[gpui_kit::test]
fn a_card_head_draws_the_toggles_of_its_overlays_after_its_tabs_and_before_its_tools(
    app: &mut TestAppContext,
) {
    let pressed = Rc::new(Cell::new(0));
    let (binder, cx) = overlay_head(app, Rc::new(Cell::new(600.)), pressed.clone());
    let toggles = named(&binder, "core.tab.overlay");
    assert_eq!(toggles.len(), OVERLAYS.len());
    let tab = span(&named(&binder, "core.card.tab")[0]);
    let add = span(&named(&binder, "core.card.add")[0]);
    let (first, second) = (span(&toggles[0]), span(&toggles[1]));
    assert!(
        first.0 >= tab.1,
        "the first toggle {first:?} stands after the active tab {tab:?}"
    );
    assert_eq!(
        second.0 - first.1,
        length("card-acts-gap"),
        "the toggles stand card-acts-gap apart"
    );
    assert!(
        second.1 <= add.0,
        "the toggles {second:?} stand before the tools {add:?}"
    );
    for (toggle, (label, _)) in toggles.iter().zip(OVERLAYS) {
        assert_eq!(
            (toggle.facts.text.as_deref(), toggle.facts.disabled),
            (Some(label), Some(false))
        );
    }
    for toggle in &toggles {
        assert_eq!(toggle.role, Some("button"));
        assert_eq!(toggle.command.as_deref(), Some("core.tab.overlay"));
        let bounds = toggle.bounds.expect("a drawn toggle");
        assert_eq!(
            f64::from(f32::from(bounds.size.height)),
            length("card-button")
        );
    }
    let buttons = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Button))
            .map(|snapshot| (snapshot.label().map(str::to_string), snapshot.checked()))
            .collect::<Vec<_>>()
    });
    for (label, shown) in OVERLAYS {
        assert!(
            buttons.contains(&(Some(label.to_string()), Some(shown))),
            "no toggle {label:?} pressed {shown} in {buttons:?}"
        );
    }
    assert_eq!(acts(&binder)["overlays"], json!("bar"));
    for index in 0..OVERLAYS.len() {
        let acted = cx.update(|window, cx| {
            soksak_workbench_gpuikit::registry::answer(
                &binder,
                "element.act",
                &json!({"name": "core.tab.overlay", "index": index, "action": "click"}),
                window,
                cx,
            )
        });
        assert!(acted.is_ok(), "{acted:?}");
    }
    assert_eq!(pressed.get(), 30000, "each toggle ran its press");
}

/// The fold counts the toggles with the lead of the head and folds them into ⋯ before the active tab drops, and a folded toggle stays
/// out of the layout with its press ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[gpui_kit::test]
fn a_card_head_folds_its_toggles_into_the_menu_before_its_active_tab(app: &mut TestAppContext) {
    let width = Rc::new(Cell::new(900.));
    let pressed = Rc::new(Cell::new(0));
    let (binder, cx) = overlay_head(app, width.clone(), pressed.clone());
    let tab_widths: Vec<f64> = named(&binder, "core.card.tab")
        .iter()
        .map(|tab| span(tab).1 - span(tab).0)
        .collect();
    let toggles = named(&binder, "core.tab.overlay");
    let overlays_width = span(&toggles[1]).1 - span(&toggles[0]).0;
    let frame = length("card-acts-pad") + f64::from(f32::from(look().palette.bw));
    let tools_width = span(&named(&binder, "core.card.close")[0]).1
        - span(&named(&binder, "core.card.add")[0]).0
        + 2. * frame;
    let measured = |width: f64| HeadWidths {
        width,
        padding_left: length("card-head-pad"),
        padding_right: length("card-head-pad"),
        lead: length("u-3") + length("card-head-gap") + length("card-button"),
        overlays_width,
        choices_width: 0.,
        gap: length("card-head-gap"),
        tools_width,
        more_width: length("card-button"),
        kept_width: length("card-button") + length("card-head-gap"),
        tab_gap: length("card-tabs-gap"),
        peek: length("tab-peek-w"),
        min_tab: length("tab-min-w"),
        grab: length("tab-grab-w"),
        tab_widths: tab_widths.clone(),
    };
    let mut folds = BTreeSet::new();
    for head_width in (60..=900).rev() {
        width.set(head_width as f32);
        redraw(cx);
        let (fit, tools, overlays) = fold(&measured(f64::from(head_width)));
        let reported = acts(&binder);
        assert_eq!(
            (&reported["fit"], &reported["tools"], &reported["overlays"]),
            (
                &json!(fit.name()),
                &json!(tools.name()),
                &json!(overlays.name())
            ),
            "the stage of a head {head_width} wide"
        );
        let toggles = named(&binder, "core.tab.overlay");
        let bar = overlays.name() == "bar";
        assert!(
            toggles.iter().all(|toggle| toggle.bounds.is_some() == bar),
            "the toggles of a head {head_width} wide stand in it only in the stage bar"
        );
        if bar {
            let end = f64::from(head_width) - length("card-head-pad");
            assert!(
                span(&toggles[1]).1 <= end,
                "the toggles stand inside the head {head_width} wide"
            );
        }
        // Down to the minimum width of a card less its two borders the active tab keeps its grab width beside the toggles
        // ([card tabs](../../../docs/spec/example-model.md#card-tabs)).
        if f64::from(head_width) >= 126. - 2. * f64::from(f32::from(look().palette.bw)) {
            let tab = span(&named(&binder, "core.card.tab")[0]);
            assert!(
                tab.1 - tab.0 >= length("tab-grab-w") - 0.5,
                "the active tab {tab:?} of a head {head_width} wide keeps its grab width"
            );
            if bar {
                assert!(
                    span(&toggles[0]).0 >= tab.1 - 0.5,
                    "the toggles of a head {head_width} wide stand after the active tab {tab:?}"
                );
            }
        }
        folds.insert(overlays.name());
    }
    assert_eq!(
        folds,
        BTreeSet::from(["bar", "menu"]),
        "the widths fold the toggles"
    );
    let acted = cx.update(|window, cx| {
        soksak_workbench_gpuikit::registry::answer(
            &binder,
            "element.act",
            &json!({"name": "core.tab.overlay", "index": 1, "action": "click"}),
            window,
            cx,
        )
    });
    assert!(acted.is_ok(), "a folded toggle still takes a press");
    assert_eq!(pressed.get(), 20000);
}

/// Each toggle of a card head is a stop of the Tab key, as the button of the page workbench is.
#[gpui_kit::test]
fn the_toggles_of_a_card_head_are_stops_of_the_tab_key(app: &mut TestAppContext) {
    let (_, cx) = overlay_head(app, Rc::new(Cell::new(600.)), Rc::new(Cell::new(0)));
    let mut reached = BTreeSet::new();
    for _ in 0..40 {
        cx.update(|window, cx| window.focus_next(cx));
        redraw(cx);
        let focused = cx.update(|window, _| {
            test_support::snapshots(window)
                .into_iter()
                .filter(|snapshot| snapshot.role() == Some(Role::Button))
                .find(|snapshot| snapshot.focused() == Some(true))
                .and_then(|snapshot| snapshot.label().map(str::to_string))
        });
        reached.extend(focused);
    }
    for (label, _) in OVERLAYS {
        assert!(
            reached.contains(label),
            "the Tab key stops at the toggle {label}: it stops at {reached:?}"
        );
    }
}

/// hover_tooltips rests the pointer on the middle of each drawn element of the names names in turn and returns, for each, the text of
/// the tooltip that the frame after the delay of 500 ms shows one point right of and below the pointer among the texts texts.
fn hover_tooltips(
    cx: &mut VisualTestContext,
    binder: &Binder,
    names: &[&str],
    texts: &[&str],
) -> Vec<Vec<String>> {
    let mut shown = Vec::new();
    for name in names {
        for element in named(binder, name) {
            let Some(bounds) = element.bounds else {
                continue;
            };
            // The pointer stands on whole points, which the device pixels of the tooltip place keep.
            let center = bounds.center();
            let at = point(
                px(f32::from(center.x).round()),
                px(f32::from(center.y).round()),
            );
            cx.simulate_mouse_move(at, None, gpui_kit::Modifiers::none());
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
            let drawn = cx.update(|window, cx| {
                test_support::begin_frame(window);
                window.refresh();
                window.draw(cx).clear(cx);
                test_support::texts(window)
            });
            shown.push(
                drawn
                    .into_iter()
                    .filter(|snapshot| {
                        snapshot.visible()
                            && texts.contains(&snapshot.text())
                            && snapshot.bounds().origin == tooltip_place::text_at(at, &look())
                    })
                    .map(|snapshot| snapshot.text().to_string())
                    .collect(),
            );
        }
    }
    shown
}

/// Each button of a card head shows its title as its tooltip at the pointer after the delay, the refused close its reason, as the
/// page workbench shows the `title` of each ([card tools](../../../docs/spec/example-model.md#card-tools)).
#[gpui_kit::test]
fn each_button_of_a_card_head_shows_its_title_as_its_tooltip(app: &mut TestAppContext) {
    let width = Rc::new(Cell::new(900.));
    let (binder, cx) = head(app, width.clone(), Rc::new(Cell::new(0)));
    let d = declarations();
    let mut titles: Vec<&str> = vec!["탭 목록", "스페이스 앱"];
    titles.extend(TOOLS.iter().map(|&(_, _, status, _, enabled)| {
        d.card_tool(if enabled { status } else { "close-refused" })
    }));
    titles.push("카드 도구");
    let mut names: Vec<&str> = vec!["core.card.tab-list", "core.card.space-apps"];
    names.extend(TOOLS.iter().map(|&(name, ..)| name));
    names.push("core.card.tools");
    let drawn: Vec<(&str, &str)> = names
        .iter()
        .zip(&titles)
        .filter(|&(name, _)| shown(&binder, name, 0))
        .map(|(&name, &title)| (name, title))
        .collect();
    assert!(
        drawn.len() >= TOOLS.len(),
        "the head draws its tools beside ≡: {drawn:?}"
    );
    let names: Vec<&str> = drawn.iter().map(|&(name, _)| name).collect();
    assert_eq!(
        hover_tooltips(cx, &binder, &names, &titles),
        drawn
            .iter()
            .map(|&(_, title)| vec![title.to_string()])
            .collect::<Vec<_>>(),
        "each drawn button shows its title, and only it, at the pointer"
    );
    width.set(200.);
    redraw(cx);
    assert!(
        shown(&binder, "core.card.tools", 0),
        "a narrow head draws ⋯"
    );
    assert_eq!(
        hover_tooltips(cx, &binder, &["core.card.tools"], &titles),
        [vec!["카드 도구".to_string()]],
        "⋯ shows its title"
    );
}

/// A name that `tab-max-w` cuts.
const LONG_TAB: &str = "a tab name far longer than the widest tab that a card head draws";

/// A card tab shows its whole name as its tooltip, also where `tab-max-w` cuts it, and its close mark shows Close, as the page sets
/// the `title` of each ([card tabs](../../../docs/spec/example-model.md#card-tabs)).
#[gpui_kit::test]
fn a_card_tab_shows_its_whole_name_and_its_close_mark_shows_its_action_as_tooltips(
    app: &mut TestAppContext,
) {
    let pressed = Rc::new(Cell::new(0));
    let (binder, _, cx) = draw_page(app, (0, 900.), move |binder, _| {
        vec![
            CardTab::new(binder, "t1", LONG_TAB, look())
                .on(true)
                .on_press(counted(&pressed, 1))
                .on_close(counted(&pressed, 2))
                .into_any_element(),
        ]
    });
    let tab = named(&binder, "core.card.tab")[0]
        .bounds
        .expect("the tab is drawn");
    assert!(
        f64::from(f32::from(tab.size.width)) <= length("tab-max-w"),
        "tab-max-w cuts the name"
    );
    let texts = [LONG_TAB, "닫기"];
    assert_eq!(
        hover_tooltips(
            cx,
            &binder,
            &["core.card.tab", "core.card.tab-close"],
            &texts
        ),
        [vec![LONG_TAB.to_string()], vec!["닫기".to_string()]],
        "the tab shows its whole name and the close mark 닫기"
    );
}

/// Only the card shows the focus: a tab takes no focus of its card and draws no border in the focus color, and every active tab
/// draws the design `.tab.on` of Main.dc.html, a border of the theme width in rule inside the tab on bg; a tab reports no `ring`
/// ([card tabs](../../../docs/spec/example-model.md#card-tabs), F2177-1, which supersedes F1798-405).
#[gpui_kit::test]
fn the_active_tab_of_the_focused_card_draws_no_focus_border(app: &mut TestAppContext) {
    let (binder, _, cx) = draw_page(app, (0, 900.), move |binder, _| {
        [("t1", true), ("t2", false)]
            .map(|(key, on)| {
                CardTab::new(binder, key, key, look())
                    .on(on)
                    .into_any_element()
            })
            .into()
    });
    for key in ["t1", "t2"] {
        let ring = binder
            .reported("core.card.tab", key)
            .and_then(|report| report.get("ring").cloned());
        assert_eq!(ring, None, "the tab {key} reports a focus border");
    }
    let p = look().palette;
    let quads = cx.update(|window, _| window.painted_quads());
    let (focus, rule, bg): (Hsla, Hsla, Hsla) = (p.focus.into(), p.rule.into(), p.bg.into());
    assert!(
        !quads.iter().any(|quad| quad.border_color == focus && quad.border_widths.left.0 > 0.),
        "a tab draws a border in the focus color"
    );
    // GPUI paints a rounded border as quads of one box, each clipped to a part of the line, so the boxes of the border are counted.
    let mut ruled: Vec<_> = quads
        .iter()
        .filter(|quad| quad.border_color == rule && quad.border_widths.left.0 > 0.)
        .map(|quad| quad.bounds)
        .collect();
    ruled.dedup();
    assert_eq!(ruled.len(), 1, "the one active tab draws no border in rule: {ruled:?}");
    assert!(
        quads.iter().any(|quad| quad.background.as_solid() == Some(bg) && quad.bounds == ruled[0]),
        "the active tab draws no fill bg under its rule border"
    );
}

/// An overlay toggle shows the tooltip that names what a press shows, the tab while its overlay is shown and the overlay while it is
/// hidden ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[gpui_kit::test]
fn an_overlay_toggle_shows_what_a_press_shows_as_its_tooltip(app: &mut TestAppContext) {
    let (binder, cx) = overlay_head(app, Rc::new(Cell::new(900.)), Rc::new(Cell::new(0)));
    let texts = [
        "GUI 닫고 탭 보기",
        "GUI 보기",
        "Log 닫고 탭 보기",
        "Log 보기",
    ];
    let shown = hover_tooltips(cx, &binder, &["core.tab.overlay"], &texts);
    assert_eq!(
        shown,
        [
            vec!["GUI 닫고 탭 보기".to_string()],
            vec!["Log 보기".to_string()]
        ],
        "the shown overlay GUI and the hidden overlay Log"
    );
}

/// The stage draws its line around the plane, the generated PlaneStage: the border width of the theme in the token rule with the
/// radius of the rail, r and half the gap, as `.stage` of the page draws `--bw solid var(--rule)` with the radius `--r-rail`, along
/// the outer edge of the stage, so the inset of the plane holds it. At the seam, a gap of 0, the line is square and the stage starts
/// its share above its place, on the bottom line of the bar above it ([values](../../../docs/spec/settings.md#values)).
#[gpui_kit::test]
fn the_stage_draws_its_border_in_the_rule_color(app: &mut TestAppContext) {
    const BAR: f32 = 10.;
    let p = look().palette;
    for (gap, radius, share) in [(px(8.), p.r + px(4.), px(0.)), (px(0.), px(0.), p.bw)] {
        let (_, _, cx) = draw_page(app, (0, 400.), move |_, _| {
            vec![
                div().h(px(BAR)).into_any_element(),
                PlaneGutter::stage(
                    PlaneStage::new(gap, look().unframed()),
                    [share, px(0.), px(0.), px(0.)],
                    px(300.),
                    px(200.),
                    [div()],
                )
                .into_any_element(),
            ]
        });
        let (scale, quads) = cx.update(|window, _| (window.scale_factor(), window.painted_quads()));
        let border = f32::from(p.bw) * scale;
        let top = (BAR - f32::from(share)) * scale;
        let (width, height) = (300. * scale, 200. * scale);
        let at = |bounds: Bounds<ScaledPixels>| {
            (
                bounds.origin.x.0,
                bounds.origin.y.0,
                bounds.size.width.0,
                bounds.size.height.0,
            )
        };
        let rule: Hsla = p.rule.into();
        let lined = quads.iter().find(|quad| {
            let widths = quad.border_widths;
            [widths.top, widths.right, widths.bottom, widths.left]
                .iter()
                .all(|width| width.0 == border)
        });
        if let Some(drawn) = lined {
            assert_eq!(at(drawn.bounds), (0., top, width, height));
            assert_eq!(drawn.border_color, rule);
            assert_eq!(drawn.corner_radii.top_left.0, f32::from(radius) * scale);
            continue;
        }
        // GPUI paints a square border as four quads of the color of the line, each the whole box clipped to one side of the
        // line width: the top and the bottom side across the box, the left and the right side between them.
        assert_eq!(
            radius,
            px(0.),
            "the stage with the radius {radius:?} draws no border: {quads:?}"
        );
        let mut sides: Vec<_> = quads
            .iter()
            .filter(|quad| quad.border_color == rule && at(quad.bounds) == (0., top, width, height))
            .map(|quad| at(quad.content_mask.bounds))
            .collect();
        sides.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            sides,
            [
                (0., top, width, border),
                (0., top + border, border, height - 2. * border),
                (0., top + height - border, width, border),
                (width - border, top + border, border, height - 2. * border),
            ],
            "the four sides of the edge of the stage with the share {share:?}: {quads:?}"
        );
    }
}

/// Seat draws the native view element of the surface `tab-1` at (30, 40), 120 by 60, under a root that holds the slots of the window.
struct Seat {
    binder: Rc<Binder>,
    slots: Rc<SurfaceSlots>,
}

impl Render for Seat {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Root::new(self.binder.clone())
            .surfaces(self.slots.clone())
            .child(
                div().absolute().left(px(30.)).top(px(40.)).child(
                    div()
                        .w(px(120.))
                        .h(px(60.))
                        .child(NativeView::new(self.slots.clone(), "tab-1")),
                ),
            )
    }
}

/// Placed records the transactions that the frames open and the slots whose surface hosts they place.
#[derive(Default)]
struct Placed {
    opened: Cell<u64>,
    slots: RefCell<Vec<Slot>>,
}

impl FrameLayout for Placed {
    fn open(&self) -> Result<u64, String> {
        self.opened.set(self.opened.get() + 1);
        Ok(self.opened.get())
    }

    fn place(&self, slot: &Slot) -> Result<(), String> {
        self.slots.borrow_mut().push(slot.clone());
        Ok(())
    }
}

/// The native view element of a surface records the slot of the surface in its prepaint, and the root element commits the frame at
/// the start of its paint: it opens the layout transaction of the window and places the surface host at the slot in it, in the
/// frame that draws the card (K3 of [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)).
#[gpui_kit::test]
fn the_native_view_element_of_a_surface_places_its_host_in_the_frame(app: &mut TestAppContext) {
    let binder = Rc::new(Binder::default());
    let slots = Rc::new(SurfaceSlots::default());
    let placed = Rc::new(Placed::default());
    slots.connect(placed.clone());
    let (_, cx) = app.add_window_view(|_, _| Seat {
        binder,
        slots: slots.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let scale = cx.update(|window, _| window.scale_factor());
    let seat = Slot {
        surface: "tab-1".into(),
        bounds: Bounds::new(point(px(30.), px(40.)), size(px(120.), px(60.))),
        scale,
    };
    assert_eq!(
        placed.opened.get(),
        1,
        "the transactions that the frame opened"
    );
    assert_eq!(
        *placed.slots.borrow(),
        vec![seat.clone()],
        "the slots that the frame placed"
    );
    assert_eq!(
        slots.take_placement().map(|placement| placement.slots),
        Some(vec![seat]),
        "the lines that the frame left to the placement"
    );
}

/// The rename field of a tab is a text box of the accessibility tree over its whole box: the spec tabRenameField is the element of its
/// name with the role textbox, as the input of the page and the text input of mygo are text boxes
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
#[gpui_kit::test]
fn the_rename_field_of_a_tab_is_a_text_box_of_the_accessibility_tree(app: &mut TestAppContext) {
    let (binder, inputs, cx) = draw_page(app, (1, WIDTH), |binder, inputs| {
        vec![TabRenameField::new(
            binder,
            "core.rename.input",
            &inputs[0],
            (px(120.), px(13.)),
            false,
            frame_look(1.),
        )
        .into_any_element()]
    });
    let fields = named(&binder, "core.rename.input");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].role, Some("textbox"));
    let tree = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .map(|snapshot| (snapshot.role(), snapshot.bounds()))
            .collect::<Vec<_>>()
    });
    let boxes = tree
        .iter()
        .filter(|(role, _)| *role == Some(Role::TextInput))
        .map(|(_, bounds)| *bounds)
        .collect::<Vec<_>>();
    assert_eq!(boxes.len(), 1, "the roles of the tree: {tree:?}");
    assert_eq!(Some(boxes[0]), fields[0].bounds);
}
