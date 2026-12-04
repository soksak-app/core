//! The Unix domain socket of the local endpoint, the connection to a persistent service with the transfer images that it carries,
//! and the process entries of the process table of Linux (`/proc`).
//!
//! The socket is placed in a directory that the caller decides (the application uses `soksak/` under the temporary
//! directory of the user). The path of the configuration directory can exceed the length limit of a socket path (108
//! bytes). The directory is accessible only to the current user, and a directory with other permissions or another
//! owner is not opened.

use std::fs;
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use super::super::{Connection, Listener, PersistentStream, ProcessEntry};

/// The length in bytes of a unix socket path. `sockaddr_un.sun_path` has 108 bytes on Linux (`sys/un.h`), and the last
/// of them is the terminating NUL.
const SOCKET_PATH_LIMIT: usize = 107;

/// Reads `pid` from the process table of the kernel: the parent is the fourth field of `/proc/<pid>/stat`, and the start time is
/// its twenty-second field, the clock ticks from the boot of the system, added to the boot time `btime` of `/proc/stat`
/// (proc(5)). A pid that the table does not have answers None.
pub fn process_entry(pid: u32) -> Result<Option<ProcessEntry>, String> {
    if pid == 0 || pid > i32::MAX as u32 {
        return Ok(None);
    }
    let path = format!("/proc/{pid}/stat");
    let stat = match fs::read_to_string(&path) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot read process {pid}: {path}: {error}")),
    };
    // The command name of the second field is in parentheses and may hold spaces and parentheses, so the fields after it start
    // after its last closing parenthesis.
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .map(|(_, rest)| rest.split_whitespace().collect())
        .ok_or_else(|| format!("cannot read process {pid}: {path} has no command field"))?;
    // fields[0] is the third field of the line, the state.
    let field = |number: usize| {
        fields
            .get(number - 3)
            .ok_or_else(|| format!("cannot read process {pid}: {path} has no field {number}"))
            .and_then(|value| {
                value.parse::<i64>().map_err(|error| {
                    format!("cannot read process {pid}: field {number} of {path}: {error}")
                })
            })
    };
    let parent = field(4)?;
    let ticks = field(22)?;
    // SAFETY: sysconf only reads a value of the system.
    let per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if per_second <= 0 {
        return Err(format!(
            "cannot read process {pid}: the clock ticks per second are unknown: {}",
            std::io::Error::last_os_error()
        ));
    }
    let boot = boot_time()?;
    Ok(Some(ProcessEntry {
        parent: parent as u32,
        started: boot * 1000 + ticks * 1000 / per_second as i64,
    }))
}

/// The boot time of the system in seconds since the Unix epoch, the line `btime` of `/proc/stat`.
fn boot_time() -> Result<i64, String> {
    let stat = fs::read_to_string("/proc/stat")
        .map_err(|error| format!("cannot read the boot time: /proc/stat: {error}"))?;
    stat.lines()
        .find_map(|line| line.strip_prefix("btime "))
        .ok_or_else(|| "cannot read the boot time: /proc/stat has no btime line".to_string())?
        .trim()
        .parse()
        .map_err(|error| format!("cannot read the boot time: btime of /proc/stat: {error}"))
}

