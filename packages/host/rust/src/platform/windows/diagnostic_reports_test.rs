use std::path::PathBuf;

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};
use windows::core::PCWSTR;

use super::{dump_folder, wide};

/// A key of the current user for the settings of one test, which the drop removes.
struct TestKey(String);

impl TestKey {
    fn new(name: &str) -> TestKey {
        TestKey(format!(
            r"Software\soksak-test-{}-{name}",
            std::process::id()
        ))
    }

    /// Writes the value DumpFolder of the key `path` under the test key, or creates the key alone when value is None.
    fn set(&self, path: &str, value: Option<(&str, REG_VALUE_TYPE)>) {
        let name = wide(&format!(r"{}\{path}", self.0));
        let mut key = HKEY::default();
        // SAFETY: name is a NUL-terminated key path, and key receives the created key.
        let created = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(name.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        };
        assert!(created.is_ok(), "create {path}: {created:?}");
        if let Some((text, kind)) = value {
            let data: Vec<u8> = wide(text)
                .iter()
                .flat_map(|unit| unit.to_le_bytes())
                .collect();
            let field = wide("DumpFolder");
            // SAFETY: the key is open, and the data holds the NUL-terminated text.
            let set =
                unsafe { RegSetValueExW(key, PCWSTR(field.as_ptr()), None, kind, Some(&data)) };
            assert!(set.is_ok(), "set {path}: {set:?}");
        }
        // SAFETY: the key was just created and is closed once.
        assert!(unsafe { RegCloseKey(key) }.is_ok(), "close {path}");
    }

    fn path(&self, path: &str) -> String {
        format!(r"{}\{path}", self.0)
    }
}

impl Drop for TestKey {
    fn drop(&mut self) {
        let name = wide(&self.0);
        // SAFETY: name is a NUL-terminated key path.
        let removed = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(name.as_ptr())) };
        if removed.is_err() {
            eprintln!("remove the test key {}: {removed:?}", self.0);
        }
    }
}

// contract: platform.windows.crash.folder-is-the-local-dumps-folder
#[test]
fn the_crash_folder_is_the_local_dumps_folder_of_the_application() {
    let root = TestKey::new("dumps");
    let dumps = root.path("LocalDumps");
    let error = dump_folder(HKEY_CURRENT_USER, &dumps, "host.exe").unwrap_err();
    assert!(error.contains("writes no local dumps"), "{error}");
    root.set("LocalDumps", None);
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA"));
    assert_eq!(
        dump_folder(HKEY_CURRENT_USER, &dumps, "host.exe"),
        Ok(local.join("CrashDumps"))
    );
    root.set("LocalDumps", Some((r"%LOCALAPPDATA%\Dumps", REG_EXPAND_SZ)));
    assert_eq!(
        dump_folder(HKEY_CURRENT_USER, &dumps, "host.exe"),
        Ok(local.join("Dumps"))
    );
    root.set(r"LocalDumps\host.exe", Some((r"C:\HostDumps", REG_SZ)));
    assert_eq!(
        dump_folder(HKEY_CURRENT_USER, &dumps, "host.exe"),
        Ok(PathBuf::from(r"C:\HostDumps"))
    );
    assert_eq!(
        dump_folder(HKEY_CURRENT_USER, &dumps, "other.exe"),
        Ok(local.join("Dumps"))
    );
    root.set(r"LocalDumps\host.exe", Some(("Dumps", REG_SZ)));
    let error = dump_folder(HKEY_CURRENT_USER, &dumps, "host.exe").unwrap_err();
    assert!(error.contains("not an absolute path"), "{error}");
}
