use super::*;

use ::windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use ::windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use ::windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_EXPAND_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use ::windows::core::{HSTRING, w};

// contract: platform.windows.login-shell.is-the-command-interpreter
#[test]
fn the_login_shell_is_the_command_interpreter_of_the_user() {
    let shell = login_shell().unwrap();
    assert_eq!(shell, std::env::var("ComSpec").unwrap());
    assert!(
        std::path::Path::new(&shell).is_file(),
        "the login shell {shell} is no file"
    );
}

/// The value of the variable name of the user in the registry, not expanded, or None when the user has none.
fn user_variable(name: &str) -> Option<String> {
    let name = HSTRING::from(name);
    let mut size = 0u32;
    // SAFETY: the call writes the size of the value.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Environment"),
            &name,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
            None,
            None,
            Some(&mut size),
        )
    };
    if found == ERROR_FILE_NOT_FOUND {
        return None;
    }
    assert_eq!(found, ERROR_SUCCESS, "read the size of {name}");
    let mut value = vec![0u16; size as usize / 2 + 1];
    // SAFETY: the buffer has the size that the call states.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Environment"),
            &name,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    assert_eq!(read, ERROR_SUCCESS, "read {name}");
    let length = value.iter().position(|unit| *unit == 0).unwrap();
    Some(String::from_utf16_lossy(&value[..length]))
}

/// Removes the variable of the user that the test set.
struct UserVariable(HSTRING);

impl Drop for UserVariable {
    fn drop(&mut self) {
        // SAFETY: the call removes one value of the key of the user.
        let removed = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, w!("Environment"), &self.0) };
        assert_eq!(removed, ERROR_SUCCESS, "remove {}", self.0);
    }
}

/// Expands the references `%NAME%` of value with the variables of this process, as the logon expands them.
fn expand(value: &str) -> String {
    let source = HSTRING::from(value);
    // SAFETY: without a buffer the call answers the size that the expansion needs.
    let size = unsafe { ExpandEnvironmentStringsW(&source, None) };
    assert_ne!(size, 0, "expand {value}");
    let mut expanded = vec![0u16; size as usize];
    // SAFETY: the buffer has the size that the call answered.
    let written = unsafe { ExpandEnvironmentStringsW(&source, Some(&mut expanded)) };
    assert_eq!(written, size, "expand {value}");
    String::from_utf16_lossy(&expanded[..size as usize - 1])
}

// contract: platform.windows.login-shell.logon-environment-holds-the-user-variables
#[test]
fn the_logon_environment_holds_the_variables_of_the_user() {
    // The variable of the user is set for the test only, as a value that the logon expands, and removed after it. It refers to
    // USERPROFILE, which CreateEnvironmentBlock sets from the profile of the token before it expands the variables of the
    // user; it sets USERNAME after them, so a reference to USERNAME expands to the name of the system environment.
    let name = format!("SOKSAK_TEST_LOGON_RUST_{}", std::process::id());
    let data: Vec<u16> = "%USERPROFILE%-logon\0".encode_utf16().collect();
    // SAFETY: the data has the size that the call states.
    let set = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Environment"),
            &HSTRING::from(name.as_str()),
            REG_EXPAND_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    };
    assert_eq!(set, ERROR_SUCCESS);
    let _remove = UserVariable(HSTRING::from(name.as_str()));
    let environment = logon_environment()
        .unwrap()
        .expect("Windows holds the environment of a logon");
    // The names of Windows variables do not distinguish case.
    let value = |wanted: &str| {
        environment
            .iter()
            .find(|(variable, _)| variable.to_string_lossy().eq_ignore_ascii_case(wanted))
            .map(|(_, value)| value.to_string_lossy().into_owned())
    };
    // The block belongs to the user of the token: its USERNAME and USERPROFILE are those of this process.
    for variable in ["USERNAME", "USERPROFILE"] {
        assert_eq!(
            value(variable),
            std::env::var(variable).ok(),
            "the logon environment holds another {variable}"
        );
    }
    assert_eq!(
        value(&name),
        Some(format!("{}-logon", std::env::var("USERPROFILE").unwrap()))
    );
    let path = value("Path").expect("the logon environment holds a PATH");
    let logon_path: Vec<String> = path.split(';').map(str::to_lowercase).collect();
    let user_path = user_variable("Path")
        .map(|path| expand(&path))
        // default: a user without a Path of its own adds no folder to the PATH of the logon.
        .unwrap_or_default();
    for folder in user_path
        .to_lowercase()
        .split(';')
        .filter(|folder| !folder.is_empty())
    {
        assert!(
            logon_path.iter().any(|entry| entry == folder),
            "the PATH of the logon {path} lacks the folder {folder} of the user"
        );
    }
}
