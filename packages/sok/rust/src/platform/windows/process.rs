use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, IntoRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND,
    ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_PARAMETER, ERROR_LOCK_VIOLATION, ERROR_PATH_NOT_FOUND,
    ERROR_SUCCESS, FILETIME, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, EqualSid, GetSecurityDescriptorDacl, GetTokenInformation,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CREATE_NEW, CreateDirectoryW, CreateFileW, DELETE,
    FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_CREATION_DISPOSITION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_RENAME_INFO,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES, FILE_WRITE_EA,
    FileRenameInfoEx, GetFileInformationByHandle, GetVolumeInformationW, GetVolumePathNameW,
    LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx, OPEN_ALWAYS, OPEN_EXISTING,
    READ_CONTROL, SYNCHRONIZE, SetFileInformationByHandle,
};
use windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows::Win32::System::IO::OVERLAPPED;
use windows::Win32::System::SystemServices::FILE_READ_ONLY_VOLUME;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, INFINITE, OpenProcess, OpenProcessToken,
    PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTimePrecise;
use windows::core::{PCWSTR, PWSTR};

use super::super::{Connection, HookAgent, Platform};
use super::Windows;
use super::application;
use super::unsupported;

/// The one byte of the process lock that the hosts lock (docs/spec/endpoint.md#discovery): a lock of LockFileEx refuses the reads
/// and writes of other opens in its range, so the lock covers a byte after the end of any content and a command that finds the
/// lock held still reads the owner that the file names.
const PROCESS_LOCK_OFFSET: u64 = (1 << 63) - 2;

/// The text of a path for a wide function of Windows, ended by a NUL.
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// An open process, or none when no process has the identifier; Windows answers ERROR_INVALID_PARAMETER for such an identifier. The
/// handle is closed when the value is dropped: a process handle holds no data, so its close has no result to report.
fn open_process(
    pid: u32,
    access: PROCESS_ACCESS_RIGHTS,
) -> Result<Option<OwnedHandle>, windows::core::Error> {
    if pid == 0 {
        return Ok(None);
    }
    // SAFETY: OpenProcess takes no pointer.
    match unsafe { OpenProcess(access, false, pid) } {
        Ok(handle) => {
            // SAFETY: the handle was just opened and nothing else owns it.
            Ok(Some(unsafe { OwnedHandle::from_raw_handle(handle.0) }))
        }
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether the opened process ended, from the state of its process object, which Windows signals at the end of the process.
fn ended(process: &OwnedHandle) -> Result<bool, String> {
    // SAFETY: the handle is an open process handle.
    let event = unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) };
    if event == WAIT_OBJECT_0 {
        Ok(true)
    } else if event == WAIT_TIMEOUT {
        Ok(false)
    } else {
        Err(format!(
            "WaitForSingleObject returned {:#x}: {}",
            event.0,
            std::io::Error::last_os_error()
        ))
    }
}

/// The access that the process checks ask for: the creation time and the token, and the wait for the end.
const PROCESS_ACCESS: PROCESS_ACCESS_RIGHTS =
    PROCESS_ACCESS_RIGHTS(PROCESS_QUERY_LIMITED_INFORMATION.0 | PROCESS_SYNCHRONIZE.0);

/// Whether ERROR_ACCESS_DENIED is the error.
fn access_denied(error: &windows::core::Error) -> bool {
    error.code() == ERROR_ACCESS_DENIED.to_hresult()
}

/// The user of the token of the process, as the bytes of the TOKEN_USER structure, whose SID lies in the same buffer.
fn token_user(process: HANDLE) -> Result<Option<Vec<u64>>, String> {
    let mut token = HANDLE::default();
    // SAFETY: token is a valid place for the handle of the token.
    match unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } {
        Ok(()) => {}
        Err(error) if access_denied(&error) => return Ok(None),
        Err(error) => return Err(format!("OpenProcessToken: {error}")),
    }
    // SAFETY: the token was just opened and nothing else owns it.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let mut length = 0u32;
    // SAFETY: the first call asks only for the length; it fails with ERROR_INSUFFICIENT_BUFFER, which the length answers.
    match unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            None,
            0,
            &mut length,
        )
    } {
        Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {}
        Ok(()) => return Err("the user of the process token: no length was asked for".into()),
        Err(error) => {
            return Err(format!(
                "the length of the user of the process token: {error}"
            ));
        }
    }
    // A buffer of u64 aligns the TOKEN_USER structure that GetTokenInformation writes at its start.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer holds length bytes.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }
    .map_err(|error| format!("the user of the process token: {error}"))?;
    Ok(Some(buffer))
}

/// The SID of a TOKEN_USER buffer of token_user.
fn sid_of(buffer: &[u64]) -> windows::Win32::Security::PSID {
    // SAFETY: the buffer starts with the TOKEN_USER structure that GetTokenInformation wrote.
    unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid }
}

