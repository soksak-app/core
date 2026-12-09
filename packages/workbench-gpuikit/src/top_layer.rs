//! The top layer of a window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)): the parts of the workbench that lie
//! above the native views, the selection layer, the error toasts, the notice center and the debug panel. Each drawn object of a
//! part records its box and the corner radius of its look as an item of the top layer ([TopShape]), which the placement sends as
//! `topLayer`; a part of a card stays in the base layer under the cover of a dialog surface ([Part]). Before the host opened the top layer
//! of the window, the view of the window draws the parts; once the host opened it, the view of the layer ([TopView]) draws them
//! in the window of the layer, with the state of the shell of the window and a binder of its own, whose elements follow those of
//! the window in its tree.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, Element, ElementId, Entity, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Render, SharedString, Window, div,
};

use crate::{
    shell::Shell,
    surfaces::{SurfaceSlots, TopItem},
};

/// Part is a part of the top layer of a window, by its owner: the selection layer belongs to its card, and the error toasts, the
/// notice center and the debug view belong to the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Picker,
    Toasts,
    Notices,
    Debug,
}

impl Part {
    /// lies_in_the_layer tells whether the part lies in the top layer of a window whose workbench a dialog surface covers when
    /// covered is true. The top layer keeps the stacking order of the window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)):
    /// a part of a card lies under the cover and the view of the dialog, so it stays in the base layer, and the parts of the window
    /// lie above the cover.
    pub fn lies_in_the_layer(self, covered: bool) -> bool {
        match self {
            Part::Picker => !covered,
            Part::Toasts | Part::Notices | Part::Debug => true,
        }
    }
}

/// TopShape is the element of one drawn object of the top layer, such as a toast, the panel of a picker or a card: while top holds
/// the slots of the window, it records in its prepaint the bounds that GPUI gave its child as the item id with radius, the corner
/// radius that the look of the object gives its box, so the item has the shape of what it draws. Without top, as for a part that
/// stays in the base layer, it records nothing. It takes the layout of its child.
pub struct TopShape {
    top: Option<Rc<SurfaceSlots>>,
    id: SharedString,
    radius: Pixels,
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
        Self {
            top: top.cloned(),
            id: id.into(),
            radius,
            child: Some(child.into_any_element()),
        }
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
        if let Some(top) = &self.top {
            top.record_top(TopItem {
                id: self.id.clone(),
                bounds,
                radius: self.radius,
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

/// TopPart is the element of a part of the top layer: it records in its prepaint the bounds that GPUI gave its child as the item
/// id of the top layer of the frame, with the corner radius 0, and takes the layout of its child.
pub struct TopPart {
    surfaces: Rc<SurfaceSlots>,
    id: SharedString,
    child: Option<AnyElement>,
}

impl TopPart {
    /// new returns the part id of the top layer that draws child and records its bounds into surfaces.
    pub fn new(
        surfaces: Rc<SurfaceSlots>,
        id: impl Into<SharedString>,
        child: impl IntoElement,
    ) -> Self {
        Self {
            surfaces,
            id: id.into(),
            child: Some(child.into_any_element()),
        }
    }
}

impl Element for TopPart {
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
        self.surfaces.record_top(TopItem {
            id: self.id.clone(),
            bounds,
            radius: Pixels::ZERO,
        });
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

/// TopView is the view of the top layer of a window, which the root of the window of the layer holds: it draws the parts of the
/// top layer of the shell of the window and draws again each time the shell does.
pub struct TopView {
    shell: Entity<Shell>,
}

impl TopView {
    /// new returns the view of the top layer of shell, which the shell from now on leaves the parts of the top layer to.
    pub fn new(shell: Entity<Shell>, cx: &mut Context<Self>) -> Self {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        shell.update(cx, |shell, cx| shell.attach_layer(cx));
        Self { shell }
    }
}

impl TopView {
    /// set_shell makes shell, the shell of a workbench that started again in the window, the shell whose parts the view draws.
    pub fn set_shell(&mut self, shell: Entity<Shell>, cx: &mut Context<Self>) {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        shell.update(cx, |shell, cx| shell.attach_layer(cx));
        self.shell = shell;
        cx.notify();
    }
}

impl Render for TopView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shell
            .update(cx, |shell, cx| shell.draw_top(window, cx))
    }
}
