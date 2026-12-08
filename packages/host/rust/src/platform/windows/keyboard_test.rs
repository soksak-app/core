use super::*;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WINDOW_EX_STYLE,
    WS_CHILD, WS_VISIBLE,
};
use ::windows::core::w;
use serde_json::{Value, json};
use webview2_com::FocusChangedEventHandler;

use crate::event_record::buffered_events;
use crate::platform::devtools_input::{After, Call, Complete, InputQueue, Transport};
use crate::platform::windows::webview::tests::{TestWebview, register_with_queue};
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};
use crate::platform::{Delivery, Key, Pointer};

/// The longest time that a test waits for a change; a change that arrives later is a failure of the test.
const WAIT: Duration = Duration::from_secs(5);
const FOCUS: &str = "Emulation.setFocusEmulationEnabled";
const KEY: &str = "Input.dispatchKeyEvent";
const MOUSE: &str = "Input.dispatchMouseEvent";

/// Runs the messages of the test thread until ended holds or the test waited WAIT, and tells whether ended holds.
fn run_until(ended: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !ended() && start.elapsed() < WAIT {
        // The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without one.
        let rest = WAIT.saturating_sub(start.elapsed()).as_millis() as u32;
        unsafe { MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _translated = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
    ended()
}

/// A child edit control of window, which takes the keyboard focus.
fn edit_child(window: &TestWindow) -> HWND {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            None,
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            100,
            20,
            Some(window.0),
            None,
            None,
            None,
        )
    }
    .expect("the test edit control was not created")
}

/// Gives the keyboard focus of the test thread to window.
fn focus(window: HWND) {
    let _previous = unsafe { SetFocus(Some(window)) };
    assert_eq!(
        unsafe { GetFocus() },
        window,
        "the window does not hold the focus"
    );
}

/// The calls of an input queue, which end when the test completes them.
#[derive(Default)]
struct Calls {
    methods: RefCell<Vec<&'static str>>,
    completes: RefCell<Vec<Option<Complete>>>,
}

impl Calls {
    /// Completes the calls in their order, each of which starts the next one.
    fn complete_all(&self) {
        let mut index = 0;
        while index < self.completes.borrow().len() {
            let complete = self.completes.borrow_mut()[index].take();
            if let Some(complete) = complete {
                complete(Ok(()));
            }
            index += 1;
        }
    }

    fn methods(&self) -> Vec<&'static str> {
        self.methods.borrow().clone()
    }
}

struct FakeTransport(Rc<Calls>);

impl Transport for FakeTransport {
    fn send(&self, call: &Call, complete: Complete) -> Result<(), String> {
        self.0.methods.borrow_mut().push(call.method);
        self.0.completes.borrow_mut().push(Some(complete));
        Ok(())
    }
}

/// A window whose main web view sends its input calls to a fake protocol, with the web view and the calls. The web view closes before
/// its window is destroyed.
struct KeyWindow {
    calls: Rc<Calls>,
    web: Option<TestWebview>,
    window: TestWindow,
}

impl KeyWindow {
    fn new() -> Self {
        let window = TestWindow::new();
        let web = TestWebview::new(&window);
        let calls = Rc::new(Calls::default());
        // The waits of the calls never end in a test, which completes every call.
        let after: After = Rc::new(|_, _| Box::new(|| ()));
        register_with_queue(
            &window,
            &web,
            InputQueue::new(Box::new(FakeTransport(calls.clone())), after),
        );
        Self {
            calls,
            web: Some(web),
            window,
        }
    }

    fn handle(&self) -> Handle {
        self.window.handle()
    }

    /// Injects the key a and fails the test unless it is answered as delivered.
    fn key(&self) {
        let key = Key {
            key: "a".into(),
            text: None,
            modifiers: 0,
            down: true,
        };
        assert_eq!(
            super::super::input::key(self.handle(), &key),
            Ok(Delivery::Delivered)
        );
    }
}

/// Opens the wait of the keys of window for the decision of the workbench, as the release of a press on the workbench of a window that
/// holds a surface opens it.
fn wait_for_decision(window: Handle) {
    with_keyboard(window, |keyboard| keyboard.decision = true).expect("the window has a keyboard");
}

// contract: platform.windows.keyboard.window-without-main-web-view-takes-the-keyboard
#[test]
fn the_keyboard_moves_to_a_window_without_a_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    focus(edit_child(&window));
    assert_eq!(focus_workbench(window.handle()), Ok(()));
    assert_eq!(unsafe { GetFocus() }, window.0);
}