/// Whether the token of the opened process names the user of this process. A token that the user may not open belongs to another
/// user.
fn owned_by_user(process: &OwnedHandle) -> Result<bool, String> {
    let Some(owner) = token_user(HANDLE(process.as_raw_handle()))? else {
        return Ok(false);
    };
    // SAFETY: GetCurrentProcess returns the pseudo handle of this process, which needs no close.
    let current = token_user(unsafe { GetCurrentProcess() })?
        .ok_or_else(|| "the user of this process: the token cannot be opened".to_string())?;
    // SAFETY: both SIDs lie in their live buffers; EqualSid fails without an error when they differ.
    Ok(unsafe { EqualSid(sid_of(&owner), sid_of(&current)) }.is_ok())
}

/// The SID of the user of this process as text (`S-1-5-…`).
pub(super) fn user_sid() -> Result<String, String> {
    // SAFETY: GetCurrentProcess returns the pseudo handle of this process, which needs no close.
    let user = token_user(unsafe { GetCurrentProcess() })?
        .ok_or_else(|| "the user of this process: the token cannot be opened".to_string())?;
    let mut text = PWSTR::null();
    // SAFETY: the SID lies in its live buffer, and text receives a string that LocalFree releases.
    unsafe { ConvertSidToStringSidW(sid_of(&user), &mut text) }
        .map_err(|error| format!("the user of this process: {error}"))?;
    // SAFETY: the function wrote a NUL-terminated string.
    let sid = unsafe { text.to_string() };
    // SAFETY: the string was allocated by LocalAlloc and is released once.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid.map_err(|error| format!("the user of this process: {error}"))
}

/// The security descriptor that gives the user of this process full access and nobody else any: a protected access list with one
/// entry, so no entry of the parent folder is inherited. `inherit` lets the entry of a folder pass to the files and folders that are
/// created in it. It is the access of mode 0700 and 0600 on the other systems. LocalFree releases it when the value is dropped.
struct PrivateDescriptor(PSECURITY_DESCRIPTOR);

impl PrivateDescriptor {
    fn new(inherit: bool) -> Result<PrivateDescriptor, String> {
        let text = format!(
            "D:P(A;{};FA;;;{})",
            if inherit { "OICI" } else { "" },
            user_sid()?
        );
        let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: text is a NUL-terminated string, and descriptor receives a descriptor that LocalFree releases.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(text.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }
        .map_err(|error| format!("the private security descriptor: {error}"))?;
        Ok(PrivateDescriptor(descriptor))
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }

    /// The access list of the descriptor, which lives as long as the descriptor.
    fn dacl(&self) -> Result<*mut ACL, String> {
        let mut present = windows::core::BOOL::default();
        let mut defaulted = windows::core::BOOL::default();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        // SAFETY: the descriptor is valid, and the three places receive its parts.
        unsafe { GetSecurityDescriptorDacl(self.0, &mut present, &mut dacl, &mut defaulted) }
            .map_err(|error| format!("the private access list: {error}"))?;
        Ok(dacl)
    }
}

impl Drop for PrivateDescriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated by LocalAlloc and is released once; LocalFree of it cannot fail.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// Creates `path` and its missing parents with the descriptor, as `create_dir_all` does with a mode.
fn create_private_directories(path: &Path, descriptor: &PrivateDescriptor) -> std::io::Result<()> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => return Ok(()),
        Ok(_) => return Err(std::io::Error::from(std::io::ErrorKind::NotADirectory)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        create_private_directories(parent, descriptor)?;
    }
    let name = wide(path);
    let attributes = descriptor.attributes();
    // SAFETY: name is a NUL-terminated path, and the attributes point to the live descriptor.
    match unsafe { CreateDirectoryW(PCWSTR(name.as_ptr()), Some(&attributes)) } {
        Ok(()) => Ok(()),
        Err(error) if error.code() == ERROR_ALREADY_EXISTS.to_hresult() => Ok(()),
        Err(error) => Err(std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF)),
    }
}

/// Opens `path` with the access and the disposition, and creates it with private access when the disposition creates a file. The
/// share mode lets other open files read, write, rename and remove it, as the files of the other systems allow, so the owner of the
/// process lock removes the file before it closes it. An existing file keeps its access list.
fn open_private(
    path: &Path,
    access: u32,
    disposition: FILE_CREATION_DISPOSITION,
) -> Result<std::fs::File, String> {
    open_private_with(path, access, disposition, FILE_FLAGS_AND_ATTRIBUTES(0))
}

/// `open_private` with the flags of the open.
fn open_private_with(
    path: &Path,
    access: u32,
    disposition: FILE_CREATION_DISPOSITION,
    flags: FILE_FLAGS_AND_ATTRIBUTES,
) -> Result<std::fs::File, String> {
    let descriptor =
        PrivateDescriptor::new(false).map_err(|error| format!("{}: {error}", path.display()))?;
    open_with_descriptor(path, &descriptor, access, disposition, flags)
        .map_err(|error| crate::files::file_error(path.display(), &error))
}

