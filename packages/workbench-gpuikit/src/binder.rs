//! The binder of the gpuikit workbench holds the element tree of the last frame that its window drew
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)). The binder element of `components_binder` records each element of
//! a declared element name in the prepaint of a frame, and the root element of the window commits the tree of that frame when
//! its paint begins, after GPUI has prepainted every element of the frame. The registry answers the element requests from the tree
//! of the last frame on the main thread.

use std::{
    cell::{Cell, RefCell},
    mem,
    rc::Rc,
};

use gpui_kit::{App, Bounds, Pixels, SharedString, Window};

/// Press is the handler that a press of an element runs: the handler that pointer and key input run.
pub type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// Value is the handler that an input of a value into an element runs with that value: the handler that key input runs.
pub type Value = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Text is the handler that a change of the text of a field runs with the text: the handler that key input runs.
pub type Text = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// Element is one element of the element tree: its element name, its index among the elements of that name in the order of the
/// prepaints, its bounds in window points, the role that its component reports, the declared command that it runs, the handlers
/// that its component gave it, and whether an open dialog of the frame makes it inert. An element that its component keeps out of
/// the layout has no bounds.
#[derive(Clone)]
pub struct Element {
    pub name: SharedString,
    pub index: usize,
    pub bounds: Option<Bounds<Pixels>>,
    pub role: Option<&'static str>,
    pub command: Option<SharedString>,
    pub press: Option<Press>,
    pub value: Option<Value>,
    pub inert: bool,
}

/// Recorded is an element of the frame with whether it lies in a dialog: the dialog element itself or an element that GPUI
/// prepainted inside it.
struct Recorded {
    element: Element,
    in_dialog: bool,
}

/// Binder holds the element tree of the frame that its window prepaints and the tree of the last frame that the window drew. A
/// window holds one binder, and every element of the window records into it on the main thread. An open dialog, a dialog element
/// that the frame lays out, makes every element outside it inert ([exposure](../../../docs/spec/exposure.md)): the binder element of
/// a dialog opens it before GPUI prepaints its children and closes it after, so the binder knows each element that lies in it.
#[derive(Default)]
pub struct Binder {
    frame: RefCell<Vec<Recorded>>,
    last: RefCell<Vec<Element>>,
    dialogs: Cell<usize>,
}

impl Binder {
    /// begin starts the tree of a frame. The root element calls it when its prepaint begins, so the elements of a frame that GPUI
    /// prepainted and did not paint stay out of the next tree.
    pub fn begin(&self) {
        self.frame.borrow_mut().clear();
        self.dialogs.set(0);
    }

    /// record adds an element to the tree of the frame, with the next index of its name.
    pub fn record(
        &self,
        name: SharedString,
        bounds: Option<Bounds<Pixels>>,
        role: Option<&'static str>,
        command: Option<SharedString>,
        press: Option<Press>,
        value: Option<Value>,
    ) {
        let mut frame = self.frame.borrow_mut();
        let index = frame
            .iter()
            .filter(|recorded| recorded.element.name == name)
            .count();
        let in_dialog = self.dialogs.get() > 0 || (role == Some("dialog") && bounds.is_some());
        frame.push(Recorded {
            element: Element {
                name,
                index,
                bounds,
                role,
                command,
                press,
                value,
                inert: false,
            },
            in_dialog,
        });
    }

    /// open_dialog starts the children of a dialog element: each element that the frame records until close_dialog lies in it.
    pub fn open_dialog(&self) {
        self.dialogs.set(self.dialogs.get() + 1);
    }

    /// close_dialog ends the children of the dialog element that open_dialog started.
    pub fn close_dialog(&self) {
        let open = self.dialogs.get();
        assert!(open > 0, "close_dialog ran without an open dialog");
        self.dialogs.set(open - 1);
    }

    /// commit makes the tree of the frame the tree of the last frame, with each element outside an open dialog inert. The root
    /// element calls it when its paint begins.
    pub fn commit(&self) {
        let frame = mem::take(&mut *self.frame.borrow_mut());
        let open = frame.iter().any(|recorded| {
            recorded.element.role == Some("dialog") && recorded.element.bounds.is_some()
        });
        *self.last.borrow_mut() = frame
            .into_iter()
            .map(|recorded| Element {
                inert: open && !recorded.in_dialog,
                ..recorded.element
            })
            .collect();
    }

    /// tree returns the elements of the last frame in the order of their prepaints.
    pub fn tree(&self) -> Vec<Element> {
        self.last.borrow().clone()
    }
}
