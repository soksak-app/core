//! The items of the top layer in a window of the GPUI test platform ([top layer](../../../docs/spec/native-surfaces.md#top-layer)):
//! each drawn object of the top layer records its own box with the corner radius of its look, so the hit and the input shape of the
//! layer match what it draws, and the top layer keeps the stacking order of the window. A generated component that the spec marks as
//! an object of the top layer takes `top(slots, id)`, and records itself there with the radius of its look.

use std::rc::Rc;

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div,
    point, px, size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{FrameLook, Look, Palette},
    components_binder::Root,
    components_errors::{ToastBox, ToastLine, ToastMore},
    declarations::declarations,
    surfaces::SurfaceSlots,
    top_layer::Part,
};

fn look() -> FrameLook {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
    .unframed()
}

struct Toasts {
    binder: Rc<Binder>,
    slots: Rc<SurfaceSlots>,
}

impl Render for Toasts {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (binder, top) = (&self.binder, Some(&self.slots));
        let width = declarations().length("toast-width");
        let press: Press = Rc::new(|_, _| {});
        // The toast stack is no longer a wrapper component: the stack is a column at the right end of its box.
        Root::new(binder.clone()).child(
            div()
                .absolute()
                .left(px(20.))
                .top(px(100.))
                .w(width)
                .h(px(400.))
                .flex()
                .flex_col()
                .items_end()
                .children([
                    ToastMore::new(binder, "core.toasts.more", "+2", "", look())
                        .on_press(press)
                        .top(top, "toasts.more")
                        .into_any_element(),
                    ToastBox::new(look())
                        .top(top, "toast e1")
                        .part(div().w(width).h(px(40.)))
                        .into_any_element(),
                    ToastLine::new(look())
                        .top(top, "toast e2")
                        .part(div().w(px(80.)))
                        .into_any_element(),
                ]),
        )
    }
}

// Each object of the top layer records its box with the corner radius of its look, not one rectangle of radius 0 around the part.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn each_object_of_the_top_layer_records_its_box_and_the_radius_of_its_look() {
    let binder = Rc::new(Binder::default());
    let slots = Rc::new(SurfaceSlots::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Toasts {
        binder: binder.clone(),
        slots: slots.clone(),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let items = slots.top_items();
    let ids: Vec<&str> = items.iter().map(|item| item.id.as_ref()).collect();
    assert_eq!(
        ids,
        ["toasts.more", "toast e1", "toast e2"],
        "one item per drawn object, back to front"
    );
    let declared = declarations();
    let tree = binder.tree();
    let more = tree
        .iter()
        .find(|element| element.name == "core.toasts.more")
        .expect("the count");
    assert_eq!(
        Some(items[0].bounds),
        more.bounds,
        "the count is its own box"
    );
    assert_eq!(items[0].radius, declared.length("toast-line-h"));
    assert_eq!(
        items[1].radius,
        look().step("r-1"),
        "a toast has the radius r-1 of its look"
    );
    assert_eq!(items[2].radius, declared.length("toast-line-h"));
    assert_eq!(items[2].bounds.size.height, declared.length("toast-line-h"));
}

// A picker belongs to its card, under the cover of a dialog surface, and stays in the base layer while a cover stands; the parts that
// lie above the cover lie in the top layer.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_picker_under_a_cover_stays_in_the_base_layer() {
    assert!(Part::Picker.lies_in_the_layer(false));
    assert!(!Part::Picker.lies_in_the_layer(true));
    for part in [Part::Toasts, Part::Notices, Part::Debug] {
        assert!(part.lies_in_the_layer(false), "{part:?} without a cover");
        assert!(part.lies_in_the_layer(true), "{part:?} above a cover");
    }
}
