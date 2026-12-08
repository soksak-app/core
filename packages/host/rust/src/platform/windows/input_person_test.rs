//! The inputs of the action of a person: the move before a press or a scroll, the absolute coordinates of the virtual desktop and the
//! answers of a window that is not shown or not in front.

use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL,
};

use super::input_person::{
    Desktop, PersonEvent, WHEEL_DELTA, absolute, dispatch, person_events, person_refusal,
};

// contract: platform.windows.person-action.moves-before-press-or-scroll
#[test]
fn the_action_of_a_person_moves_to_the_point_before_it_presses_or_scrolls() {
    let screen = Desktop {
        left: -1920,
        top: 0,
        width: 3840,
        height: 1080,
    };
    let place = (MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK).0;
    let with = |flags: u32, data: i32| PersonEvent {
        dx: absolute(100 + 1920, 3840),
        dy: absolute(200, 1080),
        data,
        flags,
    };
    assert_eq!(
        person_events("move", 100, 200, screen),
        Ok(vec![with(place, 0)])
    );
    assert_eq!(
        person_events("press", 100, 200, screen),
        Ok(vec![
            with(place, 0),
            with(place | MOUSEEVENTF_LEFTDOWN.0, 0),
            with(place | MOUSEEVENTF_LEFTUP.0, 0)
        ])
    );
    assert_eq!(
        person_events("scroll", 100, 200, screen),
        Ok(vec![
            with(place, 0),
            with(place | MOUSEEVENTF_WHEEL.0, -WHEEL_DELTA)
        ])
    );
}

// contract: platform.windows.person-action.refuses-an-unknown-action-and-an-empty-desktop
#[test]
fn the_action_of_a_person_refuses_an_unknown_action_and_a_desktop_without_size() {
    let sized = Desktop {
        left: 0,
        top: 0,
        width: 10,
        height: 10,
    };
    assert_eq!(
        person_events("drag", 1, 1, sized),
        Err("action must be press, move or scroll".to_string())
    );
    let empty = Desktop {
        left: 0,
        top: 0,
        width: 0,
        height: 0,
    };
    assert_eq!(
        person_events("move", 1, 1, empty),
        Err("the virtual desktop has no size".to_string())
    );
    assert_eq!(
        dispatch(0, "press\0", 1.0, 1.0),
        Err("action must be press, move or scroll".to_string())
    );
}

// contract: platform.windows.person-action.absolute-coordinate-names-its-pixel
#[test]
fn the_absolute_coordinate_of_a_pixel_names_that_pixel() {
    for length in [1, 7, 1080, 1366, 3840, 7680] {
        for offset in 0..length {
            let n = absolute(offset, length);
            let named = i64::from(n) * i64::from(length) / 65536;
            assert!(
                (0..=65535).contains(&n) && named == i64::from(offset),
                "the pixel {offset} of {length} has the coordinate {n}, which names the pixel {named}"
            );
        }
    }
}

// contract: platform.windows.input.send-input-has-the-layout-of-the-system
#[test]
fn the_mouse_input_has_the_layout_of_input() {
    use ::windows::Win32::UI::Input::KeyboardAndMouse::INPUT;
    assert_eq!(std::mem::size_of::<INPUT>(), 40);
    assert_eq!(std::mem::offset_of!(INPUT, Anonymous), 8);
}

// contract: platform.windows.person-action.window-not-shown-or-not-in-front
#[test]
fn the_action_of_a_person_keeps_the_answers_of_a_window_that_is_not_shown_or_not_in_front() {
    let not_shown = Err("the window is not shown".to_string());
    assert_eq!(person_refusal("move", false, true), not_shown);
    assert_eq!(person_refusal("press", false, true), not_shown);
    assert_eq!(
        person_refusal("press", true, false),
        Err("a press of a person reaches only the key window".to_string())
    );
    assert_eq!(person_refusal("move", true, false), Ok(()));
    assert_eq!(person_refusal("scroll", true, false), Ok(()));
    assert_eq!(person_refusal("press", true, true), Ok(()));
}
