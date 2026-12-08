//! What a WebView2 receives for pointer and key input, and the order of its calls. It holds no COM call, so it also runs where
//! WebView2 does not exist.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};
use std::sync::LazyLock;
use std::time::Duration;

use serde_json::{Value, json};

use crate::platform::{Delivery, Key, Pointer, PointerHeld, TextInput, TextPhase};

const PHASE_MOVE: i32 = 0;
pub(crate) const PHASE_PRESS: i32 = 1;
pub(crate) const PHASE_DRAG: i32 = 2;
pub(crate) const PHASE_RELEASE: i32 = 3;
const PHASE_SCROLL: i32 = 4;

/// The largest click count of a press and a release, as on the other platforms.
const MAX_CLICKS: i32 = 3;

/// One call of the DevTools protocol, with its parameters as JSON.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Call {
    pub(crate) method: &'static str,
    pub(crate) params: String,
}

impl Call {
    fn new(method: &'static str, params: Value) -> Self {
        Self {
            method,
            params: params.to_string(),
        }
    }
}

/// The open press of each button of a window and the pointer that holds them. A page has one mouse pointer, so a window
/// holds one press of each button, all of one pointer.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PressState {
    pub(crate) open: [bool; 2],
    /// The pointer of the open presses; it is None while no press is open.
    pub(crate) holder: Option<String>,
    /// The point of the last delivered down or drag of each open press, in CSS pixels of the web view.
    pub(crate) at: [[f64; 2]; 2],
    /// The message of each press, by pointer and button, that the input of a person ended, which the next drag or up of its pointer
    /// and button answers once, and which a delivered down of them forgets.
    pub(crate) interrupted: HashMap<(String, usize), String>,
}

/// A press that the input of a person ended: the release that its web view receives and the message of the interruption.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EndedPress {
    pub(crate) pointer: String,
    pub(crate) button: usize,
    pub(crate) release: Call,
    pub(crate) message: String,
}

/// The reason of a Delivery::PointerHeld rejection: the page has one mouse pointer, which the presses of the holder take.
pub(crate) const POINTER_HELD_REASON: &str = "the page has one mouse pointer";

impl PressState {
    /// Answers a drag or a release of a press that the input of a person ended with the message of the interruption, once.
    pub(crate) fn interruption(
        &mut self,
        pointer: &str,
        phase: i32,
        button: i32,
    ) -> Option<String> {
        if phase != PHASE_DRAG && phase != PHASE_RELEASE {
            return None;
        }
        let button = match button {
            0 => 0,
            1 => 1,
            _ => return None,
        };
        self.interrupted.remove(&(pointer.to_string(), button))
    }

    /// Ends every open press. describe gives the message of the interruption of the press of a pointer whose last down or drag was
    /// at a point. Each press is released with no button at that point, as a release of a person after the end of the gesture, and
    /// the next drag or up of its pointer and button answers the message.
    pub(crate) fn interrupt(
        &mut self,
        describe: impl Fn(&str, [f64; 2]) -> String,
    ) -> Vec<EndedPress> {
        let Some(pointer) = self.holder.clone() else {
            return Vec::new();
        };
        let mut ended = Vec::new();
        for button in 0..self.open.len() {
            if !self.open[button] {
                continue;
            }
            self.open[button] = false;
            let at = self.at[button];
            let message = describe(&pointer, at);
            self.interrupted
                .insert((pointer.clone(), button), message.clone());
            let release = Call::new(
                "Input.dispatchMouseEvent",
                json!({"type": "mouseReleased", "x": at[0], "y": at[1], "button": "none", "buttons": self.buttons(None), "clickCount": 0}),
            );
            ended.push(EndedPress {
                pointer: pointer.clone(),
                button,
                release,
                message,
            });
        }
        self.holder = None;
        ended
    }

    /// The protocol's mask of the open presses, with the button changed to pressed.
    fn buttons(&self, changed: Option<(usize, bool)>) -> u8 {
        let mut open = self.open;
        if let Some((button, pressed)) = changed {
            open[button] = pressed;
        }
        u8::from(open[0]) | u8::from(open[1]) << 1
    }

