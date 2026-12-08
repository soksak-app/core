use super::*;

use std::cell::Cell;
use std::sync::mpsc;

use ::windows::Win32::Foundation::{POINT, WAIT_OBJECT_0};
use ::windows::Win32::Graphics::Gdi::ScreenToClient;
use ::windows::Win32::System::Threading::INFINITE;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetCursorPos, HWND_TOPMOST, MSG, MsgWaitForMultipleObjects, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage,
};

use crate::event_record::buffered_events;
use crate::platform::devtools_input::tests::{Mock, queue};
use crate::platform::devtools_input::{PHASE_DRAG, PHASE_RELEASE};
use crate::platform::windows::activity_observers::tests::{raise, send_person, window_center};
use crate::platform::windows::webview::tests::{TestWebview, register_with_queue};
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

// Activation asks the system for the foreground, which the system refuses a process that is not in front; the refusal is recorded,
// and a foreground that the system gave is not.
// contract: platform.windows.input.refused-foreground-is-recorded
#[test]
fn a_refused_foreground_is_recorded_and_a_given_one_is_not() {
    let from = buffered_events().len();
    foreground_asked(true);
    foreground_asked(false);
    let texts: Vec<serde_json::Value> = buffered_events()[from..]
        .iter()
        .filter(|(name, fields)| name == "native.record.info" && fields["where"] == "activation")
        .map(|(_, fields)| fields["text"].clone())
        .collect();
    assert_eq!(texts, ["the system refused the foreground"]);
}

/// Runs the messages of the test thread until ended holds. The wait returns at each message of the thread, such as the task that the
/// hook of a person posts, and has no bound of its own: the runner limits the test.
fn run_messages_until(ended: impl Fn() -> bool) {
    while !ended() {
        let waited = unsafe { MsgWaitForMultipleObjects(None, false, INFINITE, QS_ALLINPUT) };
        assert_eq!(
            waited,
            WAIT_OBJECT_0,
            "the wait for a message of the test thread answered {:#x}: {}",
            waited.0,
            ::windows::core::Error::from_thread()
        );
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
            let _translated = unsafe { TranslateMessage(&message) };
            // default: the answer of DispatchMessageW is the answer of the window procedure, which the test does not read.
            unsafe { DispatchMessageW(&message) };
        }
    }
}

/// Moves the pointer of the system back to the point at its drop, so the test leaves the desktop as it found it.
struct CursorBack(POINT);

impl Drop for CursorBack {
    fn drop(&mut self) {
        send_person(false, self.0, 0);
    }
}

