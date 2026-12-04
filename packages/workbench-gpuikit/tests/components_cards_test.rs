//! The card components in a window of the GPUI test platform: the header and the status line of a content card and the header of a
//! group card take the declared measures and record their element names and roles over their whole boxes
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::rc::Rc;

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, Window,
    div, point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::{Look, Palette},
    components_binder::Root,
    components_cards::{
        Frame, GroupColors, card_frame, card_header, card_status_row, group_frame, group_header,
        status_note,
    },
    declarations::declarations,
};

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
                    div()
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
                        )),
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
