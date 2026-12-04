//! The elements of the binder ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)): the root element of a window, which
//! starts the element tree of a frame and commits it, and the binder element, which records an element of a declared element name
//! in that tree. Each element of this file draws its children.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, SharedString, Style, Styled, Window, div,
};

use crate::{
    binder::{Binder, Press, Value},
    declarations::declarations,
};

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

    /// part adds part as the next child of the root: a page composes the root through it, because a page names no trait that adds
    /// a child to an element.
    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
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

/// Bound is the binder element: it wraps the element of a declared element name and, in the prepaint of each frame, records in the
/// tree of the frame the name, the bounds that GPUI gave the element in window points, the role that the component reports and the
/// press and value handlers that the component gave the element. It takes the layout of the element that it wraps. An element
/// that its component keeps out of the layout, such as a tab that its head hides, is recorded without bounds and draws nothing, so
/// neither the pointer nor the keyboard stops at it.
pub struct Bound {
    binder: Rc<Binder>,
    name: SharedString,
    role: Option<&'static str>,
    command: Option<SharedString>,
    press: Option<Press>,
    value: Option<Value>,
    child: Option<AnyElement>,
}

impl Bound {
    /// new returns the binder element of child, whose element name is name. A name that the declaration does not hold stops the
    /// build with the name, as the binder of the mygo workbench refuses it.
    pub fn new(binder: Rc<Binder>, name: impl Into<SharedString>, child: impl IntoElement) -> Self {
        Self {
            binder,
            name: declared(name.into()),
            role: None,
            command: None,
            press: None,
            value: None,
            child: Some(child.into_any_element()),
        }
    }

    /// absent returns the binder element of an element of the name name that its component keeps out of the layout.
    pub fn absent(binder: Rc<Binder>, name: impl Into<SharedString>) -> Self {
        Self {
            binder,
            name: declared(name.into()),
            role: None,
            command: None,
            press: None,
            value: None,
            child: None,
        }
    }

    /// role sets the ARIA role that the component of the element reports.
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = Some(role);
        self
    }

    /// command sets the declared command that the element runs, which the element tree holds. A command that the declaration does
    /// not hold stops the build with the command.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        let command = command.into();
        if !declarations().is_command(&command) {
            panic!("command {command} is not declared");
        }
        self.command = Some(command);
        self
    }

    /// on_press sets the handler that the component runs on a press of the element.
    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// on_value sets the handler that the component runs on an input of a value into the element.
    pub fn on_value(mut self, value: Value) -> Self {
        self.value = Some(value);
        self
    }
}

impl Element for Bound {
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
        match self.child.take() {
            Some(mut child) => (child.request_layout(window, cx), Some(child)),
            None => {
                let style = Style {
                    display: Display::None,
                    ..Style::default()
                };
                (window.request_layout(style, [], cx), None)
            }
        }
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
        self.binder.record(
            self.name.clone(),
            child.as_ref().map(|_| bounds),
            self.role,
            self.command.clone(),
            self.press.clone(),
            self.value.clone(),
        );
        if let Some(child) = child {
            let dialog = self.role == Some("dialog");
            if dialog {
                self.binder.open_dialog();
            }
            child.prepaint(window, cx);
            if dialog {
                self.binder.close_dialog();
            }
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

/// declared returns name when the declaration holds it as an element name and stops the build with the name otherwise.
fn declared(name: SharedString) -> SharedString {
    if !declarations().is_element(&name) {
        panic!("element name {name} is not declared");
    }
    name
}
