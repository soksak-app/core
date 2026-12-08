//! The operations of the operating system that the sok tests use. Windows has symbolic links, the end of a process by its
//! handle, the access list of an unreadable file and the named pipe of the endpoint, and no signals; it keeps no Unix mode and
//! names no file with bytes that are not UTF-16 text, so the tests that need one of those end with the reason.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::Shutdown;
use std::path::Path;

use std::os::windows::ffi::OsStrExt;

use soksak_sok::platform::pipe::{PipeConnection, PipeListener};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_PARAMETER, HANDLE,
    HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetTokenInformation,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Diagnostics::Debug::{
    FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS, FormatMessageW,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_TERMINATE, TerminateProcess,
};
use windows::core::{PCWSTR, PWSTR};

/// Sets the part of a Unix mode that Windows keeps, as os.Chmod of Go sets it: Windows keeps no Unix mode, so the mode sets only
/// the read-only attribute, which a mode without the write bit of the owner sets and a mode with it clears.
pub fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_readonly(mode & 0o200 == 0);
    std::fs::set_permissions(path, permissions)
}

/// Makes the folder at path unwritable for each user, this user included: a protected access list whose first entry denies the user
/// of this process the creation of files and folders in it and whose second gives that user full access, so the owner can still
/// change the list. It is the meaning of the mode 0555 that the tests of an unwritable folder use on the other systems.
pub fn make_unwritable(path: &Path) -> std::io::Result<()> {
    let user = user_sid()?;
    set_access_list(path, &format!("D:P(D;;0x6;;;{user})(A;;FA;;;{user})"))
}

/// Gives the folder at path the private access of its user again, the meaning of the mode 0755, so the folder of the test can be
/// removed.
pub fn make_writable(path: &Path) -> std::io::Result<()> {
    set_access_list(path, &format!("D:P(A;;FA;;;{})", user_sid()?))
}

/// The program file of a path that names a program without the extension of Windows: the path with .exe, the file that the hosts
/// and the sok start for it (docs/spec/sidecars.md#executable-file).
pub fn executable_path(path: &str) -> String {
    format!("{path}.exe")
}

/// The reason that a test reads no Unix mode: Windows keeps no Unix mode of a file, and a process has no umask.
pub fn unix_modes() -> Result<(), String> {
    Err("windows keeps no unix mode of a file, and a process has no umask".to_string())
}

/// The reason that a test runs no fixture program that is a script of sh: a plain Windows has no /bin/sh.
pub fn script_fixtures() -> Result<(), String> {
    Err("the fixture program is a script of sh, and a plain windows has no /bin/sh".to_string())
}

/// Makes the file at path unreadable for each user, this user included: a protected access list whose first entry denies the user of
/// this process FILE_READ_DATA and whose second gives that user full access, so the owner can still change the list. It is the
/// meaning of the mode 000 that the tests of an unreadable file use on the other systems.
pub fn make_unreadable(path: &Path) -> std::io::Result<()> {
    let user = user_sid()?;
    set_access_list(path, &format!("D:P(D;;0x1;;;{user})(A;;FA;;;{user})"))
}

/// Gives the file at path the private access of its user again, a protected access list that gives the user of this process alone
/// full access, the meaning of the mode 0600, so the folder of the test can be removed.
pub fn make_readable(path: &Path) -> std::io::Result<()> {
    set_access_list(path, &format!("D:P(A;;FA;;;{})", user_sid()?))
}

/// The text that the contract cli.file.errors-name-the-path-and-the-reason states for a Windows error code: the English (United
/// States) message of the system without its trailing line break. The tests need the English messages of the system.
pub fn system_text(code: i32) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: the buffer holds its length in units for the whole call, and FORMAT_MESSAGE_IGNORE_INSERTS reads no arguments.
    let length = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
            None,
            code as u32,
            0x0409,
            PWSTR(buffer.as_mut_ptr()),
            buffer.len() as u32,
            None,
        )
    };
    assert!(
        length != 0,
        "the system has no English (United States) message for the error code {code}: {}",
        std::io::Error::last_os_error()
    );
    String::from_utf16(&buffer[..length as usize])
        .expect("the message is UTF-16 text")
        .trim_end_matches(['\r', '\n'])
        .to_string()
}

/// The error of the system for a read that the access list of a file refuses: ERROR_ACCESS_DENIED.
pub fn denied_read() -> std::io::Error {
    std::io::Error::from_raw_os_error(ERROR_ACCESS_DENIED.0 as i32)
}

