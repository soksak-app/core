//! The surfaces of a window of the gpuikit workbench ([native views](../../../docs/spec/hosts.md#native-views), K3 of
//! [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)): the native view element of each surface records the slot of
//! the surface in the prepaint of a frame, and the root element of the window decides at the start of its paint whether the frame
//! draws other surface lines than the last placement. A frame that does opens the layout transaction of its window when none is open,
//! sets the frames of the surface hosts that already exist in that transaction before GPUI presents the frame, and leaves its lines
//! to the placement after the frame, which takes the transaction over.

use std::{
    cell::{Cell, RefCell},
    mem,
    rc::Rc,
};

use gpui_kit::{Bounds, Pixels, Point, SharedString, Size, px};

/// Slot is the slot of a surface in a frame: the id of the surface, the bounds that GPUI gave its native view element in window
/// points, which `core.surfaces` states as `declared`, and the scale of the window in that frame, whose device pixels the frame
/// fits the surface host to.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub surface: SharedString,
    pub bounds: Bounds<Pixels>,
    pub scale: f32,
}

impl Slot {
    /// applied returns the frame of the surface host in window points: each edge of the slot rounded to the nearest device pixel of
    /// the scale, as GPUI rounds an edge that it paints, so the view and the lines beside it share their device pixels
    /// ([native workbench](../../../docs/spec/hosts.md#native-workbench)).
    pub fn applied(&self) -> Bounds<Pixels> {
        device_pixels(self.bounds, self.scale)
    }

    /// visible returns whether the slot has a presented area: a slot of zero width or zero height is placed as invisible
    /// ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
    pub fn visible(&self) -> bool {
        let applied = self.applied();
        applied.size.width > px(0.) && applied.size.height > px(0.)
    }
}

/// device_pixels returns bounds with each edge rounded to the nearest device pixel of scale, as GPUI rounds an edge that it paints.
fn device_pixels(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    let edge = |value: Pixels| px((f32::from(value) * scale).round() / scale);
    let (left, top) = (edge(bounds.origin.x), edge(bounds.origin.y));
    let (right, bottom) = (
        edge(bounds.origin.x + bounds.size.width),
        edge(bounds.origin.y + bounds.size.height),
    );
    Bounds {
        origin: Point { x: left, y: top },
        size: Size {
            width: right - left,
            height: bottom - top,
        },
    }
}

/// Shape is a shown element of a frame that the host repeats over the surface hosts as a shape
/// ([shapes](../../../docs/spec/hosts.md#platform-interface)): the id of the shape, the bounds that GPUI gave the element in window
/// points, the scale of the window in that frame, and the look of the component instance that the element draws: its corner radius,
/// the width of its line inside its edge, and its fill and line colors as sRGB `[r, g, b, a]` with the channels from 0 to 255 and the
/// alpha from 0 to 1, as the layout request carries them.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: SharedString,
    pub bounds: Bounds<Pixels>,
    pub scale: f32,
    pub radius: Pixels,
    pub line_width: Pixels,
    pub fill: [f64; 4],
    pub line: [f64; 4],
}

impl Shape {
    /// applied returns the rectangle of the shape in window points: each edge of the element rounded to the nearest device pixel of
    /// the scale, as the slot of a surface is rounded ([Slot::applied]), so the shape and the part of the component that GPUI draws
    /// share their device pixels.
    pub fn applied(&self) -> Bounds<Pixels> {
        device_pixels(self.bounds, self.scale)
    }
}

/// TopItem is a drawn object of the top layer of the window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)), such as
/// a picker, a toast or the notice center: the id of the item, the bounds that GPUI gave its element in window points, and its
/// corner radius, and whether it takes input: an item of no input, as the drop target and the chip ghost of a chip drag, is drawn and
/// takes no point. The layout request carries the items of a frame back to front as its member `topLayer`.
#[derive(Clone, Debug, PartialEq)]
pub struct TopItem {
    pub id: SharedString,
    pub bounds: Bounds<Pixels>,
    pub radius: Pixels,
    pub input: bool,
}

/// FrameLayout is the host side of the frame of a window: the layout transaction that a frame opens and the frames of the surface
/// hosts that the frame sets in it. GPUI has no native view element, so the frame sets them, as the native view element of the mygo
/// framework sets them in its frame (U2 of [native views](../../../docs/spec/hosts.md#native-views)).
pub trait FrameLayout {
    /// open opens the layout transaction of the window for the frame that draws, while none is open, and returns its ticket.
    fn open(&self) -> Result<u64, String>;
    /// place sets the frame of the surface host of slot to the applied frame of the slot in the open transaction, when the surface
    /// has a host: a surface that the next placement creates has none yet, and that placement places it.
    fn place(&self, slot: &Slot) -> Result<(), String>;
}

