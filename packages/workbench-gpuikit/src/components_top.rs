//! The element of a drawn object of the top layer of a window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)): TopShape
//! records the box of the object and the corner radius of its look as an item of the layer, and the frame of a shown spec layer is one
//! such object. It lays out and paints its child, so it is a component of the component set and no page.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, SharedString, Styled, Window,
    div, px,
};

use crate::{
    layers::Frame,
    surfaces::{SurfaceSlots, TopItem},
};

/// TopShape is the element of one drawn object of the top layer, such as a toast, the panel of a picker or a card: while top holds
/// the slots of the window, it records in its prepaint the bounds that GPUI gave its child as the item id with radius, the corner
/// radius that the look of the object gives its box, so the item has the shape of what it draws. Without top, as for a part that
/// stays in the base layer, it records nothing. It takes the layout of its child.
pub struct TopShape {
    top: Option<(Rc<SurfaceSlots>, SharedString)>,
    radius: Pixels,
    input: bool,
    child: Option<AnyElement>,
}

impl TopShape {
    /// new returns the object id of radius that draws child and records its bounds into top.
    pub fn new(
        top: Option<&Rc<SurfaceSlots>>,
        id: impl Into<SharedString>,
        radius: Pixels,
        child: impl IntoElement,
    ) -> Self {
        let id = id.into();
        Self::of(top.map(|slots| (slots.clone(), id)), radius, child)
    }

    /// of returns the object of radius that draws child and records its bounds into the slots of top as its item id, the slots
    /// and the id that a generated component of the top layer keeps.
    pub fn of(
        top: Option<(Rc<SurfaceSlots>, SharedString)>,
        radius: Pixels,
        child: impl IntoElement,
    ) -> Self {
        Self {
            top,
            radius,
            input: true,
            child: Some(child.into_any_element()),
        }
    }

    /// no_input makes the object an item of no input: the layer draws it and takes no point inside it, as the drop target and the
    /// chip ghost of a chip drag, over which the drag goes on.
    pub fn no_input(mut self) -> Self {
        self.input = false;
        self
    }
}

impl Element for TopShape {
    type RequestLayoutState = Option<AnyElement>;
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
    ) -> (LayoutId, Option<AnyElement>) {
        let mut child = self
            .child
            .take()
            // default: new always holds a child until the layout takes it, so an empty box stands only for a second layout.
            .unwrap_or_else(|| div().into_any_element());
        (child.request_layout(window, cx), Some(child))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((top, id)) = &self.top {
            top.record_top(TopItem {
                id: id.clone(),
                bounds,
                radius: self.radius,
                input: self.input,
            });
        }
        if let Some(child) = child {
            child.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut Option<AnyElement>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}

/// spec_layer_frame returns the frame of a shown spec layer at frame, which draws tree clipped to it and takes the presses on it from
/// what lies under it, an object of the top layer of the slots top as the item `spec <surface>` of radius 0, or of none in the base
/// layer ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
pub fn spec_layer_frame(
    frame: &Frame,
    surface: &str,
    tree: impl IntoElement,
    top: Option<&Rc<SurfaceSlots>>,
) -> impl IntoElement {
    let drawn = div()
        .absolute()
        .left(px(frame.x as f32))
        .top(px(frame.y as f32))
        .w(px(frame.width as f32))
        .h(px(frame.height as f32))
        .overflow_hidden()
        .occlude()
        .child(tree);
    TopShape::new(top, format!("spec {surface}"), px(0.), drawn)
}
