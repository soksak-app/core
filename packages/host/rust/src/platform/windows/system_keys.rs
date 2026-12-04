//! The keys of `input.key` in the foreground window of the application go through SendInput, the input of the system, as the
//! keyboard of a person sends them: a key with a physical key is its scan code, which the keyboard layout and the input method of the
//! focus translate, and a text that no physical key types is its UTF-16 units as KEYEVENTF_UNICODE, which the system delivers as
//! VK_PACKET characters. The system delivers both to the focus of the foreground window, so a key of another window of an active
//! application is refused, as on macOS, and a window of an application that is not active takes its keys through the DevTools
//! protocol (input.rs).

use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, SendInput, VIRTUAL_KEY,
};
use ::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::platform::Handle;
use crate::platform::devtools_input::{COMMAND, CONTROL, NAMED_KEYS, OPTION, SHIFT, character_key};

/// KEYEVENTF_EXTENDEDKEY.
pub const KEY_EXTENDED: u32 = 0x0001;
/// KEYEVENTF_KEYUP.
pub const KEY_UP: u32 = 0x0002;
/// KEYEVENTF_UNICODE.
pub const KEY_UNICODE: u32 = 0x0004;
/// KEYEVENTF_SCANCODE.
pub const KEY_SCAN_CODE: u32 = 0x0008;

/// The reason of a key to a window while another window of the application is the foreground window.
pub const NOT_KEY_WINDOW_REASON: &str = "another window is the key window";

/// One keyboard input: the scan code of a physical key with its flags, or one UTF-16 unit of a text with KEYEVENTF_UNICODE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub scan: u16,
    pub flags: u32,
}

/// The scan code of set 1 of a key of the keyboard, and whether it has the E0 prefix of the extended keys.
#[derive(Clone, Copy)]
struct PhysicalKey {
    scan: u16,
    extended: bool,
}

/// The physical keys of the named keys of `input.key` and of the letters and digits, at their places of a keyboard of 101 keys; the
/// keyboard layout of the system gives each its character.
fn scan_code(place: &str) -> Option<PhysicalKey> {
    let (scan, extended) = match place {
        "Enter" => (0x1C, false),
        "Tab" => (0x0F, false),
        "Escape" => (0x01, false),
        "Backspace" => (0x0E, false),
        "Delete" => (0x53, true),
        "Space" => (0x39, false),
        "ArrowLeft" => (0x4B, true),
        "ArrowUp" => (0x48, true),
        "ArrowRight" => (0x4D, true),
        "ArrowDown" => (0x50, true),
        "Home" => (0x47, true),
        "End" => (0x4F, true),
        "PageUp" => (0x49, true),
        "PageDown" => (0x51, true),
        "Q" => (0x10, false),
        "W" => (0x11, false),
        "E" => (0x12, false),
        "R" => (0x13, false),
        "T" => (0x14, false),
        "Y" => (0x15, false),
        "U" => (0x16, false),
        "I" => (0x17, false),
        "O" => (0x18, false),
        "P" => (0x19, false),
        "A" => (0x1E, false),
        "S" => (0x1F, false),
        "D" => (0x20, false),
        "F" => (0x21, false),
        "G" => (0x22, false),
        "H" => (0x23, false),
        "J" => (0x24, false),
        "K" => (0x25, false),
        "L" => (0x26, false),
        "Z" => (0x2C, false),
        "X" => (0x2D, false),
        "C" => (0x2E, false),
        "V" => (0x2F, false),
        "B" => (0x30, false),
        "N" => (0x31, false),
        "M" => (0x32, false),
        "1" => (0x02, false),
        "2" => (0x03, false),
        "3" => (0x04, false),
        "4" => (0x05, false),
        "5" => (0x06, false),
        "6" => (0x07, false),
        "7" => (0x08, false),
        "8" => (0x09, false),
        "9" => (0x0A, false),
        "0" => (0x0B, false),
        _ => return None,
    };
    Some(PhysicalKey { scan, extended })
}

/// The physical keys of the modifiers of `input.key` with their bits: Shift, Control, Alt for Option and the left Windows key for
/// Command.
const MODIFIER_KEYS: [(u32, PhysicalKey); 4] = [
    (
        SHIFT,
        PhysicalKey {
            scan: 0x2A,
            extended: false,
        },
    ),
    (
        CONTROL,
        PhysicalKey {
            scan: 0x1D,
            extended: false,
        },
    ),
    (
        OPTION,
        PhysicalKey {
            scan: 0x38,
            extended: false,
        },
    ),
    (
        COMMAND,
        PhysicalKey {
            scan: 0x5B,
            extended: true,
        },
    ),
];

