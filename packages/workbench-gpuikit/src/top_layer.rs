//! The top layer of a window ([top layer](../../../docs/spec/native-surfaces.md#top-layer)): the parts of the workbench that lie
//! above the native views, the selection layer, the error toasts, the notice center and the debug panel. Each part records its
//! bounds as an item of the top layer ([TopPart]), which the placement sends as `topLayer`. Before the host opened the top layer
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
