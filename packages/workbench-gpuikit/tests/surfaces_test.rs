//! The slots of the surfaces of a window: a frame that draws other surface lines than the last placement opens the layout transaction
//! of its window when none is open, sets the frames of the surface hosts in it before GPUI presents, and leaves its lines to the
//! placement after it, which takes the transaction over (K3 of [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions),
//! [native views](../../../docs/spec/hosts.md#native-views)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{Bounds, Pixels, point, px, size};
use soksak_workbench_gpuikit::surfaces::{
    FrameLayout, Placement, Shape, Slot, SurfaceSlots, TopItem,
};

/// Host records the transactions that the frames open and the frames that they set, and refuses an open while refusing holds.
#[derive(Default)]
struct Host {
    opened: RefCell<u64>,
    placed: RefCell<Vec<(String, Bounds<Pixels>)>>,
    refusing: RefCell<bool>,
}

impl FrameLayout for Host {
    fn open(&self) -> Result<u64, String> {
        if *self.refusing.borrow() {
            return Err("project window is closed".to_string());
        }
        let mut opened = self.opened.borrow_mut();
        *opened += 1;
        Ok(*opened)
    }

    fn place(&self, slot: &Slot) -> Result<(), String> {
        self.placed
            .borrow_mut()
            .push((slot.surface.to_string(), slot.applied()));
        Ok(())
    }
}

fn slot(surface: &str, x: f32, y: f32, width: f32, height: f32) -> Slot {
    Slot {
        surface: surface.to_string().into(),
        bounds: Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        },
        scale: 1.,
    }
}

/// connected returns the slots of a window whose host side is a new Host.
fn connected() -> (SurfaceSlots, Rc<Host>) {
    let host = Rc::new(Host::default());
    let slots = SurfaceSlots::default();
    slots.connect(host.clone());
    (slots, host)
}

/// ROW and VIEWPORT are the height of the first row and the size of the window of each frame.
const ROW: f32 = 38.;
const VIEWPORT: (f32, f32) = (1200., 800.);

/// frame records slots as the native view elements of one frame of the first row ROW in a window of VIEWPORT and begins its paint.
fn frame(slots: &SurfaceSlots, drawn: &[Slot]) {
    slots.drawn(px(ROW), size(px(VIEWPORT.0), px(VIEWPORT.1)));
    slots.begin();
    for slot in drawn {
        slots.record(slot.clone());
    }
    slots.commit();
}

#[test]
fn a_frame_that_draws_other_lines_opens_the_transaction_and_places_its_surfaces() {
    let (slots, host) = connected();
    let drawn = [slot("a", 10., 20., 100., 50.), slot("b", 0., 0., 0., 50.)];
    frame(&slots, &drawn);
    assert_eq!(
        *host.opened.borrow(),
        1,
        "the transactions that the frame opened"
    );
    assert_eq!(
        *host.placed.borrow(),
        vec![("a".to_string(), drawn[0].bounds)],
        "the frame sets the frame of each visible slot and none of a slot without area"
    );
    assert_eq!(
        slots.take_placement(),
        Some(Placement {
            slots: drawn.to_vec(),
            shapes: vec![],
            top_layer: vec![],
            row: px(ROW),
            viewport: size(px(VIEWPORT.0), px(VIEWPORT.1)),
            opened: Some(1),
        }),
        "the frame leaves its lines, its row, its size and its transaction to the placement"
    );
}

#[test]
fn a_frame_with_the_lines_of_the_last_placement_opens_nothing() {
    let (slots, host) = connected();
    let drawn = [slot("a", 10., 20., 100., 50.)];
    frame(&slots, &drawn);
    assert!(slots.take_placement().is_some());
    slots.placement_ended();
    frame(&slots, &drawn);
    assert_eq!(
        *host.opened.borrow(),
        1,
        "a frame of the same lines opened a transaction"
    );
    assert_eq!(
        host.placed.borrow().len(),
        1,
        "a frame of the same lines set a frame"
    );
    assert_eq!(
        slots.take_placement(),
        None,
        "a frame of the same lines left a placement"
    );
}

/// drop returns the shape drop of the drop preview at x in a window of scale 2.
fn drop(x: f32) -> Shape {
    Shape {
        id: "drop".into(),
        bounds: Bounds {
            origin: point(px(x), px(20.)),
            size: size(px(300.), px(200.)),
        },
        scale: 2.,
        radius: px(6.),
        line_width: px(2.),
        fill: [51., 102., 204., 0.2],
        line: [51., 102., 204., 1.],
    }
}

#[test]
fn a_frame_that_draws_other_shapes_over_the_same_slots_leaves_them_to_the_placement() {
    let (slots, host) = connected();
    let drawn = [slot("a", 10., 20., 100., 50.)];
    frame(&slots, &drawn);
    assert!(slots.take_placement().is_some());
    slots.placement_ended();
    for x in [10., 40.] {
        slots.drawn(px(ROW), size(px(VIEWPORT.0), px(VIEWPORT.1)));
        slots.begin();
        slots.record(drawn[0].clone());
        slots.record_shape(drop(x));
        slots.commit();
        assert_eq!(
            slots.take_placement(),
            Some(Placement {
                slots: drawn.to_vec(),
                shapes: vec![drop(x)],
                top_layer: vec![],
                row: px(ROW),
                viewport: size(px(VIEWPORT.0), px(VIEWPORT.1)),
                opened: Some(*host.opened.borrow()),
            }),
            "a frame of other shapes leaves its lines with its shapes to the placement"
        );
        slots.placement_ended();
    }
    // The shape leaves with the frame that no longer draws it, and the lines of the last placement carry no shape.
    frame(&slots, &drawn);
    assert_eq!(
        slots.take_placement().map(|placement| placement.shapes),
        Some(vec![]),
        "the frame without the shape leaves no shape"
    );
    slots.placement_ended();
    assert_eq!(
        slots.take_lines().shapes,
        vec![],
        "the lines of the last placement"
    );
}