impl PhysicalKey {
    /// The down or the up of the key.
    fn press(self, down: bool) -> KeyEvent {
        let mut flags = KEY_SCAN_CODE;
        if self.extended {
            flags |= KEY_EXTENDED;
        }
        if !down {
            flags |= KEY_UP;
        }
        KeyEvent {
            scan: self.scan,
            flags,
        }
    }
}

/// The physical key of the key name and the text that it types on a keyboard layout of the United States with modifiers, or None
/// for a name that has no physical key.
fn physical_of(name: &str, modifiers: u32) -> Option<(PhysicalKey, String)> {
    if let Some(named) = NAMED_KEYS.get(name) {
        return Some((scan_code(name)?, named.text.clone()));
    }
    let found = character_key(name)?;
    let (code, _) = found.code?;
    let place = &code[code.len() - 1..];
    let key = scan_code(place)?;
    let shifted = modifiers & SHIFT != 0;
    let types = if code == format!("Key{place}") {
        if shifted {
            place.to_string()
        } else {
            place.to_lowercase()
        }
    } else if shifted {
        // A digit with Shift types the symbol of the layout above it, which no text names here.
        String::new()
    } else {
        place.to_string()
    };
    Some((key, types))
}

/// The keyboard inputs of a key of `input.key`. A key with a physical key goes as its scan code when it has no text or its text is
/// the text that the key types with its modifiers: a down presses the modifiers before the key, and an up releases the key before
/// the modifiers. Any other text, and the character of a key without a physical key, goes as its UTF-16 units, which no modifier
/// changes. A name that is neither a named key nor one character is refused.
pub fn system_keys(
    name: &str,
    text: &str,
    modifiers: u32,
    down: bool,
) -> Result<Vec<KeyEvent>, String> {
    if let Some((key, types)) = physical_of(name, modifiers)
        && (text.is_empty() || text == types)
    {
        let held = MODIFIER_KEYS
            .iter()
            .filter(|(bit, _)| modifiers & bit != 0)
            .map(|(_, modifier)| *modifier);
        return Ok(if down {
            held.map(|modifier| modifier.press(true))
                .chain([key.press(true)])
                .collect()
        } else {
            [key.press(false)]
                .into_iter()
                .chain(held.rev().map(|modifier| modifier.press(false)))
                .collect()
        });
    }
    let typed = if text.is_empty() {
        let found = NAMED_KEYS
            .get(name)
            .cloned()
            .or_else(|| character_key(name))
            .ok_or_else(|| "unknown key name".to_string())?;
        if found.text.is_empty() {
            return Err("unknown key name".into());
        }
        found.text
    } else {
        text.to_string()
    };
    let flags = if down {
        KEY_UNICODE
    } else {
        KEY_UNICODE | KEY_UP
    };
    Ok(typed
        .encode_utf16()
        .map(|unit| KeyEvent { scan: unit, flags })
        .collect())
}

/// How a key of `input.key` is delivered to a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRoute {
    /// Through the system: the window is the foreground window.
    System,
    /// Refused: another window of the application is the foreground window.
    Refused,
    /// Through the DevTools protocol: the application is not active.
    Protocol,
}

/// The route of a key to window, with the foreground window and whether that window belongs to this process.
pub fn route_key(window: Handle, foreground: Handle, foreground_ours: bool) -> KeyRoute {
    if foreground == window {
        KeyRoute::System
    } else if foreground_ours {
        KeyRoute::Refused
    } else {
        KeyRoute::Protocol
    }
}

/// Reads the foreground window and the route of a key to window. Call it on the UI thread.
pub fn foreground_key_route(window: Handle) -> KeyRoute {
    let foreground = unsafe { GetForegroundWindow() };
    let mut process = 0u32;
    // A window that is gone has no process, which leaves 0.
    if !foreground.is_invalid() {
        unsafe { GetWindowThreadProcessId(foreground, Some(&mut process)) };
    }
    route_key(
        window,
        foreground.0 as Handle,
        !foreground.is_invalid() && process == unsafe { GetCurrentProcessId() },
    )
}

/// Gives the keyboard inputs to the system, which puts them in its input stream.
pub fn send_keys(events: &[KeyEvent]) -> Result<(), String> {
    if events.is_empty() {
        return Ok(());
    }
    let inputs: Vec<INPUT> = events
        .iter()
        .map(|event| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: event.scan,
                    dwFlags: KEYBD_EVENT_FLAGS(event.flags),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        })
        .collect();
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        // The system refuses the input of a process whose integrity is below that of the foreground window (UIPI) without a reason.
        return Err(format!(
            "SendInput inserted {sent} of the {} keyboard inputs: {}",
            inputs.len(),
            ::windows::core::Error::from_thread()
        ));
    }
    Ok(())
}
