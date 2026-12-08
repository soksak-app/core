//! The user variable Path of Windows, the value Path of HKCU\Environment, which the user PATH registration edits in place of startup
//! files and links (docs/spec/cli.md#user-path-registration).

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, LPARAM, WIN32_ERROR, WPARAM,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::PCWSTR;

use super::super::{UserPathValue, UserPathVariable};

/// The time that the announcement of a change waits for each top-level window, in milliseconds.
const ANNOUNCE_MILLIS: u32 = 5000;

/// The text as a string of UTF-16 units that ends with a zero unit.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The error of an operation on the registry item `item`, with the text of the error of the system.
fn registry_error(item: &str, code: WIN32_ERROR) -> String {
    format!(
        "{item}: {}",
        crate::platform::system_error_text(code.0 as i32)
    )
}

/// The value Path of HKCU\Environment.
pub(super) struct UserPath;

impl UserPathVariable for UserPath {
    /// The separator of the lists of folders of Windows.
    fn separator(&self) -> char {
        ';'
    }

    /// Reads the value without expanding its references; a missing key or value is absent.
    fn read(&self) -> Result<Option<UserPathValue>, String> {
        let name = wide("Environment");
        let mut key = HKEY::default();
        // SAFETY: name ends with a zero unit, and key receives the handle.
        let code = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(name.as_ptr()),
                None,
                KEY_QUERY_VALUE,
                &mut key,
            )
        };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if code != ERROR_SUCCESS {
            return Err(registry_error(r"HKCU\Environment", code));
        }
        let read = query_path(key);
        // SAFETY: key is the key that this function opened.
        let closed = unsafe { RegCloseKey(key) };
        let value = read?;
        if closed != ERROR_SUCCESS {
            return Err(registry_error(r"HKCU\Environment", closed));
        }
        Ok(value)
    }

    /// Stores the value as REG_EXPAND_SZ or REG_SZ and announces the change with WM_SETTINGCHANGE "Environment", so Explorer
    /// rebuilds its environment from the registry.
    fn write(&self, value: &UserPathValue) -> Result<(), String> {
        let name = wide("Environment");
        let mut key = HKEY::default();
        // SAFETY: name ends with a zero unit, and key receives the handle.
        let code = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(name.as_ptr()),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(registry_error(r"HKCU\Environment", code));
        }
        let kind = if value.expands { REG_EXPAND_SZ } else { REG_SZ };
        let path = wide("Path");
        let data: Vec<u8> = wide(&value.text)
            .iter()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        // SAFETY: path ends with a zero unit, and data holds the units of the value with its zero unit.
        let stored = unsafe { RegSetValueExW(key, PCWSTR(path.as_ptr()), None, kind, Some(&data)) };
        // SAFETY: key is the key that this function opened.
        let closed = unsafe { RegCloseKey(key) };
        if stored != ERROR_SUCCESS {
            return Err(registry_error(r"HKCU\Environment\Path", stored));
        }
        if closed != ERROR_SUCCESS {
            return Err(registry_error(r"HKCU\Environment", closed));
        }
        announce_environment()
    }
}

/// The value Path of the open key, or None when the key has no such value. A value of another type than a string is an error.
fn query_path(key: HKEY) -> Result<Option<UserPathValue>, String> {
    let name = wide("Path");
    let mut kind = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    // SAFETY: the call writes only the type and the size of the value.
    let code = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(registry_error(r"HKCU\Environment\Path", code));
    }
    if kind != REG_SZ && kind != REG_EXPAND_SZ {
        return Err(format!(
            r"HKCU\Environment\Path: expected a string value, found type {}",
            kind.0
        ));
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: data holds size bytes, which the call fills.
    let code = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if code != ERROR_SUCCESS {
        return Err(registry_error(r"HKCU\Environment\Path", code));
    }
    let units: Vec<u16> = data[..size as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let text = String::from_utf16(&units)
        .map_err(|_| r"HKCU\Environment\Path is not valid UTF-16".to_string())?;
    Ok(Some(UserPathValue {
        // A string value of the registry ends with its zero unit, which is no part of the text.
        text: text.trim_end_matches('\0').to_string(),
        expands: kind == REG_EXPAND_SZ,
    }))
}

/// Sends WM_SETTINGCHANGE with "Environment" to every top-level window and waits at most 5 s for each, ending at a window that does
/// not answer.
fn announce_environment() -> Result<(), String> {
    let parameter = wide("Environment");
    let mut result = 0usize;
    // SAFETY: parameter ends with a zero unit and lives for the call, and result receives the answer.
    let sent = unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(parameter.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            ANNOUNCE_MILLIS,
            Some(&mut result),
        )
    };
    if sent.0 == 0 {
        return Err(format!(
            "announce the change of the environment: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
