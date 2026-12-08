use std::path::PathBuf;

use super::super::{Connection, HookAgent, Platform};
use super::Linux;
use super::application;

impl Platform for Linux {
    /// Checks with signal 0 whether the process exists. A process of another user (EPERM) is running too. A pid that is not
    /// positive names no single process: kill(2) sends to a process group or to every process for 0 and the negative numbers.
    fn process_running(&self, pid: i32) -> Result<(), String> {
        if pid <= 0 {
            return Err(format!(
                "process {pid} is not running: no process has this pid"
            ));
        }
        // SAFETY: kill sends signal 0 only to check that the process exists and does not touch memory.
        if unsafe { libc::kill(pid, 0) } == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::EPERM) {
            return Ok(());
        }
        Err(format!(
            "process {pid} is not running: {}",
            crate::files::os_reason(&error)
        ))
    }

    fn endpoint_transport(&self) -> (&'static str, &'static str) {
        ("unix", "unix sockets")
    }

    fn connect(&self, address: &str) -> Result<Box<dyn Connection>, String> {
        Linux::connect(address)
    }

    fn on_interrupt(
        &self,
        interrupted: Box<dyn FnOnce(&'static str) + Send>,
    ) -> Result<(), String> {
        Linux::on_interrupt(interrupted)
    }

    fn config_dir(&self) -> Result<PathBuf, String> {
        Linux::config_dir()
    }

    /// The declared path itself: macOS and Linux start an executable by its name without an extension
    /// (docs/spec/sidecars.md#executable-file).
    fn program_file(&self, declared: &std::path::Path) -> std::path::PathBuf {
        declared.to_path_buf()
    }

    /// The path itself: a `file:` URL of a unix system writes the path of the file (docs/spec/installation.md#file-urls).
    fn url_path(&self, path: &std::path::Path) -> Result<String, String> {
        path.to_str()
            .map(str::to_string)
            .ok_or_else(|| format!("{} is not a UTF-8 path", path.display()))
    }

    /// The path of the URL itself: a `file:` URL of a unix system writes the path of the file.
    fn local_path(&self, url_path: &str) -> Result<String, String> {
        Ok(url_path.to_string())
    }

    /// The name alone: a program file of Unix has no extension of its kind.
    fn program_file_names(&self, name: &str) -> Result<Vec<String>, String> {
        Ok(vec![name.to_string()])
    }

    /// The file name of the path: a program file of Unix has no extension of its kind.
    fn program_name(&self, path: &std::path::Path) -> Result<Option<String>, String> {
        Ok(path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string))
    }

    fn executable(
        &self,
        _path: &std::path::Path,
        metadata: &std::fs::Metadata,
    ) -> Result<bool, String> {
        use std::os::unix::fs::PermissionsExt;
        Ok(metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    }

    fn set_executable(&self, path: &std::path::Path, executable: bool) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let mode = if executable { 0o755 } else { 0o644 };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn close_file(&self, file: std::fs::File, path: &std::path::Path) -> Result<(), String> {
        use std::os::unix::io::IntoRawFd;
        let fd = file.into_raw_fd();
        if unsafe { libc::close(fd) } == 0 {
            Ok(())
        } else {
            let error = std::io::Error::last_os_error();
            Err(crate::files::file_error(path.display(), &error))
        }
    }

    /// Creates the index file with the mode 0600 when it does not exist.
    fn open_index(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    /// Takes `flock(LOCK_EX)` on the file, which excludes the other open files of the same file in every process.
    fn lock_file(&self, file: &std::fs::File) -> Result<(), String> {
        use std::os::unix::io::AsRawFd;
        // SAFETY: flock only reads the descriptor of the open file.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
            Ok(())
        } else {
            Err(format!(
                "the file cannot be locked: {}",
                std::io::Error::last_os_error()
            ))
        }
    }

    /// Takes `flock(LOCK_EX|LOCK_NB)` on the file through the standard library, the lock that the host takes. A lock held by
    /// another open file is reported as false, not as an error.
    fn try_lock_file(&self, file: &std::fs::File, path: &std::path::Path) -> Result<bool, String> {
        match file.try_lock() {
            Ok(()) => Ok(true),
            Err(std::fs::TryLockError::WouldBlock) => Ok(false),
            Err(std::fs::TryLockError::Error(error)) => {
                Err(crate::ownership::lock_failure(path, &error))
            }
        }
    }

    fn same_file(&self, file: &std::fs::File, path: &std::path::Path) -> Result<bool, String> {
        use std::os::unix::fs::MetadataExt;
        let opened = file
            .metadata()
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        match std::fs::metadata(path) {
            Ok(named) => Ok(opened.dev() == named.dev() && opened.ino() == named.ino()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(crate::files::file_error(path.display(), &error)),
        }
    }

    fn prepare_log_directory(&self, path: &std::path::Path) -> Result<(), String> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn create_log_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .create_new(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn append_log_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    /// Creates a new file with a unique name beside path, with private access (mode 0600), that a replacement of path writes and
    /// renames over it. A failure names path.
    fn create_replacement_file(
        &self,
        path: &std::path::Path,
    ) -> Result<(std::fs::File, PathBuf), String> {
        use std::os::unix::fs::OpenOptionsExt;
        let name = path
            .file_name()
            .ok_or_else(|| format!("{} has no file name", path.display()))?;
        let folder = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            // default: a bare file name is in the current folder.
            _ => std::path::Path::new("."),
        };
        let mut prefix = std::ffi::OsString::from(".");
        prefix.push(name);
        prefix.push(".");
        tempfile::Builder::new()
            .prefix(&prefix)
            .make_in(folder, |temp| {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(temp)
            })
            .and_then(|file| file.keep().map_err(|error| error.error))
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    /// rename(2) replaces the name in one step while an open of the earlier file keeps reading it.
    fn replace_file(&self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        std::fs::rename(from, to)
    }

    /// An open file does not keep it from being replaced or removed.
    fn open_shared_file(&self, path: &std::path::Path) -> std::io::Result<std::fs::File> {
        std::fs::File::open(path)
    }

    fn open_process_lock_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    /// Reads `CLOCK_MONOTONIC`.
    fn monotonic_nanos(&self) -> Result<u64, String> {
        let mut now = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: clock_gettime writes only the timespec that is passed.
        if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) } != 0 {
            return Err(format!(
                "the monotonic clock cannot be read: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(now.tv_sec as u64 * 1_000_000_000 + now.tv_nsec as u64)
    }

    /// The login shells of Linux read the startup files that the user PATH registration edits.
    fn user_path(&self) -> Result<(), String> {
        Ok(())
    }

    /// HOME, the home of the person on this system.
    fn home_variable(&self) -> &'static str {
        "HOME"
    }

    /// None: the login shells read the user PATH registration from startup files.
    fn user_path_variable(&self) -> Option<Box<dyn super::super::UserPathVariable>> {
        None
    }

    /// The folder of the user configuration of the XDG Base Directory Specification: `XDG_CONFIG_HOME` of the login shell when
    /// it is an absolute path, else `~/.config`.
    fn user_config_folder(
        &self,
        home: &std::path::Path,
        variables: &std::collections::BTreeMap<String, String>,
    ) -> Result<PathBuf, String> {
        Ok(variables
            .get("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            // default: the specification ignores an XDG_CONFIG_HOME that is missing, empty or relative.
            .unwrap_or_else(|| home.join(".config")))
    }

    /// Opens the lock with `O_NOFOLLOW`, so a symbolic link at the path is refused, and `O_NONBLOCK`, so a FIFO at the path does
    /// not stop the open.
    fn open_agent_setup_lock_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn create_private_folders(&self, path: &std::path::Path) -> Result<(), String> {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    }

    fn create_symlink(
        &self,
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    fn owns_folder(&self, path: &std::path::Path) -> Result<bool, String> {
        use std::os::unix::fs::MetadataExt;
        let info = std::fs::symlink_metadata(path)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        // SAFETY: geteuid reads the effective uid and takes no arguments or memory.
        Ok(info.uid() == unsafe { libc::geteuid() })
    }

    fn extract_bundle(
        &self,
        release: &std::path::Path,
        folder: &std::path::Path,
    ) -> Result<(), String> {
        application::extract(release, folder)
    }

    /// Reads the process from the process table of Linux, `/proc` (proc(5)), through a descriptor of the folder `/proc/<pid>`,
    /// so both files that it reads describe one process: a read through the folder of a process that ended answers ESRCH, also
    /// after another process received the pid. A pid that the table does not list has ended, and so has a process that it lists
    /// as a zombie (`Z`) or dead (`X`), or with the flag PF_EXITING, which the kernel sets when the process begins its exit; a
    /// process of another user did not publish the endpoint, and a folder or a file that the kernel refuses to open for this user
    /// (the mount option `hidepid`) describes such a process. The owner is the effective user of the `Uid` line of `status`,
    /// which stays the user of the process also when the process is not dumpable and its folder belongs to root. The start time
    /// is field 22 of `stat`, the clock ticks from the boot, added to the boot time; a process that started later than
    /// `published` received the pid after the publisher ended. The field counts whole ticks, so a process that started in
    /// the tick of the publication counts as started before it: a service publishes within milliseconds of its start, while a
    /// pid reused in that tick needs the publisher to end and the pid to return within it. The kernel stamps the modification
    /// time of a file with its coarse clock, which holds the time of its last update by the timer interrupt, so `published`
    /// lies before the write by up to one interval of that clock (the resolution of CLOCK_REALTIME_COARSE, 4 ms at 250 Hz) and
    /// by more when the interrupt is late (4.48 ms under full CPU load). The start therefore counts as not later than the
    /// publication while it is not later than `published` plus one clock tick of the start time, the same tick in which a
    /// reused pid needs the publisher to end and the pid to return.
    fn service_process_exists(
        &self,
        pid: u32,
        published: std::time::SystemTime,
    ) -> Result<bool, String> {
        if pid == 0 || pid > i32::MAX as u32 {
            return Ok(false);
        }
        let folder_path = std::path::PathBuf::from(format!("/proc/{pid}"));
        let folder = match std::fs::File::open(&folder_path) {
            Ok(folder) => folder,
            Err(error) if process_absent_or_refused(&error) => return Ok(false),
            Err(error) => {
                return Err(format!(
                    "cannot inspect service process {pid}: {}",
                    crate::files::file_error(folder_path.display(), &error)
                ));
            }
        };
        let files = read_process_file(self, pid, &folder, &folder_path, "stat").and_then(|stat| {
            Ok(match stat {
                Some(stat) => read_process_file(self, pid, &folder, &folder_path, "status")?
                    .map(|status| (stat, status)),
                None => None,
            })
        });
        let closed = self
            .close_file(folder, &folder_path)
            .map_err(|error| format!("cannot inspect service process {pid}: close {error}"));
        let Some((stat, status)) = files? else {
            closed?;
            return Ok(false);
        };
        closed?;
        let stat_path = folder_path.join("stat");
        // The command name of field 2 is in parentheses and may hold spaces and parentheses, so the fields after it start
        // after its last closing parenthesis; fields[0] is field 3, the state, which the read of field 22 shows to exist.
        let fields: Vec<&str> = stat
            .rsplit_once(')')
            .map(|(_, rest)| rest.split_whitespace().collect())
            .ok_or_else(|| {
                format!(
                    "cannot inspect service process {pid}: {} has no command field",
                    stat_path.display()
                )
            })?;
        let field = |number: usize| {
            fields
                .get(number - 3)
                .ok_or_else(|| {
                    format!(
                        "cannot inspect service process {pid}: {} has no field {number}",
                        stat_path.display()
                    )
                })
                .and_then(|value| {
                    value.parse::<u64>().map_err(|error| {
                        format!(
                            "cannot inspect service process {pid}: field {number} of {}: {error}",
                            stat_path.display()
                        )
                    })
                })
        };
        let flags = field(9)?;
        let ticks = field(22)?;
        let owner = effective_user(pid, &status, &folder_path.join("status"))?;
        // SAFETY: sysconf only reads a value of the system.
        let per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if per_second <= 0 {
            return Err(format!(
                "cannot inspect service process {pid}: the clock ticks per second are unknown: {}",
                std::io::Error::last_os_error()
            ));
        }
        let per_second = per_second as u64;
        let tick = std::time::Duration::from_nanos(1_000_000_000 / per_second);
        let started = boot_time(pid)?
            + std::time::Duration::from_secs(ticks / per_second)
            + std::time::Duration::from_nanos((ticks % per_second) * 1_000_000_000 / per_second);
        let ended = matches!(fields[0], "Z" | "X" | "x") || flags & PF_EXITING != 0;
        // SAFETY: geteuid reads the effective user of this process.
        let user = u64::from(unsafe { libc::geteuid() });
        Ok(owner == user && !ended && started <= published + tick)
    }

    /// Waits on a pidfd of the process, which poll reports readable when the process ends, also while it stays a zombie, so
    /// no timer asks whether it ended. A process that does not exist has ended; pidfd_open answers ESRCH for it.
    fn wait_process_end(&self, pid: i32) -> Result<(), String> {
        if pid <= 0 {
            return Ok(());
        }
        let failed = |operation: &str, error: std::io::Error| {
            format!("cannot wait for process {pid}: {operation}: {error}")
        };
        // SAFETY: pidfd_open only creates a descriptor of the process.
        let descriptor = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        if descriptor < 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ESRCH) {
                return Ok(());
            }
            return Err(failed("pidfd_open", error));
        }
        let process = descriptor as libc::c_int;
        let mut entry = libc::pollfd {
            fd: process,
            events: libc::POLLIN,
            revents: 0,
        };
        let result = loop {
            // SAFETY: entry is the one entry that the call states, and the pidfd is open; a timeout of -1 waits for the end.
            if unsafe { libc::poll(&mut entry, 1, -1) } < 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                break Err(failed("poll", error));
            }
            break Ok(());
        };
        // SAFETY: process is the descriptor that pidfd_open returned above, which nothing else owns.
        if unsafe { libc::close(process) } < 0 {
            return result.and(Err(failed(
                "close the pidfd",
                std::io::Error::last_os_error(),
            )));
        }
        result
    }

    fn copy_bundle(
        &self,
        source: &std::path::Path,
        destination: &std::path::Path,
    ) -> Result<(), String> {
        application::copy(source, destination)
    }

    fn open_application(
        &self,
        bundle: &std::path::Path,
        arguments: &[String],
        activate: bool,
    ) -> Result<(), String> {
        application::open(bundle, arguments, activate)
    }

    fn bundle_version(&self, bundle: &std::path::Path) -> Result<String, String> {
        application::version(bundle)
    }

    fn is_bundle(&self, path: &std::path::Path) -> Result<bool, String> {
        application::is_application(path)
    }

    fn executable_bundle(
        &self,
        executable: &std::path::Path,
    ) -> Result<Option<std::path::PathBuf>, String> {
        application::executable_application(executable)
    }

    fn key(&self) -> Result<String, String> {
        match std::env::consts::ARCH {
            "aarch64" => Ok("linux-arm64".into()),
            "x86_64" => Ok("linux-x64".into()),
            other => Err(format!("linux/{other} has no platform key")),
        }
    }

    /// Reads the mount flags of the file system with statvfs.
    fn read_only_volume(&self, path: &std::path::Path) -> Result<bool, String> {
        let status = rustix::fs::statvfs(path).map_err(|error| {
            crate::files::file_error(path.display(), &std::io::Error::from(error))
        })?;
        Ok(status
            .f_flag
            .contains(rustix::fs::StatVfsMountFlags::RDONLY))
    }

    /// Linux has no application bundle, so the first sok on PATH is registered as it is.
    fn registrable_sok(&self, _sok: &std::path::Path) -> Result<bool, String> {
        Ok(true)
    }

    fn exec(&self, program: &std::path::Path, arguments: &[String]) -> String {
        use std::os::unix::process::CommandExt;
        let error = std::process::Command::new(program).args(arguments).exec();
        format!(
            "exec {}: {}",
            program.display(),
            crate::files::os_reason(&error)
        )
    }

    fn hook_entry(&self, agent: HookAgent, line: &str) -> Vec<(&'static str, String)> {
        super::hook::entry(agent, line)
    }
}

/// PF_EXITING of `<linux/sched.h>`, which the `libc` crate does not declare: the process is in its exit.
const PF_EXITING: u64 = 0x4;

/// Whether an error of a file of `/proc/<pid>` means that the table does not list the process (ENOENT, ESRCH) or that the
/// kernel refuses to describe it to this user (EACCES, EPERM).
fn process_absent_or_refused(error: &std::io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(libc::ENOENT | libc::ESRCH | libc::EACCES | libc::EPERM)
    )
}

