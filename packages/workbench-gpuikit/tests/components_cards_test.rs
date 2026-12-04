//! The card components in a window of the GPUI test platform: the header and the status line of a content card and the header of a
//! group card take the declared measures and record their element names and roles over their whole boxes
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

// Each test crate uses a part of the shared window support.
#[allow(dead_code)]
#[path = "support/window.rs"]
mod window;

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, Window,
    div, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::{Look, Palette},
    components_binder::Root,
    components_cards::{
        CardTab, Frame, GroupColors, card_body, card_frame, card_header, card_place,
        card_status_row, card_tabs, group_frame, group_header, stage, status_note,
    },
    declarations::declarations,
};
use window::{draw as draw_page, named};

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
                        .child(card_header(
                            binder,
                            &look,
                            palette.edge,
                            px(WIDTH),
                            px(HEAD),
                            div(),
                        ))
                        .child(div().flex_grow_1())
                        .child(card_status_row(
                            binder,
                            &look,
                            palette.edge,
                            px(STATUS),
                            status_note(&look, "ready", palette.muted),
                        ))],
                ))
                .child(group_header(
                    binder,
                    &look,
                    colors,
                    px(WIDTH),
                    px(HEAD),
                    declarations().length("card-head-pad"),
                    div(),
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

#[test]
fn the_header_of_a_group_card_records_its_name_after_the_names_of_the_card_above_it() {
    let tree = draw();
    let names: Vec<_> = tree
        .iter()
        .map(|element| element.name.to_string())
        .collect();
    assert_eq!(
        names,
        ["core.card.header", "core.card.status", "core.group.header"]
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
                stage(
                    px(300.),
                    px(200.),
                    [card_place(
                        binder,
                        "a",
                        Bounds::new(point(px(20.), px(30.)), size(px(100.), px(60.))),
                        count(100),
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
                                card_header(
                                    binder,
                                    &look,
                                    palette.edge,
                                    px(100.),
                                    px(HEAD),
                                    card_tabs(tabs),
                                )
                                .into_any_element(),
                                card_body().into_any_element(),
                            ],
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