/// Waits for the end of the service process `pid` on a pidfd of the process, which poll reports readable when the process
/// ends, also while it stays a zombie, or for `stop`, which writes to an eventfd of the same poll. A process that does not
/// exist has ended; pidfd_open answers ESRCH for it.
pub fn wait_service_process_end(pid: u32, stop: &super::super::StopSignal) -> Result<bool, String> {
    let failed = |error: std::io::Error| format!("cannot wait for service process {pid}: {error}");
    let Ok(id) = libc::pid_t::try_from(pid) else {
        return Ok(true);
    };
    if id == 0 {
        return Ok(true);
    }
    // SAFETY: pidfd_open only creates a descriptor of the process.
    let descriptor = unsafe { libc::syscall(libc::SYS_pidfd_open, id, 0) };
    if descriptor < 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            return Ok(true);
        }
        return Err(failed(error));
    }
    // SAFETY: the pidfd is a new descriptor that nothing else owns.
    let process = unsafe { OwnedFd::from_raw_fd(descriptor as i32) };
    // SAFETY: eventfd only creates a descriptor.
    let descriptor = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if descriptor < 0 {
        return Err(format!(
            "cannot wait for service process {pid}: stop event: {}",
            std::io::Error::last_os_error()
        ));
    }
    // The eventfd closes when the function returns, after the watch below is dropped, so no wake writes to a closed or
    // reused descriptor.
    // SAFETY: the eventfd is a new descriptor that nothing else owns.
    let wake = unsafe { OwnedFd::from_raw_fd(descriptor) };
    // A write that fails leaves the wait to the end of the process, and the wait returns that failure with its answer.
    let trigger_failure = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
    let raw = wake.as_raw_fd();
    let failure = std::sync::Arc::clone(&trigger_failure);
    let Some(watch) = stop.watch(move || {
        // SAFETY: the eventfd stays open while the watch lives.
        if unsafe { libc::eventfd_write(raw, 1) } != 0 {
            *failure
                .lock()
                // default: the slot holds only the text of the failure, which a panic does not tear.
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(std::io::Error::last_os_error().to_string());
        }
    }) else {
        return Ok(false);
    };
    let ended = wait_process_descriptor(&process, &wake).map_err(failed);
    drop(watch);
    let trigger_failure = trigger_failure
        .lock()
        // default: the slot holds only the text of the failure, which a panic does not tear.
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    match (ended, trigger_failure) {
        (Ok(_), Some(error)) => Err(format!(
            "cannot wake the wait for service process {pid}: {error}"
        )),
        (ended, _) => ended,
    }
}

/// Waits until the pidfd `process` or the eventfd `wake` is readable, and answers whether the process ended.
fn wait_process_descriptor(process: &OwnedFd, wake: &OwnedFd) -> std::io::Result<bool> {
    let mut descriptors = [
        libc::pollfd {
            fd: process.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: wake.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    loop {
        // SAFETY: descriptors holds the two entries that the call states, and both descriptors are open.
        if unsafe { libc::poll(descriptors.as_mut_ptr(), 2, -1) } < 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return Err(error);
        }
        return Ok(descriptors[0].revents != 0);
    }
}

/// Writes the wait status of an ended process as `exit status <code>` or `signal <number>`.
pub fn exit_status(status: std::process::ExitStatus) -> Result<String, String> {
    use std::os::unix::process::ExitStatusExt;
    if let Some(signal) = status.signal() {
        return Ok(format!("signal {signal}"));
    }
    match status.code() {
        Some(code) => Ok(format!("exit status {code}")),
        None => Err(format!(
            "wait status {:#x} has neither an exit code nor a signal",
            status.into_raw()
        )),
    }
}

/// Whether an ended process ended by SIGTERM.
pub fn exited_by_termination(status: std::process::ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    status.signal() == Some(libc::SIGTERM)
}

/// Makes command the leader of a new session with setsid.
pub fn new_session(command: &mut std::process::Command) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    // The function of pre_exec runs in the child between fork and exec, so only setsid, which is async-signal-safe, is
    // called. If it fails, spawn returns that error.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(())
}

/// Returns whether the process with the number pid has ended: kill(2) with the signal 0 answers ESRCH for no such process.
fn ended(pid: i32) -> bool {
    // SAFETY: the signal 0 only checks that the process exists.
    let result = unsafe { libc::kill(pid, 0) };
    result != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// Removes the socket of the name name that an ended process left in directory. A process that was terminated by force
/// cannot delete its own socket. When a process with the number exists, the socket is kept even if it is another
/// program.
fn remove_ended(directory: &Path, name: &str) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", directory.display()))?;
        let file = entry.file_name();
        let Some(pid) = file.to_str().and_then(|file| {
            file.strip_prefix(name)?
                .strip_prefix('-')?
                .strip_suffix(".sock")?
                .parse::<i32>()
                // default: a file name without a process number is no socket of this name, so the sweep leaves it.
                .ok()
        }) else {
            continue;
        };
        if pid <= 0 || !ended(pid) {
            continue;
        }
        match fs::remove_file(entry.path()) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", entry.path().display())),
        }
    }
    Ok(())
}