    /// The call that delivers a pointer input, or the result of an input that is not sent. The coordinates are CSS pixels of the web view
    /// at the content area of the window. It keeps the press rules of the other platforms: a button has one press, and a drag and a release
    /// need it. While another pointer holds a press, a move, a press, a drag and a release are PointerHeld, and a scroll is sent.
    pub(crate) fn call(&self, pointer: &Pointer) -> Result<Call, Delivery> {
        let button = match pointer.button {
            0 => 0,
            1 => 1,
            _ => return Err(Delivery::Rejected(String::new())),
        };
        if let Some(holder) = &self.holder
            && *holder != pointer.pointer
            && pointer.phase != PHASE_SCROLL
        {
            return Err(Delivery::PointerHeld(PointerHeld {
                pointer: holder.clone(),
                reason: POINTER_HELD_REASON.to_string(),
            }));
        }
        let name = ["left", "right"][button];
        let clicks = pointer.clicks;
        let valid_clicks = (1..=MAX_CLICKS).contains(&clicks);
        let (kind, named, count, buttons) = match pointer.phase {
            PHASE_MOVE => ("mouseMoved", "none", 0, self.buttons(None)),
            PHASE_SCROLL => ("mouseWheel", "none", 0, self.buttons(None)),
            PHASE_PRESS => {
                if self.open[button] {
                    return Err(Delivery::PressOpen);
                }
                if !valid_clicks {
                    return Err(Delivery::Rejected(String::new()));
                }
                (
                    "mousePressed",
                    name,
                    clicks,
                    self.buttons(Some((button, true))),
                )
            }
            PHASE_DRAG => {
                if !self.open[button] {
                    return Err(Delivery::Rejected(String::new()));
                }
                ("mouseMoved", name, 0, self.buttons(None))
            }
            PHASE_RELEASE => {
                if !self.open[button] || !valid_clicks {
                    return Err(Delivery::Rejected(String::new()));
                }
                (
                    "mouseReleased",
                    name,
                    clicks,
                    self.buttons(Some((button, false))),
                )
            }
            _ => return Err(Delivery::Rejected(String::new())),
        };
        let mut event = json!({
            "type": kind, "x": pointer.x, "y": pointer.y, "button": named, "buttons": buttons, "clickCount": count,
        });
        if pointer.phase == PHASE_SCROLL {
            event["deltaX"] = json!(pointer.delta_x);
            event["deltaY"] = json!(pointer.delta_y);
        }
        Ok(Call::new("Input.dispatchMouseEvent", event))
    }

    /// Records a pointer input of pointer at x, y that reached the page. An input that failed leaves the press as it was.
    pub(crate) fn delivered(&mut self, pointer: &str, phase: i32, button: i32, x: f64, y: f64) {
        let button = usize::from(button == 1);
        match phase {
            PHASE_PRESS => {
                self.open[button] = true;
                self.holder = Some(pointer.to_string());
                self.at[button] = [x, y];
                self.interrupted.remove(&(pointer.to_string(), button));
            }
            PHASE_DRAG => self.at[button] = [x, y],
            PHASE_RELEASE => {
                self.open[button] = false;
                if self.open == [false, false] {
                    self.holder = None;
                }
            }
            _ => {}
        }
    }
}

/// A key of `input.key`.
#[derive(Clone)]
pub(crate) struct FoundKey {
    pub(crate) key: String,
    pub(crate) code: Option<(String, u32)>,
    pub(crate) text: String,
}

