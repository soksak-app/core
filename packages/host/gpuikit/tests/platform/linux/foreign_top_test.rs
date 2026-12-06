//! Tests of the window operations of Linux on the X window of a GPUI window that need no X server.

use std::sync::{Arc, Mutex};

use soksak_host::framework::WindowEvent;

use super::{
    DESTROYED, FOCUSED, MOVED, RESIZED, UNFOCUSED, observed, pixels, report_destroyed, scale,
    set_scale, top_changed,
};

/// A listener that records each event that it receives in events.
fn recorder(events: &Arc<Mutex<Vec<WindowEvent>>>) -> super::super::super::WindowListener {
    let events = Arc::clone(events);
    Box::new(move |event| events.lock().expect("the events are recorded").push(*event))
}

// A logical value is the rounded value in pixels at the scale of the window, and a value outside the range of the X protocol
// or no number is refused with its name.
// contract: gpuikit.linux.foreign-top-reads-the-window-in-pixels
#[test]
fn a_logical_value_is_a_value_in_pixels_of_the_x_protocol() {
    assert_eq!(pixels::<u32>(100.4, 2.0, "width"), Ok(201));
    assert_eq!(pixels::<i32>(-10.0, 1.5, "x"), Ok(-15));
    assert_eq!(
        pixels::<u32>(-1.0, 1.0, "width"),
        Err("width -1 is outside the range of the X protocol".to_string())
    );
    assert_eq!(
        pixels::<u32>(f64::NAN, 1.0, "height"),
        Err("height NaN is no value in pixels".to_string())
    );
}

// The scale of a window is the value that GPUI gave when the adapter read the window, and a window that it never read has none.
// contract: gpuikit.linux.foreign-top-reads-the-window-in-pixels
#[test]
fn the_scale_of_a_window_is_the_scale_that_gpui_gave() {
    assert_eq!(
        scale(0x51),
        Err("window 81 was not read from GPUI".to_string())
    );
    set_scale(0x51, 1.5);
    assert_eq!(scale(0x51), Ok(1.5));
}

// Each change that the native library reports reaches every listener of its window, the destruction ends the observation of the
// window, and an unknown change reaches no listener.
// contract: gpuikit.linux.foreign-top-reports-window-changes
#[test]
fn each_change_of_the_library_reaches_the_listeners_of_its_window() {
    let window = 0x52;
    let (first, second) = (
        Arc::new(Mutex::new(Vec::new())),
        Arc::new(Mutex::new(Vec::new())),
    );
    observed().insert(window, vec![recorder(&first), recorder(&second)]);
    for change in [RESIZED, MOVED, FOCUSED, UNFOCUSED, 99, DESTROYED, RESIZED] {
        top_changed(std::ptr::null_mut(), window, change);
    }
    let expected = [
        WindowEvent::Resized,
        WindowEvent::Moved,
        WindowEvent::Focused(true),
        WindowEvent::Focused(false),
        WindowEvent::Destroyed,
    ];
    assert_eq!(*first.lock().unwrap(), expected);
    assert_eq!(*second.lock().unwrap(), expected);
    assert!(
        !observed().contains_key(&window),
        "the destroyed window is still observed"
    );
}

// The destruction that the adapter reports before the X window is destroyed reaches the listeners once, so the destruction that
// the library reports later reaches none.
// contract: gpuikit.linux.foreign-top-reports-window-changes
#[test]
fn a_reported_destruction_ends_the_observation_of_the_window() {
    let window = 0x53;
    let events = Arc::new(Mutex::new(Vec::new()));
    observed().insert(window, vec![recorder(&events)]);
    report_destroyed(window);
    top_changed(std::ptr::null_mut(), window, DESTROYED);
    assert_eq!(*events.lock().unwrap(), [WindowEvent::Destroyed]);
}
