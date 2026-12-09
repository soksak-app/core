//! The items of the top layer in a window of the GPUI test platform ([top layer](../../../docs/spec/native-surfaces.md#top-layer)):
//! each drawn object of the top layer records its own box with the corner radius of its look, so the hit and the input shape of the
//! layer match what it draws, and the top layer keeps the stacking order of the window.

use std::rc::Rc;

use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Render, TestAppContext, Window, div, point, px,
    size,
};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{Look, Palette},
    components_binder::Root,
    components_errors::{Align, toast_box, toast_line, toast_more, toast_popup, toast_stack},
    declarations::declarations,
    surfaces::SurfaceSlots,
    top_layer::Part,
};

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
    }
}

/// RADIUS is the radius setting of the window of the checks.
const RADIUS: f32 = 10.;

struct Toasts {
    binder: Rc<Binder>,
    slots: Rc<SurfaceSlots>,
}

impl Render for Toasts {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (binder, top) = (&self.binder, Some(&self.slots));
        let look = look();
        let width = declarations().length("toast-width");
        let press: Press = Rc::new(|_, _| {});
        Root::new(binder.clone()).child(toast_popup(
            Bounds::new(point(px(20.), px(100.)), size(width, px(400.))),
            toast_stack(
                Align::End,
                [
                    toast_more(binder, &look, top, "+2", look.palette.muted, press)
                        .into_any_element(),
                    toast_box(&look, top, "toast e1", px(RADIUS), width, vec![div().h(px(40.)).into_any_element()])
                        .into_any_element(),
                    toast_line(&look, top, "toast e2", vec![div().w(px(80.)).into_any_element()])
                        .into_any_element(),
                ],
            ),
        ))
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
    assert_eq!(ids, ["toasts.more", "toast e1", "toast e2"], "one item per drawn object, back to front");
    let declared = declarations();
    let tree = binder.tree();
    let more = tree.iter().find(|element| element.name == "core.toasts.more").expect("the count");
    assert_eq!(Some(items[0].bounds), more.bounds, "the count is its own box");
    assert_eq!(items[0].radius, declared.length("toast-line-h"));
    assert_eq!(
        items[1].radius,
        px((RADIUS * declared.number("r-sm-ratio")).round()),
        "a toast has the middle radius of the radius setting"
    );
    assert_eq!(items[1].bounds.size.width, declared.length("toast-width"));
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