/// The key names of `input.key` (docs/spec/exposure.md).
pub(crate) static NAMED_KEYS: LazyLock<HashMap<&'static str, FoundKey>> = LazyLock::new(|| {
    let named = |key: &str, code: &str, virtual_key: u32, text: &str| FoundKey {
        key: key.to_string(),
        code: Some((code.to_string(), virtual_key)),
        text: text.to_string(),
    };
    HashMap::from([
        ("Enter", named("Enter", "Enter", 0x0D, "\r")),
        ("Tab", named("Tab", "Tab", 0x09, "\t")),
        ("Escape", named("Escape", "Escape", 0x1B, "")),
        ("Backspace", named("Backspace", "Backspace", 0x08, "")),
        ("Delete", named("Delete", "Delete", 0x2E, "")),
        ("Space", named(" ", "Space", 0x20, " ")),
        ("ArrowLeft", named("ArrowLeft", "ArrowLeft", 0x25, "")),
        ("ArrowUp", named("ArrowUp", "ArrowUp", 0x26, "")),
        ("ArrowRight", named("ArrowRight", "ArrowRight", 0x27, "")),
        ("ArrowDown", named("ArrowDown", "ArrowDown", 0x28, "")),
        ("Home", named("Home", "Home", 0x24, "")),
        ("End", named("End", "End", 0x23, "")),
        ("PageUp", named("PageUp", "PageUp", 0x21, "")),
        ("PageDown", named("PageDown", "PageDown", 0x22, "")),
    ])
});

/// The key of one character. A letter and a digit have a physical key, and any other character has only its text.
pub(crate) fn character_key(name: &str) -> Option<FoundKey> {
    let mut characters = name.chars();
    let character = characters.next()?;
    if characters.next().is_some() {
        return None;
    }
    let upper = character.to_ascii_uppercase();
    let code = if upper.is_ascii_uppercase() {
        Some((format!("Key{upper}"), upper as u32))
    } else if character.is_ascii_digit() {
        Some((format!("Digit{character}"), character as u32))
    } else {
        None
    };
    Some(FoundKey {
        key: name.to_string(),
        code,
        text: name.to_string(),
    })
}

pub(crate) const SHIFT: u32 = 1;
pub(crate) const CONTROL: u32 = 2;
pub(crate) const OPTION: u32 = 4;
pub(crate) const COMMAND: u32 = 8;

/// The protocol's bit sum of the modifiers of `input.key`: Alt 1, Ctrl 2, Meta 4, Shift 8.
fn protocol_modifiers(modifiers: u32) -> u32 {
    let mut bits = 0;
    if modifiers & OPTION != 0 {
        bits |= 1;
    }
    if modifiers & CONTROL != 0 {
        bits |= 2;
    }
    if modifiers & COMMAND != 0 {
        bits |= 4;
    }
    if modifiers & SHIFT != 0 {
        bits |= 8;
    }
    bits
}

/// The call that delivers a key input. A key types the given text, and without one its own characters unless Control, Option or Command
/// holds it. A key that types nothing goes down as rawKeyDown, which inserts nothing.
pub(crate) fn key_call(key: &Key) -> Result<Call, Delivery> {
    let found = NAMED_KEYS
        .get(key.key.as_str())
        .cloned()
        .or_else(|| character_key(&key.key))
        .ok_or_else(|| Delivery::Rejected("unknown key name".into()))?;
    let mut event = json!({"key": found.key, "modifiers": protocol_modifiers(key.modifiers)});
    if let Some((code, virtual_key)) = &found.code {
        event["code"] = json!(code);
        event["windowsVirtualKeyCode"] = json!(virtual_key);
    }
    if !key.down {
        event["type"] = json!("keyUp");
        return Ok(Call::new("Input.dispatchKeyEvent", event));
    }
    // default: a key without given text types the text of the key itself
    let given = key.text.as_deref().unwrap_or("");
    let types = if !given.is_empty() {
        given
    } else if key.modifiers & (CONTROL | OPTION | COMMAND) == 0 {
        found.text.as_str()
    } else {
        ""
    };
    if types.is_empty() {
        event["type"] = json!("rawKeyDown");
    } else {
        event["type"] = json!("keyDown");
        event["text"] = json!(types);
        event["unmodifiedText"] = json!(types);
    }
    Ok(Call::new("Input.dispatchKeyEvent", event))
}

