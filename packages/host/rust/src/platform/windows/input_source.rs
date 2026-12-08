//! Reads and selects the keyboard input source through the input profiles of TSF, the input method framework of Windows: the profile
//! manager (ITfInputProcessorProfileMgr) gives the active keyboard profile and activates a profile for the session, as the language
//! switch of the taskbar does, and the profile activation sink of the UI thread (activity_observers.rs) reports the profile that the
//! thread adopted. An input method starts in the mode that it last had, so a selection of korean or japanese also opens the input
//! method of the focus of the foreground window of the application in its native mode, through the default IME window of that
//! focus, which answers WM_IME_CONTROL for another process as well. It is included only in diagnostic builds.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use ::windows::Win32::Foundation::{LPARAM, WPARAM};
use ::windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use ::windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use ::windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD, ITfInputProcessorProfileMgr,
    TF_INPUTPROCESSORPROFILE,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, SendMessageW,
};
use ::windows::core::GUID;

use super::activity_observers::{
    PROFILE_ACTIVATED, PROFILE_TYPE_KEYBOARD_LAYOUT, profile_identifier,
};
use crate::platform::InputSourceEnd;

/// TF_PROFILETYPE_INPUTPROCESSOR.
pub const PROFILE_TYPE_INPUT_PROCESSOR: u32 = 1;
/// TF_IPPMF_FORSESSION and TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE.
const PROFILE_FOR_SESSION: u32 = 0x2000_0000;
const PROFILE_ANY_LANGUAGE: u32 = 0x4;
/// WM_IME_CONTROL with IMC_SETCONVERSIONMODE and IMC_SETOPENSTATUS.
const WM_IME_CONTROL: u32 = 0x0283;
const IMC_SET_CONVERSION: usize = 0x0002;
const IMC_SET_OPEN_STATUS: usize = 0x0006;
/// IME_CMODE_NATIVE (Hangul for Korean and kana for Japanese), IME_CMODE_FULLSHAPE and IME_CMODE_ROMAN.
const CONVERSION_NATIVE: isize = 0x0001;
const CONVERSION_FULL_SHAPE: isize = 0x0008;
const CONVERSION_ROMAN: isize = 0x0010;

/// The input source of a role: its profile and the conversion mode that its input method composes in, 0 for a keyboard layout, which
/// has no input method.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceRole {
    pub name: &'static str,
    pub identifier: &'static str,
    pub conversion: isize,
}

/// The input sources of the roles of diagnostics.input.source: the keyboard layout of the United States, the Microsoft IME of
/// Korean, whose default layout is the 2-set layout, in Hangul mode, and the Microsoft IME of Japanese in hiragana mode with romaji
/// input.
pub const SOURCE_ROLES: [SourceRole; 3] = [
    SourceRole {
        name: "latin",
        identifier: "layout:0409:04090409",
        conversion: 0,
    },
    SourceRole {
        name: "korean",
        identifier: "tip:0412:A028AE76-01B1-46C2-99C4-ACD9858AE02F:B5FE1F02-D5F2-4445-9C03-C568F23C99A1",
        conversion: CONVERSION_NATIVE,
    },
    SourceRole {
        name: "japanese",
        identifier: "tip:0411:03B5835F-F03C-411B-9CE2-AA23E1171E36:A76C93D9-5523-4E90-AAFA-4DB112F9AC76",
        conversion: CONVERSION_NATIVE | CONVERSION_FULL_SHAPE | CONVERSION_ROMAN,
    },
];

/// The input source of the role name.
pub fn role_of(name: &str) -> Option<SourceRole> {
    SOURCE_ROLES.into_iter().find(|role| role.name == name)
}

/// The role whose input source has identifier.
pub fn role_of_identifier(identifier: &str) -> Option<SourceRole> {
    SOURCE_ROLES
        .into_iter()
        .find(|role| role.identifier == identifier)
}

/// The profile of an identifier: its type, its language, its class, its profile and its keyboard layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceProfile {
    pub kind: u32,
    pub language: u16,
    pub class: GUID,
    pub profile: GUID,
    pub layout: usize,
}

/// Reads a GUID in the digits of guid_text.
fn parse_guid(text: &str) -> Option<GUID> {
    let parts: Vec<&str> = text.split('-').collect();
    let lengths = [8, 4, 4, 4, 12];
    if parts.len() != 5
        || parts.iter().zip(lengths).any(|(part, length)| {
            part.len() != length || !part.bytes().all(|b| b.is_ascii_hexdigit())
        })
    {
        return None;
    }
    // default: the parts were checked as hexadecimal digits of their lengths, so a part that does not parse is no GUID.
    let tail = u64::from_str_radix(&format!("{}{}", parts[3], parts[4]), 16).ok()?;
    Some(GUID {
        // default: the parts were checked as hexadecimal digits of their lengths, so a part that does not parse is no GUID.
        data1: u32::from_str_radix(parts[0], 16).ok()?,
        // default: the parts were checked as hexadecimal digits of their lengths, so a part that does not parse is no GUID.
        data2: u16::from_str_radix(parts[1], 16).ok()?,
        // default: the parts were checked as hexadecimal digits of their lengths, so a part that does not parse is no GUID.
        data3: u16::from_str_radix(parts[2], 16).ok()?,
        data4: tail.to_be_bytes(),
    })
}

