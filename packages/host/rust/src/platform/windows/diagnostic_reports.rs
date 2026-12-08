use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW,
    RegOpenKeyExW,
};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::PCWSTR;

/// The key of the settings of the local dumps of Windows Error Reporting.
const LOCAL_DUMPS: &str = r"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";

/// The folder in which Windows Error Reporting writes the dump of a crashed process of the application, as its settings under
/// HKEY_LOCAL_MACHINE name it.
pub fn directory() -> Result<PathBuf, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("the crash report folder: {error}"))?;
    let name = executable
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            format!(
                "the crash report folder: {} has no name",
                executable.display()
            )
        })?;
    dump_folder(HKEY_LOCAL_MACHINE, LOCAL_DUMPS, name)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Reads the folder of the local dumps of the executable from the key `path` under `root`: the value DumpFolder of the subkey of the
/// executable, else that of the key, else the folder `%LOCALAPPDATA%\CrashDumps` that Windows Error Reporting takes when the key names
/// none. Without the key Windows Error Reporting writes no local dump, so the folder is unknown and an error.
pub(super) fn dump_folder(root: HKEY, path: &str, executable: &str) -> Result<PathBuf, String> {
    let mut key = HKEY::default();
    let name = wide(path);
    // SAFETY: name is a NUL-terminated key path, and key receives the open key.
    let opened =
        unsafe { RegOpenKeyExW(root, PCWSTR(name.as_ptr()), None, KEY_QUERY_VALUE, &mut key) };
    if opened == ERROR_FILE_NOT_FOUND {
        return Err(format!(
            "Windows Error Reporting writes no local dumps: the key {path} does not exist"
        ));
    }
    if opened.is_err() {
        return Err(format!(
            "the crash report folder: {path}: {}",
            std::io::Error::from_raw_os_error(opened.0 as i32)
        ));
    }
    // SAFETY: the key was just opened and is closed once.
    let closed = unsafe { RegCloseKey(key) };
    if closed.is_err() {
        return Err(format!(
            "the crash report folder: {path}: close: {}",
            std::io::Error::from_raw_os_error(closed.0 as i32)
        ));
    }
    for subkey in [format!(r"{path}\{executable}"), path.to_string()] {
        if let Some(folder) = folder_value(root, &subkey)? {
            return Ok(folder);
        }
    }
    // SAFETY: the function returns a string that CoTaskMemFree releases.
    let local = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }
        .map_err(|error| {
            format!("the crash report folder: the local application data folder: {error}")
        })?;
    // SAFETY: the function wrote a NUL-terminated string.
    let text = unsafe { local.to_string() };
    // SAFETY: the string was allocated by the task allocator and is released once.
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(local.0.cast())) };
    let local = text.map_err(|error| {
        format!("the crash report folder: the local application data folder: {error}")
    })?;
    Ok(PathBuf::from(local).join("CrashDumps"))
}

/// The value DumpFolder of the key `path` under `root` with its environment variables expanded. A key or a value that does not
/// exist names no folder.
fn folder_value(root: HKEY, path: &str) -> Result<Option<PathBuf>, String> {
    let fail = |error: WIN32_ERROR| {
        format!(
            r"the crash report folder: {path}\DumpFolder: {}",
            std::io::Error::from_raw_os_error(error.0 as i32)
        )
    };
    let key = wide(path);
    let value = wide("DumpFolder");
    let mut length = 0u32;
    // SAFETY: both names are NUL-terminated, and length receives the size of the value in bytes.
    let sized = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut length),
        )
    };
    if sized == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if sized.is_err() {
        return Err(fail(sized));
    }
    let mut buffer = vec![0u16; (length as usize).div_ceil(2)];
    // SAFETY: the buffer holds length bytes, which the value with its expansion and its NUL takes.
    let read = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut length),
        )
    };
    if read.is_err() {
        return Err(fail(read));
    }
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        // default: RegGetValueW ends the text with a NUL when the buffer holds it, and a text without one fills the buffer.
        .unwrap_or(buffer.len());
    let folder = PathBuf::from(String::from_utf16(&buffer[..end]).map_err(|error| {
        format!(r"the crash report folder: {path}\DumpFolder is not UTF-16: {error}")
    })?);
    if !folder.is_absolute() {
        return Err(format!(
            r"the crash report folder: {path}\DumpFolder is not an absolute path: {:?}",
            folder.display().to_string()
        ));
    }
    Ok(Some(folder))
}

#[cfg(test)]
#[path = "diagnostic_reports_test.rs"]
mod tests;

/// None: the run ledger of Windows keeps the process identifier and the moment of a run.
pub fn crash_run_marks() -> Result<Vec<String>, String> {
    Ok(Vec::new())
}