/// Opens `path` with the access, the disposition and the flags, and gives a file that the open creates the descriptor as its
/// security descriptor.
fn open_with_descriptor(
    path: &Path,
    descriptor: &PrivateDescriptor,
    access: u32,
    disposition: FILE_CREATION_DISPOSITION,
    flags: FILE_FLAGS_AND_ATTRIBUTES,
) -> std::io::Result<std::fs::File> {
    let name = wide(path);
    let attributes = descriptor.attributes();
    // SAFETY: name is a NUL-terminated path, and the attributes point to the live descriptor.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            Some(&attributes),
            disposition,
            FILE_ATTRIBUTE_NORMAL | flags,
            None,
        )
    }
    .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))?;
    // SAFETY: the handle was just opened and nothing else owns it.
    Ok(unsafe { std::fs::File::from_raw_handle(handle.0) })
}

/// The flags of FILE_RENAME_INFO for `FileRenameInfoEx`: FILE_RENAME_FLAG_REPLACE_IF_EXISTS and FILE_RENAME_FLAG_POSIX_SEMANTICS,
/// which the bindings do not define.
const FILE_RENAME_FLAG_REPLACE_IF_EXISTS: u32 = 0x1;
const FILE_RENAME_FLAG_POSIX_SEMANTICS: u32 = 0x2;

/// The access of a file that is written only at its end: every right of writing except FILE_WRITE_DATA, as the append mode of the
/// standard library asks for.
const APPEND_ACCESS: u32 =
    FILE_APPEND_DATA.0 | FILE_WRITE_ATTRIBUTES.0 | FILE_WRITE_EA.0 | READ_CONTROL.0 | SYNCHRONIZE.0;

/// The access of a file that is read and written.
const READ_WRITE_ACCESS: u32 = FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0;

/// The volume serial number and the file index of the open file, which name the file on its volume.
fn file_identity(handle: HANDLE) -> std::io::Result<(u32, u64)> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is an open file, and information receives its data.
    unsafe { GetFileInformationByHandle(handle, &mut information) }
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))?;
    Ok((
        information.dwVolumeSerialNumber,
        (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow),
    ))
}

impl Platform for Windows {
    /// Opens the process and reads whether its process object is signaled, which Windows sets at the end of the process. A process
    /// that the user may not open (ERROR_ACCESS_DENIED), such as one of another user, exists and is running, as EPERM of signal 0 is
    /// on the other systems.
    fn process_running(&self, pid: i32) -> Result<(), String> {
        let process = match open_process(pid.max(0) as u32, PROCESS_ACCESS) {
            Ok(Some(process)) => process,
            Ok(None) => {
                return Err(format!(
                    "process {pid} is not running: no process has the identifier"
                ));
            }
            Err(error) if access_denied(&error) => return Ok(()),
            Err(error) => return Err(format!("process {pid} is not running: {error}")),
        };
        if ended(&process).map_err(|error| format!("process {pid} is not running: {error}"))? {
            return Err(format!("process {pid} is not running: the process ended"));
        }
        Ok(())
    }

    fn endpoint_transport(&self) -> (&'static str, &'static str) {
        ("pipe", "named pipes")
    }

    /// Opens the named pipe of the endpoint (docs/spec/endpoint.md#transport).
    fn connect(&self, address: &str) -> Result<Box<dyn Connection>, String> {
        let connection = super::pipe::PipeConnection::open(address)
            .map_err(|error| format!("cannot connect to {error}"))?;
        Ok(Box::new(connection))
    }