/// Reads the profile of an identifier that profile_identifier wrote.
pub fn parse_identifier(identifier: &str) -> Result<SourceProfile, String> {
    let refused = || format!("{identifier:?} is no input profile of windows");
    let hex = |text: &str, digits: usize| {
        (text.len() == digits && text.bytes().all(|b| b.is_ascii_hexdigit()))
            // default: a text that is no hexadecimal number of its digits is no part of a profile, which the caller refuses.
            .then(|| u32::from_str_radix(text, 16).ok())
            .flatten()
    };
    let parts: Vec<&str> = identifier.split(':').collect();
    match parts.as_slice() {
        ["layout", language, layout] => Ok(SourceProfile {
            kind: PROFILE_TYPE_KEYBOARD_LAYOUT,
            language: hex(language, 4).ok_or_else(refused)? as u16,
            class: GUID::zeroed(),
            profile: GUID::zeroed(),
            layout: hex(layout, 8).ok_or_else(refused)? as usize,
        }),
        ["tip", language, class, profile] => Ok(SourceProfile {
            kind: PROFILE_TYPE_INPUT_PROCESSOR,
            language: hex(language, 4).ok_or_else(refused)? as u16,
            class: parse_guid(class).ok_or_else(refused)?,
            profile: parse_guid(profile).ok_or_else(refused)?,
            layout: 0,
        }),
        _ => Err(refused()),
    }
}

/// The profile manager of TSF. Call it on the UI thread.
fn profile_manager() -> Result<ITfInputProcessorProfileMgr, String> {
    unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| format!("CoCreateInstance of the TSF profile manager: {e}"))
}

/// The identifier of the active keyboard profile of the UI thread.
fn active_identifier() -> Result<String, String> {
    let mut active = TF_INPUTPROCESSORPROFILE::default();
    unsafe { profile_manager()?.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active) }
        .map_err(|e| format!("GetActiveProfile of the keyboard: {e}"))?;
    Ok(profile_identifier(
        active.dwProfileType,
        active.langid,
        &active.clsid,
        &active.guidProfile,
        active.hkl.0 as usize,
    ))
}

/// The role of the active keyboard profile, None for a profile without a role, and its identifier. Call it on the UI thread.
pub fn input_source() -> Result<(Option<String>, String), String> {
    let identifier = active_identifier()?;
    Ok((
        role_of_identifier(&identifier).map(|role| role.name.to_string()),
        identifier,
    ))
}

/// A selection that waits for the profile activation sink to report its profile.
struct SourceWait {
    id: u64,
    identifier: String,
    conversion: isize,
    adopted: Box<dyn Fn(Result<(), String>)>,
}

thread_local! {
    /// The selections that wait. Only the UI thread reads and changes them.
    static SOURCE_WAITS: RefCell<Vec<SourceWait>> = const { RefCell::new(Vec::new()) };
    /// The number of the last selection that waited.
    static LAST_WAIT: Cell<u64> = const { Cell::new(0) };
}

/// Answers the selections that wait for identifier, which the UI thread adopted.
fn profile_adopted(identifier: &str) {
    let answered: Vec<SourceWait> = SOURCE_WAITS.with_borrow_mut(|waits| {
        let (answered, kept) = waits
            .drain(..)
            .partition(|wait| wait.identifier == identifier);
        *waits = kept;
        answered
    });
    for wait in answered {
        (wait.adopted)(open_input_method(wait.conversion));
    }
}

