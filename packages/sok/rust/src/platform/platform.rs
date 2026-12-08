//! Operating system specific behavior of the command line and the selection of the implementation for the current operating system. Operating system specific code lives only under `<os>/` of this
//! directory.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::PoisonError;

/// One endpoint connection.
pub trait Connection: Read + Write + Send {
    /// A second handle of this connection, so one thread reads while another writes (docs/spec/cli.md#mcp-server).
    fn try_clone(&self) -> Result<Box<dyn Connection>, String>;
    /// A function that closes this connection from another thread. A thread that waits for a read receives an error that the connection closed.
    fn closer(&self) -> Result<Box<dyn Fn() -> Result<(), String> + Send>, String>;
    /// Closes the connection and returns the result.
    fn close(self: Box<Self>) -> Result<(), String>;
}

/// The value of the user PATH variable as the system keeps it: the text without its references expanded, and whether the value
/// expands references (REG_EXPAND_SZ on Windows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserPathValue {
    pub text: String,
    pub expands: bool,
}

/// The variable PATH of the user that the system keeps apart from a shell, the value Path of HKCU\Environment on Windows
/// (docs/spec/cli.md#user-path-registration).
pub trait UserPathVariable {
    /// The character that separates the entries of the value, which a registration keeps as the person wrote them.
    fn separator(&self) -> char;
    /// The value, or None when the variable does not exist.
    fn read(&self) -> Result<Option<UserPathValue>, String>;
    /// Stores the value with its kind of expansion and announces the change to the programs of the session.
    fn write(&self, value: &UserPathValue) -> Result<(), String>;
}

