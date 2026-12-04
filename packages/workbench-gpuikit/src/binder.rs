//! The binder of the gpuikit workbench holds the element tree of the last frame that its window drew
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)). The binder element of `components_binder` records each element of
//! a declared element name in the prepaint of a frame, and the root element of the window commits the tree of that frame when
//! its paint begins, after GPUI has prepainted every element of the frame. An element request reads the tree of the last frame on
//! the main thread.

use std::{cell::RefCell, mem, rc::Rc};

use gpui_kit::{App, Bounds, Pixels, SharedString, Window};

use crate::registry::{FAILED, Refusal, UNREGISTERED};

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

/// Action is the action of an element request: `click` runs the press handler of the element, `input` runs its value handler with
/// the value, and `dispatch`, which sends a DOM event on a page, fails, because the workbench has no DOM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Click,
    Input(String),
    Dispatch,
}

/// Rect is the answer of a rectangle request: the bounds of the element in window points, zero for an element without bounds, and
/// the role that its component reports.
#[derive(Debug, Clone, PartialEq)]
pub struct Rect {
    pub bounds: Bounds<Pixels>,
    pub role: Option<&'static str>,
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

    /// rect returns the rectangle of the element of name at index in the tree of the last frame.
    pub fn rect(&self, name: &str, index: usize) -> Result<Rect, Refusal> {
        let element = self.element(name, index)?;
        Ok(Rect {
            bounds: element.bounds.unwrap_or_default(),
            role: element.role,
        })
    }

    /// act performs action on the element of name at index in the tree of the last frame: it runs the handler that the component
    /// gave the element, as pointer or key input runs it.
    pub fn act(
        &self,
        name: &str,
        index: usize,
        action: Action,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<(), Refusal> {
        let element = self.element(name, index)?;
        match action {
            Action::Click => {
                let press = element
                    .press
                    .ok_or_else(|| failed(format!("element {name} takes no click")))?;
                press(window, cx);
            }
            Action::Input(value) => {
                let handler = element
                    .value
                    .ok_or_else(|| failed(format!("element {name} takes no input")))?;
                handler(&value, window, cx);
            }
            Action::Dispatch => {
                return Err(failed("the gpuikit workbench has no DOM events".into()));
            }
        }
        Ok(())
    }

    /// element returns a copy of the element of name at index in the tree of the last frame, so that its handler can draw a frame
    /// of the window, which commits a new tree.
    fn element(&self, name: &str, index: usize) -> Result<Element, Refusal> {
        let last = self.last.borrow();
        let named: Vec<&Element> = last.iter().filter(|element| element.name == name).collect();
        if named.is_empty() {
            return Err(Refusal {
                code: UNREGISTERED,
                message: format!("element {name} has no element"),
            });
        }
        named
            .get(index)
            .map(|element| (*element).clone())
            .ok_or_else(|| Refusal {
                code: UNREGISTERED,
                message: format!("element {name} has no element at index {index}"),
            })
    }
}

/// failed returns the refusal of a request whose element takes no such action.
fn failed(message: String) -> Refusal {
    Refusal {
        code: FAILED,
        message,
    }
}