/// Placement is what a frame leaves to the placement after it: the slots of the frame in the order of their prepaints, the shapes of
/// the frame in the order of their prepaints, the height of
/// the first row and the size of the window that the frame drew, which the placement carries as its title bar and its viewport
/// ([title bar height](../../../docs/spec/native-surfaces.md#title-bar-height)), and the ticket of the layout transaction that the
/// frame opened for it, which the placement takes over, or None when a transaction was already open.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub slots: Vec<Slot>,
    pub shapes: Vec<Shape>,
    /// top_layer holds the items of the top layer of the frame, back to front.
    pub top_layer: Vec<TopItem>,
    pub row: Pixels,
    pub viewport: Size<Pixels>,
    pub opened: Option<u64>,
}

/// SurfaceSlots holds the slots and the shapes of the frame that its window prepaints and those of the last placement of the window.
/// A window holds one, and every native view element and every shape element of the window records into it on the main thread.
#[derive(Default)]
pub struct SurfaceSlots {
    layout: RefCell<Option<Rc<dyn FrameLayout>>>,
    frame: RefCell<Vec<Slot>>,
    /// shapes holds the shapes of the frame that draws.
    shapes: RefCell<Vec<Shape>>,
    /// top holds the items of the top layer of the frame that draws them: the frame of the window, or while the window is layered
    /// the last frame of its top layer.
    top: RefCell<Vec<TopItem>>,
    /// layered is whether the top layer of the window draws the parts of the top layer in its own window.
    layered: Cell<bool>,
    /// drawn is the height of the first row and the size of the window of the frame that draws.
    drawn: Cell<(Pixels, Size<Pixels>)>,
    /// last holds the slots that the last frame that drew other lines left to its placement, the lines that a placement places.
    last: RefCell<Vec<Slot>>,
    /// last_shapes holds the shapes of that frame.
    last_shapes: RefCell<Vec<Shape>>,
    /// last_top holds the items of the top layer of that frame.
    last_top: RefCell<Vec<TopItem>>,
    /// pending is what the frames left to the placement that has not taken it yet.
    pending: RefCell<Option<Placement>>,
    /// preparing is whether a placement took the lines of a frame and has not ended, which keeps the transaction of the window open.
    preparing: Cell<bool>,
    failures: RefCell<Vec<String>>,
}

impl SurfaceSlots {
    /// connect makes layout the host side of the frames of the window.
    pub fn connect(&self, layout: Rc<dyn FrameLayout>) {
        *self.layout.borrow_mut() = Some(layout);
    }

    /// drawn gives the height of the first row and the size of the window of the frame that draws. The shell gives them when it
    /// renders the frame.
    pub fn drawn(&self, row: Pixels, viewport: Size<Pixels>) {
        self.drawn.set((row, viewport));
    }

    /// begin starts the slots and the shapes of a frame. The root element calls it when its prepaint begins.
    pub fn begin(&self) {
        self.frame.borrow_mut().clear();
        self.shapes.borrow_mut().clear();
        if !self.layered.get() {
            self.top.borrow_mut().clear();
        }
    }

    /// set_layered tells whether the top layer of the window draws the parts of the top layer in its own window, whose frames then
    /// record the items. The items of the last placement stay until the first frame of the layer, because the host ends the window
    /// of a layer without an item.
    pub fn set_layered(&self, layered: bool) {
        if layered && !self.layered.get() {
            *self.top.borrow_mut() = self.last_top.borrow().clone();
        }
        self.layered.set(layered);
    }

    /// layered tells whether the top layer of the window draws the parts of the top layer.
    pub fn layered(&self) -> bool {
        self.layered.get()
    }

    /// begin_top starts the items of a frame of the top layer of the window. The root of the layer calls it when its prepaint begins.
    pub fn begin_top(&self) {
        self.top.borrow_mut().clear();
    }

    /// top_changed tells whether the items of the top layer that the frames record differ from those of the last placement.
    pub fn top_changed(&self) -> bool {
        *self.top.borrow() != *self.last_top.borrow()
    }

    /// drawn_size returns the height of the first row and the size of the window of the frame that draws.
    pub fn drawn_size(&self) -> (Pixels, Size<Pixels>) {
        self.drawn.get()
    }

    /// top_items returns the items of the top layer that the frames recorded last, back to front.
    pub fn top_items(&self) -> Vec<TopItem> {
        self.top.borrow().clone()
    }