/// Operating system specific behavior.
pub trait Platform {
    /// Ok when the process pid is running.
    fn process_running(&self, pid: i32) -> Result<(), String>;
    /// Checks whether `pid` is the live sidecar service process that published the endpoint whose modification time is
    /// `published`: a process that started later received the pid after the publisher ended
    /// (docs/spec/persistent-services.md#endpoint-publisher). The hosts read it before they reuse an endpoint, and the
    /// installer before it changes the version of a sidecar (docs/spec/persistent-services.md#updates).
    fn service_process_exists(
        &self,
        pid: u32,
        published: std::time::SystemTime,
    ) -> Result<bool, String>;
    /// The transport of endpoint.json that this system connects to, and the name of its connections in a refusal of another
    /// transport: `unix` and unix sockets on Unix, `pipe` and named pipes on Windows (docs/spec/endpoint.md#transport).
    fn endpoint_transport(&self) -> (&'static str, &'static str);
    /// Connects to the address of endpoint.json.
    fn connect(&self, address: &str) -> Result<Box<dyn Connection>, String>;
    /// Calls interrupted with the name of the first interrupt signal (`SIGINT`, `SIGTERM`) when it arrives.
    fn on_interrupt(&self, interrupted: Box<dyn FnOnce(&'static str) + Send>)
    -> Result<(), String>;
    /// The user configuration folder, at the same location as os.UserConfigDir of Go.
    fn config_dir(&self) -> Result<PathBuf, String>;
    /// The file names under which a folder of PATH holds the program name, in the order of the search: the name on Unix; on
    /// Windows the name itself when it has a program extension of PATHEXT, and otherwise the name with each extension of
    /// PATHEXT in order, as the command processor searches.
    /// A PATHEXT that is no Unicode text is an error, because no list of extensions can be read from it.
    fn program_file_names(&self, name: &str) -> Result<Vec<String>, String>;
    /// The file that the system starts for a declared executable path of a sidecar: the path itself on macOS and Linux, and
    /// the path with `.exe` appended on Windows (docs/spec/sidecars.md#executable-file). The hosts start a sidecar and
    /// `sok debug replay` starts a replay executable through it.
    fn program_file(&self, declared: &std::path::Path) -> std::path::PathBuf;
    /// The path of the `file:` URL of the absolute path, before its escapes: the path itself on macOS and Linux, and on Windows `/`
    /// and the path on a drive letter with `/` for each separator, as RFC 8089 writes it (docs/spec/installation.md#file-urls). A
    /// path that is no UTF-8 text is an error, and on Windows a path that is not on a drive letter.
    fn url_path(&self, path: &std::path::Path) -> Result<String, String>;
    /// The path of the file that the path of a `file:` URL names, with its escapes read: the inverse of `url_path`. On Windows a
    /// URL path that does not begin with `/`, a drive letter, `:` and `/` is an error.
    fn local_path(&self, url_path: &str) -> Result<String, String>;
    /// The name of the program file at path: its file name, on Windows without a program extension of PATHEXT, so sok.exe is
    /// named sok there; None for a path without a file name of UTF-8. A PATHEXT that is no Unicode text is an error.
    fn program_name(&self, path: &std::path::Path) -> Result<Option<String>, String>;
    /// Whether the file at path, which metadata describes, is a regular file that the system runs as a program: one with an
    /// execute bit on Unix, and one whose extension is a program extension of PATHEXT on Windows.
    /// A PATHEXT that is no Unicode text is an error.
    fn executable(
        &self,
        path: &std::path::Path,
        metadata: &std::fs::Metadata,
    ) -> Result<bool, String>;
    /// The release key (`<os>-<arch>`) of this platform; an architecture without a key is an error.
    fn key(&self) -> Result<String, String>;
    /// Ok when this operating system has the user PATH registration, and otherwise the reason that it has none
    /// (docs/spec/cli.md#user-path-registration).
    fn user_path(&self) -> Result<(), String>;
    /// The variable of the environment that names the home of the person: HOME on macOS and Linux, USERPROFILE on Windows
    /// (docs/spec/cli.md#operating-systems).
    fn home_variable(&self) -> &'static str;
    /// The user PATH variable of the system, which the user PATH registration edits in place of startup files and links, or None
    /// where the login shells read the registration from startup files (docs/spec/cli.md#user-path-registration).
    fn user_path_variable(&self) -> Option<Box<dyn UserPathVariable>>;
    /// The user configuration folder of the person whose home is `home` and whose login shell has the variables, which holds the
    /// setup record of the user PATH registration (docs/spec/cli.md#user-path-registration).
    fn user_config_folder(
        &self,
        home: &std::path::Path,
        variables: &std::collections::BTreeMap<String, String>,
    ) -> Result<PathBuf, String>;
    /// Opens or creates the user setup lock with private access (mode 0600 on Unix) and refuses a symbolic link.
    fn open_agent_setup_lock_file(&self, path: &std::path::Path) -> Result<std::fs::File, String>;
    /// Creates the missing folders of the path with private access (mode 0700 on Unix) and leaves the existing folders unchanged.
    fn create_private_folders(&self, path: &std::path::Path) -> Result<(), String>;
    /// Creates a symbolic link at `link` that names `target`.
    fn create_symlink(
        &self,
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()>;
    /// Whether the effective user of this process owns the folder at path, read without following a symbolic link at path.
    fn owns_folder(&self, path: &std::path::Path) -> Result<bool, String>;
    /// Sets the mode of an unpacked file to 0755 for an executable and to 0644 otherwise.
    fn set_executable(&self, path: &std::path::Path, executable: bool) -> Result<(), String>;
    /// Closes the file at path and returns the result. The drop of the standard library discards the result of closing.
    fn close_file(&self, file: std::fs::File, path: &std::path::Path) -> Result<(), String>;
    /// Extracts the release file of an application into the folder (docs/spec/installation.md#application-forms).
    fn extract_bundle(
        &self,
        release: &std::path::Path,
        folder: &std::path::Path,
    ) -> Result<(), String>;
    /// The version that the application at the path declares.
    fn bundle_version(&self, bundle: &std::path::Path) -> Result<String, String>;
    /// Whether the folder at the path is an application of this platform: a bundle on macOS, an application folder on Linux. A
    /// path that does not exist is no application; another error of reading the path is an error.
    fn is_bundle(&self, path: &std::path::Path) -> Result<bool, String>;
    /// The application that holds the executable at the path, or None when the executable runs outside an application.
    fn executable_bundle(
        &self,
        executable: &std::path::Path,
    ) -> Result<Option<std::path::PathBuf>, String>;
    /// Waits until the operating system reports that the process pid ended. It takes no time limit.
    fn wait_process_end(&self, pid: i32) -> Result<(), String>;
    /// Copies an application to a destination that does not exist, also across volumes, keeping its modes and, on macOS, its
    /// signature.
    fn copy_bundle(
        &self,
        source: &std::path::Path,
        destination: &std::path::Path,
    ) -> Result<(), String>;
    /// The system-wide monotonic clock in nanoseconds that the events carry as `mono_ns` (docs/spec/logging.md#event). It is
    /// the clock of the native library, so events of different processes compare.
    fn monotonic_nanos(&self) -> Result<u64, String>;
    /// Opens the index file at the path for reading and writing, and creates it with the mode of a private file when it does not exist.
    fn open_index(&self, path: &std::path::Path) -> Result<std::fs::File, String>;
    /// Takes an exclusive advisory lock on the open file and waits until it holds it, so the processes that update one index exclude
    /// each other (docs/spec/logging.md#index). Closing the file releases the lock.
    fn lock_file(&self, file: &std::fs::File) -> Result<(), String>;
    /// Takes the exclusive lock of the configuration ownership on the open process lock file at the path without waiting
    /// (docs/spec/endpoint.md#discovery): `flock(LOCK_EX|LOCK_NB)` on Unix, and on Windows `LockFileEx` on the one byte at
    /// offset 2^63 − 2, so another open still reads the owner that the file names. It answers false when another open file
    /// holds the lock. Closing the file releases the lock.
    fn try_lock_file(&self, file: &std::fs::File, path: &std::path::Path) -> Result<bool, String>;
    /// Whether the open file is the file at the path (the same device and the same index).
    fn same_file(&self, file: &std::fs::File, path: &std::path::Path) -> Result<bool, String>;
    /// Creates and restricts the event-log directory to the current user (mode 0700 on Unix).
    fn prepare_log_directory(&self, path: &std::path::Path) -> Result<(), String>;
    /// Creates a new event-log file for appending with private access (mode 0600 on Unix).
    fn create_log_file(&self, path: &std::path::Path) -> Result<std::fs::File, String>;
    /// Opens an event-log file for appending, creating it with private access when absent.
    fn append_log_file(&self, path: &std::path::Path) -> Result<std::fs::File, String>;
    /// Creates a new file with a unique name beside path, with private access (mode 0600 on Unix), and returns it with its path:
    /// a replacement of path writes it and renames it over path (docs/spec/cli.md#operating-systems). A failure names path.
    fn create_replacement_file(
        &self,
        path: &std::path::Path,
    ) -> Result<(std::fs::File, PathBuf), String>;
    /// Moves the file at from over the file at to in one step, so a reader of to finds the earlier file or the new one and an open
    /// of the earlier file keeps reading it (docs/spec/cli.md#operating-systems).
    fn replace_file(&self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()>;
    /// Opens the file at path for reading and leaves it free to be replaced or removed while it is open, as a reader of a file
    /// that another process replaces needs (docs/spec/cli.md#operating-systems).
    fn open_shared_file(&self, path: &std::path::Path) -> std::io::Result<std::fs::File>;
    /// Opens or creates the configuration ownership lock with private access (mode 0600 on Unix).
    fn open_process_lock_file(&self, path: &std::path::Path) -> Result<std::fs::File, String>;
    /// Starts a new instance of the application bundle with the arguments. It activates the new instance only when
    /// activate is set.
    fn open_application(
        &self,
        bundle: &std::path::Path,
        arguments: &[String],
        activate: bool,
    ) -> Result<(), String>;
    /// Whether the file system that holds the path is mounted read-only (docs/spec/cli.md#mcp-registration).
    fn read_only_volume(&self, path: &std::path::Path) -> Result<bool, String>;
    /// Whether the sok at the path may be registered as the MCP server: on macOS only the sok of an application bundle,
    /// in `Contents/MacOS` of a folder whose name ends in `.app` (docs/spec/cli.md#mcp-registration).
    fn registrable_sok(&self, sok: &std::path::Path) -> Result<bool, String>;
    /// Replaces this process with the program and the arguments, with the same environment. It returns only on a failure, with its
    /// text.
    fn exec(&self, program: &std::path::Path, arguments: &[String]) -> String;
    /// The members after the member type of the entry of the session restart hook that sok setup writes into the hook file of the
    /// agent, where line is the shell line of the hook (docs/spec/agent-roles.md#session-restart-hook): the member command with the
    /// line on macOS and Linux, and on Windows the members of the entry that names a shell of Windows.
    fn hook_entry(&self, agent: HookAgent, line: &str) -> Vec<(&'static str, String)>;
}

/// The agent whose hook file holds an entry of the session restart hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookAgent {
    /// Claude Code, whose hook file is settings.json of a Claude folder.
    Claude,
    /// Codex, whose hook file is hooks.json of the Codex folder.
    Codex,
}

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
mod darwin;

#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod linux;

#[cfg(windows)]
#[path = "windows/windows.rs"]
mod windows;

// `native` returns the implementation of the current operating system.
#[cfg(target_os = "macos")]
use darwin::native;

#[cfg(target_os = "linux")]
use linux::native;

#[cfg(windows)]
use windows::native;

// `system_error_text` is the text of an error code of the current operating system (contract
// cli.file.errors-name-the-path-and-the-reason).
#[cfg(target_os = "macos")]
pub(crate) use darwin::system_error_text;

#[cfg(target_os = "linux")]
pub(crate) use linux::system_error_text;

#[cfg(windows)]
pub(crate) use windows::system_error_text;

/// The named pipe of the local endpoint, which the host listens on and the sok connects to on Windows.
#[cfg(windows)]
pub use windows::pipe;

/// The implementation that `register` set in place of the one of the operating system; a test of an operation registers one
/// that records the calls of the operation, as the Go library does with platform.Register.
static REGISTERED: std::sync::Mutex<Option<std::sync::Arc<dyn Platform + Send + Sync>>> =
    std::sync::Mutex::new(None);

/// Sets the implementation that `current` returns, or with None the one of the operating system again.
pub fn register(platform: Option<std::sync::Arc<dyn Platform + Send + Sync>>) {
    let registered = REGISTERED.lock();
    // default: a poisoned lock holds a valid registration.
    *registered.unwrap_or_else(PoisonError::into_inner) = platform;
}

/// The registered implementation, or the implementation for the current operating system.
/// Reads the whole file at path through `open_shared_file` of the current platform, so a replacement of the file by another
/// process does not fail while it is read (docs/spec/cli.md#operating-systems).
pub fn read_shared_file(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    let mut file = current()
        .map_err(std::io::Error::other)?
        .open_shared_file(path)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    Ok(data)
}

/// Moves the file at from over the file at to through `replace_file` of the current platform (docs/spec/cli.md#operating-systems).
pub fn replace_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    current()
        .map_err(std::io::Error::other)?
        .replace_file(from, to)
}

/// Moves a temporary file of `tempfile` over the file at to through `replace_file`, as its `persist` does without the fallback
/// to `MoveFileExW` (docs/spec/cli.md#operating-systems). `keep` takes the temporary attribute of Windows off the file first, as
/// `persist` does; a failed replace removes the file, and a removal that fails is added to the error.
pub fn persist_file(file: tempfile::NamedTempFile, to: &std::path::Path) -> std::io::Result<()> {
    let (handle, path) = file.into_parts();
    drop(handle);
    let path = path.keep().map_err(|error| error.error)?;
    replace_file(&path, to).map_err(|error| match std::fs::remove_file(&path) {
        Err(removed) if removed.kind() != std::io::ErrorKind::NotFound => std::io::Error::new(
            error.kind(),
            format!("{error}; cleanup {}: {removed}", path.display()),
        ),
        _ => error,
    })
}

pub fn current() -> Result<std::sync::Arc<dyn Platform + Send + Sync>, String> {
    let registered = REGISTERED.lock();
    // default: a poisoned lock holds a valid registration.
    let registered = registered.unwrap_or_else(PoisonError::into_inner);
    if let Some(platform) = registered.clone() {
        return Ok(platform);
    }
    Ok(native())
}

#[cfg(test)]
#[path = "platform_test.rs"]
mod tests;
