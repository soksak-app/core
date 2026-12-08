//! The home of an agent environment and the user PATH registration of Windows (docs/spec/cli.md#user-path-registration). The
//! registration writes the value Path of HKCU\Environment, so each check maps HKEY_CURRENT_USER of this process to a key of its
//! own (RegOverridePredefKey) and the variable of the person stays unchanged. The mapping holds for the whole process, so the
//! checks that map it run one at a time.

#![cfg(windows)]

#[path = "../../support/agents.rs"]
mod agents;
#[path = "../../support/folder.rs"]
mod folder;
#[path = "../../support/signal_end.rs"]
mod signal_end;
#[path = "../../support/platform/system.rs"]
mod system;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use windows::Win32::Foundation::{ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, KEY_QUERY_VALUE, REG_EXPAND_SZ,
    REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteKeyW,
    RegOpenKeyExW, RegOverridePredefKey, RegQueryValueExW, RegSetValueExW,
};
use windows::core::PCWSTR;

use agents::Machine;
use soksak_sok::setup::{Environment, State, configure_user_path, user_path_state};

/// The checks that map HKEY_CURRENT_USER of this process hold this lock while the mapping lasts.
static USER_KEY: Mutex<()> = Mutex::new(());

/// The text as a string of UTF-16 units that ends with a zero unit.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Panics with the operation and the error of the system when code is not ERROR_SUCCESS.
fn check(code: WIN32_ERROR, operation: &str) {
    assert_eq!(
        code,
        ERROR_SUCCESS,
        "{operation}: {:?}",
        code.to_hresult().message()
    );
}

/// Creates or opens the key name under parent with all access.
fn create_key(parent: HKEY, name: &str) -> HKEY {
    let name = wide(name);
    let mut key = HKEY::default();
    // SAFETY: name ends with a zero unit, and key receives the handle.
    let code = unsafe {
        RegCreateKeyExW(
            parent,
            PCWSTR(name.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_ALL_ACCESS,
            None,
            &mut key,
            None,
        )
    };
    check(code, "RegCreateKeyExW");
    key
}

/// Stores text as the value name of the key with the type kind.
fn set_value(key: HKEY, name: &str, text: &str, kind: REG_VALUE_TYPE) {
    let name = wide(name);
    let data: Vec<u8> = wide(text)
        .iter()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    // SAFETY: name ends with a zero unit, and data holds the units of the value with its zero unit.
    let code = unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, kind, Some(&data)) };
    check(code, "RegSetValueExW");
}

/// HKEY_CURRENT_USER of this process mapped to a new key of the check under the key of the user, with an Environment key whose
/// value Path is the text of the type kind, or no value for None. Its drop maps the key of the user back and removes the key.
struct IsolatedUserKey {
    key: HKEY,
    name: String,
    _lock: MutexGuard<'static, ()>,
}

impl IsolatedUserKey {
    fn new(label: &str, path: Option<(&str, REG_VALUE_TYPE)>) -> IsolatedUserKey {
        // default: a check that panicked while it held the lock left the mapping to its drop, which ran.
        let lock = USER_KEY.lock().unwrap_or_else(PoisonError::into_inner);
        let name = format!(r"Software\soksak-test-{}-{label}", std::process::id());
        let key = create_key(HKEY_CURRENT_USER, &name);
        let environment = create_key(key, "Environment");
        if let Some((text, kind)) = path {
            set_value(environment, "Path", text, kind);
        }
        // SAFETY: environment is a key that this check opened.
        check(unsafe { RegCloseKey(environment) }, "RegCloseKey");
        // SAFETY: key is an open key of this check, which stays open until the mapping ends.
        check(
            unsafe { RegOverridePredefKey(HKEY_CURRENT_USER, Some(key)) },
            "RegOverridePredefKey",
        );
        IsolatedUserKey {
            key,
            name,
            _lock: lock,
        }
    }
}

impl Drop for IsolatedUserKey {
    fn drop(&mut self) {
        // SAFETY: None maps HKEY_CURRENT_USER back to the key of the user.
        let restored = unsafe { RegOverridePredefKey(HKEY_CURRENT_USER, None) };
        // SAFETY: key is the open key of this check.
        let closed = unsafe { RegCloseKey(self.key) };
        let mut removed = Vec::new();
        for sub in [format!(r"{}\Environment", self.name), self.name.clone()] {
            let sub = wide(&sub);
            // SAFETY: sub ends with a zero unit.
            removed.push(unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr())) });
        }
        if !std::thread::panicking() {
            check(restored, "RegOverridePredefKey");
            check(closed, "RegCloseKey");
            for code in removed {
                check(code, "RegDeleteKeyW");
            }
        }
    }
}

/// The value Path of HKCU\Environment of the mapped key and its type.
fn user_path() -> (String, REG_VALUE_TYPE) {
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
    check(code, "RegOpenKeyExW");
    let value = wide("Path");
    let mut kind = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    // SAFETY: the call writes the type and the size of the value.
    let code = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(value.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    check(code, "RegQueryValueExW");
    let mut data = vec![0u8; size as usize];
    // SAFETY: data holds size bytes.
    let code = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(value.as_ptr()),
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut size),
        )
    };
    check(code, "RegQueryValueExW");
    // SAFETY: key is the key that this function opened.
    check(unsafe { RegCloseKey(key) }, "RegCloseKey");
    let units: Vec<u16> = data[..size as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let text = String::from_utf16(&units).expect("UTF-16 Path");
    (text.trim_end_matches('\0').to_string(), kind)
}

