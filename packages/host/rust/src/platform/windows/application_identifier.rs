//! The application identifier of the process on Windows. Windows groups the windows of a process on the taskbar, shows its
//! jump list and names the sender of its toasts by the AppUserModelID of the process (Application User Model IDs), so the host
//! sets its application identifier as that ID before a window opens. A program that is not installed as a package shows a
//! toast only under an ID that the current user registered under `HKEY_CURRENT_USER\Software\Classes\AppUserModelId`, so the
//! host writes that key at each start, as the deep link scheme is written at each start.

use std::sync::OnceLock;

use ::windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegSetValueExW,
};
use ::windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use ::windows::core::HSTRING;

/// The name with which Windows shows the application as the sender of its toasts.
pub(super) const DISPLAY_NAME: &str = "soksak";

/// The longest AppUserModelID that Windows accepts.
const MAXIMUM_LENGTH: usize = 128;

/// The identifier that the host set for the process.
static IDENTIFIER: OnceLock<String> = OnceLock::new();

/// Checks that identifier is an AppUserModelID: 1 to 128 characters without a space or a control character.
pub(super) fn check(identifier: &str) -> Result<(), String> {
    let length = identifier.chars().count();
    if length == 0
        || length > MAXIMUM_LENGTH
        || identifier
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "application identifier {identifier:?} is not 1 to {MAXIMUM_LENGTH} characters without a space or a control character"
        ));
    }
    Ok(())
}

/// The registry key of the current user that registers identifier for toasts.
pub(super) fn registration_key(identifier: &str) -> String {
    format!("Software\\Classes\\AppUserModelId\\{identifier}")
}

/// Writes the display name of identifier under its registration key of the current user.
pub(super) fn register(identifier: &str) -> Result<(), String> {
    let path = registration_key(identifier);
    let mut key = HKEY::default();
    // SAFETY: the path lives during the call and key receives one open key.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path.as_str()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    }
    // silent: ok turns the status of RegCreateKeyExW into the Result reported on the next line
    .ok()
    .map_err(|error| format!("registry key {path}: {error}"))?;
    let value: Vec<u8> = DISPLAY_NAME
        .encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    // SAFETY: the key is open for writing, and the name and the bytes live during the call.
    let written = unsafe {
        RegSetValueExW(
            key,
            &HSTRING::from("DisplayName"),
            None,
            REG_SZ,
            Some(&value),
        )
    }
    // silent: ok turns the status of RegSetValueExW into the Result reported on the next line
    .ok()
    .map_err(|error| format!("registry value {path}\\DisplayName: {error}"));
    // SAFETY: the key was opened above and is closed once.
    let closed = unsafe { RegCloseKey(key) }
        // silent: ok turns the status of RegCloseKey into the Result reported on the next line
        .ok()
        .map_err(|error| format!("registry key {path}: close: {error}"));
    written.and(closed)
}

/// Sets identifier as the AppUserModelID of the process and registers it for toasts. A second call with another identifier is
/// refused, because the windows, the jump list and the toasts of one process have one identifier.
pub fn set(identifier: &str) -> Result<(), String> {
    check(identifier)?;
    if let Some(set) = IDENTIFIER.get() {
        return if set == identifier {
            Ok(())
        } else {
            Err(format!(
                "the application identifier is {set:?} and cannot become {identifier:?}"
            ))
        };
    }
    register(identifier)?;
    // SAFETY: the identifier lives during the call, which copies it.
    unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(identifier)) }
        .map_err(|error| format!("SetCurrentProcessExplicitAppUserModelID: {error}"))?;
    IDENTIFIER.set(identifier.to_string()).map_err(|_| {
        "the application identifier was set by another call during this call".to_string()
    })
}

/// The identifier that the host set, or an error that names the operation that needs it.
pub(super) fn get(operation: &str) -> Result<&'static str, String> {
    IDENTIFIER.get().map(String::as_str).ok_or_else(|| {
        format!("{operation} needs the application identifier, which the host has not set")
    })
}

#[cfg(test)]
#[path = "application_identifier_test.rs"]
mod tests;