/// Creates path as a directory that only the current user can access. When it already exists, the owner and the
/// permissions are checked.
pub fn private_directory(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(format!("{}: {e}", path.display())),
    }
    let metadata = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !metadata.is_dir() {
        return Err(format!("{} is not a directory", path.display()));
    }
    // SAFETY: geteuid only reads the user of the process.
    if metadata.uid() != unsafe { libc::geteuid() } {
        return Err(format!("{} belongs to another user", path.display()));
    }
    if metadata.mode() & 0o777 != 0o700 {
        return Err(format!(
            "{} has mode {:o}, want 700",
            path.display(),
            metadata.mode() & 0o777
        ));
    }
    Ok(())
}

struct Socket {
    listener: UnixListener,
    path: PathBuf,
}

impl Listener for Socket {
    fn accept(&self) -> Result<Box<dyn Connection>, String> {
        let (stream, _) = self.listener.accept().map_err(|e| e.to_string())?;
        Ok(Box::new(Stream(stream)))
    }

    fn transport(&self) -> &'static str {
        "unix"
    }

    fn address(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    fn remove(&self) {
        if let Err(error) = fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            crate::application_log::log_error(&self.path.display().to_string(), error);
        }
    }
}

struct Stream(UnixStream);

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for Stream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Connection for Stream {
    fn try_clone(&self) -> Result<Box<dyn Connection>, String> {
        Ok(Box::new(Stream(
            self.0.try_clone().map_err(|e| e.to_string())?,
        )))
    }

    /// The process of the peer from the credentials that the kernel stored at the connect (SO_PEERCRED).
    fn peer_process(&self) -> Result<u32, String> {
        // SAFETY: a zeroed ucred is a valid value that getsockopt overwrites.
        let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
        let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: the descriptor belongs to the stream, and credentials and length are a buffer of the size that length states.
        let result = unsafe {
            libc::getsockopt(
                self.0.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut credentials).cast(),
                &raw mut length,
            )
        };
        if result != 0 {
            return Err(format!(
                "cannot read the peer process of the connection: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(credentials.pid as u32)
    }

    fn close(&self) -> Result<(), String> {
        match self.0.shutdown(Shutdown::Both) {
            // A connection that the peer closed first or that was already closed is in the closed state, so it is not a
            // failure.
            Err(error) if error.kind() == std::io::ErrorKind::NotConnected => Ok(()),
            result => result.map_err(|error| error.to_string()),
        }
    }
}

/// Opens the socket `<directory>/<name>-<pid>.sock`. First it removes the socket of an ended process and the socket
/// file of the same path that an ended process with the same number left. A path longer than the limit is refused
/// before the directory is changed.
pub fn listen(directory: &Path, name: &str) -> Result<Box<dyn Listener>, String> {
    let path = directory.join(format!("{name}-{}.sock", std::process::id()));
    let length = path.as_os_str().as_encoded_bytes().len();
    if length > SOCKET_PATH_LIMIT {
        return Err(format!(
            "endpoint socket path {} is {length} bytes, over the limit of {SOCKET_PATH_LIMIT} bytes of a unix socket address",
            path.display()
        ));
    }
    private_directory(directory)?;
    remove_ended(directory, name)?;
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", path.display())),
    }
    let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Box::new(Socket { listener, path }))
}

struct PersistentUnixStream(UnixStream);

impl Read for PersistentUnixStream {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for PersistentUnixStream {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// The descriptor of a transfer image, a sealed memfd, that came with the line of an image envelope; dropping it closes it
/// (docs/spec/native-surfaces.md#image-frames-on-linux).
#[derive(Debug)]
pub struct TransferImage(OwnedFd);

impl TransferImage {
    /// The token identifier that the image region presents: the number of the descriptor, which stays open while this value lives.
    pub fn token_id(&self) -> u32 {
        self.0.as_raw_fd() as u32
    }
}

/// A transfer image from the descriptor of a sealed memfd, as the reader of a persistent connection makes it from a received
/// descriptor; the tests of the image envelopes make the transfer image of their frame with it.
impl From<OwnedFd> for TransferImage {
    fn from(image: OwnedFd) -> Self {
        TransferImage(image)
    }
}

impl PersistentStream for PersistentUnixStream {
    fn try_clone(&self) -> Result<Box<dyn PersistentStream>, String> {
        self.0
            .try_clone()
            .map(|stream| Box::new(Self(stream)) as Box<dyn PersistentStream>)
            .map_err(|error| error.to_string())
    }