/// Reads the file `name` of the folder of the process `pid`. A process that the table no longer lists, or that the kernel
/// refuses to describe, answers None.
fn read_process_file(
    platform: &Linux,
    pid: u32,
    folder: &std::fs::File,
    folder_path: &std::path::Path,
    name: &str,
) -> Result<Option<String>, String> {
    use std::io::Read;
    let path = folder_path.join(name);
    let failed = |error: &std::io::Error| {
        format!(
            "cannot inspect service process {pid}: {}",
            crate::files::file_error(path.display(), error)
        )
    };
    let mut file = match rustix::fs::openat(
        folder,
        name,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    ) {
        Ok(descriptor) => std::fs::File::from(descriptor),
        Err(error) => {
            let error = std::io::Error::from(error);
            return if process_absent_or_refused(&error) {
                Ok(None)
            } else {
                Err(failed(&error))
            };
        }
    };
    let mut text = String::new();
    let read = file.read_to_string(&mut text);
    platform
        .close_file(file, &path)
        .map_err(|error| format!("cannot inspect service process {pid}: close {error}"))?;
    match read {
        Ok(_) => Ok(Some(text)),
        Err(error) if process_absent_or_refused(&error) => Ok(None),
        Err(error) => Err(failed(&error)),
    }
}

/// Reads the effective user, the second number of the `Uid` line, from the status file at `path`.
fn effective_user(pid: u32, status: &str, path: &std::path::Path) -> Result<u64, String> {
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .ok_or_else(|| {
            format!(
                "cannot inspect service process {pid}: {} has no Uid line",
                path.display()
            )
        })?;
    line.split_whitespace()
        .nth(1)
        .ok_or_else(|| {
            format!(
                "cannot inspect service process {pid}: the Uid line of {} has no effective user",
                path.display()
            )
        })?
        .parse::<u32>()
        .map(u64::from)
        .map_err(|error| {
            format!(
                "cannot inspect service process {pid}: the Uid line of {}: {error}",
                path.display()
            )
        })
}

/// The time of the boot of the system on the system clock: CLOCK_REALTIME less CLOCK_BOOTTIME, the time since the boot that
/// the start times of `/proc` count.
fn boot_time(pid: u32) -> Result<std::time::SystemTime, String> {
    let read = |clock: libc::clockid_t, name: &str| {
        let mut now = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: clock_gettime writes only the timespec that is passed.
        if unsafe { libc::clock_gettime(clock, &mut now) } != 0 {
            return Err(format!(
                "cannot inspect service process {pid}: the {name} clock cannot be read: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(std::time::Duration::new(
            now.tv_sec as u64,
            now.tv_nsec as u32,
        ))
    };
    let now = read(libc::CLOCK_REALTIME, "system")?;
    let since_boot = read(libc::CLOCK_BOOTTIME, "boot")?;
    (std::time::UNIX_EPOCH + now)
        .checked_sub(since_boot)
        .ok_or_else(|| {
            format!(
                "cannot inspect service process {pid}: the system clock is earlier than the boot"
            )
        })
}