// A move of a person ends the open synthetic press of a window: the web view receives the release with no button at the point of
// the last drag, the interruption is recorded, and the next drag answers 1013 with the message that names the move and the point of
// the release, once. A move that another program sends without the mark of a person ends nothing (docs/spec/exposure.md#named-pointers).
// contract: endpoint.input.interruption
#[test]
fn a_persons_input_ends_the_synthetic_gesture() {
    let _desktop = hold_desktop();
    match super::super::window::input_desktop() {
        Ok(name) if name == "Default" => {}
        other => panic!(
            "the input of the system reaches the windows of this session only while the desktop Default takes the input, and the input desktop is {other:?}: unlock the session and end its screen saver"
        ),
    }
    // The test thread is the UI thread: it owns the web view of the window, and the hook of a person posts its tasks to it.
    super::super::ui_thread::start_task_window().expect("the task window of the test thread");
    assert!(
        super::super::ui_thread::on_ui_thread(),
        "the task window belongs to another thread of the test process"
    );
    let window = TestWindow::new();
    let web = TestWebview::new(&window);
    let (queue, mock) = queue();
    register_with_queue(&window, &web, queue);
    // ShowWindow answers whether the window was visible before, which a new window was not.
    let _was_visible = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    raise(window.0, HWND_TOPMOST);
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.expect("the place of the cursor");
    let _cursor_back = CursorBack(cursor);

    let completed = Cell::new(0);
    // Completes the protocol calls that the web view received, in their order; each completion starts the next call.
    let complete_calls = |mock: &Mock| {
        while completed.get() < mock.completes.borrow().len() {
            mock.complete(completed.get(), Ok(()));
            completed.set(completed.get() + 1);
        }
    };
    // Injects a pointer input of the pointer a with the left button, completes the protocol calls that it sent and returns its answer.
    let inject = |phase: i32, x: f64, y: f64| {
        let (sent, answer) = mpsc::channel();
        let input = Pointer {
            pointer: "a".to_string(),
            x,
            y,
            phase,
            button: 0,
            delta_x: 0.0,
            delta_y: 0.0,
            clicks: 1,
            activate: false,
        };
        pointer(
            window.handle(),
            input,
            super::super::RECEIVE_WAIT,
            Box::new(move |delivery, _| {
                sent.send(delivery).expect("the test waits for the answer")
            }),
        )
        .expect("the pointer input was not queued");
        complete_calls(&mock);
        // Each input answers in the call that injected it or in the completion of its protocol call, which the test ran.
        answer.recv().expect("the pointer input dropped its answer")
    };
    assert_eq!(inject(PHASE_PRESS, 10.0, 20.0), Delivery::Delivered);
    assert_eq!(inject(PHASE_DRAG, 30.0, 40.0), Delivery::Delivered);

    let center = window_center(window.0);
    let other = POINT {
        x: center.x - 40,
        y: center.y - 30,
    };
    let person = POINT {
        x: center.x + 20,
        y: center.y + 10,
    };
    let from = buffered_events().len();
    let interruption = || {
        buffered_events()
            .into_iter()
            .skip(from)
            .find(|(name, fields)| {
                name == "native.record.info" && fields["where"] == "input inject"
            })
    };
    // The move without the mark comes first: had it ended the gesture, the record would name its point.
    send_person(false, other, 0);
    send_person(false, person, PERSON_MARK);
    run_messages_until(|| interruption().is_some());
    let mut local = person;
    assert!(
        unsafe { ScreenToClient(window.0, &mut local) }.as_bool(),
        "the point {person:?} in the window {:#x}",
        window.handle()
    );
    let scale = super::super::surface::scale_of(window.0).expect("the scale of the window");
    let message = format!(
        "a person's move at ({}, {}) in the window of the gesture ended the synthetic gesture of pointer a, whose press was released at (30, 40)",
        f64::from(local.x) / scale,
        f64::from(local.y) / scale
    );
    let (_, record) = interruption().expect("the interruption record");
    let text = record["text"].as_str().expect("the text of the record");
    let fields: serde_json::Value = serde_json::from_str(text)
        .unwrap_or_else(|error| panic!("the interruption record holds {text:?}: {error}"));
    assert_eq!(
        fields,
        serde_json::json!({"kind": "interruption", "pointer": "a", "button": 0, "message": message})
    );

    assert_eq!(
        mock.methods.borrow().last(),
        Some(&"Input.dispatchMouseEvent"),
        "the last call is the release of the press"
    );
    let release: serde_json::Value = serde_json::from_str(
        mock.params
            .borrow()
            .last()
            .expect("the web view received a call"),
    )
    .expect("the release is JSON");
    assert_eq!(
        release,
        serde_json::json!({"type": "mouseReleased", "x": 30.0, "y": 40.0, "button": "none", "buttons": 0, "clickCount": 0})
    );
    complete_calls(&mock);
    assert_eq!(
        inject(PHASE_DRAG, 50.0, 60.0),
        Delivery::Interrupted(message),
        "the drag after the move of the person"
    );
    assert_eq!(
        inject(PHASE_RELEASE, 50.0, 60.0),
        Delivery::Rejected(String::new()),
        "the release after the answered interruption: the interruption answers once"
    );
}
