//! Files and directories for the current user only. The Unix modes 0700 and 0600 of the other systems are a protected
//! access list (DACL) on Windows: the current user owns the file, the list takes no entry from the parent directory, and
//! its one entry allows the current user all access.

use std::ffi::c_void;

use super::Checked;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, ERROR_LOCK_VIOLATION,
    GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL, LocalFree,
};
#[cfg(feature = "diagnostics")]
use windows::Win32::Security::Authorization::GetNamedSecurityInfoW;
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
#[cfg(feature = "diagnostics")]
use windows::Win32::Security::OWNER_SECURITY_INFORMATION;
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetTokenInformation,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CREATE_ALWAYS, CREATE_NEW, CreateDirectoryW, CreateFileW,
    FILE_ATTRIBUTE_NORMAL, FILE_CREATION_DISPOSITION, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_GENERIC_WRITE, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FILE_WRITE_DATA, GetFileInformationByHandle, OPEN_ALWAYS, OPEN_EXISTING,
};
use windows::Win32::Storage::FileSystem::{
    LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx,
};
use windows::Win32::System::IO::OVERLAPPED;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{BOOL, PCWSTR, PWSTR};

/// The security descriptor of a new private directory in SDDL: the owner, a protected list (P), and one entry that allows
/// all file access (FA) and passes to the files (OI) and directories (CI) that are created in the directory, so a file that
/// another call creates there is private as well.
fn private_directory_access(user: &str) -> String {
    format!("O:{user}D:P(A;OICI;FA;;;{user})")
}

/// The security descriptor of a new private file in SDDL.
fn private_file_access(user: &str) -> String {
    format!("O:{user}D:P(A;;FA;;;{user})")
}

/// The I/O error of a failed Win32 call. The crate carries the Win32 code inside an HRESULT, and std reads the error kind
/// only from the Win32 code.
pub(super) fn io_error(error: windows::core::Error) -> std::io::Error {
    let code = error.code().0 as u32;
    if code & 0xFFFF_0000 == 0x8007_0000 {
        std::io::Error::from_raw_os_error((code & 0xFFFF) as i32)
    } else {
        std::io::Error::other(error)
    }
}

/// The path as a NUL-terminated wide string.
pub(super) fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Frees memory that the system allocated with LocalAlloc for a conversion or a query.
pub(super) fn free_local(memory: *mut c_void) -> Result<(), String> {
    // SAFETY: memory is the allocation that the system returned, and nothing reads it after this call.
    let left = unsafe { LocalFree(Some(HLOCAL(memory))) };
    if left.0.is_null() {
        Ok(())
    } else {
        Err(format!("LocalFree: {}", std::io::Error::last_os_error()))
    }
}

/// The text of a SID, such as `S-1-5-21-…`.
pub(super) fn sid_text(sid: PSID) -> Result<String, String> {
    let mut text = PWSTR::null();
    // SAFETY: sid is a valid SID, and the call stores an allocation in text.
    unsafe { ConvertSidToStringSidW(sid, &mut text) }.map_err(|error| format!("SID: {error}"))?;
    // SAFETY: text is the NUL-terminated string that the call allocated.
    let value = unsafe { text.to_string() }.map_err(|error| format!("SID: {error}"));
    free_local(text.0.cast())?;
    value
}

/// The user of the process token: the TOKEN_USER structure in a buffer that the SID it points to is part of.
pub(super) struct User(Vec<u64>);

impl User {
    pub(super) fn current() -> Result<User, String> {
        let mut token = HANDLE::default();
        // SAFETY: the pseudo handle of the current process needs no close, and the call stores the token in token.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
            .map_err(|error| format!("current user: {error}"))?;
        let user = Self::read(token);
        // SAFETY: token is the handle that OpenProcessToken opened, and nothing uses it after this call.
        let closed =
            unsafe { CloseHandle(token) }.map_err(|error| format!("current user: {error}"));
        let user = user?;
        closed?;
        Ok(user)
    }

    fn read(token: HANDLE) -> Result<User, String> {
        let mut size = 0u32;
        // SAFETY: a query without a buffer stores the size that the information needs.
        match unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut size) } {
            Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {}
            Err(error) => return Err(format!("current user: {error}")),
            Ok(()) => return Err("current user: the token user has no size".to_string()),
        }
        let mut buffer = vec![0u64; (size as usize).div_ceil(size_of::<u64>())];
        // SAFETY: buffer holds size bytes, aligned for TOKEN_USER.
        unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                size,
                &mut size,
            )
        }
        .map_err(|error| format!("current user: {error}"))?;
        Ok(User(buffer))
    }

    /// The SID of the user, which points into the buffer of self.
    pub(super) fn sid(&self) -> PSID {
        // SAFETY: the buffer holds the TOKEN_USER structure that GetTokenInformation wrote.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    pub(super) fn text(&self) -> Result<String, String> {
        sid_text(self.sid())
    }
}

