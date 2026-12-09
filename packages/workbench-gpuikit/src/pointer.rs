//! The last pointer sequence of the workbench, the value of the status `core.pointer`
//! ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)). The root of the window observes each press and each
//! release before the element under the pointer handles it, and names what stands under the pointer from the element tree of the
//! last frame, as `packages/workbench-mygo/src/pointer.go` does.

use gpui_kit::{Pixels, Point, SharedString};
use serde_json::{Value, json};

use crate::binder::Element;

/// NO_ELEMENT is the name of a target that the element tree does not hold.
const NO_ELEMENT: &str = "unknown";

/// Hit is an element of the tree of a frame: its element name, its item and its index among the elements of that name. A row of a
/// keyed list is the same row by its name and item whatever its index, as page and mygo key the row; an element of no row (empty
/// item) is the same element by its name and index.
#[derive(Clone, Debug, PartialEq)]
struct Hit {
    name: SharedString,
    item: SharedString,
    index: usize,
}

impl Hit {
    /// of returns the hit of element.
    fn of(element: &Element) -> Self {
        Self {
            name: element.name.clone(),
            item: element.item.clone(),
            index: element.index,
        }
    }

    /// is tells whether other is the same element as self: by name and item for a row, else by name and index.
    fn is(&self, other: &Self) -> bool {
        self.name == other.name
            && if self.item.is_empty() {
                other.item.is_empty() && self.index == other.index
            } else {
                self.item == other.item
            }
    }
}

/// PointerSequence holds the last pointer sequence of a window: the number of presses, the names of the targets of the press, the
/// release and the click, whether the pressed element was still in the tree at the release, and the path of the press.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointerSequence {
    sequence: u64,
    down: Option<String>,
    up: Option<String>,
    pressed_connected: Option<bool>,
    click: Option<String>,
    /// pressed is the path of the press: the elements of the tree whose bounds hold the place of the press, in the order of their
    /// prepaints up to the target, empty outside the tree.
    pressed: Vec<Hit>,
}

impl PointerSequence {
    /// down records a press at the place at of the window over tree, the element tree of the last frame: the sequence grows and
    /// the other members start anew.
    pub fn down(&mut self, tree: &[Element], at: Point<Pixels>) {
        let pressed = path_at(tree, at);
        *self = Self {
            sequence: self.sequence + 1,
            down: Some(path_name(&pressed)),
            pressed,
            ..Self::default()
        };
    }

    /// up records the release of a button at the place at over tree, the element tree of the last frame. A release of the primary
    /// button clicks the nearest element around the press and the release, unless the pressed element left the tree.
    pub fn up(&mut self, tree: &[Element], at: Point<Pixels>, primary: bool) {
        let path = path_at(tree, at);
        self.up = Some(path_name(&path));
        let mut lost = false;
        if let Some(pressed) = self.pressed.last() {
            let connected = tree.iter().any(|element| pressed.is(&Hit::of(element)));
            self.pressed_connected = Some(connected);
            lost = !connected;
        }
        if !primary || lost {
            return;
        }
        let shared = self
            .pressed
            .iter()
            .zip(&path)
            .take_while(|(pressed, released)| pressed.is(released))
            .count();
        self.click = Some(path_name(&self.pressed[..shared]));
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

/// path_at returns the path of the target at the place at in tree: the elements whose bounds hold it in the order of their
/// prepaints, up to the last one that no open dialog makes inert. The binder records an element before the elements inside it,
/// and an element drawn later stands over the elements drawn before, so that last element is the innermost element on top.
fn path_at(tree: &[Element], at: Point<Pixels>) -> Vec<Hit> {
    let holding: Vec<&Element> = tree
        .iter()
        .filter(|element| element.bounds.is_some_and(|bounds| bounds.contains(&at)))
        .collect();
    let Some(target) = holding.iter().rposition(|element| !element.inert) else {
        return Vec::new();
    };
    holding[..=target]
        .iter()
        .map(|element| Hit::of(element))
        .collect()
}

/// path_name returns the element name of the end of path, or [NO_ELEMENT] for an empty path: every element of the tree has an
/// element name, so the gpuikit host names no tag.
fn path_name(path: &[Hit]) -> String {
    // default: a place that no element of the tree holds is unknown, as on the mygo host.
    path.last()
        .map_or_else(|| NO_ELEMENT.to_string(), |hit| hit.name.to_string())
}
