use super::*;

fn pointer(phase: i32, button: i32, clicks: i32) -> Pointer {
    named("main", phase, button, clicks)
}

fn named(name: &str, phase: i32, button: i32, clicks: i32) -> Pointer {
    Pointer {
        pointer: name.to_string(),
        x: 10.5,
        y: 20.0,
        phase,
        button,
        delta_x: 3.0,
        delta_y: -4.0,
        clicks,
        activate: false,
    }
}

fn params(call: &Call) -> Value {
    serde_json::from_str(&call.params).unwrap()
}

fn key(name: &str, text: Option<&str>, modifiers: u32, down: bool) -> Key {
    Key {
        key: name.to_string(),
        text: text.map(str::to_string),
        modifiers,
        down,
    }
}

// contract: platform.windows.input.pointer-phase-becomes-mouse-event
#[test]
fn a_pointer_phase_becomes_its_mouse_event() {
    let closed = [false, false];
    for (open, phase, button, want) in [
        (
            closed,
            PHASE_MOVE,
            0,
            json!({"type": "mouseMoved", "x": 10.5, "y": 20.0, "button": "none", "buttons": 0, "clickCount": 0}),
        ),
        (
            closed,
            PHASE_PRESS,
            0,
            json!({"type": "mousePressed", "x": 10.5, "y": 20.0, "button": "left", "buttons": 1, "clickCount": 2}),
        ),
        (
            closed,
            PHASE_PRESS,
            1,
            json!({"type": "mousePressed", "x": 10.5, "y": 20.0, "button": "right", "buttons": 2, "clickCount": 2}),
        ),
        (
            [true, false],
            PHASE_DRAG,
            0,
            json!({"type": "mouseMoved", "x": 10.5, "y": 20.0, "button": "left", "buttons": 1, "clickCount": 0}),
        ),
        (
            [true, false],
            PHASE_RELEASE,
            0,
            json!({"type": "mouseReleased", "x": 10.5, "y": 20.0, "button": "left", "buttons": 0, "clickCount": 2}),
        ),
        (
            [true, true],
            PHASE_RELEASE,
            0,
            json!({"type": "mouseReleased", "x": 10.5, "y": 20.0, "button": "left", "buttons": 2, "clickCount": 2}),
        ),
        (
            [true, false],
            PHASE_MOVE,
            0,
            json!({"type": "mouseMoved", "x": 10.5, "y": 20.0, "button": "none", "buttons": 1, "clickCount": 0}),
        ),
        (
            closed,
            PHASE_SCROLL,
            0,
            json!({"type": "mouseWheel", "x": 10.5, "y": 20.0, "button": "none", "buttons": 0, "clickCount": 0, "deltaX": 3.0, "deltaY": -4.0}),
        ),
    ] {
        let call = PressState {
            open,
            holder: None,
            ..PressState::default()
        }
        .call(&pointer(phase, button, 2))
        .unwrap();
        assert_eq!(call.method, "Input.dispatchMouseEvent");
        assert_eq!(params(&call), want);
    }
}

// contract: platform.windows.input.pointer-breaking-press-rules-is-not-sent
#[test]
fn a_pointer_that_breaks_the_press_rules_is_not_sent() {
    let closed = [false, false];
    for (open, phase, button, clicks, want) in [
        ([true, false], PHASE_PRESS, 0, 1, Delivery::PressOpen),
        (closed, PHASE_DRAG, 0, 0, Delivery::Rejected(String::new())),
        (
            closed,
            PHASE_RELEASE,
            0,
            1,
            Delivery::Rejected(String::new()),
        ),
        (closed, PHASE_PRESS, 0, 0, Delivery::Rejected(String::new())),
        (closed, PHASE_PRESS, 0, 4, Delivery::Rejected(String::new())),
        (closed, 5, 0, 1, Delivery::Rejected(String::new())),
        (closed, PHASE_PRESS, 2, 1, Delivery::Rejected(String::new())),
    ] {
        let holder = open.contains(&true).then(|| "main".to_string());
        let got = PressState {
            open,
            holder,
            ..PressState::default()
        }
        .call(&pointer(phase, button, clicks));
        assert_eq!(got, Err(want));
    }
}

