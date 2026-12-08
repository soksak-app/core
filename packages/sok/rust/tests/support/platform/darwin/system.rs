//! The operations of the operating system that the sok tests use: file modes, symbolic links, a name that is not UTF-8, the end
//! of a process, the signal that ended a child and the local socket of the case player.

#![allow(dead_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The listener and the stream of a local socket: a Unix socket. Only the tests of the case player take them, as each test
/// takes a part of this module.
#[allow(unused_imports)]
pub use std::os::unix::net::{UnixListener as LocalListener, UnixStream as LocalStream};

/// The transport of the endpoint that a test writes in endpoint.json: the Unix socket.
pub const ENDPOINT_TRANSPORT: &str = "unix";

/// The address of the endpoint that a test listens on at path: the path of its socket.
pub fn endpoint_address(path: &Path) -> String {
    path.display().to_string()
}

/// Wakes the accept of listener, whose address is address, so that its loop sees that the player closes: a connection to the
/// socket, which the backlog of the socket takes also when no accept waits.
pub fn wake_accept(_listener: &LocalListener, address: &str) -> std::io::Result<()> {
    LocalStream::connect(address).map(drop)
}

/// Sets the Unix mode of the file or directory at path.
pub fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

/// Makes the folder at path unwritable for each user that its permissions bind, this user included: the mode 0555.
pub fn make_unwritable(path: &Path) -> std::io::Result<()> {
    set_mode(path, 0o555)
}

/// Gives the folder at path the mode 0755 again, so the folder of the test can be removed.
pub fn make_writable(path: &Path) -> std::io::Result<()> {
    set_mode(path, 0o755)
}

/// The program file of a path that names a program: the path itself.
pub fn executable_path(path: &str) -> String {
    path.to_string()
}

/// Whether a test sends a signal to a process: this system sends one.
pub fn signals() -> Result<(), String> {
    Ok(())
}

/// Whether a test sets the file size limit of a process: a shell sets it (ulimit -f), past which a write fails with EFBIG.
pub fn file_size_limit() -> Result<(), String> {
    Ok(())
}

/// Whether a test reads Unix modes: this system keeps the Unix mode of a file, and a process has a umask.
pub fn unix_modes() -> Result<(), String> {
    Ok(())
}

/// Whether a test runs a fixture program that is a script of sh: this system runs it with /bin/sh.
pub fn script_fixtures() -> Result<(), String> {
    Ok(())
}

/// Makes the file at path unreadable for each user that its permissions bind, this user included: the mode 000.
pub fn make_unreadable(path: &Path) -> std::io::Result<()> {
    set_mode(path, 0o000)
}

/// Gives the file at path the private access of its user again, the mode 0600, so the folder of the test can be removed.
pub fn make_readable(path: &Path) -> std::io::Result<()> {
    set_mode(path, 0o600)
}

/// The text that the system gives for an error code: the text of the C library, without the " (os error N)" that the standard
/// library appends (contract cli.file.errors-name-the-path-and-the-reason).
pub fn system_text(code: i32) -> String {
    let text = std::io::Error::from_raw_os_error(code).to_string();
    text.trim_end_matches(&format!(" (os error {code})"))
        .to_string()
}

/// The error of the system for a read that the permissions of a file refuse: EACCES.
pub fn denied_read() -> std::io::Error {
    std::io::Error::from_raw_os_error(libc::EACCES)
}

/// The whole environment of a sok that a test starts with the home folder home: HOME, under which the sok finds its
/// configuration directory and the folders of the agents.
pub fn sok_environment(home: &Path) -> Vec<(&'static str, std::ffi::OsString)> {
    vec![("HOME", home.as_os_str().to_os_string())]
}

/// The refusal of the default configuration folder of a sok whose environment `sok_environment` gave for a home folder that is
/// not UTF-8, written with the escaped home: the folder is under HOME.
pub fn config_folder_refusal(escaped_home: &str) -> String {
    format!("HOME is not UTF-8: {escaped_home}")
}