/// The SID of the user of this process as text (`S-1-5-…`).
fn user_sid() -> std::io::Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess returns the pseudo handle of this process, and token receives the handle of its token.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(std::io::Error::other)?;
    let user = token_user(token);
    // SAFETY: the token was opened above and is closed once.
    let closed = unsafe { CloseHandle(token) };
    let user = user?;
    closed.map_err(std::io::Error::other)?;
    let mut text = PWSTR::null();
    // SAFETY: the buffer starts with the TOKEN_USER structure that GetTokenInformation wrote, and text receives a string that
    // LocalFree releases.
    unsafe { ConvertSidToStringSidW((*user.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text) }
        .map_err(std::io::Error::other)?;
    // SAFETY: the function wrote a NUL-terminated string.
    let sid = unsafe { text.to_string() };
    // SAFETY: the string was allocated by LocalAlloc and is released once.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid.map_err(std::io::Error::other)
}

/// The TOKEN_USER structure of the token, in a buffer of u64 that aligns it.
fn token_user(token: HANDLE) -> std::io::Result<Vec<u64>> {
    let mut length = 0u32;
    // SAFETY: the first call asks only for the length; it fails with ERROR_INSUFFICIENT_BUFFER, which the length answers.
    match unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut length) } {
        Err(error) if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {}
        Ok(()) => {
            return Err(std::io::Error::other(
                "the user of the process token: no length was asked for",
            ));
        }
        Err(error) => return Err(std::io::Error::other(error)),
    }
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: the buffer holds length bytes.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        )
    }
    .map_err(std::io::Error::other)?;
    Ok(buffer)
}

/// Sets the protected access list of the security descriptor text on the file at path.
fn set_access_list(path: &Path, text: &str) -> std::io::Result<()> {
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
    .map_err(std::io::Error::other)?;
    let result = set_descriptor_access_list(path, descriptor);
    // SAFETY: the descriptor was allocated by LocalAlloc and is released once.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    result
}

/// Sets the access list of the descriptor on the file at path, protected from the entries of its folder.
fn set_descriptor_access_list(
    path: &Path,
    descriptor: PSECURITY_DESCRIPTOR,
) -> std::io::Result<()> {
    let mut present = windows::core::BOOL::default();
    let mut defaulted = windows::core::BOOL::default();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    // SAFETY: the descriptor is valid, and the three places receive its parts.
    unsafe { GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted) }
        .map_err(std::io::Error::other)?;
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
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
        return Err(std::io::Error::from_raw_os_error(result.0 as i32));
    }
    Ok(())
}

/// The whole environment of a sok that a test starts with the home folder home: USERPROFILE, the home under which the sok finds the folders of
/// the agents, AppData in home, under which it finds its configuration directory (docs/spec/cli.md#operating-systems), and the
/// SystemRoot of the test process, which Windows needs to load the libraries of the system into a program.
pub fn sok_environment(home: &Path) -> Vec<(&'static str, std::ffi::OsString)> {
    let root = std::env::var_os("SystemRoot")
        .filter(|root| !root.is_empty())
        .expect("%SystemRoot% of the test process is defined");
    vec![
        ("USERPROFILE", home.as_os_str().to_os_string()),
        (
            "AppData",
            home.join("AppData").join("Roaming").into_os_string(),
        ),
        ("SystemRoot", root),
    ]
}

/// The refusal of the default configuration folder of a sok whose environment `sok_environment` gave for a home folder that is
/// not UTF-8, written with the escaped home: the folder is under %AppData%, which is `AppDataRoaming` in the home, and the escape
/// doubles each backslash.
pub fn config_folder_refusal(escaped_home: &str) -> String {
    format!("%AppData% is not UTF-8: {escaped_home}\\\\AppData\\\\Roaming")
}

/// The working directory of an agent session whose Unix form is path: an absolute path of Windows is a path on a volume, here C:,
/// whose separators are backslashes.
pub fn session_cwd(path: &str) -> String {
    format!("C:{}", path.replace('/', "\\"))
}

/// The encoded cwd of Claude Code for the working directory of `session_cwd` whose Unix form encodes to folder: the volume C: is
/// written C-, and each backslash is a `-` as each slash is, so the folder of a short path gets C- before it.
pub fn session_folder(folder: &str) -> String {
    format!("C-{folder}")
}

/// The member of a folder-name case that holds the pair of this system (docs/spec/cases/conversation-folder-names.json).
pub const FOLDER_CASE_FORM: Option<&str> = Some("windows");