// contract: platform.windows.keyboard.main-web-view-takes-the-keyboard
#[test]
fn the_keyboard_moves_to_the_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let _shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    let web = TestWebview::new(&window);
    assert_eq!(
        super::super::webview::set_main(window.handle(), web.id()),
        Ok(())
    );
    focus(edit_child(&window));
    let got = Rc::new(Cell::new(0u32));
    let counting = got.clone();
    let handler = FocusChangedEventHandler::create(Box::new(move |_, _| {
        counting.set(counting.get() + 1);
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { web.0.add_GotFocus(&handler, &mut token) }
        .expect("the focus of the web view is observed");
    assert_eq!(focus_workbench(window.handle()), Ok(()));
    assert!(
        run_until(|| got.get() > 0),
        "the main web view did not take the keyboard"
    );
}

// contract: platform.windows.keyboard.modal-wait-keeps-the-keyboard
#[test]
fn a_modal_wait_keeps_the_keyboard_until_it_ends() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let child = edit_child(&window);
    focus(child);
    assert_eq!(modal_hold(window.handle()), Ok(()));
    assert_eq!(focus_workbench(window.handle()), Ok(()));
    assert_eq!(
        unsafe { GetFocus() },
        child,
        "the move ran while the modal waits"
    );
    assert_eq!(modal_hold_end(window.handle()), Ok(()));
    assert_eq!(
        unsafe { GetFocus() },
        window.0,
        "the recorded move did not run"
    );
}

// contract: platform.windows.keyboard.modal-wait-keeps-the-keyboard
#[test]
fn the_end_of_a_modal_wait_without_a_move_leaves_the_keyboard() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let child = edit_child(&window);
    focus(child);
    assert_eq!(modal_hold(window.handle()), Ok(()));
    assert_eq!(modal_hold_end(window.handle()), Ok(()));
    assert_eq!(unsafe { GetFocus() }, child);
    // A second end changes nothing.
    assert_eq!(modal_hold_end(window.handle()), Ok(()));
}

// contract: platform.windows.keyboard.after-modal-returns-to-the-workbench
#[test]
fn the_keyboard_returns_to_the_workbench_after_a_modal() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let child = edit_child(&window);
    focus(child);
    assert_eq!(modal_hold(window.handle()), Ok(()));
    assert_eq!(keyboard_after_modal(window.handle()), Ok(()));
    assert_eq!(
        unsafe { GetFocus() },
        child,
        "the return ran while a modal waits"
    );
    assert_eq!(modal_hold_end(window.handle()), Ok(()));
    assert_eq!(unsafe { GetFocus() }, child);
    assert_eq!(keyboard_after_modal(window.handle()), Ok(()));
    assert_eq!(unsafe { GetFocus() }, window.0);
}

// contract: platform.windows.keyboard.injected-keys-wait-in-order
#[test]
fn injected_keys_wait_for_the_modal_in_their_order() {
    let _desktop = hold_desktop();
    let keys = KeyWindow::new();
    assert_eq!(modal_hold(keys.handle()), Ok(()));
    keys.key();
    keys.key();
    assert_eq!(keys.calls.methods(), Vec::<&str>::new());
    assert_eq!(modal_hold_end(keys.handle()), Ok(()));
    keys.key();
    keys.calls.complete_all();
    assert_eq!(keys.calls.methods(), vec![FOCUS, KEY, KEY, KEY]);
}

// contract: platform.windows.keyboard.injected-keys-wait-in-order
#[test]
fn keys_wait_while_the_decision_or_the_modal_waits() {
    let _desktop = hold_desktop();
    let keys = KeyWindow::new();
    wait_for_decision(keys.handle());
    assert_eq!(modal_hold(keys.handle()), Ok(()));
    keys.key();
    assert_eq!(modal_hold_end(keys.handle()), Ok(()));
    assert_eq!(keys.calls.methods(), Vec::<&str>::new());
    assert_eq!(keys_decided(keys.handle()), Ok(()));
    keys.calls.complete_all();
    assert_eq!(keys.calls.methods(), vec![FOCUS, KEY]);
}