/// The sok of the folder of an application in the home of the machine.
fn application_sok(machine: &Machine) -> PathBuf {
    machine.sok_in(&machine.home.join(r"Programs\soksak"))
}

/// The environment of a registration with the home of the machine and the PATH, without other variables.
fn environment(machine: &Machine, path: &str) -> Environment {
    Environment {
        home: Some(machine.home_text()),
        path: Some(path.to_string()),
        claude_config_dir: None,
        variables: Default::default(),
    }
}

const SHELL: &str = r"C:\Windows\system32\cmd.exe";

// The home of the environment of an agent on Windows is USERPROFILE, which claude takes as the home; HOME is no variable of
// Windows (docs/spec/cli.md#operating-systems).
// contract: cli.setup.environment-prints-the-variables
#[test]
fn the_home_of_the_agent_environment_is_the_user_profile() {
    let machine = Machine::new("user-path-profile");
    let sok = application_sok(&machine);
    let elsewhere = machine.root.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).expect("elsewhere");
    let home = machine.home_text();
    let elsewhere = elsewhere.display().to_string();
    let run = agents::run_sok(
        &sok,
        &["setup", "environment"],
        &[("HOME", elsewhere.as_str()), ("USERPROFILE", home.as_str())],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    let line = run.json();
    assert_eq!(line["HOME"], Value::String(home), "{}", run.stdout);
}

// contract: cli.setup.windows-user-path-is-the-user-variable
#[test]
fn the_user_path_registration_is_the_folder_of_sok_in_the_user_variable() {
    let existing = r"%USERPROFILE%\bin;C:\tools";
    let _key = IsolatedUserKey::new("entry", Some((existing, REG_EXPAND_SZ)));
    let machine = Machine::new("user-path-variable");
    let sok = application_sok(&machine);
    let folder = sok.parent().expect("folder of sok").display().to_string();
    let paths = r"C:\Windows\system32";
    let mut environment = environment(&machine, paths);
    let record = machine
        .home
        .join(r"AppData\Roaming\app.soksak\agent-setup.json");

    let before = user_path_state(&environment).expect("state before the registration");
    assert_eq!((before.state, before.enabled), (State::Missing, Some(true)));
    assert_eq!(
        configure_user_path(&environment, SHELL, &sok, None),
        Ok(true)
    );
    assert_eq!(user_path(), (format!("{existing};{folder}"), REG_EXPAND_SZ));
    let written: Value =
        serde_json::from_slice(&std::fs::read(&record).expect("record")).expect("record JSON");
    assert_eq!(
        written,
        serde_json::json!({"format": 1, "path": {"enabled": true, "profiles": [], "entries": [folder]}})
    );

    // A fresh environment of a logon finds the sok of the folder, and the registration is current.
    environment.path = Some(format!("{paths};{folder}"));
    let after = user_path_state(&environment).expect("state after the registration");
    assert_eq!(
        (after.state, after.file.as_str()),
        (State::Ok, sok.display().to_string().as_str())
    );
    assert_eq!(
        configure_user_path(&environment, SHELL, &sok, None),
        Ok(false)
    );
    assert_eq!(
        configure_user_path(&environment, SHELL, &sok, Some(false)),
        Ok(true)
    );
    assert_eq!(user_path(), (existing.to_string(), REG_EXPAND_SZ));
    environment.path = Some(paths.to_string());
    assert_eq!(
        configure_user_path(&environment, SHELL, &sok, None),
        Ok(false)
    );
    let disabled = user_path_state(&environment).expect("state of the disabled registration");
    assert_eq!((disabled.state, disabled.enabled), (State::Ok, Some(false)));
}

// A user without the value Path gets one of the type REG_EXPAND_SZ that holds the folder.
// contract: cli.setup.windows-user-path-is-the-user-variable
#[test]
fn the_user_path_registration_creates_an_absent_user_variable() {
    let _key = IsolatedUserKey::new("absent", None);
    let machine = Machine::new("user-path-absent");
    let sok = application_sok(&machine);
    let environment = environment(&machine, r"C:\Windows\system32");
    assert_eq!(
        configure_user_path(&environment, SHELL, &sok, None),
        Ok(true)
    );
    let folder = sok.parent().expect("folder of sok").display().to_string();
    assert_eq!(user_path(), (folder, REG_EXPAND_SZ));
}

// The user configuration folder of the record is APPDATA of the environment when it is absolute, else AppData\Roaming of the home,
// and the home of the person is a folder of the user of the process.
// contract: cli.setup.windows-user-path-is-the-user-variable
#[test]
fn the_user_config_folder_is_the_roaming_folder_of_the_environment() {
    let machine = Machine::new("user-path-config");
    let platform = soksak_sok::platform::current().expect("platform");
    let roaming = machine.home.join(r"AppData\Roaming");
    for (appdata, want) in [
        (r"C:\roaming", PathBuf::from(r"C:\roaming")),
        ("roaming", roaming.clone()),
        ("", roaming.clone()),
    ] {
        let variables = [("APPDATA".to_string(), appdata.to_string())].into();
        assert_eq!(
            platform.user_config_folder(&machine.home, &variables),
            Ok(want),
            "APPDATA {appdata:?}"
        );
    }
    assert_eq!(platform.owns_folder(&machine.home), Ok(true));
    assert_eq!(platform.user_path(), Ok(()));
    assert_eq!(
        platform.registrable_sok(&application_sok(&machine)),
        Ok(true)
    );
}