// contract: platform.windows.input.only-delivered-pointer-changes-press
#[test]
fn only_a_delivered_pointer_changes_the_press() {
    let mut state = PressState::default();
    state.delivered("main", PHASE_PRESS, 1, 0.0, 0.0);
    assert_eq!(state.open, [false, true]);
    assert_eq!(state.holder.as_deref(), Some("main"));
    state.delivered("main", PHASE_DRAG, 1, 0.0, 0.0);
    assert_eq!(state.open, [false, true]);
    state.delivered("main", PHASE_RELEASE, 1, 0.0, 0.0);
    assert_eq!(state.open, [false, false]);
    assert_eq!(state.holder, None);
}

// A page has one mouse pointer: while one pointer holds a press, the move, press, drag and release of another pointer are
// not sent, its scroll is sent, and after the release the other pointer presses.
// contract: platform.windows.input.pointer-held-by-another-pointer
#[test]
fn another_pointer_waits_for_the_release_of_a_page() {
    let mut state = PressState::default();
    state.delivered("a", PHASE_PRESS, 0, 0.0, 0.0);
    let held = Delivery::PointerHeld(PointerHeld {
        pointer: "a".to_string(),
        reason: POINTER_HELD_REASON.to_string(),
    });
    for phase in [PHASE_MOVE, PHASE_PRESS, PHASE_DRAG, PHASE_RELEASE] {
        assert_eq!(
            state.call(&named("b", phase, 1, 1)),
            Err(held.clone()),
            "phase {phase} of another pointer"
        );
    }
    assert!(state.call(&named("b", PHASE_SCROLL, 0, 1)).is_ok());
    assert!(state.call(&named("a", PHASE_DRAG, 0, 1)).is_ok());
    state.delivered("a", PHASE_RELEASE, 0, 0.0, 0.0);
    assert!(state.call(&named("b", PHASE_PRESS, 0, 1)).is_ok());
}

