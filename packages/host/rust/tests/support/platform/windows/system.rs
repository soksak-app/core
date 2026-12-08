//! The user variables and the unwritable folder of the setup tests on Windows: the variables of the user that the system holds in
//! HKEY_CURRENT_USER\Environment, which the user PATH registration edits (docs/spec/cli.md#user-path-registration), and the
//! access list of a folder.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HANDLE, HLOCAL, LocalFree, WIN32_ERROR};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetTokenInformation,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, REG_OPTION_NON_VOLATILE, RRF_NOEXPAND,
    RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegGetValueW,
    RegOverridePredefKey,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

/// The count of the isolations of this process, which names the key of each.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The user variables of a test: HKEY_CURRENT_USER of the test process maps to a new key under the key of the user with an
/// empty Environment key, so the user variable Path that the registration writes is the one of the test. The drop maps the
/// predefined key back and removes the key.
pub struct UserEnvironment {
    key: HKEY,
    name: String,
}

/// The result of a registry call as an error that names the call.
fn checked(call: &str, code: WIN32_ERROR) -> Result<(), String> {
    code.ok().map_err(|error| format!("{call}: {error}"))
}

/// Creates the key name under parent with all access.
fn create_key(parent: HKEY, name: &str) -> Result<HKEY, String> {
    let mut key = HKEY::default();
    // SAFETY: key receives the opened key, which the caller closes.
    let code = unsafe {
        RegCreateKeyExW(
            parent,
            &HSTRING::from(name),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_ALL_ACCESS,
            None,
            &mut key,
            None,
        )
    };
    checked(&format!("RegCreateKeyExW {name}"), code)?;
    Ok(key)
}

/// Keeps the user variables of the system in a key of the test until the returned value ends. It panics on any error.
pub fn isolate_user_environment() -> UserEnvironment {
    let name = format!(
        r"Software\soksak-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    );
    let isolate = || -> Result<UserEnvironment, String> {
        let key = create_key(HKEY_CURRENT_USER, &name)?;
        let environment = create_key(key, "Environment")?;
        // SAFETY: environment is the key that create_key opened.
        checked("RegCloseKey", unsafe { RegCloseKey(environment) })?;
        // SAFETY: key stays open until the drop maps the predefined key back.
        checked("RegOverridePredefKey", unsafe {
            RegOverridePredefKey(HKEY_CURRENT_USER, Some(key))
        })?;
        Ok(UserEnvironment {
            key,
            name: name.clone(),
        })
    };
    isolate().unwrap_or_else(|error| panic!("isolate the user variables in {name}: {error}"))
}

impl Drop for UserEnvironment {
    fn drop(&mut self) {
        let mut failures = Vec::new();
        // SAFETY: no key maps HKEY_CURRENT_USER after this call, which restores the key of the user.
        if let Err(error) = checked("RegOverridePredefKey", unsafe {
            RegOverridePredefKey(HKEY_CURRENT_USER, None)
        }) {
            failures.push(error);
        }
        // SAFETY: the key is the open key of this isolation, closed once here.
        if let Err(error) = checked("RegCloseKey", unsafe { RegCloseKey(self.key) }) {
            failures.push(error);
        }
        for sub in [format!(r"{}\Environment", self.name), self.name.clone()] {
            // SAFETY: the name is a key of this isolation under the key of the user.
            if let Err(error) = checked(&format!("RegDeleteKeyW {sub}"), unsafe {
                RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(sub.as_str()))
            }) {
                failures.push(error);
            }
        }
        if !failures.is_empty() {
            let message = format!(
                "end the user variables of the test: {}",
                failures.join("; ")
            );
            // A panic during the unwinding of a failed assertion aborts the process, so that case reports on stderr.
            if std::thread::panicking() {
                eprintln!("{message}");
            } else {
                panic!("{message}");
            }
        }
    }
}

/// The value Path of HKCU\Environment of the test, or "" when it holds none. It panics on any other error.
pub fn user_path() -> String {
    let (subkey, value) = (HSTRING::from("Environment"), HSTRING::from("Path"));
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let mut size = 0u32;
    // SAFETY: the first call writes only the size of the value.
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &subkey,
            &value,
            flags,
            None,
            None,
            Some(&mut size),
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return String::new();
    }
    checked("RegGetValueW Path", code).unwrap_or_else(|error| panic!("{error}"));
    let mut data = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: data holds size bytes.
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &subkey,
            &value,
            flags,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    checked("RegGetValueW Path", code).unwrap_or_else(|error| panic!("{error}"));
    let units = &data[..(size as usize) / 2];
    String::from_utf16_lossy(units.strip_suffix(&[0]).unwrap_or(units))
}