/// Runs body with the security descriptor that sddl states, and frees the descriptor after it.
pub(super) fn with_descriptor<T>(
    sddl: &str,
    body: impl FnOnce(PSECURITY_DESCRIPTOR) -> Result<T, String>,
) -> Result<T, String> {
    let text: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: text is a NUL-terminated string, and the call stores an allocation in descriptor.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(text.as_ptr()),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
    }
    .map_err(|error| format!("private access list: {error}"))?;
    let result = body(descriptor);
    free_local(descriptor.0)?;
    result
}

/// Runs body with the security attributes of a new private directory or file for the current user.
fn with_private_attributes<T>(
    directory: bool,
    body: impl FnOnce(&SECURITY_ATTRIBUTES) -> T,
) -> Result<T, String> {
    let user = User::current()?.text()?;
    let sddl = if directory {
        private_directory_access(&user)
    } else {
        private_file_access(&user)
    };
    with_descriptor(&sddl, |descriptor| {
        Ok(body(&SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: BOOL::from(false),
        }))
    })
}

/// Creates the directory path with attributes.
fn create_directory(path: &Path, attributes: &SECURITY_ATTRIBUTES) -> std::io::Result<()> {
    let name = wide(path);
    // SAFETY: name is a NUL-terminated path, and attributes holds a valid descriptor during the call.
    unsafe { CreateDirectoryW(PCWSTR(name.as_ptr()), Some(attributes)) }.map_err(io_error)
}

/// Creates the missing directories of path with attributes, the first missing one first, as a recursive DirBuilder creates
/// them with a mode. An existing directory is not changed.
fn create_directories(path: &Path, attributes: &SECURITY_ATTRIBUTES) -> std::io::Result<()> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => return Ok(()),
        Ok(_) => {
            return Err(std::io::Error::from_raw_os_error(
                ERROR_ALREADY_EXISTS.0 as i32,
            ));
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_directories(parent, attributes)?;
    }
    match create_directory(path, attributes) {
        // A directory that another process created after the check above is the directory that was asked for.
        Err(_) if path.is_dir() => Ok(()),
        result => result,
    }
}

/// The share mode of a private file: other opens read, write and remove it while it is open, as Unix allows them. The access
/// list decides who opens the file; the owner of a lock file removes it while it holds the file open.
fn private_share() -> windows::Win32::Storage::FileSystem::FILE_SHARE_MODE {
    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
}

