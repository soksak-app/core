//! The binder of the gpuikit workbench holds the element tree of the last frame that its window drew
//! ([gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)). The binder element of `components_binder` records each element of
//! a declared element name in the prepaint of a frame, and the root element of the window commits the tree of that frame when
//! its paint begins, after GPUI has prepainted every element of the frame. The registry answers the element requests from the tree
//! of the last frame on the main thread.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    mem,
    rc::{Rc, Weak},
};

use gpui_kit::{App, Bounds, FocusHandle, Pixels, SharedString, Window};

use crate::components_binder::Prepainting;

/// Pressing is the closure of a [Press].
type Pressing = dyn Fn(&mut Window, &mut App);

/// Press is the handler that a press of an element runs: the handler that pointer and key input run.
pub type Press = Rc<Pressing>;

/// Value is the handler that an input of a value into an element runs with that value: the handler that key input runs.
pub type Value = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// RangeChange is the change of a generated range: it runs with the value at each move of a drag, and with done at the release
/// ([controls](../../../docs/spec/settings.md#controls)).
pub type RangeChange = Rc<dyn Fn(f32, bool, &mut Window, &mut App)>;

/// Text is the handler that a change of the text of a field runs with the text: the handler that key input runs.
pub type Text = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// Amount is the handler that takes a size in points, such as the size of a side that a drag of its grip gives.
pub type Amount = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// Element is one element of the element tree: its element name, its index among the elements of that name in the order of the
/// prepaints, its item, the key of the row of a keyed list that it draws, as mygo keys an element Exposed{Name, Item} and the page sets
/// data-key, or empty for an element of no row, so the same row has the same item on every host whatever its index, its bounds in window points, the role that its component reports, the declared command that it runs, the handlers
/// that its component gave it, whether it holds the keyboard focus of the window, the focus handle by which it takes that focus,
/// None for an element that takes no keyboard focus, and whether an open dialog of the frame makes it inert. An element that its
/// component keeps out of the layout has no bounds.
#[derive(Clone)]
pub struct Element {
    pub name: SharedString,
    pub index: usize,
    pub item: SharedString,
    pub bounds: Option<Bounds<Pixels>>,
    pub role: Option<&'static str>,
    pub command: Option<SharedString>,
    pub press: Option<Press>,
    pub value: Option<Value>,
    pub focused: bool,
    /// focus is the focus handle of the element, or None for an element that takes no keyboard focus.
    pub focus: Option<FocusHandle>,
    pub inert: bool,
    pub facts: Facts,
}

/// Facts are what the items of a window snapshot hold about an element
/// ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)): its text, whether it is disabled, its font size in points and
/// its font weight, its four corner radii from the top left clockwise and the params of its command. The binder element reads the
/// font and the corner radii from the style that GPUI draws the element with; the text, the disabled state and the params are
/// facts that the binder cannot read from that element, so the component states them. A fact that is not known is None, and an
/// item leaves it out. level is the rank of a heading, one to six, which mygo records with the role heading and the page draws as
/// the tag h<level>, checked is the state of a radio, which mygo marks Checked and the page sets as aria-checked, and expanded is
/// the state of a button that opens a list, which mygo marks Expanded and the page sets as aria-expanded; an item carries each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub text: Option<String>,
    pub disabled: Option<bool>,
    pub font: Option<(f32, u16)>,
    pub radius: Option<[f32; 4]>,
    pub params: Option<serde_json::Value>,
    pub level: Option<u8>,
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
}

/// AUDIT_TEXT is the number of characters to which the text of a row of the audit is cut, as the page binder cuts it.
const AUDIT_TEXT: usize = 40;

/// audit_text is the text of a row of the audit: the text trimmed and cut to its first AUDIT_TEXT characters, a character being a Unicode
/// scalar value.
pub fn audit_text(text: &str) -> String {
    text.trim().chars().take(AUDIT_TEXT).collect()
}

/// TEXT_LENGTH is the number of Unicode scalar values to which the text of an item is cut.
const TEXT_LENGTH: usize = 120;