/// The effective user id of this process, which Windows does not have.
pub fn effective_user() -> u32 {
    panic!("the effective user id is not implemented on windows")
}

/// The mode of the file or directory at path, with the kind of the file, as os.Stat of Go reports it on Windows: Windows keeps no
/// Unix mode, so a file has 0666 and a folder 0777, without the write bits when the read-only attribute is set.
pub fn mode(path: &Path) -> std::io::Result<u32> {
    let metadata = std::fs::metadata(path)?;
    let (kind, all) = if metadata.is_dir() {
        (0o040000, 0o777)
    } else {
        (0o100000, 0o666)
    };
    let write = if metadata.permissions().readonly() {
        0o222
    } else {
        0
    };
    Ok(kind | (all & !write))
}

/// Creates a symbolic link at link that names target, a directory link for a directory and a file link otherwise.
pub fn symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) -> std::io::Result<()> {
    let (target, link) = (target.as_ref(), link.as_ref());
    let resolved = link
        .parent()
        .map_or_else(|| target.to_path_buf(), |parent| parent.join(target));
    if resolved.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

/// A file name that is not UTF-8, a name of UTF-16 units with the unpaired surrogate U+D800, and the escaped bytes that a refusal
/// of it writes: the standard library encodes the surrogate as the three bytes ED A0 80.
pub fn not_utf8_name() -> (std::ffi::OsString, &'static str) {
    use std::os::windows::ffi::OsStringExt;
    (
        std::ffi::OsString::from_wide(&[0x61, 0xD800, 0x62]),
        "a\\xed\\xa0\\x80b",
    )
}

/// Writes a program file named name in folder and returns its path: a program of Windows is a file whose extension PATHEXT
/// names, so an executable file is name.exe and another file is name without an extension.
pub fn program_file(
    folder: &Path,
    name: &str,
    executable: bool,
) -> std::io::Result<std::path::PathBuf> {
    let path = if executable {
        folder.join(format!("{name}.exe"))
    } else {
        folder.join(name)
    };
    std::fs::write(&path, "#!/bin/sh\n")?;
    Ok(path)
}

/// An operating system text of prefix, the UTF-16 units invalid and suffix, which is not UTF-8: Windows keeps the environment as
/// UTF-16 units, so the text holds an unpaired surrogate.
pub fn not_utf8_text(prefix: &str, invalid: &[u16], suffix: &str) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let units: Vec<u16> = prefix
        .encode_utf16()
        .chain(invalid.iter().copied())
        .chain(suffix.encode_utf16())
        .collect();
    std::ffi::OsString::from_wide(&units)
}

/// An operating system text of the bytes, which need not be UTF-8.
pub fn os_text(_bytes: &[u8]) -> std::ffi::OsString {
    panic!("a file name of bytes is not implemented on windows")
}

/// The signal that ended a child: Windows ends every process with an exit code and no process by a signal.
pub fn exit_signal(_status: std::process::ExitStatus) -> Option<i32> {
    None
}

/// Ends the process pid; a process that does not exist has ended.
pub fn end_process(pid: u32) -> std::io::Result<()> {
    // SAFETY: OpenProcess takes a process id; the handle is closed below.
    let process = match unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(error) => return Err(std::io::Error::other(error)),
    };
    // SAFETY: the handle has the right to terminate the process.
    let ended = unsafe { TerminateProcess(process, 1) };
    // SAFETY: the handle was opened above and is closed once.
    let closed = unsafe { CloseHandle(process) };
    ended.map_err(std::io::Error::other)?;
    closed.map_err(std::io::Error::other)
}

/// Makes command the leader of a new process group, the group to which interrupt sends its event. A Ctrl+Break event to the
/// group of the test would end the test itself.
pub fn prepare_interrupt(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(windows::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP.0);
}

/// Sends the interrupt of Windows to the process pid, which prepare_interrupt made the leader of its process group: a Ctrl+Break
/// event of the console to that group, which sok receives as SIGINT.
pub fn interrupt(pid: u32) -> std::io::Result<()> {
    use windows::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
    // SAFETY: the call takes the event and the group by value.
    unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid) }.map_err(|error| {
        std::io::Error::other(format!("the Ctrl+Break event to the process group {pid}: {error}"))
    })
}

/// The transport of the endpoint that a test writes in endpoint.json: the named pipe (docs/spec/endpoint.md#transport).
pub const ENDPOINT_TRANSPORT: &str = "pipe";

