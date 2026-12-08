//! The file facilities of the integration tests on Windows: symbolic links, the identity of a file, and the actions that the
//! access lists of files bind.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE, LUID};
use windows::Win32::Security::{
    GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_BACKUP_NAME,
    SE_PRIVILEGE_ENABLED, SE_RESTORE_NAME, TOKEN_PRIVILEGES, TOKEN_QUERY, TokenPrivileges,
};
use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

/// Creates at link a symbolic link that points to target: a directory link when target is a directory, and a file link
/// otherwise, also for a target that does not exist or is the link itself. The standard library asks for the unprivileged
/// creation, which Windows grants in developer mode; without it the creation needs the privilege SeCreateSymbolicLinkPrivilege.
pub fn link(target: &Path, link: &Path) -> std::io::Result<()> {
    let made = if target.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    };
    made.map_err(|error| {
        std::io::Error::new(
            error.kind(),
            format!(
                "symbolic link {} to {}: {error} (Windows creates it in developer mode or with SeCreateSymbolicLinkPrivilege)",
                link.display(),
                target.display()
            ),
        )
    })
}

/// The identity of the file at path in its volume, its file index, which changes when a write replaces the file.
pub fn file_inode(path: &Path) -> u64 {
    let file =
        std::fs::File::open(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is the open file, and information lives for the call.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information) }
        .unwrap_or_else(|error| panic!("{}: file index: {error}", path.display()));
    (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow)
}

/// Runs `action` and returns its result. The access list of a file binds each process of Windows except one whose token has
/// the privilege SeBackupPrivilege or SeRestorePrivilege enabled, which passes it for an open with backup semantics, as the
/// standard library opens a directory; a token has them disabled unless its process enables them, so a test that runs with
/// one of them enabled fails here.
pub fn with_file_permissions<T>(action: impl FnOnce() -> T) -> T {
    let enabled = enabled_privileges();
    for (name, label) in [
        (SE_BACKUP_NAME, "SeBackupPrivilege"),
        (SE_RESTORE_NAME, "SeRestorePrivilege"),
    ] {
        let mut luid = LUID::default();
        // SAFETY: name is a NUL-terminated privilege name, and luid lives for the call.
        unsafe { LookupPrivilegeValueW(PCWSTR::null(), name, &mut luid) }
            .unwrap_or_else(|error| panic!("look up {label}: {error}"));
        assert!(
            !enabled
                .iter()
                .any(|each| (each.LowPart, each.HighPart) == (luid.LowPart, luid.HighPart)),
            "a process with {label} enabled passes the access lists on windows"
        );
    }
    action()
}

/// The privileges that the token of this process has enabled.
fn enabled_privileges() -> Vec<LUID> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess returns the pseudo handle of this process, and token is a valid place for the handle.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .unwrap_or_else(|error| panic!("open the token of the process: {error}"));
    // SAFETY: the token was just opened and nothing else owns it.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut length = 0u32;
    // SAFETY: the first call asks only for the length; it fails with ERROR_INSUFFICIENT_BUFFER, which the length answers.
    match unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenPrivileges,
            None,
            0,
            &mut length,
        )
    } {
        Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {}
        answer => panic!("the length of the privileges of the token: {answer:?}"),
    }
    // The buffer of u64 values aligns the TOKEN_PRIVILEGES at its start.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: buffer holds length bytes and length is a valid output.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenPrivileges,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }
    .unwrap_or_else(|error| panic!("the privileges of the token: {error}"));
    // SAFETY: the call wrote a TOKEN_PRIVILEGES at the start of the aligned buffer, with its entries after the count.
    let privileges = unsafe {
        let header = &*buffer.as_ptr().cast::<TOKEN_PRIVILEGES>();
        std::slice::from_raw_parts::<LUID_AND_ATTRIBUTES>(
            header.Privileges.as_ptr(),
            header.PrivilegeCount as usize,
        )
    };
    privileges
        .iter()
        .filter(|each| each.Attributes.contains(SE_PRIVILEGE_ENABLED))
        .map(|each| each.Luid)
        .collect()
}
