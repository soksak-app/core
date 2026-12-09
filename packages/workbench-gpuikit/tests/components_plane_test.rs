//! The plane components in a window of the GPUI test platform: the element of the plane and the grab area of a boundary record their
//! element names, roles and rectangles, and the press of the grab area runs its handler
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, TestAppContext, Window, point, px,
    size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::{Look, Palette},
    components_binder::Root,
    components_cards::{PlaneFocusMark, PlaneRule},
    components_plane::{Axis, Boundary, divider, plane_element},
    declarations::declarations,
};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

/// Plane draws a plane at the inset 6 with one boundary line, the focus mark and two grab areas.
struct Plane {
    binder: Rc<Binder>,
    pressed: Rc<Cell<usize>>,
}

impl Render for Plane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let look = look();
        let pressed = self.pressed.clone();
        let divide: f32 = declarations().length("divider").into();
        Root::new(binder.clone())
            .child(plane_element(binder, px(6.), px(400.), px(300.)))
            .child(PlaneRule::new(
                rect(206., 6., 1., 300.),
                false,
                look.unframed(),
            ))
            .child(PlaneFocusMark::new(
                rect(6., 6., 200., 300.),
                look.unframed(),
            ))
            .child(divider(
                binder,
                &look,
                Boundary {
                    id: "a".into(),
                    axis: Axis::X,
                    rect: rect(206. - divide / 2., 6., divide, 300.),
                    held: false,
                },
                Rc::new(move |_, _| pressed.set(pressed.get() + 1)),
                |_, _, _| {},
            ))
            .child(divider(
                binder,
                &look,
                Boundary {
                    id: "b".into(),
                    axis: Axis::Y,
                    rect: rect(6., 156. - divide / 2., 200., divide),
                    held: true,
                },
                Rc::new(|_, _| {}),
                |_, _, _| {},
            ))
    }
}

fn named<'a>(tree: &'a [Element], name: &str) -> Vec<&'a Element> {
    tree.iter().filter(|element| element.name == name).collect()
}

#[test]
fn the_plane_and_its_grab_areas_record_their_names_roles_and_rectangles() {
    let binder = Rc::new(Binder::default());
    let pressed = Rc::new(Cell::new(0));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Plane {
        binder: binder.clone(),
        pressed: pressed.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let tree = binder.tree();
    let plane = named(&tree, "core.plane");
    assert_eq!(plane.len(), 1);
    assert_eq!(plane[0].role, Some("group"));
    assert_eq!(plane[0].bounds, Some(rect(6., 6., 400., 300.)));
    let divide: f32 = declarations().length("divider").into();
    let dividers = named(&tree, "core.divider");
    assert_eq!(
        dividers
            .iter()
            .map(|element| (element.index, element.role, element.bounds))
            .collect::<Vec<_>>(),
        [
            (
                0,
                Some("separator"),
                Some(rect(206. - divide / 2., 6., divide, 300.))
            ),
            (
                1,
                Some("separator"),
                Some(rect(6., 156. - divide / 2., 200., divide))
            ),
        ]
    );
    let press = dividers[0]
        .press
        .clone()
        .expect("the grab area has no press");
    cx.update(|window, cx| press(window, cx));
    assert_eq!(
        pressed.get(),
        1,
        "the press of the grab area ran no handler"
    );
}