/// item_text returns text with each run of white space, the class `\s` of a JavaScript regular expression, joined into one space and
/// cut to its first [TEXT_LENGTH] Unicode scalar values, as a page reads the text content of an element. The class differs from
/// [char::is_whitespace], which holds U+0085 and not U+FEFF, so the class is written out.
pub fn item_text(text: &str) -> String {
    let space = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    };
    let mut joined = String::new();
    let mut in_space = false;
    for c in text.chars() {
        match (space(c), in_space) {
            (true, true) => {}
            (true, false) => {
                joined.push(' ');
                in_space = true;
            }
            (false, _) => {
                joined.push(c);
                in_space = false;
            }
        }
    }
    joined.chars().take(TEXT_LENGTH).collect()
}

/// Recorded is an element of the frame with whether it lies in a dialog, the dialog element itself or an element that GPUI
/// prepainted inside it, whether it lies above a dialog surface, as an error toast does, and whether it belongs to the page of a tab
/// behind the shown screen, which the frame lays out without drawing it.
struct Recorded {
    element: Element,
    in_dialog: bool,
    above: bool,
    behind: bool,
}

/// Report is a value that the component of an element of the name name reported in a frame for the object key that the element
/// shows, such as the stage of the head of a card, which `core.grid` reports as the `acts` of that card.
struct Report {
    name: SharedString,
    key: SharedString,
    value: serde_json::Value,
    bounds: Option<Bounds<Pixels>>,
}

/// Commanded is the command and the params that a press runs, which the binder keeps for the press while a handle of it lives.
struct Commanded {
    press: Weak<Pressing>,
    command: SharedString,
    params: serde_json::Value,
}

/// Binder holds the element tree of the frame that its window prepaints and the tree of the last frame that the window drew. A
/// window holds one binder, and every element of the window records into it on the main thread. An open dialog, a dialog element
/// that the frame lays out, makes every element outside it inert ([exposure](../../../docs/spec/exposure.md)): the binder element of
/// a dialog opens it before GPUI prepaints its children and closes it after, so the binder knows each element that lies in it.
/// A dialog surface, the view of the open dialog or of the shown modal, stands over the workbench too, so while the window covers
/// the workbench with one every element is inert but those above it, the error toasts, which the toast layer opens with open_above
/// ([exposure](../../../docs/spec/exposure.md)).
/// The binder also holds the reports of the frame and of the last frame, which the statuses read, and the command and the params of
/// each press that runs a declared command, which the element of the press records as the page element carries `data-command` and
/// `data-params`. A press is a closure, which carries no data that an element could read, so the binder keeps them for the address of
/// the press.
#[derive(Default)]
pub struct Binder {
    frame: RefCell<Vec<Recorded>>,
    last: RefCell<Vec<Element>>,
    reports: RefCell<Vec<Report>>,
    last_reports: RefCell<Vec<Report>>,
    dialogs: Cell<usize>,
    covered: Cell<bool>,
    above: Cell<usize>,
    behind: Cell<usize>,
    last_behind: RefCell<Vec<Element>>,
    commands: RefCell<HashMap<usize, Commanded>>,
    /// layer is the binder of the top layer of the window, whose elements follow those of the window in the tree
    /// ([top layer](../../../docs/spec/native-surfaces.md#top-layer)).
    layer: RefCell<Option<Rc<Binder>>>,
    failures: RefCell<Vec<(String, String)>>,
    failed: RefCell<HashSet<String>>,
    running: RefCell<Option<Running>>,
    /// spec_elements holds the element names that the mounted spec surfaces of the window declare, which the generated kinds draw
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    spec_elements: RefCell<HashSet<String>>,
}

/// Running makes the press that runs a declared command with params on the window of the binder.
pub type Running = Rc<dyn Fn(&str, &serde_json::Value) -> Press>;

/// address returns the address of the closure of press, which every handle of the press shares.
fn address(press: &Press) -> usize {
    Rc::as_ptr(press).cast::<()>() as usize
}

impl Binder {
    /// set_spec_elements sets the element names that the mounted spec surfaces of the window declare; the window sets them in each
    /// frame after its spec surfaces mounted and before it draws their trees.
    pub fn set_spec_elements(&self, names: HashSet<String>) {
        *self.spec_elements.borrow_mut() = names;
    }

