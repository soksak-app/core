use super::*;

use ::windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, WINDOW_EX_STYLE, WS_CHILD, WS_VISIBLE,
};
use ::windows::core::w;
use std::cell::Cell;

use crate::platform::windows::window::tests::{TestWindow, hold_desktop};
use soksak_host_test_support::platform::messages::run_messages_until;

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
    run_messages_until(|| count.get() > 0);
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
