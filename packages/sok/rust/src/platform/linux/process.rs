use std::path::PathBuf;

use super::super::{Connection, Platform};
use super::Linux;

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

    /// Linux has no user PATH registration.
    fn user_path(&self) -> Result<(), String> {
        Err("the user PATH registration is not implemented on linux".into())
    }

    fn user_path_state(
        &self,
        _environment: &crate::setup::Environment,
    ) -> Result<crate::setup::Part, String> {
        Err("user PATH registration is not implemented on linux".into())
    }

    fn configure_user_path(
        &self,
        _environment: &crate::setup::Environment,
        _shell: &str,
        _executable: &std::path::Path,
        _enabled: Option<bool>,
    ) -> Result<bool, String> {
        Err("user PATH registration is not implemented on linux".into())
    }

    fn extract_bundle(
        &self,
        _zip: &std::path::Path,
        _folder: &std::path::Path,
    ) -> Result<(), String> {
        Err("application bundles are not implemented on linux".into())
    }

    fn service_process_exists(
        &self,
        _pid: u32,
        _published: std::time::SystemTime,
    ) -> Result<bool, String> {
        Err("service process inspection is not implemented on linux".into())
    }

    // The wait reads the exit of the process through a pidfd, which becomes readable when the process ends; a poll without a timeout
    // waits for that event. A process that is already absent has ended.
    fn wait_process_end(&self, pid: i32) -> Result<(), String> {
        if pid <= 0 {
            return Ok(());
        }
        // SAFETY: pidfd_open takes a pid and flags and returns a descriptor that this function closes.
        let descriptor = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        if descriptor < 0 {
            let error = std::io::Error::last_os_error();
            return match error.raw_os_error() {
                Some(libc::ESRCH) => Ok(()),
                _ => Err(format!(
                    "cannot wait for process {pid}: pidfd_open: {error}"
                )),
            };
        }
        let descriptor = descriptor as libc::c_int;
        let mut ready = libc::pollfd {
            fd: descriptor,
            events: libc::POLLIN,
            revents: 0,
        };
        let result = loop {
            // SAFETY: ready is a live pollfd and the count is 1; a negative timeout waits for the event.
            let count = unsafe { libc::poll(&mut ready, 1, -1) };
            if count < 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                break Err(format!("cannot wait for process {pid}: poll: {error}"));
            }
            break Ok(());
        };
        // SAFETY: the descriptor is open and owned by this function.
        unsafe { libc::close(descriptor) };
        result
    }

    fn copy_bundle(
        &self,
        _source: &std::path::Path,
        _destination: &std::path::Path,
    ) -> Result<(), String> {
        Err("application bundles are not implemented on linux".into())
    }

    fn open_application(
        &self,
        _bundle: &std::path::Path,
        _arguments: &[String],
        _activate: bool,
    ) -> Result<(), String> {
        Err("application bundles are not implemented on linux".into())
    }

    fn bundle_version(&self, _bundle: &std::path::Path) -> Result<String, String> {
        Err("application bundles are not implemented on linux".into())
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