/// The calls that give one step of a composition to the focused element of the page, and the marked text after it. marked is the
/// marked text before the step, which the page holds after an earlier mark. A mark sets the composition with
/// `Input.imeSetComposition`; an insert commits text with `Input.insertText`, which replaces the composition, after a composition of
/// text over its replacement range when it has one; an unmark commits the marked text as it is, and does nothing without one. A
/// selection outside the text and a range with a negative length are refused. Ranges count UTF-16 code units.
pub(crate) fn text_calls(input: &TextInput, marked: &str) -> Result<(Vec<Call>, String), Delivery> {
    let refused = || Delivery::Rejected(String::new());
    // default: unmark takes no text, and a mark or an insert without one gives the empty text
    let text = input.text.as_deref().unwrap_or("");
    let length = text.encode_utf16().count() as i64;
    if input.replacement_start >= 0 && input.replacement_length < 0 {
        return Err(refused());
    }
    let composition = |start: i64, end: i64| {
        let mut params = json!({"text": text, "selectionStart": start, "selectionEnd": end});
        if input.replacement_start >= 0 {
            params["replacementStart"] = json!(input.replacement_start);
            params["replacementEnd"] = json!(input.replacement_start + input.replacement_length);
        }
        Call::new("Input.imeSetComposition", params)
    };
    match input.phase {
        TextPhase::Mark => {
            let (start, selected) = (input.selection_start, input.selection_length);
            if start < 0 || selected < 0 || start + selected > length {
                return Err(refused());
            }
            Ok((vec![composition(start, start + selected)], text.to_string()))
        }
        TextPhase::Insert => {
            let insert = Call::new("Input.insertText", json!({"text": text}));
            if input.replacement_start < 0 {
                Ok((vec![insert], String::new()))
            } else {
                Ok((vec![composition(length, length), insert], String::new()))
            }
        }
        TextPhase::Unmark if marked.is_empty() => Ok((Vec::new(), String::new())),
        TextPhase::Unmark => Ok((
            vec![Call::new("Input.insertText", json!({"text": marked}))],
            String::new(),
        )),
    }
}

/// Makes a page count as active. Its `:focus` needs that, and a window behind others is not active.
pub(crate) fn focus_emulation() -> Call {
    Call::new(
        "Emulation.setFocusEmulationEnabled",
        json!({"enabled": true}),
    )
}

/// Makes a page count as active only while its window is.
pub(crate) fn focus_end() -> Call {
    Call::new(
        "Emulation.setFocusEmulationEnabled",
        json!({"enabled": false}),
    )
}

// The virtual key window of Windows is the window whose web view the DevTools protocol makes count as active: the first protocol
// input of a web view enables `Emulation.setFocusEmulationEnabled`, so its page answers as focused while the window is behind
// others, as the virtual key window of macOS answers as the key window. A process has at most one: the protocol input of another web
// view moves it there, the close of its web view ends it, and `virtual_key_end` ends it with the reason of its ender. Each change is
// recorded as `native.input.virtual`, and an ended web view enables the emulation again at its next protocol input
// (docs/spec/exposure.md).

thread_local! {
    /// The input queue of the web view whose page counts as focused through the protocol. Only the UI thread reads and changes it.
    static VIRTUAL_KEY: RefCell<Option<WeakQueue>> = const { RefCell::new(None) };
}

/// Stores the change of the virtual key window.
fn record_virtual(phase: &str, reason: &str) {
    crate::event_record::emit_native(
        crate::event_log::Level::Info,
        "native.input.virtual",
        json!({"phase": phase, "reason": reason}),
    );
}

/// Queues a protocol call on queue; the call that enables the focus emulation of its page makes its web view the virtual key window.
pub(crate) fn push_input(
    queue: &InputQueue,
    call: Call,
    wait: Duration,
    answer: Option<Answer>,
) -> Result<(), String> {
    let entering = !queue.emulates_focus();
    queue.push(call, wait, answer)?;
    if entering {
        let current = VIRTUAL_KEY.with_borrow(Clone::clone);
        if current.is_some_and(|key| key.upgrade().is_none_or(|key| !key.same(queue))) {
            end_virtual_key("another window became the virtual key window", wait)?;
        }
        VIRTUAL_KEY.with_borrow_mut(|key| *key = Some(queue.downgrade()));
        record_virtual(
            "entered",
            "the DevTools protocol emulates the focus of the page",
        );
    }
    Ok(())
}