// contract: platform.windows.input.key-becomes-key-event
#[test]
fn a_key_becomes_its_key_event() {
    for (input, want) in [
        (
            key("a", None, 0, true),
            json!({"type": "keyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "text": "a", "unmodifiedText": "a", "modifiers": 0}),
        ),
        (
            key("a", None, 0, false),
            json!({"type": "keyUp", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "modifiers": 0}),
        ),
        (
            key("7", None, 0, true),
            json!({"type": "keyDown", "key": "7", "code": "Digit7", "windowsVirtualKeyCode": 55, "text": "7", "unmodifiedText": "7", "modifiers": 0}),
        ),
        (
            key("Enter", None, 0, true),
            json!({"type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r", "unmodifiedText": "\r", "modifiers": 0}),
        ),
        (
            key("Space", None, 0, true),
            json!({"type": "keyDown", "key": " ", "code": "Space", "windowsVirtualKeyCode": 32, "text": " ", "unmodifiedText": " ", "modifiers": 0}),
        ),
        (
            key("ArrowLeft", None, 0, true),
            json!({"type": "rawKeyDown", "key": "ArrowLeft", "code": "ArrowLeft", "windowsVirtualKeyCode": 37, "modifiers": 0}),
        ),
        (
            key("c", None, 2, true),
            json!({"type": "rawKeyDown", "key": "c", "code": "KeyC", "windowsVirtualKeyCode": 67, "modifiers": 2}),
        ),
        (
            key("c", None, 15, true),
            json!({"type": "rawKeyDown", "key": "c", "code": "KeyC", "windowsVirtualKeyCode": 67, "modifiers": 15}),
        ),
        (
            key("a", None, 2, true),
            json!({"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "modifiers": 2}),
        ),
        (
            key("a", None, 8, true),
            json!({"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "modifiers": 4}),
        ),
        (
            key("A", None, 1, true),
            json!({"type": "keyDown", "key": "A", "code": "KeyA", "windowsVirtualKeyCode": 65, "text": "A", "unmodifiedText": "A", "modifiers": 8}),
        ),
        (
            key("a", Some("한"), 4, true),
            json!({"type": "keyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "text": "한", "unmodifiedText": "한", "modifiers": 1}),
        ),
        (
            key("한", None, 0, true),
            json!({"type": "keyDown", "key": "한", "text": "한", "unmodifiedText": "한", "modifiers": 0}),
        ),
    ] {
        let call = key_call(&input).unwrap();
        assert_eq!(call.method, "Input.dispatchKeyEvent");
        assert_eq!(params(&call), want);
    }
}

// contract: platform.windows.input.key-without-name-or-character-is-not-sent
#[test]
fn a_key_that_is_no_name_and_no_character_is_not_sent() {
    for name in ["", "Enterr", "ab"] {
        assert_eq!(
            key_call(&key(name, None, 0, true)),
            Err(Delivery::Rejected("unknown key name".into()))
        );
    }
}

fn text_step(
    phase: TextPhase,
    text: &str,
    selection: (i64, i64),
    replacement: (i64, i64),
) -> TextInput {
    TextInput {
        phase,
        text: Some(text.to_string()),
        selection_start: selection.0,
        selection_length: selection.1,
        replacement_start: replacement.0,
        replacement_length: replacement.1,
    }
}

/// The method and the parameters of each call of a step of `input.text`.
fn steps(calls: &[Call]) -> Vec<(&'static str, Value)> {
    calls
        .iter()
        .map(|call| (call.method, params(call)))
        .collect()
}

// contract: platform.windows.input.text-step-becomes-composition-call
#[test]
fn a_step_of_a_composition_becomes_its_composition_call() {
    let (calls, marked) =
        text_calls(&text_step(TextPhase::Mark, "한", (0, 1), (-1, 0)), "").unwrap();
    assert_eq!(
        steps(&calls),
        vec![(
            "Input.imeSetComposition",
            json!({"text": "한", "selectionStart": 0, "selectionEnd": 1})
        )]
    );
    assert_eq!(marked, "한");
    let (calls, marked) =
        text_calls(&text_step(TextPhase::Insert, "한", (0, 0), (-1, 0)), "하").unwrap();
    assert_eq!(
        steps(&calls),
        vec![("Input.insertText", json!({"text": "한"}))]
    );
    assert_eq!(marked, "");
    let (calls, marked) =
        text_calls(&text_step(TextPhase::Insert, "😀", (0, 0), (1, 2)), "").unwrap();
    assert_eq!(
        steps(&calls),
        vec![
            (
                "Input.imeSetComposition",
                json!({"text": "😀", "selectionStart": 2, "selectionEnd": 2, "replacementStart": 1, "replacementEnd": 3})
            ),
            ("Input.insertText", json!({"text": "😀"}))
        ]
    );
    assert_eq!(marked, "");
    let mut unmark = text_step(TextPhase::Unmark, "", (0, 0), (-1, 0));
    unmark.text = None;
    let (calls, marked) = text_calls(&unmark, "하").unwrap();
    assert_eq!(
        steps(&calls),
        vec![("Input.insertText", json!({"text": "하"}))]
    );
    assert_eq!(marked, "");
    assert_eq!(text_calls(&unmark, ""), Ok((Vec::new(), String::new())));
}

// contract: platform.windows.input.text-step-outside-its-text-is-not-sent
#[test]
fn a_step_of_a_composition_outside_its_text_is_not_sent() {
    for (selection, replacement) in [((0, 2), (-1, 0)), ((-1, 0), (-1, 0)), ((0, 0), (0, -1))] {
        assert_eq!(
            text_calls(
                &text_step(TextPhase::Mark, "한", selection, replacement),
                "하"
            ),
            Err(Delivery::Rejected(String::new()))
        );
    }
}

/// Holds the calls of a queue, which end when the test completes them, and the waits of a queue.
#[derive(Default)]
pub(in crate::platform) struct Mock {
    pub(in crate::platform) methods: RefCell<Vec<&'static str>>,
    pub(in crate::platform) params: RefCell<Vec<String>>,
    pub(in crate::platform) completes: RefCell<Vec<Option<Complete>>>,
    refuse: RefCell<Option<String>>,
    waits: RefCell<Vec<Option<Task>>>,
}

impl Mock {
    pub(in crate::platform) fn complete(&self, index: usize, result: Result<(), String>) {
        let complete = self.completes.borrow_mut()[index].take().unwrap();
        complete(result);
    }

    fn fire(&self, index: usize) {
        let timer = self.waits.borrow_mut()[index].take().unwrap();
        timer();
    }

    fn after(self: &Rc<Self>) -> After {
        let mock = self.clone();
        Rc::new(move |_, task| {
            let index = mock.waits.borrow().len();
            mock.waits.borrow_mut().push(Some(task));
            let mock = mock.clone();
            Box::new(move || mock.waits.borrow_mut()[index] = None)
        })
    }
}

struct MockTransport(Rc<Mock>);

impl Transport for MockTransport {
    fn send(&self, call: &Call, complete: Complete) -> Result<(), String> {
        if let Some(refused) = self.0.refuse.borrow().clone() {
            return Err(refused);
        }
        self.0.methods.borrow_mut().push(call.method);
        self.0.params.borrow_mut().push(call.params.clone());
        self.0.completes.borrow_mut().push(Some(complete));
        Ok(())
    }
}

const WAIT: Duration = Duration::from_secs(1);
const FOCUS: &str = "Emulation.setFocusEmulationEnabled";

fn call(method: &'static str) -> Call {
    Call {
        method,
        params: "{}".to_string(),
    }
}

pub(in crate::platform) fn queue() -> (InputQueue, Rc<Mock>) {
    let mock = Rc::new(Mock::default());
    let after = mock.after();
    (
        InputQueue::new(Box::new(MockTransport(mock.clone())), after),
        mock,
    )
}

/// A transport whose calls complete at once.
struct CompletingTransport(Rc<Mock>);

impl Transport for CompletingTransport {
    fn send(&self, call: &Call, complete: Complete) -> Result<(), String> {
        self.0.methods.borrow_mut().push(call.method);
        self.0.params.borrow_mut().push(call.params.clone());
        complete(Ok(()));
        Ok(())
    }
}

fn completing_queue() -> (InputQueue, Rc<Mock>) {
    let mock = Rc::new(Mock::default());
    let after = mock.after();
    (
        InputQueue::new(Box::new(CompletingTransport(mock.clone())), after),
        mock,
    )
}

/// The phase and the reason of each `native.input.virtual` record after the first from records.
fn virtual_records(from: usize) -> Vec<(String, String)> {
    crate::event_record::buffered_events()
        .into_iter()
        .skip(from)
        .filter(|(name, _)| name == "native.input.virtual")
        .map(|(_, fields)| {
            (
                fields["phase"].as_str().unwrap().to_string(),
                fields["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

// contract: platform.windows.input.protocol-focus-is-the-virtual-key-window
#[test]
fn the_focus_emulation_of_one_web_view_is_the_virtual_key_window() {
    let from = crate::event_record::buffered_events().len();
    let (first, first_calls) = completing_queue();
    let (second, second_calls) = completing_queue();
    push_input(&first, call("a"), WAIT, None).unwrap();
    push_input(&first, call("b"), WAIT, None).unwrap();
    push_input(&second, call("c"), WAIT, None).unwrap();
    assert!(!first.emulates_focus() && second.emulates_focus());
    assert_eq!(*first_calls.methods.borrow(), vec![FOCUS, "a", "b", FOCUS]);
    assert_eq!(first_calls.params.borrow()[3], focus_end().params);
    end_virtual_key("the check ended", WAIT).unwrap();
    end_virtual_key("the check ended again", WAIT).unwrap();
    assert_eq!(*second_calls.methods.borrow(), vec![FOCUS, "c", FOCUS]);
    push_input(&first, call("d"), WAIT, None).unwrap();
    assert_eq!(
        *first_calls.methods.borrow(),
        vec![FOCUS, "a", "b", FOCUS, FOCUS, "d"]
    );
    forget_virtual_key(&second);
    forget_virtual_key(&first);
    end_virtual_key("nothing is left", WAIT).unwrap();
    let entered = "the DevTools protocol emulates the focus of the page";
    let want: Vec<(String, String)> = [
        ("entered", entered),
        ("ended", "another window became the virtual key window"),
        ("entered", entered),
        ("ended", "the check ended"),
        ("entered", entered),
        ("ended", "the virtual key window closed"),
    ]
    .into_iter()
    .map(|(phase, reason)| (phase.to_string(), reason.to_string()))
    .collect();
    assert_eq!(virtual_records(from), want);
}

/// A queue whose focus emulation already completed, so that the next call is the first one of the mock after its index 0.
fn focused_queue() -> (InputQueue, Rc<Mock>) {
    let (queue, mock) = queue();
    queue.0.state.borrow_mut().focused = true;
    (queue, mock)
}

type Answers = Rc<RefCell<Vec<Result<(), InputFailure>>>>;

fn answers() -> (Answers, impl Fn() -> Answer) {
    let got: Answers = Rc::default();
    let held = got.clone();
    let answer = move || -> Answer {
        let held = held.clone();
        Box::new(move |result: Result<(), InputFailure>| held.borrow_mut().push(result))
    };
    (got, answer)
}

// contract: platform.windows.input.queue-sends-one-call-at-a-time
#[test]
fn a_queue_sends_one_call_at_a_time() {
    let (queue, mock) = queue();
    let (got, answer) = answers();
    queue.push(call("a"), WAIT, Some(answer())).unwrap();
    queue.push(call("b"), WAIT, Some(answer())).unwrap();
    assert_eq!(*mock.methods.borrow(), [FOCUS]);
    mock.complete(0, Ok(()));
    assert_eq!(*mock.methods.borrow(), [FOCUS, "a"]);
    mock.complete(1, Ok(()));
    assert_eq!(got.borrow().len(), 1);
    mock.complete(2, Ok(()));
    assert_eq!(got.borrow().len(), 2);
}

// contract: platform.windows.input.queue-emulates-focus-before-first-input-only
#[test]
fn a_queue_emulates_the_focus_before_its_first_input_only() {
    let (queue, mock) = queue();
    queue.push(call("a"), WAIT, None).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&mock.params.borrow()[0]).unwrap(),
        json!({"enabled": true})
    );
    mock.complete(0, Ok(()));
    mock.complete(1, Ok(()));
    queue.push(call("b"), WAIT, None).unwrap();
    assert_eq!(*mock.methods.borrow(), [FOCUS, "a", "b"]);
}

// contract: platform.windows.input.failed-call-answers-its-failure
#[test]
fn a_call_that_fails_answers_its_failure() {
    let (queue, mock) = focused_queue();
    let (got, answer) = answers();
    queue.push(call("a"), WAIT, Some(answer())).unwrap();
    mock.complete(0, Err("refused".to_string()));
    assert_eq!(
        *got.borrow(),
        [Err(InputFailure::Failed("refused".to_string()))]
    );
}

// contract: platform.windows.input.unanswered-failure-goes-to-next-input
#[test]
fn the_failure_of_a_call_with_no_answer_goes_to_the_next_input() {
    let (queue, mock) = focused_queue();
    queue.push(call("a"), WAIT, None).unwrap();
    mock.complete(0, Err("refused".to_string()));
    let failure = queue.push(call("b"), WAIT, None).unwrap_err();
    assert!(failure.contains("refused"), "{failure}");
    queue.push(call("c"), WAIT, None).unwrap();
}

// contract: platform.windows.input.call-that-cannot-start-answers-and-next-runs
#[test]
fn a_call_that_cannot_start_answers_its_failure_and_the_next_one_runs() {
    let (queue, mock) = focused_queue();
    let (got, answer) = answers();
    *mock.refuse.borrow_mut() = Some("no call".to_string());
    queue.push(call("a"), WAIT, Some(answer())).unwrap();
    assert_eq!(
        *got.borrow(),
        [Err(InputFailure::Failed("no call".to_string()))]
    );
    *mock.refuse.borrow_mut() = None;
    queue.push(call("b"), WAIT, None).unwrap();
    assert_eq!(*mock.methods.borrow(), ["b"]);
}

// contract: platform.windows.input.incomplete-call-ends-wait-and-stops-queue
#[test]
fn a_call_that_does_not_complete_ends_its_wait_and_stops_the_queue() {
    let (queue, mock) = focused_queue();
    let (got, answer) = answers();
    queue.push(call("a"), WAIT, Some(answer())).unwrap();
    mock.fire(0);
    assert_eq!(*got.borrow(), [Err(InputFailure::TimedOut)]);
    let failure = queue.push(call("b"), WAIT, None).unwrap_err();
    assert!(failure.contains("did not complete"), "{failure}");
    mock.complete(0, Ok(()));
    assert_eq!(got.borrow().len(), 1);
    queue.push(call("c"), WAIT, None).unwrap();
    assert_eq!(*mock.methods.borrow(), ["a", "c"]);
}

// contract: platform.windows.input.completed-call-ends-its-wait
#[test]
fn a_completed_call_ends_its_wait() {
    let (queue, mock) = focused_queue();
    queue.push(call("a"), WAIT, None).unwrap();
    mock.complete(0, Ok(()));
    assert!(mock.waits.borrow()[0].is_none());
}

// contract: platform.windows.input.call-answer-becomes-pointer-result
#[test]
fn an_answer_of_a_call_becomes_the_pointer_result() {
    assert_eq!(pointer_delivery(&Ok(())), Delivery::Delivered);
    assert_eq!(
        pointer_delivery(&Err(InputFailure::TimedOut)),
        Delivery::Unreceived
    );
    assert_eq!(
        pointer_delivery(&Err(InputFailure::Failed("refused".to_string()))),
        Delivery::Rejected(String::new())
    );
}
