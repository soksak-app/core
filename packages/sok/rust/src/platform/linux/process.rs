use std::path::PathBuf;

use super::super::{Connection, Platform};
use super::Linux;
use super::application;

impl Platform for Linux {
    /// Checks with signal 0 whether the process exists. A process of another user (EPERM) is running too.
    fn process_running(&self, pid: i32) -> Result<(), String> {
        // SAFETY: kill sends signal 0 only to check that the process exists and does not touch memory.
        if unsafe { libc::kill(pid, 0) } == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::EPERM) {
            return Ok(());
        }
        Err(format!("process {pid} is not running: {error}"))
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

    fn executable(&self, metadata: &std::fs::Metadata) -> bool {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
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

    fn runs_as_root(&self) -> Result<bool, String> {
        // SAFETY: geteuid reads the effective uid and takes no arguments or memory.
        Ok(unsafe { libc::geteuid() } == 0)
    }

    fn extract_bundle(
        &self,
        release: &std::path::Path,
        folder: &std::path::Path,
    ) -> Result<(), String> {
        application::extract(release, folder)
    }

    fn service_process_exists(
        &self,
        _pid: u32,
        _published: std::time::SystemTime,
    ) -> Result<bool, String> {
        Err("service process inspection is not implemented on linux".into())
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
}
