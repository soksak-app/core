//! The elements of the binder ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)): the root element of a window, which
//! starts the element tree of a frame and commits it. Each element of this file draws its children.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, ParentElement, Pixels, Styled, Window, div,
};

use crate::binder::Binder;

/// Root is the root element of a window: it fills the window with its children, starts the element tree of the frame when its
/// prepaint begins and commits that tree when its paint begins. GPUI prepaints the root, the deferred draws, the prompt and the
/// tooltip before it paints the root (`Window::draw_roots`), so every element of the frame has recorded itself by then.
pub struct Root {
    binder: Rc<Binder>,
    children: Vec<AnyElement>,
}

impl Root {
    /// new returns the root element of the window of binder.
    pub fn new(binder: Rc<Binder>) -> Self {
        Self {
            binder,
            children: Vec::new(),
        }
    }
}

impl ParentElement for Root {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Element for Root {
    type RequestLayoutState = AnyElement;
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
    ) -> (LayoutId, AnyElement) {
        let mut content = div()
            .size_full()
            .children(std::mem::take(&mut self.children))
            .into_any_element();
        (content.request_layout(window, cx), content)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        content: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.binder.begin();
        content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        content: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.binder.commit();
        content.paint(window, cx);
    }
}