/// Ends the virtual key window that the web view of queue is, without a call, because that web view closed.
pub(crate) fn forget_virtual_key(queue: &InputQueue) {
    let closed = VIRTUAL_KEY.with_borrow_mut(|key| {
        let held = key
            .as_ref()
            .and_then(WeakQueue::upgrade)
            .is_some_and(|key| key.same(queue));
        if held {
            *key = None;
        }
        held
    });
    if closed {
        record_virtual("ended", "the virtual key window closed");
    }
}

/// Ends the virtual key window with reason: its web view stops the focus emulation, so its page answers as focused only while its
/// window is the foreground window. Without a virtual key window it does nothing, and one whose web view closed is recorded as closed.
pub(crate) fn end_virtual_key(reason: &str, wait: Duration) -> Result<(), String> {
    let Some(key) = VIRTUAL_KEY.with_borrow_mut(Option::take) else {
        return Ok(());
    };
    match key.upgrade() {
        Some(queue) => {
            record_virtual("ended", reason);
            queue.end_focus(wait)
        }
        None => {
            record_virtual("ended", "the virtual key window closed");
            Ok(())
        }
    }
}

/// How a call of a queue ended without success.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InputFailure {
    /// The call did not complete within its wait.
    TimedOut,
    Failed(String),
}

/// The result of a pointer input from the answer of its call.
pub(crate) fn pointer_delivery(result: &Result<(), InputFailure>) -> Delivery {
    match result {
        Ok(()) => Delivery::Delivered,
        Err(InputFailure::TimedOut) => Delivery::Unreceived,
        Err(InputFailure::Failed(_)) => Delivery::Rejected(String::new()),
    }
}

pub(crate) type Answer = Box<dyn FnOnce(Result<(), InputFailure>)>;
/// Receives the end of a call: nothing, or the error text of the web view.
pub(crate) type Complete = Box<dyn FnOnce(Result<(), String>)>;
pub(crate) type Cancel = Box<dyn FnOnce()>;
/// The work that a wait runs at its end.
pub(crate) type Task = Box<dyn FnOnce()>;
pub(crate) type After = Rc<dyn Fn(Duration, Task) -> Cancel>;

/// What an [`InputQueue`] needs of its web view.
pub(crate) trait Transport {
    /// Starts a call, and complete runs when it ends. An error means that complete does not run.
    fn send(&self, call: &Call, complete: Complete) -> Result<(), String>;
}

struct Entry {
    call: Call,
    wait: Duration,
    /// None for an input that answered when it was queued.
    answer: RefCell<Option<Answer>>,
    has_answer: bool,
    answered: Cell<bool>,
}

#[derive(Default)]
struct QueueState {
    waiting: VecDeque<Rc<Entry>>,
    current: Option<Rc<Entry>>,
    /// The failure of a call that has no answer, which the next input reports.
    failed: Option<String>,
    /// Whether the focus emulation was asked for.
    focused: bool,
}

struct QueueInner {
    transport: Box<dyn Transport>,
    after: After,
    state: RefCell<QueueState>,
}

/// An [`InputQueue`] that does not keep its web view alive; it ends with the web view.
#[derive(Clone)]
pub(crate) struct WeakQueue(Weak<QueueInner>);

impl WeakQueue {
    /// The queue while its web view lives.
    pub(crate) fn upgrade(&self) -> Option<InputQueue> {
        self.0.upgrade().map(InputQueue)
    }
}

/// Sends the calls of one web view. The protocol may process calls out of order, so a call starts when the one before it completed. Use it
/// on the UI thread: a completion and a wait end there.
#[derive(Clone)]
pub(crate) struct InputQueue(Rc<QueueInner>);

impl InputQueue {
    pub(crate) fn new(transport: Box<dyn Transport>, after: After) -> Self {
        Self(Rc::new(QueueInner {
            transport,
            after,
            state: RefCell::default(),
        }))
    }

    /// The queue without keeping it, and so its web view, alive.
    pub(crate) fn downgrade(&self) -> WeakQueue {
        WeakQueue(Rc::downgrade(&self.0))
    }