    /// spec_element returns whether a mounted spec surface of the window declares the element name name.
    pub fn spec_element(&self, name: &str) -> bool {
        self.spec_elements.borrow().contains(name)
    }

    /// begin starts the tree of a frame. The root element calls it when its prepaint begins, so the elements of a frame that GPUI
    /// prepainted and did not paint stay out of the next tree.
    pub fn begin(&self) {
        self.frame.borrow_mut().clear();
        self.reports.borrow_mut().clear();
        self.dialogs.set(0);
        self.above.set(0);
        self.behind.set(0);
    }

    /// cover states whether a dialog surface stands over the workbench in the frame, which makes each element that lies below it
    /// inert. The window states it before the frame commits.
    pub fn cover(&self, covered: bool) {
        self.covered.set(covered);
    }

    /// open_above starts the elements that lie above a dialog surface: each element that the frame records until close_above.
    pub fn open_above(&self) {
        self.above.set(self.above.get() + 1);
    }

    /// close_above ends the elements above a dialog surface that open_above started.
    pub fn close_above(&self) {
        let open = self.above.get();
        // invariant: close_above runs only in the draw function that ran open_above before it.
        assert!(open > 0, "close_above ran without open_above");
        self.above.set(open - 1);
    }

    /// open_behind starts the elements of the page of a tab behind the shown screen: each element that the frame records until
    /// close_behind stays out of the tree of the window and goes to the tree of the tab behind ([behind_tree](Binder::behind_tree)).
    pub fn open_behind(&self) {
        self.behind.set(self.behind.get() + 1);
    }

    /// close_behind ends the elements of a tab behind that open_behind started.
    pub fn close_behind(&self) {
        let open = self.behind.get();
        // invariant: close_behind runs only in the prepaint that ran open_behind before it.
        assert!(open > 0, "close_behind ran without open_behind");
        self.behind.set(open - 1);
    }

    /// set_layer makes layer the binder of the top layer of the window, or None while the window draws the parts of the top layer
    /// itself.
    pub fn set_layer(&self, layer: Option<Rc<Binder>>) {
        *self.layer.borrow_mut() = layer;
    }

    /// layer returns the binder of the top layer of the window, or None before the top layer draws.
    fn layer(&self) -> Option<Rc<Binder>> {
        self.layer.borrow().clone()
    }

    /// fail queues the error text of a part at the place place, once for each text, as a part draws each frame; the shell takes the
    /// queue after the frame and reports each error as `fail` of its model, which shows it and writes its record
    /// ([host parity](../../../docs/spec/host-parity.md)).
    pub fn fail(&self, place: &str, text: String) {
        if self.failed.borrow_mut().insert(text.clone()) {
            self.failures.borrow_mut().push((place.to_string(), text));
        }
    }

    /// take_failures returns the errors that the parts queued through fail and empties the queue.
    pub fn take_failures(&self) -> Vec<(String, String)> {
        mem::take(&mut *self.failures.borrow_mut())
    }

    /// report adds to the frame the value that the component of the element of the name name reports for the object key. Only an
    /// element in its prepaint holds a [Prepainting]: the frame starts its reports when the root prepaints, so a report of a render
    /// would be cleared before the frame commits.
    pub fn report(
        &self,
        prepainting: &Prepainting,
        name: SharedString,
        key: SharedString,
        value: serde_json::Value,
    ) {
        self.report_at(prepainting, name, key, value, None);
    }

    /// report_at adds to the frame the value that the component of the element of the name name reports for the object key, with the
    /// bounds that GPUI gave that element in window points, None for an element out of the layout.
    pub fn report_at(
        &self,
        _: &Prepainting,
        name: SharedString,
        key: SharedString,
        value: serde_json::Value,
        bounds: Option<Bounds<Pixels>>,
    ) {
        // A component of the page of a tab behind reports nothing of the window, which does not draw it.
        if self.behind.get() > 0 {
            return;
        }
        self.reports.borrow_mut().push(Report {
            name,
            key,
            value,
            bounds,
        });
    }