/// The address of the endpoint that a test listens on at path: a pipe name is no path of the file system, so the name is the
/// path under `\\.\pipe\` with each backslash written as a slash, the one character that a pipe name cannot hold.
pub fn endpoint_address(path: &Path) -> String {
    format!(
        r"\\.\pipe\{}",
        path.display().to_string().replace('\\', "/")
    )
}

/// The listener of the endpoint of a test, the named pipe of `endpoint_address` of its path, which the clones share.
pub struct LocalListener(std::sync::Arc<PipeListener>);

impl LocalListener {
    pub fn bind(path: impl AsRef<Path>) -> std::io::Result<Self> {
        PipeListener::create(&endpoint_address(path.as_ref()))
            .map(|listener| Self(std::sync::Arc::new(listener)))
            .map_err(std::io::Error::other)
    }
    pub fn accept(&self) -> std::io::Result<(LocalStream, ())> {
        let connection = self.0.accept().map_err(std::io::Error::other)?;
        Ok((LocalStream(connection), ()))
    }
    pub fn try_clone(&self) -> std::io::Result<Self> {
        Ok(Self(std::sync::Arc::clone(&self.0)))
    }
}

/// Wakes the accept of listener so that its loop sees that the player closes: the stop of the pipe listener. A connection would
/// wait forever when a client of the test took the instance that no accept will connect, since a pipe has no backlog.
pub fn wake_accept(listener: &LocalListener, _address: &str) -> std::io::Result<()> {
    listener.0.stop().map_err(std::io::Error::other)
}

/// A connection to the endpoint of a test, one end of its named pipe.
pub struct LocalStream(PipeConnection);

impl LocalStream {
    /// Connects to the endpoint at address, the name of its pipe.
    pub fn connect(address: impl AsRef<Path>) -> std::io::Result<Self> {
        let address = address.as_ref();
        let name = address.to_str().ok_or_else(|| {
            std::io::Error::other(format!("{} is no pipe name", address.display()))
        })?;
        PipeConnection::open(name)
            .map(Self)
            .map_err(std::io::Error::other)
    }
    pub fn try_clone(&self) -> std::io::Result<Self> {
        self.0.duplicate().map(Self).map_err(std::io::Error::other)
    }
    /// Ends the reads and the writes of every clone of the connection; a pipe has no half of a connection to end.
    pub fn shutdown(&self, how: Shutdown) -> std::io::Result<()> {
        if how != Shutdown::Both {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "a named pipe ends both directions at once",
            ));
        }
        self.0.end().map_err(std::io::Error::other)
    }
}

impl Read for LocalStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for LocalStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.write(buffer)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// The member of docs/spec/cases/setup/hook-files.json and of each of its cases that holds the hook entries and the install bytes of
/// Windows.
pub fn hook_case_form() -> Option<&'static str> {
    Some("windows")
}

/// The process of the shell that the hook entry names (docs/spec/agent-roles.md#session-restart-hook): powershell.exe with -Command
/// for the shell powershell, as Claude Code runs it, and cmd.exe /C with the line of commandWindows in quotes, as Codex runs it. Its
/// environment holds only the PATHEXT of the test process, to which a test adds its own, because both shells find a program on
/// PATH by the extensions that PATHEXT names, as in the session of an agent. Each shell is the program of the system, PowerShell of
/// %SystemRoot% and the command processor of %ComSpec%, as Codex takes it, since the PATH of the test names no folder of the system.
pub fn hook_command(entry: &serde_json::Value) -> Result<std::process::Command, String> {
    use std::os::windows::process::CommandExt;
    let variable = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .ok_or(format!("%{name}% of the test process is not defined"))
    };
    let extensions = variable("PATHEXT")?;
    let mut process = if entry["shell"] == "powershell" {
        let command = entry["command"]
            .as_str()
            .ok_or_else(|| format!("the hook entry {entry} has no command"))?;
        let powershell = Path::new(&variable("SystemRoot")?)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        let mut process = std::process::Command::new(powershell);
        process.args(["-NoProfile", "-NonInteractive", "-Command", command]);
        process
    } else if let Some(line) = entry["commandWindows"].as_str() {
        let mut process = std::process::Command::new(variable("ComSpec")?);
        process.raw_arg(format!("/C \"{line}\""));
        process
    } else {
        return Err(format!("the hook entry {entry} names no shell of windows"));
    };
    process.env_clear().env("PATHEXT", extensions);
    Ok(process)
}