    /// record_top adds an item of the top layer to the frame that draws it.
    pub fn record_top(&self, item: TopItem) {
        self.top.borrow_mut().push(item);
    }

    /// record adds the slot of a native view element to the frame.
    pub fn record(&self, slot: Slot) {
        self.frame.borrow_mut().push(slot);
    }

    /// record_shape adds the shape of a shown shape element to the frame.
    pub fn record_shape(&self, shape: Shape) {
        self.shapes.borrow_mut().push(shape);
    }

    /// commit decides for the frame whose paint begins. A frame whose slots and shapes equal the lines of the last placement changes
    /// nothing. A frame that draws other lines opens the layout transaction of its window when none is open, sets in it the frame of the
    /// surface host of each visible slot, before GPUI presents the frame, and leaves its slots to the placement after it. A frame
    /// whose transaction does not open sets no frame and keeps its lines for the placement; each failure is kept for the window to
    /// show ([take_failures](Self::take_failures)). The root element calls it when its paint begins.
    pub fn commit(&self) {
        let slots = mem::take(&mut *self.frame.borrow_mut());
        let shapes = mem::take(&mut *self.shapes.borrow_mut());
        // The items of a layered window belong to the frames of its layer, so the frame of the window reads them and keeps them.
        let top = match self.layered.get() {
            true => self.top.borrow().clone(),
            false => mem::take(&mut *self.top.borrow_mut()),
        };
        if *self.last.borrow() == slots
            && *self.last_shapes.borrow() == shapes
            && *self.last_top.borrow() == top
        {
            return;
        }
        let layout = self.layout.borrow().clone();
        let mut pending = self.pending.borrow_mut();
        let open = self.preparing.get() || pending.as_ref().is_some_and(|p| p.opened.is_some());
        let mut opened = pending.as_ref().and_then(|p| p.opened);
        if let Some(layout) = layout {
            let began = match open {
                true => Ok(()),
                false => layout.open().map(|ticket| opened = Some(ticket)),
            };
            match began {
                Ok(()) => {
                    for slot in slots.iter().filter(|slot| slot.visible()) {
                        if let Err(error) = layout.place(slot) {
                            self.failures
                                .borrow_mut()
                                .push(format!("surface {}: {error}", slot.surface));
                        }
                    }
                }
                Err(error) => self.failures.borrow_mut().push(error),
            }
        }
        *self.last.borrow_mut() = slots.clone();
        *self.last_shapes.borrow_mut() = shapes.clone();
        *self.last_top.borrow_mut() = top.clone();
        let (row, viewport) = self.drawn.get();
        *pending = Some(Placement {
            slots,
            shapes,
            top_layer: top,
            row,
            viewport,
            opened,
        });
    }

    /// take_placement returns what the frames left to the placement after them, None when no frame drew other lines since the last
    /// placement, and counts the placement as preparing until [placement_ended](Self::placement_ended), so the frames meanwhile
    /// open no transaction.
    pub fn take_placement(&self) -> Option<Placement> {
        let placement = self.pending.borrow_mut().take();
        if placement.is_some() {
            self.preparing.set(true);
        }
        placement
    }

    /// take_lines returns the lines of the last placement with the first row and the size of the window of the last frame and no
    /// ticket, for a placement that the window needs while no frame drew other lines, such as the placement of a service
    /// ([services](../../../docs/spec/plugins.md#services)), and counts it as preparing as [take_placement](Self::take_placement)
    /// does.
    pub fn take_lines(&self) -> Placement {
        self.preparing.set(true);
        let (row, viewport) = self.drawn.get();
        Placement {
            slots: self.last.borrow().clone(),
            shapes: self.last_shapes.borrow().clone(),
            top_layer: self.last_top.borrow().clone(),
            row,
            viewport,
            opened: None,
        }
    }

    /// placement_ended tells that the placement that took the lines ended, so the transaction of the window is closed.
    pub fn placement_ended(&self) {
        self.preparing.set(false);
    }

    /// lines returns the slots of the last frame that drew other lines than the frame before it, the lines that the window places.
    pub fn lines(&self) -> Vec<Slot> {
        self.last.borrow().clone()
    }

    /// shapes returns the shapes of the last frame that drew other lines than the frame before it, the shapes that the window places.
    pub fn shapes(&self) -> Vec<Shape> {
        self.last_shapes.borrow().clone()
    }

    /// take_failures returns the failures of the frames since the last call.
    pub fn take_failures(&self) -> Vec<String> {
        mem::take(&mut *self.failures.borrow_mut())
    }
}
