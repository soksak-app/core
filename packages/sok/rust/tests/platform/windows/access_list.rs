//! The access list of a file in the form of a security descriptor string, and the one that a private file has.

#![allow(dead_code)]

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetSecurityDescriptorControl, PSECURITY_DESCRIPTOR,
    SE_DACL_PROTECTED,
};
use windows::core::{PCWSTR, PWSTR};

/// The access list of the file at path as a string, with the mark AI of a list that the automatic inheritance wrote removed, since
/// it changes no entry, and whether the list is protected from the entries of its folder.
pub fn access_list(path: &Path) -> (String, bool) {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: name is a NUL-terminated path, and descriptor receives a descriptor that LocalFree releases.
    let result = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut descriptor,
        )
    };
    assert!(
        result.is_ok(),
        "access list of {}: {result:?}",
        path.display()
    );
    let mut control = 0u16;
    let mut revision = 0u32;
    // SAFETY: the descriptor is valid, and the places receive its control and revision.
    unsafe {
        GetSecurityDescriptorControl(descriptor, (&mut control as *mut u16).cast(), &mut revision)
    }
    .expect("control of the descriptor");
    let mut text = PWSTR::null();
    // SAFETY: the descriptor is valid, and text receives a string that LocalFree releases.
    unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            None,
        )
    }
    .expect("descriptor string");
    // SAFETY: the function wrote a NUL-terminated string.
    let string = unsafe { text.to_string() }.expect("descriptor string is UTF-16");
    // SAFETY: both were allocated by LocalAlloc and are released once.
    unsafe {
        LocalFree(Some(HLOCAL(text.0.cast())));
        LocalFree(Some(HLOCAL(descriptor.0)));
    }
    (
        string.replacen("D:PAI(", "D:P(", 1),
        control & SE_DACL_PROTECTED.0 != 0,
    )
}

/// The SID of the user of the test as text, as `whoami /user` names it.
pub fn user_sid() -> String {
    let output = std::process::Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .expect("run whoami");
    let text = String::from_utf8(output.stdout).expect("whoami output is UTF-8");
    text.trim()
        .rsplit(',')
        .next()
        .expect("whoami names the SID")
        .trim_matches('"')
        .to_string()
}

/// Fails unless the access list of path is protected and gives the user of the test, and nobody else, full access; `folder` tells
/// whether the entry passes to the files and folders that are created in it.
pub fn require_private(path: &Path, folder: bool) {
    let want = format!(
        "D:P(A;{};FA;;;{})",
        if folder { "OICI" } else { "" },
        user_sid()
    );
    let (got, protected) = access_list(path);
    assert!(
        got == want && protected,
        "access list of {} is {got} (protected {protected}), want {want}",
        path.display()
    );
}