    /// reported returns the value that the component of the element of the name name reported for the object key in the last
    /// frame, or None when the last frame drew no such element.
    pub fn reported(&self, name: &str, key: &str) -> Option<serde_json::Value> {
        self.last_reports
            .borrow()
            .iter()
            .find(|report| report.name == name && report.key == key)
            .map(|report| report.value.clone())
            .or_else(|| self.layer().and_then(|layer| layer.reported(name, key)))
    }

    /// reported_bounds returns the bounds in window points of the element of the name name that reported a value for the object key
    /// in the last frame, or None when the last frame drew no such element or kept it out of the layout.
    pub fn reported_bounds(&self, name: &str, key: &str) -> Option<Bounds<Pixels>> {
        self.last_reports
            .borrow()
            .iter()
            .find(|report| report.name == name && report.key == key)
            .and_then(|report| report.bounds)
    }

    /// record adds an element to the tree of the frame, with the next index of its name, its item, whether it holds the keyboard focus of the
    /// window and the facts that its component states.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        name: SharedString,
        item: SharedString,
        bounds: Option<Bounds<Pixels>>,
        role: Option<&'static str>,
        command: Option<SharedString>,
        press: Option<Press>,
        value: Option<Value>,
        focused: bool,
        facts: Facts,
    ) {
        let mut frame = self.frame.borrow_mut();
        // An element of a tab behind counts among the elements of that tab, and an element of the window among those of the window.
        let behind = self.behind.get() > 0;
        let index = frame
            .iter()
            .filter(|recorded| recorded.element.name == name && recorded.behind == behind)
            .count();
        let in_dialog = self.dialogs.get() > 0 || (role == Some("dialog") && bounds.is_some());
        frame.push(Recorded {
            element: Element {
                name,
                index,
                item,
                bounds,
                role,
                command,
                press,
                value,
                focused,
                focus: None,
                inert: false,
                facts: Facts {
                    text: facts.text.as_deref().map(item_text),
                    ..facts
                },
            },
            in_dialog,
            above: self.above.get() > 0,
            behind,
        });
    }

    /// command_press keeps command and params as the command that press runs, while a handle of press lives.
    pub fn command_press(
        &self,
        press: &Press,
        command: impl Into<SharedString>,
        params: serde_json::Value,
    ) {
        self.commands.borrow_mut().insert(
            address(press),
            Commanded {
                press: Rc::downgrade(press),
                command: command.into(),
                params,
            },
        );
    }

    /// run_commands gives the binder the handler that makes the press of a declared command on its window, which the shell of the
    /// window gives when it starts.
    pub fn run_commands(&self, running: Running) {
        *self.running.borrow_mut() = Some(running);
    }

    /// press returns the press of command on the window of the binder, which the binder keeps with the command and its params, as a
    /// part that holds its command makes its press when it draws ([status](../../../docs/spec/settings.md#status)). A binder of no
    /// window makes no press, and the part is then disabled.
    pub fn press(&self, command: &crate::settings_controls::Command) -> Option<Press> {
        let running = self.running.borrow().clone()?;
        let press = running(&command.name, &command.params);
        self.command_press(&press, command.name.clone(), command.params.clone());
        Some(press)
    }

    /// pressed_command returns the command and the params that press runs, or None for a press that runs no kept command.
    pub fn pressed_command(&self, press: &Press) -> Option<(SharedString, serde_json::Value)> {
        let own = {
            let commands = self.commands.borrow();
            commands.get(&address(press)).and_then(|kept| {
                let alive = kept.press.upgrade()?;
                Rc::ptr_eq(&alive, press).then(|| (kept.command.clone(), kept.params.clone()))
            })
        };
        own.or_else(|| self.layer().and_then(|layer| layer.pressed_command(press)))
    }

    /// open_dialog starts the children of a dialog element: each element that the frame records until close_dialog lies in it.
    pub fn open_dialog(&self) {
        self.dialogs.set(self.dialogs.get() + 1);
    }

    /// close_dialog ends the children of the dialog element that open_dialog started.
    pub fn close_dialog(&self) {
        let open = self.dialogs.get();
        // invariant: close_dialog runs only in the draw function that opened the dialog before it.
        assert!(open > 0, "close_dialog ran without an open dialog");
        self.dialogs.set(open - 1);
    }

    /// commit makes the tree and the reports of the frame those of the last frame, with each element outside an open dialog inert,
    /// and while a dialog surface covers the workbench each element that does not lie above it,
    /// and drops the command of each press whose every handle has ended. The root element calls it when its paint begins.
    pub fn commit(&self) {
        self.commands
            .borrow_mut()
            .retain(|_, kept| kept.press.strong_count() > 0);
        *self.last_reports.borrow_mut() = mem::take(&mut *self.reports.borrow_mut());
        let frame = mem::take(&mut *self.frame.borrow_mut());
        let open = frame.iter().any(|recorded| {
            recorded.element.role == Some("dialog") && recorded.element.bounds.is_some()
        });
        let covered = self.covered.get();
        let (behind, frame): (Vec<Recorded>, Vec<Recorded>) =
            frame.into_iter().partition(|recorded| recorded.behind);
        *self.last_behind.borrow_mut() = behind
            .into_iter()
            .map(|recorded| recorded.element)
            .collect();
        *self.last.borrow_mut() = frame
            .into_iter()
            .map(|recorded| Element {
                inert: (open && !recorded.in_dialog) || (covered && !recorded.above),
                ..recorded.element
            })
            .collect();
    }

    /// record_focus gives the element that the frame recorded last focus, the handle by which it takes the keyboard focus. It runs
    /// right after the record of that element, and a call before any record of the frame stops the build.
    pub fn record_focus(&self, focus: &FocusHandle) {
        let mut frame = self.frame.borrow_mut();
        let recorded = frame
            .last_mut()
            // invariant: every call follows the record of its element in the same draw function.
            .expect("record_focus runs after the record of its element");
        recorded.element.focus = Some(focus.clone());
    }

    /// focused returns the element of the last frame that holds the keyboard focus of the window, or None when no element of the
    /// tree holds it.
    pub fn focused(&self) -> Option<Element> {
        self.last
            .borrow()
            .iter()
            .find(|element| element.focused)
            .cloned()
            .or_else(|| self.layer().and_then(|layer| layer.focused()))
    }

    /// tree returns the elements of the last frame in the order of their prepaints, followed by those of the last frame of the top
    /// layer of the window.
    pub fn tree(&self) -> Vec<Element> {
        let mut tree = self.last.borrow().clone();
        if let Some(layer) = self.layer() {
            tree.extend(layer.tree());
        }
        tree
    }

    /// behind_tree returns the elements of the page of a tab behind the shown screen that the last frame laid out, in the order of
    /// their prepaints, or none when the frame laid out no tab behind. They are not drawn, so they are not elements of the window.
    pub fn behind_tree(&self) -> Vec<Element> {
        self.last_behind.borrow().clone()
    }

    /// audit returns the rows of `core.workbench.audit` for the last frame
    /// ([user interface](../../../docs/spec/exposure.md#user-interface)): each element that a press handler, a value handler or a
    /// focus handle makes interactive, that no open dialog makes inert and that runs no declared command, as
    /// `{role, expose, command, text}` with its text trimmed and cut to its first [AUDIT_TEXT] characters. Every element of the tree
    /// has its element name, so `command` is the only part that a row lacks. GPUI gives a host no list of the interactive elements
    /// that no binder element wraps ([gpuikit workbench](../../../docs/spec/hosts.md#gpui-framework)), so the audit reads the tree.
    pub fn audit(&self) -> Vec<serde_json::Value> {
        self.last
            .borrow()
            .iter()
            .filter(|element| {
                let interactive =
                    element.press.is_some() || element.value.is_some() || element.focus.is_some();
                interactive && !element.inert && element.command.is_none()
            })
            .map(|element| {
                // default: an element whose component states no text has empty text, as the page reads an element without one.
                let text = audit_text(element.facts.text.as_deref().unwrap_or_default());
                serde_json::json!({
                    "role": element.role,
                    "expose": element.name.to_string(),
                    "command": serde_json::Value::Null,
                    "text": text,
                })
            })
            .collect()
    }
}
