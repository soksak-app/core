//! Tests of the frontend of the GPUI framework adapter: the poisoned-lock helpers of the window records and the background of
//! the web view of a window.

use std::sync::{Arc, Mutex, RwLock};

use soksak_host::framework::Frontend as _;

use gpui_kit as gpui;

use super::{
    Frontend, Record, event_script, key_input, locked, pointer_input, port, read_locked,
    text_keystroke, write_locked,
};

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_mutex_yields_the_value_it_stored_to_locked() {
    let mutex = Arc::new(Mutex::new(vec![1, 2, 3]));
    let clone = Arc::clone(&mutex);
    let panicked = std::thread::spawn(move || {
        let _guard = clone.lock().unwrap();
        panic!("poison the mutex for the test");
    })
    .join();
    assert!(
        panicked.is_err(),
        "the thread must panic while it holds the lock"
    );
    assert!(
        mutex.is_poisoned(),
        "the mutex must be poisoned before locked runs"
    );
    assert_eq!(*locked(&mutex, "test"), vec![1, 2, 3]);
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_table_yields_its_value_to_read_locked_and_write_locked() {
    let table = Arc::new(RwLock::new(String::from("kept")));
    let clone = Arc::clone(&table);
    let panicked = std::thread::spawn(move || {
        let _guard = clone.write().unwrap();
        panic!("poison the table for the test");
    })
    .join();
    assert!(
        panicked.is_err(),
        "the thread must panic while it holds the write lock"
    );
    assert!(
        table.is_poisoned(),
        "the table must be poisoned before the helpers run"
    );
    assert_eq!(*read_locked(&table, "test"), "kept");
    write_locked(&table, "test").push('!');
    assert_eq!(*read_locked(&table, "test"), "kept!");
}

// contract: page.start.window-background-from-stored-theme
#[test]
fn a_missing_background_leaves_the_webview_as_it_is() {
    let frontend = Frontend::new(Arc::new(Record::new("main".into())));
    assert!(frontend.set_background(None).is_ok());
}

// contract: page.start.window-background-from-stored-theme
#[test]
fn a_background_without_an_open_webview_names_the_missing_webview() {
    let frontend = Frontend::new(Arc::new(Record::new("main".into())));
    let error = frontend
        .set_background(Some(port::Color(0x10, 0x11, 0x17, 0xff)))
        .expect_err("a window without an open webview has no background to set");
    assert_eq!(format!("{error}"), "webview main is not open");
}

// The event script passes the name as a JavaScript string, with its quotes escaped, and the payload as its JSON text to the entry
// of the page runtime.
// contract: gpuikit.frontend.event-script-delivers-the-event
#[test]
fn the_event_script_passes_the_name_and_the_payload_to_the_page_runtime() {
    let script = event_script(
        "core.\"theme\"",
        &serde_json::json!({ "mode": ["dark", 2] }),
    )
    .expect("the name is serialized");
    assert_eq!(
        script,
        r#"window.__soksak && window.__soksak.event("core.\"theme\"", {"mode":["dark",2]})"#
    );
}

/// A pointer input of the exposure at (12.5, 30) with the left button.
fn pointer(phase: i32) -> soksak_host::platform::Pointer {
    soksak_host::platform::Pointer {
        pointer: "mouse".into(),
        x: 12.5,
        y: 30.0,
        phase,
        button: 0,
        delta_x: 0.0,
        delta_y: 0.0,
        clicks: 2,
        activate: false,
    }
}

/// A key input of the exposure.
fn key(name: &str, text: Option<&str>, modifiers: u32, down: bool) -> soksak_host::platform::Key {
    soksak_host::platform::Key {
        key: name.into(),
        text: text.map(String::from),
        modifiers,
        down,
    }
}

/// The keystroke of a key event.
fn keystroke(input: gpui::PlatformInput) -> (bool, gpui::Keystroke) {
    match input {
        gpui::PlatformInput::KeyDown(event) => (true, event.keystroke),
        gpui::PlatformInput::KeyUp(event) => (false, event.keystroke),
        other => panic!("a key is no key event: {other:?}"),
    }
}

// contract: gpuikit.input.inputs-are-gpui-platform-inputs
#[test]
fn a_pointer_input_is_the_mouse_event_of_its_phase_at_its_point() {
    let at = gpui::point(gpui::px(12.5), gpui::px(30.0));
    match pointer_input(&pointer(0)) {
        Ok(gpui::PlatformInput::MouseMove(event)) => {
            assert_eq!(event.position, at);
            assert_eq!(event.pressed_button, None);
        }
        other => panic!("a move is {other:?}"),
    }
    match pointer_input(&pointer(1)) {
        Ok(gpui::PlatformInput::MouseDown(event)) => {
            assert_eq!(event.position, at);
            assert_eq!(event.button, gpui::MouseButton::Left);
            assert_eq!(event.click_count, 2);
        }
        other => panic!("a press is {other:?}"),
    }
    match pointer_input(&pointer(2)) {
        Ok(gpui::PlatformInput::MouseMove(event)) => {
            assert_eq!(event.position, at);
            assert_eq!(event.pressed_button, Some(gpui::MouseButton::Left));
        }
        other => panic!("a drag is {other:?}"),
    }
    let mut right = pointer(3);
    right.button = 1;
    match pointer_input(&right) {
        Ok(gpui::PlatformInput::MouseUp(event)) => {
            assert_eq!(event.position, at);
            assert_eq!(event.button, gpui::MouseButton::Right);
            assert_eq!(event.click_count, 2);
        }
        other => panic!("a release is {other:?}"),
    }
    let mut scroll = pointer(4);
    scroll.delta_x = -3.0;
    scroll.delta_y = 40.0;
    match pointer_input(&scroll) {
        Ok(gpui::PlatformInput::Scroll(event)) => {
            assert_eq!(event.position, at);
            match event.delta {
                gpui::ScrollDelta::Pixels(delta) => {
                    assert_eq!(delta, gpui::point(gpui::px(-3.0), gpui::px(40.0)));
                }
                other => panic!("a scroll moves {other:?}"),
            }
        }
        other => panic!("a scroll is {other:?}"),
    }
}

// contract: gpuikit.input.inputs-are-gpui-platform-inputs
#[test]
fn a_pointer_input_of_an_unknown_phase_or_button_is_refused() {
    assert!(pointer_input(&pointer(5)).is_err());
    let mut middle = pointer(1);
    middle.button = 2;
    assert!(pointer_input(&middle).is_err());
}

// contract: gpuikit.input.inputs-are-gpui-platform-inputs
#[test]
fn a_key_is_the_key_event_of_its_gpui_name_with_its_modifiers() {
    let (down, stroke) = keystroke(key_input(&key("ArrowLeft", None, 1 | 8, true)).unwrap());
    assert!(down);
    assert_eq!(stroke.key, "left");
    assert!(stroke.modifiers.shift && stroke.modifiers.platform);
    assert!(!stroke.modifiers.control && !stroke.modifiers.alt);
    assert_eq!(stroke.key_char, None);
    let (down, stroke) = keystroke(key_input(&key("Enter", None, 2 | 4, false)).unwrap());
    assert!(!down);
    assert_eq!(stroke.key, "enter");
    assert!(stroke.modifiers.control && stroke.modifiers.alt);
    for (name, gpui) in [
        ("Tab", "tab"),
        ("Escape", "escape"),
        ("Backspace", "backspace"),
        ("Delete", "delete"),
        ("ArrowRight", "right"),
        ("ArrowUp", "up"),
        ("ArrowDown", "down"),
        ("Home", "home"),
        ("End", "end"),
        ("PageUp", "pageup"),
        ("PageDown", "pagedown"),
    ] {
        let (_, stroke) = keystroke(key_input(&key(name, None, 0, true)).unwrap());
        assert_eq!(stroke.key, gpui);
    }
}

// contract: gpuikit.input.inputs-are-gpui-platform-inputs
#[test]
fn a_key_types_its_text_or_its_character_without_control_or_command() {
    let (_, stroke) = keystroke(key_input(&key("A", None, 1, true)).unwrap());
    assert_eq!(stroke.key, "a");
    assert_eq!(stroke.key_char.as_deref(), Some("A"));
    let (_, stroke) = keystroke(key_input(&key("Space", None, 0, true)).unwrap());
    assert_eq!(stroke.key, "space");
    assert_eq!(stroke.key_char.as_deref(), Some(" "));
    let (_, stroke) = keystroke(key_input(&key("s", None, 8, true)).unwrap());
    assert_eq!(stroke.key_char, None);
    let (_, stroke) = keystroke(key_input(&key("s", None, 2, true)).unwrap());
    assert_eq!(stroke.key_char, None);
    let (_, stroke) = keystroke(key_input(&key("s", Some("ß"), 4, true)).unwrap());
    assert_eq!(stroke.key_char.as_deref(), Some("ß"));
    let (_, stroke) = keystroke(key_input(&key("q", Some(""), 0, true)).unwrap());
    assert_eq!(stroke.key_char.as_deref(), Some("q"));
}

// contract: gpuikit.input.inputs-are-gpui-platform-inputs
#[test]
fn an_unknown_key_name_is_refused_with_its_reason() {
    assert_eq!(
        key_input(&key("F13", None, 0, true)).err().as_deref(),
        Some("unknown key name")
    );
}

// contract: gpuikit.input.inputs-are-gpui-platform-inputs
#[test]
fn the_insert_step_of_a_text_is_the_keystroke_of_its_text_and_a_mark_is_refused() {
    use soksak_host::platform::{TextInput, TextPhase};
    let step = |phase: TextPhase, text: Option<&str>| TextInput {
        phase,
        text: text.map(String::from),
        selection_start: 0,
        selection_length: 0,
        replacement_start: -1,
        replacement_length: 0,
    };
    let stroke = text_keystroke(&step(TextPhase::Insert, Some("한글"))).unwrap();
    assert_eq!(stroke.key, "한글");
    assert_eq!(stroke.key_char.as_deref(), Some("한글"));
    assert_eq!(stroke.modifiers, gpui::Modifiers::default());
    assert!(text_keystroke(&step(TextPhase::Mark, Some("ㅎ"))).is_err());
    assert!(text_keystroke(&step(TextPhase::Unmark, None)).is_err());
    assert!(text_keystroke(&step(TextPhase::Insert, None)).is_err());
}