/// A folder that the user of the test process cannot add a file or a folder to until the value ends, when the folder becomes
/// accessible again so the test can remove it.
pub struct UnwritableFolder(std::path::PathBuf);

/// Gives the folder at path a protected access list whose first entry denies the user of this process FILE_ADD_FILE and
/// FILE_ADD_SUBDIRECTORY and whose second gives that user full access to the folder and to what it holds. The read-only
/// attribute of a folder stops no file from being created in it. It panics on any error.
pub fn unwritable_folder(path: &Path) -> UnwritableFolder {
    set_access_list(path, "D:P(D;;0x6;;;{user})(A;OICI;FA;;;{user})")
        .unwrap_or_else(|error| panic!("{error}"));
    UnwritableFolder(path.to_path_buf())
}

impl Drop for UnwritableFolder {
    fn drop(&mut self) {
        // The list gives the user of this process alone full access to the folder and to what it holds.
        if let Err(error) = set_access_list(&self.0, "D:P(A;OICI;FA;;;{user})") {
            if std::thread::panicking() {
                eprintln!("{error}");
            } else {
                panic!("{error}");
            }
        }
    }
}

/// The reason that the setup operations record for an access that the access list of a file refuses: the text of
/// ERROR_ACCESS_DENIED of the system, which starts with a lowercase letter (soksak_sok files::os_reason).
pub fn denied_reason() -> String {
    "access is denied.".to_string()
}

/// The text of the SID of the user of this process.
fn user_sid() -> Result<String, String> {
    let mut token = HANDLE::default();
    // SAFETY: token receives the token of this process, which is closed below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|error| format!("OpenProcessToken: {error}"))?;
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let handle = HANDLE(token.as_raw_handle());
    let mut length = 0u32;
    // SAFETY: the first call writes only the length that the information needs, and answers ERROR_INSUFFICIENT_BUFFER.
    let _sized = unsafe { GetTokenInformation(handle, TokenUser, None, 0, &mut length) };
    // The buffer of u64 values aligns the TOKEN_USER at its start.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: buffer holds length bytes.
    unsafe {
        GetTokenInformation(
            handle,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }
    .map_err(|error| format!("GetTokenInformation: {error}"))?;
    // SAFETY: the call wrote a TOKEN_USER at the start of the aligned buffer, and its SID lies in the same buffer.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    // SAFETY: the SID lies in the live buffer; text receives a string that LocalFree releases.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }
        .map_err(|error| format!("ConvertSidToStringSidW: {error}"))?;
    // SAFETY: text is the NUL-terminated string of the call.
    let sid = unsafe { text.to_string() }.map_err(|error| format!("the SID text: {error}"));
    // SAFETY: text was allocated by the call with LocalAlloc.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid
}

/// Sets on the file at path the protected access list of the security descriptor text, in which {user} names the user of this
/// process; the entries that the list lets the folder pass on replace the inherited entries of what it holds.
fn set_access_list(path: &Path, text: &str) -> Result<(), String> {
    let text = text.replace("{user}", &user_sid()?);
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: descriptor receives a descriptor that LocalFree releases.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(text.as_str()),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
    }
    .map_err(|error| format!("the security descriptor {text}: {error}"))?;
    let set = || -> Result<(), String> {
        let (mut present, mut defaulted) = (BOOL::default(), BOOL::default());
        let mut dacl: *mut ACL = std::ptr::null_mut();
        // SAFETY: the descriptor is live; dacl points into it.
        unsafe { GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted) }
            .map_err(|error| format!("the access list of {text}: {error}"))?;
        // SAFETY: dacl points into the live descriptor.
        let code = unsafe {
            SetNamedSecurityInfoW(
                &HSTRING::from(path.as_os_str()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(dacl),
                None,
            )
        };
        checked(&format!("set the access list of {}", path.display()), code)
    };
    let result = set();
    // SAFETY: the descriptor was allocated by the conversion with LocalAlloc.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    result
}
