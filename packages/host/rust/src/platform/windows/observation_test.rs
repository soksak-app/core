use super::*;

use std::cell::Cell;
use std::time::{Duration, Instant};

use ::windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, TranslateMessage, WINDOW_EX_STYLE, WS_CHILD, WS_VISIBLE,
};
use ::windows::core::w;

use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

/// The longest time that a test waits for a change; a change that arrives later is a failure of the test.
const WAIT: Duration = Duration::from_secs(5);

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

/// A counter of the changes of an observation.
fn counter() -> (Rc<Cell<u32>>, Box<dyn Fn()>) {
    let count = Rc::new(Cell::new(0));
    let counting = count.clone();
    (count, Box::new(move || counting.set(counting.get() + 1)))
}

/// The hook of the observation at address.
fn hook_of(address: Handle) -> HWINEVENTHOOK {
    OBSERVATIONS
        .with(|observations| observations.borrow()[&address].hook)
        .expect("the observation has no hook")
}

// contract: platform.windows.observation.responder-follows-the-focus-inside-the-window
#[test]
fn the_responder_observation_reports_a_focus_inside_its_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let child = edit_child(&window);
    let other = TestWindow::new();
    let (count, changed) = counter();
    let observation = observe(Kind::Responder, window.handle(), changed).expect("no observation");
    let hook = hook_of(observation);
    focus_moved(hook, other.0);
    assert_eq!(count.get(), 0, "a focus outside the window is no change");
    focus_moved(hook, child);
    assert_eq!(count.get(), 1);
    // A later observation of the window takes the changes; the earlier one calls back no more.
    let (later_count, later) = counter();
    let replacing = observe(Kind::Responder, window.handle(), later).expect("no observation");
    focus_moved(hook, child);
    focus_moved(hook_of(replacing), child);
    assert_eq!((count.get(), later_count.get()), (1, 1));
    end(observation);
    end(replacing);
    assert!(OBSERVATIONS.with(|observations| observations.borrow().is_empty()));
}

// contract: platform.windows.observation.responder-follows-the-focus-inside-the-window
#[test]
fn the_focus_of_a_control_of_the_window_is_delivered() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let child = edit_child(&window);
    let (count, changed) = counter();
    let observation = observe(Kind::Responder, window.handle(), changed).expect("no observation");
    // The focus of a window of the thread changes while the thread holds no foreground, and the system reports the change.
    let _previous = unsafe { SetFocus(Some(child)) };
    assert!(
        run_until(|| count.get() > 0),
        "the change of the focus was not delivered"
    );
    end(observation);
}

// contract: platform.windows.observation.cursor-and-sheet-never-change
#[test]
fn the_cursor_and_the_sheet_observations_never_change() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    for kind in [Kind::Cursor, Kind::Sheet] {
        let (count, changed) = counter();
        let observation = observe(kind, window.handle(), changed).expect("no observation");
        assert!(
            OBSERVATIONS.with(|observations| observations.borrow()[&observation].hook.is_none())
        );
        assert_eq!(count.get(), 0);
        end(observation);
    }
    let gone = window.handle();
    drop(window);
    assert_eq!(
        observe(Kind::Sheet, gone, Box::new(|| {})),
        Err(format!(
            "the sheet of the window {gone:#x} cannot be observed: the window is gone"
        ))
    );
}