/// Opens path with access and disposition through CreateFileW. Windows applies attributes only to a file that the call
/// creates, so an existing file keeps its access list.
fn open_file(
    path: &Path,
    access: u32,
    disposition: FILE_CREATION_DISPOSITION,
    attributes: Option<&SECURITY_ATTRIBUTES>,
) -> std::io::Result<File> {
    let name = wide(path);
    // SAFETY: name is a NUL-terminated path, and attributes holds a valid descriptor during the call.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            access,
            private_share(),
            attributes.map(|attributes| attributes as *const SECURITY_ATTRIBUTES),
            disposition,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(io_error)?;
    // SAFETY: handle is the open handle that CreateFileW returned, and the file owns it from here.
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

/// Opens path with access and disposition and gives a file that the call creates the private access list.
fn open_private(
    path: &Path,
    access: u32,
    disposition: FILE_CREATION_DISPOSITION,
) -> std::io::Result<File> {
    with_private_attributes(false, |attributes| {
        open_file(path, access, disposition, Some(attributes))
    })
    .map_err(std::io::Error::other)?
}

/// Writes no link of the sok of a configuration directory: Windows creates a symbolic link only for a user who holds the
/// privilege to create symbolic links or in Developer Mode, which an ordinary user has neither of, so the Windows host
/// leaves path as it is and records nothing, and the session restart hook, which finds no executable at path, runs the sok
/// that the PATH of the sidecar names first (docs/spec/sidecars.md#processes-of-a-surface).
pub fn link_sok(_path: &Path, _target: &Path) -> Result<(), String> {
    Ok(())
}

/// Makes path a symbolic link to target: a folder link when target names a folder, which Windows distinguishes, and a file link
/// otherwise. A relative target is read from the folder of path, as the system reads it.
pub fn symbolic_link(target: &Path, path: &Path) -> Result<(), String> {
    let named = path
        .parent()
        .map_or_else(|| target.to_path_buf(), |folder| folder.join(target));
    let made = if named.is_dir() {
        std::os::windows::fs::symlink_dir(target, path)
    } else {
        std::os::windows::fs::symlink_file(target, path)
    };
    made.map_err(|error| format!("{}: {error}", path.display()))
}

/// Creates the missing directories of path with the private access list. The access of an existing directory is not
/// changed.
pub fn create_private_directories(path: &Path) -> Result<(), String> {
    with_private_attributes(true, |attributes| create_directories(path, attributes))?
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Opens the file at path for appending. It is created with the private access list when it does not exist. The access of
/// an existing file is not changed. The access has no FILE_WRITE_DATA, so each write goes to the end of the file.
pub fn append_private_file(path: &Path) -> Result<File, String> {
    open_private(path, FILE_GENERIC_WRITE.0 & !FILE_WRITE_DATA.0, OPEN_ALWAYS)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Creates a new file with the private access list at path and opens it for writing. It is an AlreadyExists error when
/// path already exists.
pub fn create_private_file(path: &Path) -> std::io::Result<File> {
    open_private(path, GENERIC_WRITE.0, CREATE_NEW)
}

/// Opens the existing file at path for reading and writing. A missing file is a NotFound error. Its contents and access
/// are not changed.
pub fn open_private_file(path: &Path) -> std::io::Result<File> {
    open_file(path, GENERIC_READ.0 | GENERIC_WRITE.0, OPEN_EXISTING, None)
}

/// The volume and the file index of the open file of handle.
fn identity(handle: HANDLE) -> std::io::Result<(u32, u64)> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: handle is an open file handle, and the call writes information.
    unsafe { GetFileInformationByHandle(handle, &mut information) }.map_err(io_error)?;
    Ok((
        information.dwVolumeSerialNumber,
        (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow),
    ))
}

/// Reports whether file is the file that path names now, which is the same volume and file index. A path that does not
/// exist names no file.
pub fn is_named_file(file: &File, path: &Path) -> Result<bool, String> {
    let opened = identity(HANDLE(file.as_raw_handle()))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    // The attributes are enough to read the identity, and backup semantics open a directory as well.
    let named = match std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode(private_share().0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
    {
        Ok(named) => named,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let named = identity(HANDLE(named.as_raw_handle()))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(opened == named)
}

/// The offset of the one byte that try_lock_file locks, the largest offset below the end of the signed 64-bit range. A
/// lock of LockFileEx refuses the reads and writes of other opens in its range, while flock of Unix is advisory and refuses
/// nothing, so the lock covers a byte after the end of any content and other opens still read the content of a held lock
/// file.
const LOCK_OFFSET: u64 = (1 << 63) - 2;

/// Takes LockFileEx(LOCKFILE_EXCLUSIVE_LOCK|LOCKFILE_FAIL_IMMEDIATELY) on the byte at LOCK_OFFSET of file. A lock held by
/// another open file is reported as false, not as an error. Windows releases the lock when the file closes or the process
/// ends.
pub fn try_lock_file(file: &File) -> std::io::Result<bool> {
    let mut overlapped = OVERLAPPED::default();
    overlapped.Anonymous.Anonymous.Offset = LOCK_OFFSET as u32;
    overlapped.Anonymous.Anonymous.OffsetHigh = (LOCK_OFFSET >> 32) as u32;
    // SAFETY: the handle of file is open, and overlapped lives until the call returns, which it does at once.
    match unsafe {
        LockFileEx(
            HANDLE(file.as_raw_handle()),
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            None,
            1,
            0,
            &mut overlapped,
        )
    } {
        Ok(()) => Ok(true),
        Err(error) if error.code() == ERROR_LOCK_VIOLATION.to_hresult() => Ok(false),
        Err(error) => Err(io_error(error)),
    }
}

/// Replaces the content of the file at path with data. It is created with the private access list when it does not exist.
/// The access of an existing file is not changed.
pub fn write_private_file(path: &Path, data: &[u8]) -> Result<(), String> {
    open_private(path, GENERIC_WRITE.0, CREATE_ALWAYS)
        .and_then(|mut file| file.write_all(data))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// The access list of descriptor. It is null for a NULL list, which allows every access to everyone.
pub(super) fn access_list(
    descriptor: PSECURITY_DESCRIPTOR,
) -> windows::core::Result<Option<*mut ACL>> {
    let (mut present, mut defaulted) = (BOOL::default(), BOOL::default());
    let mut dacl = std::ptr::null_mut();
    // SAFETY: descriptor is a valid descriptor, and the call stores a pointer into it.
    unsafe { GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted) }?;
    Ok(present.as_bool().then_some(dacl))
}

/// Replaces the access list of the persistent service directory path with the private access list, as chmod 0700 replaces
/// its mode. Windows passes the inheritable entry to the files and directories in it that inherit their access.
pub fn secure_service_directory(path: &Path) -> Result<(), String> {
    let user = User::current()?.text()?;
    with_descriptor(&private_directory_access(&user), |descriptor| {
        let dacl = access_list(descriptor)
            .map_err(|error| format!("private access list: {error}"))?
            .ok_or("private access list: the descriptor has no access list")?;
        let name = wide(path);
        // SAFETY: name is a NUL-terminated path, and dacl points into the descriptor that is valid during the call.
        unsafe {
            SetNamedSecurityInfoW(
                PCWSTR(name.as_ptr()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(dacl),
                None,
            )
        }
        .checked()
        .map_err(|error| {
            format!(
                "{} cannot be made private: {}",
                path.display(),
                io_error(error)
            )
        })
    })
}

/// Creates path as a directory that only the current user can access, together with its parent directories. When it
/// already exists, the kind, the owner and the access list are checked in turn.
#[cfg(feature = "diagnostics")]
pub fn private_directory(path: &Path) -> Result<(), String> {
    with_private_attributes(true, |attributes| {
        if let Some(parent) = path.parent() {
            create_directories(parent, attributes)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        match create_directory(path, attributes) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    })??;
    let metadata =
        std::fs::symlink_metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !metadata.is_dir() {
        return Err(format!("{} is not a directory", path.display()));
    }
    let name = wide(path);
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: name is a NUL-terminated path, and the call stores an allocation in descriptor.
    unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut descriptor,
        )
    }
    .checked()
    .map_err(|error| format!("{}: {}", path.display(), io_error(error)))?;
    let checked =
        User::current().and_then(|user| check_private_access(path, descriptor, user.sid()));
    free_local(descriptor.0)?;
    checked
}

/// Fails when descriptor names an owner other than user, or when its access list allows any other SID, which is the
/// Windows form of a mode other than 0700. An entry that denies access takes nothing from the check. The checked private
/// directory of the diagnostics build is its only caller.
#[cfg(any(test, feature = "diagnostics"))]
pub(super) fn check_private_access(
    path: &Path,
    descriptor: PSECURITY_DESCRIPTOR,
    user: PSID,
) -> Result<(), String> {
    use windows::Win32::Security::{
        ACCESS_ALLOWED_ACE, EqualSid, GetAce, GetSecurityDescriptorOwner,
    };
    use windows::Win32::System::SystemServices::{ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE};

    let mut owner = PSID::default();
    let mut defaulted = BOOL::default();
    // SAFETY: descriptor is a valid descriptor, and the call stores a pointer into it.
    unsafe { GetSecurityDescriptorOwner(descriptor, &mut owner, &mut defaulted) }
        .map_err(|error| format!("{}: owner: {error}", path.display()))?;
    // EqualSid answers FALSE for two different SIDs, which the crate gives as an error.
    // SAFETY: both SIDs are valid for the call.
    if owner.is_invalid() || unsafe { EqualSid(owner, user) }.is_err() {
        return Err(format!("{} belongs to another user", path.display()));
    }
    let dacl = access_list(descriptor)
        .map_err(|error| format!("{}: access list: {error}", path.display()))?
        .ok_or_else(|| format!("{}: access list: the descriptor has none", path.display()))?;
    // A NULL list allows every access to everyone.
    if dacl.is_null() {
        return Err(format!(
            "{} grants access to everyone, want the current user alone",
            path.display()
        ));
    }
    // SAFETY: dacl points to a valid list inside descriptor.
    let count = unsafe { (*dacl).AceCount };
    for index in 0..u32::from(count) {
        let mut entry = std::ptr::null_mut::<c_void>();
        // SAFETY: index is below the entry count of the list, and the call stores a pointer into it.
        unsafe { GetAce(dacl, index, &mut entry) }
            .map_err(|error| format!("{}: access entry {index}: {error}", path.display()))?;
        let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
        // SAFETY: every entry starts with its header.
        let kind = u32::from(unsafe { (*entry).Header.AceType });
        match kind {
            ACCESS_DENIED_ACE_TYPE => {}
            ACCESS_ALLOWED_ACE_TYPE => {
                // SAFETY: an allowing entry holds its SID from SidStart on.
                let sid = PSID(unsafe { std::ptr::addr_of_mut!((*entry).SidStart) }.cast());
                // SAFETY: both SIDs are valid for the call.
                if unsafe { EqualSid(sid, user) }.is_err() {
                    return Err(format!(
                        "{} grants access to {}, want the current user alone",
                        path.display(),
                        sid_text(sid)?
                    ));
                }
            }
            other => {
                return Err(format!(
                    "{} has an access entry of type {other}, want the current user alone",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "private_files_test.rs"]
mod tests;
