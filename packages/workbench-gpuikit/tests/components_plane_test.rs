//! The plane components in a window of the GPUI test platform: the element of the plane and the grab area of a boundary, PlaneDivider,
//! record their element names, roles and rectangles, and the press of the grab area runs its press command
//! ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    Bounds, Context, IntoElement, Modifiers, MouseButton, ParentElement, Pixels, Render,
    TestAppContext, Window, point, px, size,
};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    components::{Look, Palette},
    components_binder::Root,
    components_cards::{PlaneDivider, PlaneFocusMark, PlaneGutter, PlaneRule},
    declarations::declarations,
    plane_drag::DividerHold,
    settings_controls::Command,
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
}

impl Render for Plane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let binder = &self.binder;
        let look = look();
        let divide: f32 = declarations().length("divider").into();
        let center =
            |line: usize| Command::new("core.boundary.center", json!({"axis": "x", "line": line}));
        Root::new(binder.clone())
            .child(PlaneGutter::plane(
                binder,
                "core.plane",
                px(6.),
                px(400.),
                px(300.),
            ))
            .child(PlaneRule::new(
                rect(206., 6., 1., 300.),
                false,
                look.unframed(),
            ))
            .child(PlaneFocusMark::new(
                rect(6., 6., 200., 300.),
                look.unframed(),
            ))
            .child(
                PlaneDivider::new(
                    binder,
                    rect(206. - divide / 2., 6., divide, 300.),
                    "core.divider",
                    "a",
                    "x",
                    (true, false),
                    look.unframed(),
                )
                .command(center(1))
                .double_command(center(1)),
            )
            .child(PlaneDivider::new(
                binder,
                rect(6., 156. - divide / 2., 200., divide),
                "core.divider",
                "b",
                "y",
                (true, true),
                look.unframed(),
            ))
    }
}

fn named<'a>(tree: &'a [Element], name: &str) -> Vec<&'a Element> {
    tree.iter().filter(|element| element.name == name).collect()
}

#[test]
fn the_plane_and_its_grab_areas_record_their_names_roles_and_rectangles() {
    let binder = Rc::new(Binder::default());
    let ran: Rc<RefCell<Vec<(String, Value)>>> = Rc::default();
    let runs = ran.clone();
    binder.run_commands(Rc::new(move |command: &str, params: &Value| {
        let (runs, command, params) = (runs.clone(), command.to_string(), params.clone());
        Rc::new(move |_, _| runs.borrow_mut().push((command.clone(), params.clone())))
    }));
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Plane {
        binder: binder.clone(),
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
        *ran.borrow(),
        [(
            "core.boundary.center".to_string(),
            json!({"axis": "x", "line": 1})
        )],
        "the press of the grab area ran no press command"
    );
}

/// Held draws one divider of the axis x at x 206 whose drag holds it, and keeps the points where its drags started.
struct Held {
    binder: Rc<Binder>,
    held: Rc<RefCell<Vec<f64>>>,
}

impl Render for Held {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let divide: f32 = declarations().length("divider").into();
        let held = self.held.clone();
        let hold: DividerHold = Rc::new(move |_, from, _, _| held.borrow_mut().push(from));
        Root::new(self.binder.clone()).child(
            PlaneDivider::new(
                &self.binder,
                rect(206. - divide / 2., 6., divide, 300.),
                "core.divider",
                "a",
                "x",
                (true, false),
                look().unframed(),
            )
            .drag_command(Command::new(
                "core.boundary.move",
                json!({"axis": "x", "line": 1}),
            ))
            .on_hold(hold),
        )
    }
}

#[test]
fn a_drag_of_a_divider_starts_where_the_pointer_went_down() {
    // GPUI starts a drag only after the pointer moved past its threshold; the hold still starts at the press, so the line follows the
    // pointer from where it was pressed and does not lag behind it by the threshold.
    let held: Rc<RefCell<Vec<f64>>> = Rc::default();
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Held {
        binder: Rc::new(Binder::default()),
        held: held.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_down(
        point(px(206.), px(100.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        point(px(214.), px(100.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(
        *held.borrow(),
        [206.],
        "the drag did not start at the press"
    );
}