/// The working directory of an agent session whose Unix form is path, the path itself.
pub fn session_cwd(path: &str) -> String {
    path.to_string()
}

/// The encoded cwd of Claude Code for the working directory of `session_cwd` whose Unix form encodes to folder, the folder itself.
pub fn session_folder(folder: &str) -> String {
    folder.to_string()
}

/// The member of a folder-name case that holds the pair of this system: none, the pair of the case itself
/// (docs/spec/cases/conversation-folder-names.json).
pub const FOLDER_CASE_FORM: Option<&str> = None;

/// The effective user id of this process.
pub fn effective_user() -> u32 {
    // SAFETY: geteuid reads the effective uid and takes no arguments or memory.
    unsafe { libc::geteuid() }
}

/// The Unix mode of the file or directory at path, with the kind of the file.
pub fn mode(path: &Path) -> std::io::Result<u32> {
    Ok(std::fs::metadata(path)?.permissions().mode())
}

/// Creates a symbolic link at link that names target.
pub fn symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A file name that is not UTF-8, a name of bytes, and the escaped bytes that a refusal of it writes.
pub fn not_utf8_name() -> (std::ffi::OsString, &'static str) {
    (os_text(b"a\xffb"), "a\\xffb")
}

/// Writes a program file named name in folder, with the mode 0700 when it is executable and 0600 otherwise, and returns its path.
pub fn program_file(
    folder: &Path,
    name: &str,
    executable: bool,
) -> std::io::Result<std::path::PathBuf> {
    let path = folder.join(name);
    std::fs::write(&path, "#!/bin/sh\n")?;
    set_mode(&path, if executable { 0o700 } else { 0o600 })?;
    Ok(path)
}

/// An operating system text of prefix, the bytes invalid and suffix, which is not UTF-8: a value of the environment is bytes.
pub fn not_utf8_text(prefix: &str, invalid: &[u16], suffix: &str) -> std::ffi::OsString {
    let mut bytes = prefix.as_bytes().to_vec();
    bytes.extend(
        invalid
            .iter()
            .map(|byte| u8::try_from(*byte).expect("a byte")),
    );
    bytes.extend_from_slice(suffix.as_bytes());
    os_text(&bytes)
}

/// An operating system text of the bytes, which need not be UTF-8.
pub fn os_text(bytes: &[u8]) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::OsStr::from_bytes(bytes).to_os_string()
}

/// The signal that ended a child, or None when it exited with a code.
pub fn exit_signal(status: std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.signal()
}

/// Ends the process pid with SIGKILL; a process that does not exist has ended.
pub fn end_process(pid: u32) -> std::io::Result<()> {
    // SAFETY: kill(2) takes a process id and a signal number.
    if unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error);
        }
    }
    Ok(())
}

/// Asks the process pid to terminate with SIGTERM.
pub fn request_termination(pid: u32) -> std::io::Result<()> {
    // SAFETY: kill(2) takes a process id and a signal number.
    if unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// The member of docs/spec/cases/setup/hook-files.json and of each of its cases that holds the hook entries and the install bytes of
/// this system: none, the file itself holds those of macOS and Linux.
pub fn hook_case_form() -> Option<&'static str> {
    None
}

/// The process with which its agent runs the hook entry on this system: /bin/sh -c with the command of the entry, as Claude Code
/// and Codex run a hook here (docs/spec/agent-roles.md#session-restart-hook), with an empty environment, to which a test adds its
/// own: sh finds a program on PATH by its name alone.
pub fn hook_command(entry: &serde_json::Value) -> Result<std::process::Command, String> {
    let command = entry["command"]
        .as_str()
        .ok_or_else(|| format!("the hook entry {entry} has no command"))?;
    let mut process = std::process::Command::new("/bin/sh");
    process.arg("-c").arg(command).env_clear();
    Ok(process)
}