/// Opens the input method of the focus of the foreground window of the application in conversion, through the default IME window of
/// that focus. A keyboard layout (conversion 0) and an application without the foreground have no input method to open: the
/// selection then completes with the global selection.
fn open_input_method(conversion: isize) -> Result<(), String> {
    if conversion == 0 {
        return Ok(());
    }
    let foreground = unsafe { GetForegroundWindow() };
    let mut process = 0u32;
    let thread = unsafe { GetWindowThreadProcessId(foreground, Some(&mut process)) };
    if foreground.is_invalid() || thread == 0 || process != unsafe { GetCurrentProcessId() } {
        return Ok(());
    }
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetGUIThreadInfo(thread, &mut info) }.map_err(|e| {
        format!(
            "the focus of the foreground window {:#x}: {e}",
            foreground.0 as usize
        )
    })?;
    if info.hwndFocus.is_invalid() {
        return Ok(());
    }
    let window = unsafe { ImmGetDefaultIMEWnd(info.hwndFocus) };
    if window.is_invalid() {
        return Err(format!(
            "the default IME window of the focus {:#x}: {}",
            info.hwndFocus.0 as usize,
            ::windows::core::Error::from_thread()
        ));
    }
    // An input method answers IMC_SETOPENSTATUS and IMC_SETCONVERSIONMODE of WM_IME_CONTROL with 0 when it made the change, also
    // for the value that it already has, and with another value when it refused it.
    let order = |command: usize, name: &str, value: isize| {
        let answer = unsafe {
            SendMessageW(
                window,
                WM_IME_CONTROL,
                Some(WPARAM(command)),
                Some(LPARAM(value)),
            )
        };
        if answer.0 != 0 {
            return Err(format!(
                "the input method of the focus {:#x} refused {name} {value:#x}: it answered {}",
                info.hwndFocus.0 as usize, answer.0
            ));
        }
        Ok(())
    };
    order(IMC_SET_OPEN_STATUS, "IMC_SETOPENSTATUS", 1)?;
    order(IMC_SET_CONVERSION, "IMC_SETCONVERSIONMODE", conversion)
}

/// Removes the wait of id, while it still waits.
fn drop_wait(id: u64) -> Option<SourceWait> {
    SOURCE_WAITS.with_borrow_mut(|waits| {
        let index = waits.iter().position(|wait| wait.id == id)?;
        Some(waits.remove(index))
    })
}

/// Activates the profile of identifier for the session and answers adopted when the UI thread adopted it. Call it on the UI thread.
fn select_source(
    identifier: &str,
    conversion: isize,
    adopted: Box<dyn Fn(Result<(), String>)>,
) -> InputSourceEnd {
    let profile = match parse_identifier(identifier) {
        Ok(profile) => profile,
        Err(failure) => {
            adopted(Err(failure));
            return Box::new(|_| {});
        }
    };
    match active_identifier() {
        Err(failure) => {
            adopted(Err(failure));
            return Box::new(|_| {});
        }
        Ok(current) if current == identifier => {
            adopted(open_input_method(conversion));
            return Box::new(|_| {});
        }
        Ok(_) => {}
    }
    PROFILE_ACTIVATED.set(Some(profile_adopted));
    let id = LAST_WAIT.get() + 1;
    LAST_WAIT.set(id);
    // The sink may report the activation inside ActivateProfile, so the wait is registered before the call.
    SOURCE_WAITS.with_borrow_mut(|waits| {
        waits.push(SourceWait {
            id,
            identifier: identifier.to_string(),
            conversion,
            adopted,
        })
    });
    let activated = profile_manager().and_then(|manager| {
        unsafe {
            manager.ActivateProfile(
                profile.kind,
                profile.language,
                &profile.class,
                &profile.profile,
                HKL(profile.layout as *mut c_void),
                PROFILE_FOR_SESSION | PROFILE_ANY_LANGUAGE,
            )
        }
        .map_err(|e| format!("ActivateProfile of {identifier}: {e}"))
    });
    if let Err(failure) = activated {
        if let Some(wait) = drop_wait(id) {
            (wait.adopted)(Err(failure));
        }
        return Box::new(|_| {});
    }
    let wanted = identifier.to_string();
    Box::new(move |reason: &str| {
        let Some(wait) = drop_wait(id) else {
            return;
        };
        // default: a failed read of the held source is named in its place
        let held = active_identifier().unwrap_or_else(|failure| failure);
        (wait.adopted)(Err(format!(
            "the key view's text input context holds {held}, not {wanted}, before {reason}"
        )));
    })
}

/// Selects the input source of role and answers adopted when the UI thread adopted it. Call it on the UI thread.
pub fn select_input_source(role: &str, adopted: Box<dyn Fn(Result<(), String>)>) -> InputSourceEnd {
    match role_of(role) {
        Some(source) => select_source(source.identifier, source.conversion, adopted),
        None => {
            adopted(Err(format!(
                "the input source role {role:?} has no input source on windows"
            )));
            Box::new(|_| {})
        }
    }
}

/// Selects the input source whose identifier is source, with the conversion mode of its role, and answers adopted as
/// select_input_source does. Call it on the UI thread.
pub fn restore_input_source(
    source: &str,
    adopted: Box<dyn Fn(Result<(), String>)>,
) -> InputSourceEnd {
    if source.is_empty() {
        adopted(Err("input source identifier is empty".into()));
        return Box::new(|_| {});
    }
    // default: a source without a role has no input method to open
    let conversion = role_of_identifier(source).map_or(0, |role| role.conversion);
    select_source(source, conversion, adopted)
}