/// One end of a decision: its name and the call that makes it.
type DecisionEnd = (&'static str, fn(Handle));

// contract: platform.windows.keyboard.decision-ends-by-decided-page-end-or-press
#[test]
fn the_decision_ends_by_the_decided_call_the_end_of_the_page_or_a_press() {
    let _desktop = hold_desktop();
    let ends: [DecisionEnd; 3] = [
        ("decided", |window| assert_eq!(keys_decided(window), Ok(()))),
        ("page ended", |window| {
            assert_eq!(keys_page_ended(window), Ok(()))
        }),
        ("press", |window| {
            let press = Pointer {
                pointer: "mouse".into(),
                x: 10.0,
                y: 10.0,
                phase: 1,
                button: 0,
                delta_x: 0.0,
                delta_y: 0.0,
                clicks: 1,
                activate: false,
            };
            assert_eq!(
                super::super::input::pointer(window, press, WAIT, Box::new(|_, _| ())),
                Ok(())
            );
        }),
    ];
    for (name, end) in ends {
        let keys = KeyWindow::new();
        wait_for_decision(keys.handle());
        keys.key();
        assert_eq!(keys.calls.methods(), Vec::<&str>::new(), "{name}");
        end(keys.handle());
        keys.calls.complete_all();
        let mut want = vec![FOCUS, KEY];
        if name == "press" {
            // The keys that waited go before the press.
            want.push(MOUSE);
        }
        assert_eq!(keys.calls.methods(), want, "{name}");
    }
}

// contract: platform.windows.keyboard.decision-ends-by-decided-page-end-or-press
#[test]
fn a_window_whose_keys_do_not_wait_changes_nothing_at_the_ends() {
    let _desktop = hold_desktop();
    let keys = KeyWindow::new();
    assert_eq!(keys_decided(keys.handle()), Ok(()));
    assert_eq!(keys_page_ended(keys.handle()), Ok(()));
    assert_eq!(modal_hold_end(keys.handle()), Ok(()));
    keys.key();
    keys.calls.complete_all();
    assert_eq!(keys.calls.methods(), vec![FOCUS, KEY]);
}

// contract: platform.windows.keyboard.close-drops-the-keys
#[test]
fn the_close_of_a_window_drops_its_waiting_keys() {
    let _desktop = hold_desktop();
    let mut keys = KeyWindow::new();
    assert_eq!(modal_hold(keys.handle()), Ok(()));
    keys.key();
    keys.key();
    drop(keys.web.take());
    let from = buffered_events().len();
    unsafe { DestroyWindow(keys.window.0) }.expect("the test window was not destroyed");
    let dropped: Vec<(String, Value)> = buffered_events()
        .into_iter()
        .skip(from)
        .filter(|(name, _)| name == "native.keyboard.wait_dropped")
        .collect();
    assert_eq!(
        dropped,
        vec![(
            "native.keyboard.wait_dropped".to_string(),
            json!({"count": 2, "reason": "closed"})
        )]
    );
    assert_eq!(keys.calls.methods(), Vec::<&str>::new());
    assert!(!KEYBOARDS.with(|keyboards| keyboards.borrow().contains_key(&keys.handle())));
}

// contract: platform.windows.keyboard.window-without-main-web-view-takes-the-keyboard
#[test]
fn keyboard_calls_for_no_window_move_nothing() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let handle = window.handle();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let from = buffered_events().len();
    let calls: [fn(Handle) -> Result<(), String>; 6] = [
        focus_workbench,
        keys_decided,
        keys_page_ended,
        modal_hold,
        modal_hold_end,
        keyboard_after_modal,
    ];
    for call in calls {
        assert_eq!(call(handle), Ok(()));
    }
    assert!(!KEYBOARDS.with(|keyboards| keyboards.borrow().contains_key(&handle)));
    // A call for a window that is gone has no result, so its failure is a record of the native layer of Windows.
    let failures: Vec<String> = buffered_events()[from..]
        .iter()
        .filter(|(_, fields)| {
            fields["where"] == "workbench keyboard" || fields["where"] == "modal keyboard"
        })
        .map(|(name, _)| name.clone())
        .collect();
    assert!(
        !failures.is_empty() && failures.iter().all(|name| name == "native.record.error"),
        "the keyboard calls for a window that is gone recorded {failures:?}"
    );
}

// contract: platform.windows.keyboard.surface-takes-the-keyboard-of-its-workbench
#[test]
fn the_keyboard_of_a_surface_host_goes_to_the_workbench_of_its_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let _shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    let web = TestWebview::new(&window);
    assert_eq!(
        super::super::webview::set_main(window.handle(), web.id()),
        Ok(())
    );
    let surface = super::super::surface::create_surface(window.handle())
        .expect("the surface host was not created");
    let got = Rc::new(Cell::new(0u32));
    let counting = got.clone();
    let handler = FocusChangedEventHandler::create(Box::new(move |_, _| {
        counting.set(counting.get() + 1);
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { web.0.add_GotFocus(&handler, &mut token) }
        .expect("the focus of the web view is observed");
    let child = edit_child(&window);
    focus(child);
    assert_eq!(modal_hold(window.handle()), Ok(()));
    assert_eq!(focus_surface(surface), Ok(()));
    assert_eq!(
        unsafe { GetFocus() },
        child,
        "the move to the surface ran while the modal waits"
    );
    assert_eq!(modal_hold_end(window.handle()), Ok(()));
    assert!(
        run_until(|| got.get() > 0),
        "the main web view did not take the keyboard of the surface after the modal wait"
    );
    focus(child);
    let before = got.get();
    assert_eq!(focus_surface(surface), Ok(()));
    assert!(
        run_until(|| got.get() > before),
        "the main web view did not take the keyboard of the surface"
    );
    focus(child);
    assert_eq!(super::super::surface::close_surface(surface), Ok(()));
    assert_eq!(focus_surface(surface), Ok(()));
    assert_eq!(
        unsafe { GetFocus() },
        child,
        "the move to a closed surface host moved the keyboard"
    );
}