    /// Reads with one `recvmsg` call, which returns the bytes and the `SCM_RIGHTS` descriptors that came with them. A receive of
    /// a Unix domain stream socket ends with the bytes of a message that carries descriptors, so the descriptor belongs to the
    /// line that holds the last byte that the call returned. A message with more than one descriptor violates the transport: its
    /// descriptors are closed and the receive fails.
    fn receive(&mut self, buffer: &mut [u8]) -> std::io::Result<(usize, Option<TransferImage>)> {
        // The control buffer holds the header and one descriptor, aligned for the header (cmsg(3)).
        let mut control = [0u64; 4];
        // SAFETY: CMSG_SPACE computes a size from its argument.
        let space = unsafe { libc::CMSG_SPACE(std::mem::size_of::<libc::c_int>() as u32) } as usize;
        debug_assert!(space <= std::mem::size_of_val(&control));
        let mut part = libc::iovec {
            iov_base: buffer.as_mut_ptr().cast(),
            iov_len: buffer.len(),
        };
        // SAFETY: msghdr is a plain C structure, for which all bytes zero is a valid value.
        let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
        message.msg_iov = &mut part;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = space as _;
        let read = loop {
            // SAFETY: message points to the buffer and the control buffer, which live during the call.
            let read =
                unsafe { libc::recvmsg(self.0.as_raw_fd(), &mut message, libc::MSG_CMSG_CLOEXEC) };
            if read >= 0 {
                break read as usize;
            }
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::Interrupted {
                return Err(std::io::Error::new(
                    error.kind(),
                    format!("cannot receive from the service: {error}"),
                ));
            }
        };
        let mut images = Vec::new();
        // SAFETY: the kernel wrote message and its control buffer; CMSG_FIRSTHDR and CMSG_NXTHDR stay inside msg_controllen.
        unsafe {
            let mut header = libc::CMSG_FIRSTHDR(&message);
            while !header.is_null() {
                if (*header).cmsg_level == libc::SOL_SOCKET
                    && (*header).cmsg_type == libc::SCM_RIGHTS
                {
                    let data = libc::CMSG_DATA(header).cast::<libc::c_int>();
                    let count = ((*header).cmsg_len as usize - libc::CMSG_LEN(0) as usize)
                        / std::mem::size_of::<libc::c_int>();
                    for index in 0..count {
                        // SAFETY: the kernel installed each descriptor of SCM_RIGHTS for this process, which now owns it.
                        images.push(TransferImage(OwnedFd::from_raw_fd(
                            data.add(index).read_unaligned(),
                        )));
                    }
                }
                header = libc::CMSG_NXTHDR(&message, header);
            }
        }
        if message.msg_flags & libc::MSG_CTRUNC != 0 || images.len() > 1 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "a message of the service carried more than one descriptor",
            ));
        }
        Ok((read, images.pop()))
    }

    fn shutdown(&self) -> std::io::Result<()> {
        self.0.shutdown(Shutdown::Both)
    }
}

/// Connects to the socket of a persistent service at address.
pub fn connect_service(address: &str) -> Result<Box<dyn PersistentStream>, String> {
    UnixStream::connect(address)
        .map(|stream| Box::new(PersistentUnixStream(stream)) as Box<dyn PersistentStream>)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use super::listen;

    // contract: endpoint.transport.closing-a-disconnected-connection-succeeds
    #[test]
    fn closing_an_already_disconnected_connection_succeeds() {
        let folder = crate::test_folder::Folder::new();
        let listener = listen(&folder.path().join("sockets"), "test-close").unwrap();
        let _peer = UnixStream::connect(listener.address()).unwrap();
        let connection = listener.accept().unwrap();
        assert_eq!(connection.close(), Ok(()));
        // Closing an already closed connection again is not a failure. A socket whose shutdown is done returns ENOTCONN.
        assert_eq!(
            connection.close(),
            Ok(()),
            "closing a disconnected connection reported an error"
        );
        listener.remove();
    }
}

#[cfg(test)]
#[path = "peer_process_test.rs"]
mod peer_process_test;