#[test]
fn a_frame_while_a_transaction_is_open_opens_no_other() {
    let (slots, host) = connected();
    frame(&slots, &[slot("a", 0., 0., 100., 50.)]);
    // A second frame before the placement takes the lines extends the transaction that the first opened.
    frame(&slots, &[slot("a", 0., 0., 120., 50.)]);
    assert_eq!(
        *host.opened.borrow(),
        1,
        "the second frame opened another transaction"
    );
    assert_eq!(
        slots.take_placement().map(|placement| placement.opened),
        Some(Some(1)),
        "the placement takes the transaction of the first frame"
    );
    // A frame while the placement prepares draws in the transaction that the placement took over.
    frame(&slots, &[slot("a", 0., 0., 140., 50.)]);
    assert_eq!(
        *host.opened.borrow(),
        1,
        "a frame during the placement opened a transaction"
    );
    assert_eq!(
        slots.take_placement(),
        Some(Placement {
            slots: vec![slot("a", 0., 0., 140., 50.)],
            shapes: vec![],
            top_layer: vec![],
            row: px(ROW),
            viewport: size(px(VIEWPORT.0), px(VIEWPORT.1)),
            opened: None,
        }),
        "a frame during the placement leaves its lines without a transaction"
    );
    slots.placement_ended();
    frame(&slots, &[slot("a", 0., 0., 160., 50.)]);
    assert_eq!(
        *host.opened.borrow(),
        2,
        "a frame after the placement ended opened no transaction"
    );
    assert_eq!(
        host.placed.borrow().len(),
        4,
        "each frame of other lines sets the frame"
    );
}

#[test]
fn a_frame_whose_transaction_does_not_open_sets_no_frame_and_keeps_its_lines() {
    let (slots, host) = connected();
    *host.refusing.borrow_mut() = true;
    let drawn = [slot("a", 0., 0., 100., 50.)];
    frame(&slots, &drawn);
    assert!(
        host.placed.borrow().is_empty(),
        "a frame without a transaction set a frame"
    );
    assert_eq!(
        slots.take_failures(),
        vec!["project window is closed".to_string()],
        "the failure of the open"
    );
    assert_eq!(
        slots.take_placement(),
        Some(Placement {
            slots: drawn.to_vec(),
            shapes: vec![],
            top_layer: vec![],
            row: px(ROW),
            viewport: size(px(VIEWPORT.0), px(VIEWPORT.1)),
            opened: None,
        }),
        "the lines of the frame stay for the placement"
    );
}

#[test]
fn a_slot_takes_the_nearest_device_pixel_for_each_edge() {
    let mut fractional = slot("a", 10.2, 20.3, 100.5, 0.2);
    fractional.scale = 2.;
    assert_eq!(
        fractional.applied(),
        Bounds {
            origin: point(px(10.), px(20.5)),
            size: size(px(100.5), px(0.)),
        },
        "the applied frame at scale 2"
    );
    assert!(
        !fractional.visible(),
        "a slot whose edges meet on one device pixel is visible"
    );
}

/// picker returns the item of a picker of the top layer at x.
fn picker(x: f32) -> TopItem {
    TopItem {
        id: "picker".into(),
        bounds: Bounds {
            origin: point(px(x), px(60.)),
            size: size(px(240.), px(300.)),
        },
        radius: px(8.),
        input: true,
    }
}

// A frame that draws other items of the top layer leaves them with its lines to the placement, as a frame of other shapes does.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_frame_that_draws_other_top_layer_items_leaves_them_to_the_placement() {
    let (slots, _host) = connected();
    let drawn = [slot("a", 10., 20., 100., 50.)];
    frame(&slots, &drawn);
    assert!(slots.take_placement().is_some());
    slots.placement_ended();
    slots.drawn(px(ROW), size(px(VIEWPORT.0), px(VIEWPORT.1)));
    slots.begin();
    slots.record(drawn[0].clone());
    slots.record_top(picker(30.));
    slots.commit();
    assert_eq!(
        slots.take_placement().map(|placement| placement.top_layer),
        Some(vec![picker(30.)]),
        "the frame leaves the items of its top layer"
    );
    slots.placement_ended();
    frame(&slots, &drawn);
    assert_eq!(
        slots.take_placement().map(|placement| placement.top_layer),
        Some(vec![]),
        "the frame without the picker leaves no item"
    );
}

// While the window has its top layer, the frame of the layer records the items, and a frame of the window keeps them: it leaves
// the items of the last frame of the layer to the placement.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_frame_of_the_layer_gives_the_items_of_a_layered_window() {
    let (slots, _host) = connected();
    let drawn = [slot("a", 10., 20., 100., 50.)];
    slots.set_layered(true);
    slots.begin_top();
    slots.record_top(picker(30.));
    frame(&slots, &drawn);
    assert_eq!(
        slots.take_placement().map(|placement| placement.top_layer),
        Some(vec![picker(30.)]),
        "the frame of the window keeps the items of the layer"
    );
    slots.placement_ended();
    slots.begin_top();
    frame(&slots, &drawn);
    assert_eq!(
        slots.take_placement().map(|placement| placement.top_layer),
        Some(vec![]),
        "a frame of the layer without an item empties the items"
    );
}