    /// Whether other is this queue.
    pub(crate) fn same(&self, other: &InputQueue) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// Whether the queue asked for the focus emulation of its page.
    pub(crate) fn emulates_focus(&self) -> bool {
        self.0.state.borrow().focused
    }

    /// Queues the end of the focus emulation, so the page counts as active only while its window is, and the next input asks for the
    /// emulation again. The call is queued while the queue counts the emulation as asked for, so no call that asks for it comes first.
    pub(crate) fn end_focus(&self, wait: Duration) -> Result<(), String> {
        let queued = self.push(focus_end(), wait, None);
        self.0.state.borrow_mut().focused = false;
        queued
    }

    /// Queues a call, and answer receives its end. The error is why the input was not queued: the failure of an earlier call with no answer,
    /// or a call that has not completed, after which the order of the calls is not known.
    pub(crate) fn push(
        &self,
        call: Call,
        wait: Duration,
        answer: Option<Answer>,
    ) -> Result<(), String> {
        {
            let mut state = self.0.state.borrow_mut();
            if let Some(failed) = state.failed.take() {
                return Err(failed);
            }
            if let Some(current) = &state.current
                && current.answered.get()
            {
                return Err(format!(
                    "the input call {} before this one did not complete",
                    current.call.method
                ));
            }
            if !state.focused {
                state.focused = true;
                state.waiting.push_back(Rc::new(Entry {
                    call: focus_emulation(),
                    wait,
                    answer: RefCell::new(None),
                    has_answer: false,
                    answered: Cell::new(false),
                }));
            }
            let has_answer = answer.is_some();
            state.waiting.push_back(Rc::new(Entry {
                call,
                wait,
                answer: RefCell::new(answer),
                has_answer,
                answered: Cell::new(false),
            }));
        }
        Self::next(&self.0);
        Ok(())
    }

    /// Starts the first waiting call, unless a call has not completed.
    fn next(inner: &Rc<QueueInner>) {
        loop {
            let entry = {
                let mut state = inner.state.borrow_mut();
                if state.current.is_some() {
                    return;
                }
                let Some(entry) = state.waiting.pop_front() else {
                    return;
                };
                state.current = Some(entry.clone());
                entry
            };
            let timed = entry.clone();
            // timer bound DevTools call completion: a call that the web view never completes gives no event, so the next input
            // reports it after the wait of the call.
            let cancel: Rc<RefCell<Option<Cancel>>> = Rc::new(RefCell::new(Some((inner.after)(
                entry.wait,
                Box::new(move || Self::timed_out(&timed)),
            ))));
            let complete = {
                let (inner, entry, cancel) = (inner.clone(), entry.clone(), cancel.clone());
                Box::new(move |result: Result<(), String>| {
                    if let Some(cancel) = cancel.borrow_mut().take() {
                        cancel();
                    }
                    Self::completed(&inner, &entry, result);
                })
            };
            if let Err(error) = inner.transport.send(&entry.call, complete) {
                if let Some(cancel) = cancel.borrow_mut().take() {
                    cancel();
                }
                Self::completed(inner, &entry, Err(error));
            }
        }
    }

    /// Ends the wait of a call. Later calls wait for its completion, because they must not pass it.
    fn timed_out(entry: &Rc<Entry>) {
        entry.answered.set(true);
        let answer = entry.answer.borrow_mut().take();
        if let Some(answer) = answer {
            answer(Err(InputFailure::TimedOut));
        }
    }

    /// Ends a call and starts the next one. A call that timed out has answered.
    fn completed(inner: &Rc<QueueInner>, entry: &Rc<Entry>, result: Result<(), String>) {
        inner.state.borrow_mut().current = None;
        if !entry.answered.get() {
            if entry.has_answer {
                entry.answered.set(true);
                let answer = entry.answer.borrow_mut().take();
                if let Some(answer) = answer {
                    answer(result.map_err(InputFailure::Failed));
                }
            } else if let Err(error) = result {
                inner.state.borrow_mut().failed = Some(format!("{}: {error}", entry.call.method));
            }
        }
        Self::next(inner);
    }
}

#[cfg(test)]
#[path = "devtools_input_test.rs"]
pub(super) mod tests;
