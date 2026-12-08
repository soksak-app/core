//! The keyboard inputs of `input.key` through the system: the scan code of a physical key with its modifiers around it, the
//! UTF-16 units of a text that no physical key types, and the route of a key by the foreground window.

use super::system_keys::{
    KEY_EXTENDED, KEY_SCAN_CODE, KEY_UNICODE, KEY_UP, KeyEvent, KeyRoute, route_key, system_keys,
};
use crate::platform::devtools_input::{COMMAND, CONTROL, SHIFT};

const fn event(scan: u16, flags: u32) -> KeyEvent {
    KeyEvent { scan, flags }
}

// contract: platform.windows.input.key-of-the-foreground-window-goes-through-the-system
#[test]
fn a_key_of_a_person_goes_as_its_scan_code_with_its_modifiers_around_it() {
    assert_eq!(
        system_keys("a", "", CONTROL | SHIFT, true),
        Ok(vec![
            event(0x2A, KEY_SCAN_CODE),
            event(0x1D, KEY_SCAN_CODE),
            event(0x1E, KEY_SCAN_CODE)
        ])
    );
    assert_eq!(
        system_keys("a", "", CONTROL | SHIFT, false),
        Ok(vec![
            event(0x1E, KEY_SCAN_CODE | KEY_UP),
            event(0x1D, KEY_SCAN_CODE | KEY_UP),
            event(0x2A, KEY_SCAN_CODE | KEY_UP)
        ])
    );
    assert_eq!(
        system_keys("ArrowLeft", "", COMMAND, true),
        Ok(vec![
            event(0x5B, KEY_SCAN_CODE | KEY_EXTENDED),
            event(0x4B, KEY_SCAN_CODE | KEY_EXTENDED)
        ])
    );
}

// contract: platform.windows.input.key-of-the-foreground-window-goes-through-the-system
#[test]
fn a_key_whose_text_its_key_types_goes_as_its_scan_code_so_the_input_method_composes_it() {
    for (name, text, modifiers, scan) in [
        ("r", "r", 0, 0x13),
        ("R", "R", SHIFT, 0x13),
        ("k", "", 0, 0x25),
        ("7", "7", 0, 0x08),
        ("Enter", "\r", 0, 0x1C),
        ("Space", " ", 0, 0x39),
    ] {
        let events = system_keys(name, text, modifiers, true).unwrap();
        let last = events.last().unwrap();
        assert!(
            last.scan == scan && last.flags & KEY_SCAN_CODE != 0,
            "{name:?} with text {text:?} gave {events:?}, want the scan code {scan:#x}"
        );
    }
}

// contract: platform.windows.input.key-of-the-foreground-window-goes-through-the-system
#[test]
fn a_text_that_no_physical_key_types_goes_as_its_unicode_units() {
    for (name, text, modifiers, units) in [
        ("a", "가", 0, vec![0xAC00]),
        ("r", "R", 0, vec![u16::from(b'R')]),
        ("1", "!", SHIFT, vec![u16::from(b'!')]),
        (".", "", 0, vec![u16::from(b'.')]),
        ("😀", "", 0, vec![0xD83D, 0xDE00]),
    ] {
        for down in [true, false] {
            let flags = if down {
                KEY_UNICODE
            } else {
                KEY_UNICODE | KEY_UP
            };
            let want: Vec<KeyEvent> = units.iter().map(|unit| event(*unit, flags)).collect();
            assert_eq!(
                system_keys(name, text, modifiers, down),
                Ok(want),
                "{name:?} with text {text:?} down {down}"
            );
        }
    }
}

// contract: platform.windows.input.system-key-name-must-name-a-key
#[test]
fn a_key_name_that_is_no_key_is_refused() {
    assert_eq!(
        system_keys("NotAKey", "", 0, true),
        Err("unknown key name".to_string())
    );
}

// contract: platform.windows.input.key-route-follows-the-foreground-window
#[test]
fn a_key_goes_through_the_system_only_to_the_foreground_window() {
    assert_eq!(route_key(5, 5, true), KeyRoute::System);
    assert_eq!(route_key(5, 6, true), KeyRoute::Refused);
    assert_eq!(route_key(5, 6, false), KeyRoute::Protocol);
    assert_eq!(route_key(5, 0, false), KeyRoute::Protocol);
}

// contract: platform.windows.input.send-input-has-the-layout-of-the-system
#[test]
fn the_keyboard_input_has_the_layout_of_input() {
    use ::windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, KEYBDINPUT};
    assert_eq!(std::mem::size_of::<INPUT>(), 40);
    assert_eq!(std::mem::offset_of!(INPUT, Anonymous), 8);
    assert_eq!(std::mem::offset_of!(KEYBDINPUT, dwExtraInfo), 16);
}
