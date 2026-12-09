//! The last pointer sequence of the workbench, the value of the status `core.pointer`
//! ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)). The root of the window observes each press and each
//! release before the element under the pointer handles it, and names what stands under the pointer from the element tree of the
//! last frame, as `packages/workbench-mygo/src/pointer.go` does.

use gpui_kit::{Pixels, Point};
use serde_json::{Value, json};

use crate::binder::Element;

/// PointerSequence holds the last pointer sequence of a window: the number of presses, the names of the targets of the press, the
/// release and the click, whether the pressed element was still in the tree at the release, and the path of the press.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointerSequence {
    sequence: u64,
    down: Option<String>,
    up: Option<String>,
    pressed_connected: Option<bool>,
    click: Option<String>,
}

impl PointerSequence {
    /// down records a press at the place at of the window over tree, the element tree of the last frame: the sequence grows and
    /// the other members start anew.
    pub fn down(&mut self, tree: &[Element], at: Point<Pixels>) {
        // silent: the shape of the sequence; the window records no press yet.
        let _ = (tree, at);
    }

    /// up records the release of a button at the place at over tree, the element tree of the last frame. A release of the primary
    /// button clicks the nearest element around the press and the release, unless the pressed element left the tree.
    pub fn up(&mut self, tree: &[Element], at: Point<Pixels>, primary: bool) {
        // silent: the shape of the sequence; the window records no release yet.
        let _ = (tree, at, primary);
    }

    /// status returns the value of `core.pointer`: `{sequence, down, up, pressedConnected, click}`.
    pub fn status(&self) -> Value {
        json!({
            "sequence": self.sequence,
            "down": self.down,
            "up": self.up,
            "pressedConnected": self.pressed_connected,
            "click": self.click,
        })
    }
}
