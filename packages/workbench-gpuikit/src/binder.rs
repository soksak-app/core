//! The binder of the gpuikit workbench holds the element tree of the last frame that its window drew
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)). The binder element of `components_binder` records each element of
//! a declared element name in the prepaint of a frame, and the root element of the window commits the tree of that frame when
//! its paint begins, after GPUI has prepainted every element of the frame.

use std::{cell::RefCell, mem, rc::Rc};

use gpui_kit::{App, Bounds, Pixels, SharedString, Window};

/// Press is the handler that a press of an element runs: the handler that pointer and key input run.
pub type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// Value is the handler that an input of a value into an element runs with that value: the handler that key input runs.
pub type Value = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Element is one element of the element tree: its element name, its index among the elements of that name in the order of the
/// prepaints, its bounds in window points, the role that its component reports and the handlers that its component gave it. An
/// element that its component keeps out of the layout has no bounds.
#[derive(Clone)]
pub struct Element {
    pub name: SharedString,
    pub index: usize,
    pub bounds: Option<Bounds<Pixels>>,
    pub role: Option<&'static str>,
    pub press: Option<Press>,
    pub value: Option<Value>,
}

/// Binder holds the element tree of the frame that its window prepaints and the tree of the last frame that the window drew. A
/// window holds one binder, and every element of the window records into it on the main thread.
#[derive(Default)]
pub struct Binder {
    frame: RefCell<Vec<Element>>,
    last: RefCell<Vec<Element>>,
}

impl Binder {
    /// begin starts the tree of a frame. The root element calls it when its prepaint begins, so the elements of a frame that GPUI
    /// prepainted and did not paint stay out of the next tree.
    pub fn begin(&self) {
        self.frame.borrow_mut().clear();
    }

    /// record adds an element to the tree of the frame, with the next index of its name.
    pub fn record(
        &self,
        name: SharedString,
        bounds: Option<Bounds<Pixels>>,
        role: Option<&'static str>,
        press: Option<Press>,
        value: Option<Value>,
    ) {
        let mut frame = self.frame.borrow_mut();
        let index = frame.iter().filter(|element| element.name == name).count();
        frame.push(Element {
            name,
            index,
            bounds,
            role,
            press,
            value,
        });
    }

    /// commit makes the tree of the frame the tree of the last frame. The root element calls it when its paint begins.
    pub fn commit(&self) {
        *self.last.borrow_mut() = mem::take(&mut *self.frame.borrow_mut());
    }

    /// tree returns the elements of the last frame in the order of their prepaints.
    pub fn tree(&self) -> Vec<Element> {
        self.last.borrow().clone()
    }
}
