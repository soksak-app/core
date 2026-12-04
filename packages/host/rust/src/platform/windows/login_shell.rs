//! The login shell of the user on Windows is the command interpreter that the variable ComSpec of the environment of the user
//! names (docs/spec/cli.md#agents-in-the-application). Windows keeps no shell in the account of a user, as the user database of
//! Unix does; the system sets ComSpec in the environment of every logon, and programs start the command interpreter through it.
//!
//! No start file of that interpreter sets the environment of the user: the system builds the environment of a logon from the
//! variables of the system (HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment) and of the user
//! (HKCU\Environment), expanded, which `CreateEnvironmentBlock` returns for the token of the user. `logon_environment` returns
//! that block.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use ::windows::Win32::Foundation::{CloseHandle, HANDLE};
use ::windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_QUERY};
use ::windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use ::windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The value of ComSpec, which must be an absolute path.
pub fn login_shell() -> Result<String, String> {
    let shell = std::env::var("ComSpec")
        .map_err(|error| format!("login shell: the environment names no ComSpec: {error}"))?;
    if shell.is_empty() {
        return Err("login shell: the environment names no ComSpec".to_string());
    }
    if !std::path::Path::new(&shell).is_absolute() {
        return Err(format!(
            "login shell: ComSpec {shell} is not an absolute path"
        ));
    }
    Ok(shell)
}

/// The environment block that a new logon of the user of this process gets, built by `CreateEnvironmentBlock` from the token
/// of the process without the environment of this process.
pub fn logon_environment() -> Result<Option<Vec<(OsString, OsString)>>, String> {
    let mut token = HANDLE::default();
    // SAFETY: the token handle lives during the call.
    unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_IMPERSONATE,
            &mut token,
        )
    }
    .map_err(|error| format!("logon environment: open the process token: {error}"))?;
    let mut block: *mut core::ffi::c_void = std::ptr::null_mut();
    // SAFETY: the block pointer lives during the call, and the token is open.
    let created = unsafe { CreateEnvironmentBlock(&mut block, Some(token), false) }
        .map_err(|error| format!("logon environment: CreateEnvironmentBlock: {error}"));
    // SAFETY: the token was opened above and is closed once.
    let closed = unsafe { CloseHandle(token) }
        .map_err(|error| format!("logon environment: close the process token: {error}"));
    created?;
    // SAFETY: CreateEnvironmentBlock returned a block of null-terminated UTF-16 strings that ends with an empty string.
    let entries = unsafe { environment_entries(block.cast()) };
    // SAFETY: the block came from CreateEnvironmentBlock and is destroyed once.
    unsafe { DestroyEnvironmentBlock(block) }
        .map_err(|error| format!("logon environment: DestroyEnvironmentBlock: {error}"))?;
    closed?;
    Ok(Some(entries))
}

/// Reads an environment block: strings of `NAME=value` that each end with a null character, and a null character after the
/// last. A name may start with `=`, so the name ends at the first `=` after its first character.
///
/// # Safety
/// block points to such a block.
unsafe fn environment_entries(block: *const u16) -> Vec<(OsString, OsString)> {
    let mut entries = Vec::new();
    let mut at = block;
    loop {
        let mut length = 0;
        // SAFETY: the block ends each string with a null character.
        while unsafe { *at.add(length) } != 0 {
            length += 1;
        }
        if length == 0 {
            return entries;
        }
        // SAFETY: the string has length units before its null character.
        let entry = unsafe { std::slice::from_raw_parts(at, length) };
        let equals = u16::from(b'=');
        let split = entry
            .iter()
            .skip(1)
            .position(|unit| *unit == equals)
            .map(|position| position + 1);
        // An entry without `=` names a variable with an empty value.
        let (name, value) = match split {
            Some(split) => (&entry[..split], &entry[split + 1..]),
            None => (entry, &entry[length..]),
        };
        entries.push((OsString::from_wide(name), OsString::from_wide(value)));
        // SAFETY: the next string starts after the null character of this one.
        at = unsafe { at.add(length + 1) };
    }
}

#[cfg(test)]
#[path = "login_shell_test.rs"]
mod tests;