    fn on_interrupt(
        &self,
        interrupted: Box<dyn FnOnce(&'static str) + Send>,
    ) -> Result<(), String> {
        Windows::on_interrupt(interrupted)
    }

    fn config_dir(&self) -> Result<PathBuf, String> {
        Windows::config_dir()
    }

    /// The declared path with `.exe` appended, the name that cargo and go build give an executable for Windows. The file is
    /// named here, because os/exec of Go tries each extension of PATHEXT for a path without one and so also starts a batch file
    /// of that name through cmd.exe, while the standard library of Rust tries only `.exe`; both hosts and both sok programs
    /// start the same file (docs/spec/sidecars.md#executable-file).
    fn program_file(&self, declared: &std::path::Path) -> std::path::PathBuf {
        let mut file = declared.as_os_str().to_owned();
        file.push(".exe");
        file.into()
    }

    /// The name itself when it has a program extension of PATHEXT, and otherwise the name with each extension of PATHEXT in its
    /// order, which the command processor tries in each folder of PATH.
    /// `/` and the path on a drive letter with `/` for each separator, as RFC 8089 writes a file of Windows: C:\a b names `/C:/a b`
    /// (docs/spec/installation.md#file-urls). A path of a share and an extended path, which begin with two separators, have no
    /// `file:` URL.
    fn url_path(&self, path: &std::path::Path) -> Result<String, String> {
        let text = path
            .to_str()
            .ok_or_else(|| format!("{} is not a UTF-8 path", path.display()))?;
        if !drive_path(text) {
            return Err(format!(
                "{text}: a file: URL names only a path on a drive letter"
            ));
        }
        Ok(format!("/{}", text.replace('\\', "/")))
    }

    /// The path on a drive letter that the URL path names, with \ for each `/`: `/C:/a b` names C:\a b.
    fn local_path(&self, url_path: &str) -> Result<String, String> {
        match url_path.strip_prefix('/') {
            Some(rest) if drive_path(rest) && rest.as_bytes()[2] == b'/' => {
                Ok(rest.replace('/', "\\"))
            }
            _ => Err("url names no path on a drive letter".to_string()),
        }
    }

    fn program_file_names(&self, name: &str) -> Result<Vec<String>, String> {
        let extensions = program_extensions()?;
        if program_extension(Path::new(name), extensions.as_deref()) {
            return Ok(vec![name.to_string()]);
        }
        Ok(extensions
            .as_deref()
            // default: Windows runs these extensions when PATHEXT is not set.
            .unwrap_or(DEFAULT_PROGRAM_EXTENSIONS)
            .split(';')
            .filter(|extension| !extension.is_empty())
            .map(|extension| format!("{name}{}", extension.to_lowercase()))
            .collect())
    }

    /// The file name of the path without its extension when that extension is a program extension of PATHEXT, the name by which
    /// the command processor runs the program.
    fn program_name(&self, path: &Path) -> Result<Option<String>, String> {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return Ok(None);
        };
        if program_extension(path, program_extensions()?.as_deref()) {
            Ok(path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_string))
        } else {
            Ok(Some(name.to_string()))
        }
    }

    /// Windows keeps no execute bit: the command processor and the search of a program run a file by its extension, so a program
    /// is a regular file whose extension is one of PATHEXT, or of `.COM;.EXE;.BAT;.CMD` when PATHEXT is not set.
    fn executable(&self, path: &Path, metadata: &std::fs::Metadata) -> Result<bool, String> {
        Ok(metadata.is_file() && program_extension(path, program_extensions()?.as_deref()))
    }

    /// Windows keeps no execute bit, and the only bit of the modes 0755 and 0644 that a file of Windows keeps is the write bit of
    /// the owner, which both set: the read-only attribute is cleared, as os.Chmod of Go does with these modes.
    fn set_executable(&self, path: &Path, _executable: bool) -> Result<(), String> {
        let mut permissions = std::fs::metadata(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))?
            .permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn close_file(&self, file: std::fs::File, path: &Path) -> Result<(), String> {
        let handle = file.into_raw_handle();
        // SAFETY: the handle was taken from the file, which no longer closes it.
        unsafe { CloseHandle(HANDLE(handle)) }.map_err(|error| {
            crate::files::file_error(
                path.display(),
                &std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF),
            )
        })
    }

    /// Creates the index file with private access when it does not exist.
    fn open_index(&self, path: &Path) -> Result<std::fs::File, String> {
        open_private(path, READ_WRITE_ACCESS, OPEN_ALWAYS)
    }

    /// Takes the exclusive LockFileEx of every byte of the file through `File::lock`, which excludes the other open files of the same
    /// file in every process and is the lock of the Go library. Windows releases it when the file is closed or the process ends.
    fn lock_file(&self, file: &std::fs::File) -> Result<(), String> {
        std::fs::File::lock(file).map_err(|error| format!("the file cannot be locked: {error}"))
    }

    /// Takes `LockFileEx(LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY)` on the byte at PROCESS_LOCK_OFFSET, the lock
    /// that the hosts take. A lock held by another open file is reported as false, not as an error. Windows releases the lock
    /// when the file closes or the process ends.
    fn try_lock_file(&self, file: &std::fs::File, path: &Path) -> Result<bool, String> {
        let mut overlapped = OVERLAPPED::default();
        overlapped.Anonymous.Anonymous.Offset = PROCESS_LOCK_OFFSET as u32;
        overlapped.Anonymous.Anonymous.OffsetHigh = (PROCESS_LOCK_OFFSET >> 32) as u32;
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
            Err(error) => Err(crate::ownership::lock_failure(
                path,
                &std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF),
            )),
        }
    }

    /// Compares the volume serial number and the file index of the open file and of the file at the path.
    fn same_file(&self, file: &std::fs::File, path: &Path) -> Result<bool, String> {
        let opened = file_identity(HANDLE(file.as_raw_handle()))
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        let name = wide(path);
        // SAFETY: name is a NUL-terminated path; the open asks for no access, and FILE_FLAG_BACKUP_SEMANTICS opens a folder too.
        let named = match unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(FILE_FLAG_BACKUP_SEMANTICS.0),
                None,
            )
        } {
            Ok(handle) => handle,
            Err(error)
                if error.code() == ERROR_FILE_NOT_FOUND.to_hresult()
                    || error.code() == ERROR_PATH_NOT_FOUND.to_hresult() =>
            {
                return Ok(false);
            }
            Err(error) => {
                return Err(crate::files::file_error(
                    path.display(),
                    &std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF),
                ));
            }
        };
        // SAFETY: the handle was just opened and nothing else owns it; a handle opened without access holds no data, so its close
        // has no result to report.
        let named = unsafe { OwnedHandle::from_raw_handle(named.0) };
        let named = file_identity(HANDLE(named.as_raw_handle()))
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        Ok(opened == named)
    }

    /// Creates the missing event-log directories with private access and restricts the final directory to the user of this
    /// process, as mode 0700 does on the other systems.
    fn prepare_log_directory(&self, path: &Path) -> Result<(), String> {
        let descriptor =
            PrivateDescriptor::new(true).map_err(|error| format!("{}: {error}", path.display()))?;
        create_private_directories(path, &descriptor)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        let dacl = descriptor
            .dacl()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let name = wide(path);
        // SAFETY: name is a NUL-terminated path, and the access list lives in the live descriptor.
        let result = unsafe {
            SetNamedSecurityInfoW(
                PCWSTR(name.as_ptr()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(dacl),
                None,
            )
        };
        if result.is_err() {
            return Err(crate::files::file_error(
                path.display(),
                &std::io::Error::from_raw_os_error(result.0 as i32),
            ));
        }
        Ok(())
    }

    fn create_log_file(&self, path: &Path) -> Result<std::fs::File, String> {
        open_private(path, APPEND_ACCESS, CREATE_NEW)
    }

    fn append_log_file(&self, path: &Path) -> Result<std::fs::File, String> {
        open_private(path, APPEND_ACCESS, OPEN_ALWAYS)
    }

    /// Creates a new file with a unique name beside path with private access, which `std::fs::rename` then moves over path,
    /// replacing an existing file in one step; the moved file keeps its access list. `tempfile` picks the unique name and
    /// replaces a name that exists, and each name is created here with CREATE_NEW and the private descriptor, because the files
    /// that `tempfile` creates take the access list that the folder passes to them. A failure names path.
    fn create_replacement_file(&self, path: &Path) -> Result<(std::fs::File, PathBuf), String> {
        let name = path
            .file_name()
            .ok_or_else(|| format!("{} has no file name", path.display()))?;
        let folder = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            // default: a bare file name is in the current folder.
            _ => Path::new("."),
        };
        let descriptor = PrivateDescriptor::new(false)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut prefix = std::ffi::OsString::from(".");
        prefix.push(name);
        prefix.push(".");
        tempfile::Builder::new()
            .prefix(&prefix)
            .make_in(folder, |temp| {
                open_with_descriptor(
                    temp,
                    &descriptor,
                    READ_WRITE_ACCESS,
                    CREATE_NEW,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                )
            })
            .and_then(|file| file.keep().map_err(|error| error.error))
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    /// Moves the file at from over the file at to through `SetFileInformationByHandle` with `FileRenameInfoEx` and the flags
    /// REPLACE_IF_EXISTS and POSIX_SEMANTICS: the name to is given to the new file in one step also while another open of the
    /// earlier file that shares deletion holds it, and that open keeps reading the earlier file. `std::fs::rename` falls back to
    /// `MoveFileExW`, which fails while such an open holds the file, so it is not used, and a volume without POSIX semantics fails
    /// the replace.
    fn replace_file(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        let target = std::path::absolute(to)?;
        let name: Vec<u16> = target.as_os_str().encode_wide().collect();
        let source = wide(from);
        // SAFETY: source is a NUL-terminated path.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(source.as_ptr()),
                DELETE.0 | SYNCHRONIZE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT,
                None,
            )
        }
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))?;
        // SAFETY: the handle was just opened and nothing else owns it; it is closed when the value is dropped.
        let file = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        // The buffer is of 8-byte words, so the handle in the structure is aligned; it holds the name with a terminating NUL.
        let offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
        let size = offset + (name.len() + 1) * 2;
        let mut buffer = vec![0u64; size.div_ceil(8)];
        let information = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: the buffer is zeroed, aligned for FILE_RENAME_INFO and holds the structure and the name after its offset.
        unsafe {
            (*information).Anonymous.Flags =
                FILE_RENAME_FLAG_REPLACE_IF_EXISTS | FILE_RENAME_FLAG_POSIX_SEMANTICS;
            (*information).FileNameLength = (name.len() * 2) as u32;
            std::ptr::copy_nonoverlapping(
                name.as_ptr(),
                buffer.as_mut_ptr().cast::<u8>().add(offset).cast::<u16>(),
                name.len(),
            );
        }
        // SAFETY: the handle is open with DELETE, and the buffer holds a FILE_RENAME_INFO of size bytes.
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileRenameInfoEx,
                buffer.as_ptr().cast(),
                size as u32,
            )
        }
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
    }

    /// Opens the file at path for reading and shares reading, writing and deletion, so another process may replace or remove the
    /// file while it is open.
    fn open_shared_file(&self, path: &Path) -> std::io::Result<std::fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .open(path)
    }

    fn open_process_lock_file(&self, path: &Path) -> Result<std::fs::File, String> {
        open_private(path, READ_WRITE_ACCESS, OPEN_ALWAYS)
    }

    /// Reads the interrupt time of the system without the time that the machine slept: `QueryUnbiasedInterruptTimePrecise`, whose
    /// unit is 100 ns, the clock of `mono_ns` that the hosts read on Windows.
    fn monotonic_nanos(&self) -> Result<u64, String> {
        // SAFETY: the function takes no argument of the caller and returns the time.
        let units = unsafe { QueryUnbiasedInterruptTimePrecise() };
        if units == 0 {
            return Err("the monotonic clock cannot be read: it returned zero".into());
        }
        units.checked_mul(100).ok_or_else(|| {
            format!(
                "the monotonic clock cannot be read: {units} units of 100 ns exceed the nanoseconds of u64"
            )
        })
    }

    /// The user PATH registration of Windows is the user variable Path (user_path_variable).
    fn user_path(&self) -> Result<(), String> {
        Ok(())
    }

    /// USERPROFILE, the folder of the profile of the user, which Windows sets in every logon and which the programs of Windows and
    /// claude take as the home; HOME is no variable of Windows.
    fn home_variable(&self) -> &'static str {
        "USERPROFILE"
    }

    /// The value Path of HKCU\Environment.
    fn user_path_variable(&self) -> Option<Box<dyn super::super::UserPathVariable>> {
        Some(Box::new(super::user_path::UserPath))
    }

    /// APPDATA of the environment when it is an absolute path, else AppData\Roaming of the home, the folder that
    /// os.UserConfigDir of Go names.
    fn user_config_folder(
        &self,
        home: &Path,
        variables: &std::collections::BTreeMap<String, String>,
    ) -> Result<PathBuf, String> {
        Ok(variables
            .get("APPDATA")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            // default: a missing, empty or relative APPDATA selects the roaming folder of the profile.
            .unwrap_or_else(|| home.join("AppData").join("Roaming")))
    }

    /// Opens or creates the user setup lock with private access and refuses a symbolic link: the open names the link itself
    /// (FILE_FLAG_OPEN_REPARSE_POINT), and an entry that is a reparse point fails as O_NOFOLLOW fails on the other systems.
    fn open_agent_setup_lock_file(&self, path: &Path) -> Result<std::fs::File, String> {
        let file = open_private_with(
            path,
            READ_WRITE_ACCESS,
            OPEN_ALWAYS,
            FILE_FLAG_OPEN_REPARSE_POINT,
        )?;
        let mut information = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the file is open, and information receives its data.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information) }
            .map_err(|error| {
                crate::files::file_error(
                    path.display(),
                    &std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF),
                )
            })?;
        if information.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(format!("{}: the path is a symbolic link", path.display()));
        }
        Ok(file)
    }

    /// Creates the missing folders of the path with private access and leaves the existing folders unchanged.
    fn create_private_folders(&self, path: &Path) -> Result<(), String> {
        let descriptor =
            PrivateDescriptor::new(true).map_err(|error| format!("{}: {error}", path.display()))?;
        create_private_directories(path, &descriptor)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn create_symlink(&self, target: &Path, link: &Path) -> std::io::Result<()> {
        unsupported::create_symlink(target, link)
    }

    /// Whether the owner of the folder at path, read without following a reparse point at path, is the user of the token of this
    /// process.
    fn owns_folder(&self, path: &Path) -> Result<bool, String> {
        let name = wide(path);
        let fail = |error: windows::core::Error| {
            crate::files::file_error(
                path.display(),
                &std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF),
            )
        };
        // SAFETY: name ends with a NUL; READ_CONTROL reads the security descriptor of the folder.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                READ_CONTROL.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                None,
            )
        }
        .map_err(fail)?;
        // SAFETY: the handle was just opened and nothing else owns it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        let mut owner = PSID::default();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the handle is open, owner points into descriptor, and LocalFree releases descriptor.
        let code = unsafe {
            GetSecurityInfo(
                HANDLE(handle.as_raw_handle()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                Some(&mut owner),
                None,
                None,
                None,
                Some(&mut descriptor),
            )
        };
        if code != ERROR_SUCCESS {
            return Err(crate::files::file_error(
                path.display(),
                &std::io::Error::from_raw_os_error(code.0 as i32),
            ));
        }
        // SAFETY: GetCurrentProcess returns the pseudo handle of this process, which needs no close.
        let current = token_user(unsafe { GetCurrentProcess() }).and_then(|user| {
            user.ok_or_else(|| "the user of this process: the token cannot be opened".to_string())
        });
        // SAFETY: both SIDs lie in their live buffers; EqualSid fails without an error when they differ.
        let owned = current.map(|current| unsafe { EqualSid(owner, sid_of(&current)) }.is_ok());
        // SAFETY: descriptor was allocated by GetSecurityInfo and is released once; LocalFree returns no error to report.
        unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
        owned
    }

    fn extract_bundle(&self, zip: &Path, folder: &Path) -> Result<(), String> {
        application::extract_bundle(zip, folder)
    }

    /// Checks whether pid is the live process that published the persistent service endpoint whose modification time is
    /// `published` (docs/spec/persistent-services.md#endpoint-publisher). A pid that names no process has ended, and so has a process
    /// whose process object is signaled, which a handle of another process keeps after the end; a process that the user may not
    /// open, or whose token names another user, did not publish the endpoint, because the service runs as the user of the host; and
    /// a process that started later than `published` received the pid after the publisher ended.
    fn service_process_exists(
        &self,
        pid: u32,
        published: std::time::SystemTime,
    ) -> Result<bool, String> {
        let fail = |error: String| format!("cannot inspect service process {pid}: {error}");
        let process = match open_process(pid, PROCESS_ACCESS) {
            Ok(Some(process)) => process,
            Ok(None) => return Ok(false),
            Err(error) if access_denied(&error) => return Ok(false),
            Err(error) => return Err(fail(error.to_string())),
        };
        if ended(&process).map_err(fail)? {
            return Ok(false);
        }
        let owned = owned_by_user(&process).map_err(fail)?;
        let (mut creation, mut exit, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: the handle is an open process handle, and the four places receive its times.
        unsafe {
            GetProcessTimes(
                HANDLE(process.as_raw_handle()),
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        }
        .map_err(|error| fail(format!("GetProcessTimes: {error}")))?;
        // A FILETIME counts 100 ns from 1601-01-01, 11644473600 s before the Unix epoch.
        let units = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
        let since_unix = units
            .checked_sub(11_644_473_600 * 10_000_000)
            .ok_or_else(|| fail(format!("the creation time {units} is before 1970")))?;
        let started = std::time::UNIX_EPOCH + std::time::Duration::from_nanos(since_unix * 100);
        Ok(owned && started <= published)
    }

    /// Waits for the process object of pid, which Windows signals at the end of the process, so no timer asks whether it ended. It
    /// takes no time limit: the wait ends by the end of the process, or at once when no process has the identifier.
    fn wait_process_end(&self, pid: i32) -> Result<(), String> {
        let process = match open_process(pid.max(0) as u32, PROCESS_SYNCHRONIZE) {
            Ok(Some(process)) => process,
            Ok(None) => return Ok(()),
            Err(error) => return Err(format!("cannot wait for process {pid}: {error}")),
        };
        // SAFETY: the handle is an open process handle.
        let event = unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), INFINITE) };
        if event != WAIT_OBJECT_0 {
            return Err(format!(
                "cannot wait for process {pid}: WaitForSingleObject returned {:#x}: {}",
                event.0,
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    fn copy_bundle(&self, source: &Path, destination: &Path) -> Result<(), String> {
        application::copy_bundle(source, destination)
    }

    fn open_application(
        &self,
        bundle: &Path,
        arguments: &[String],
        activate: bool,
    ) -> Result<(), String> {
        application::open(bundle, arguments, activate)
    }

    fn bundle_version(&self, bundle: &Path) -> Result<String, String> {
        application::bundle_version(bundle)
    }

    fn is_bundle(&self, path: &Path) -> Result<bool, String> {
        application::is_bundle(path)
    }

    fn executable_bundle(&self, executable: &Path) -> Result<Option<PathBuf>, String> {
        application::executable_bundle(executable)
    }

    fn key(&self) -> Result<String, String> {
        match std::env::consts::ARCH {
            "aarch64" => Ok("windows-arm64".into()),
            "x86_64" => Ok("windows-x64".into()),
            other => Err(format!("windows/{other} has no platform key")),
        }
    }

    /// Reads the flags of the volume that holds the path; FILE_READ_ONLY_VOLUME is the flag of a volume that is mounted read-only.
    fn read_only_volume(&self, path: &Path) -> Result<bool, String> {
        Ok((self.volume_flags)(path)? & FILE_READ_ONLY_VOLUME != 0)
    }

    /// Every sok: Windows has no application bundle, and the application folder is a folder of the person, so the running sok is
    /// registered as it is.
    fn registrable_sok(&self, _sok: &Path) -> Result<bool, String> {
        Ok(true)
    }

    /// Starts the program as a child process with the arguments, the environment and the standard handles of sok, waits for it
    /// and exits with its exit code, because Windows has no exec that replaces the program of a process
    /// (docs/spec/cli.md#operating-systems). The console delivers a Ctrl+C or a Ctrl+Break to every process attached to it, so the
    /// child receives it itself; sok takes both events while it waits and does not act on them, so it ends only after the child.
    /// It returns only when the child does not start or its wait fails.
    fn exec(&self, program: &Path, arguments: &[String]) -> String {
        // SAFETY: take_interrupt is a function of the process for its whole life.
        if let Err(error) = unsafe { SetConsoleCtrlHandler(Some(take_interrupt), true) } {
            return format!("exec {}: SetConsoleCtrlHandler: {error}", program.display());
        }
        let mut child = match std::process::Command::new(program).args(arguments).spawn() {
            Ok(child) => child,
            Err(error) => {
                return format!(
                    "exec {}: {}",
                    program.display(),
                    crate::files::os_reason(&error)
                );
            }
        };
        match child.wait() {
            // default: a process of Windows always ends with an exit code.
            Ok(status) => std::process::exit(status.code().unwrap_or(1)),
            Err(error) => format!(
                "exec {}: wait: {}",
                program.display(),
                crate::files::os_reason(&error)
            ),
        }
    }

    fn hook_entry(&self, agent: HookAgent, line: &str) -> Vec<(&'static str, String)> {
        super::hook::entry(agent, line)
    }
}

/// The console control handler of a sok that waits for the sok that it started in its place: it takes a Ctrl+C and a Ctrl+Break,
/// which the child receives itself, and leaves every other event to the next handler.
unsafe extern "system" fn take_interrupt(event: u32) -> windows::core::BOOL {
    (event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT).into()
}

/// Whether path begins with a drive letter, `:` and a separator.
fn drive_path(path: &str) -> bool {
    matches!(path.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic())
}

/// Whether the extension of path is one of extensions, a PATHEXT list, or of the default list `.COM;.EXE;.BAT;.CMD`, without
/// regard to letter case.
pub(crate) fn program_extension(path: &Path, extensions: Option<&str>) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    extensions
        // default: Windows runs these extensions when PATHEXT is not set.
        .unwrap_or(DEFAULT_PROGRAM_EXTENSIONS)
        .split(';')
        .filter_map(|listed| listed.strip_prefix('.'))
        .any(|listed| listed.eq_ignore_ascii_case(extension))
}

/// The program extensions when PATHEXT is not set: the extensions that the command processor runs by default.
const DEFAULT_PROGRAM_EXTENSIONS: &str = ".COM;.EXE;.BAT;.CMD";

/// The program extensions of the process: PATHEXT, or None when it is not set or empty, which leaves the default list. This is
/// the one reading of PATHEXT of the Rust sok and the Rust host.
pub(crate) fn program_extensions() -> Result<Option<String>, String> {
    program_extensions_of(std::env::var("PATHEXT"))
}

/// The program extensions of a read of PATHEXT. A value that is no Unicode text is an error, because no list of extensions can be read
/// from it and the default list would decide in its place.
pub(crate) fn program_extensions_of(
    read: Result<String, std::env::VarError>,
) -> Result<Option<String>, String> {
    match read {
        Ok(value) => Ok((!value.is_empty()).then_some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(value)) => Err(format!(
            "PATHEXT holds no Unicode text: {}",
            value.to_string_lossy()
        )),
    }
}

/// The flags of the file system of the volume that holds the path: the root of its volume from GetVolumePathNameW and the flags of
/// that root from GetVolumeInformationW.
pub(super) fn volume_flags(path: &Path) -> Result<u32, String> {
    let fail = |error: windows::core::Error| {
        crate::files::file_error(
            path.display(),
            &std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF),
        )
    };
    let name = wide(path);
    let mut volume = vec![0u16; 32768];
    // SAFETY: name is a NUL-terminated path, and volume receives the root of its volume.
    unsafe { GetVolumePathNameW(PCWSTR(name.as_ptr()), &mut volume) }.map_err(fail)?;
    let mut flags = 0u32;
    // SAFETY: volume holds the NUL-terminated root, and flags receives the flags of the volume.
    unsafe {
        GetVolumeInformationW(
            PCWSTR(volume.as_ptr()),
            None,
            None,
            None,
            Some(&mut flags),
            None,
        )
    }
    .map_err(fail)?;
    Ok(flags)
}

#[cfg(test)]
#[path = "process_test.rs"]
mod tests;
