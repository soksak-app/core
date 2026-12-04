// The wait of the service for SIGTERM, SIGINT and the changes of its service folder on Linux: a signalfd for both signals, which
// the process blocks so that only the signalfd reports them, and an inotify watch of the folder, both waited for with poll.
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;

/// What ended a wait.
pub enum Change {
    /// The signal of this name arrived.
    Signal(&'static str),
    /// The entries of the service folder changed, or the folder was removed or renamed.
    Folder,
}

pub struct Watch {
    signals: File,
    folder: File,
}

fn owned(descriptor: i32, call: &str) -> Result<OwnedFd, String> {
    if descriptor < 0 {
        return Err(format!("{call}: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: the call returned a new descriptor that nothing else owns.
    Ok(unsafe { OwnedFd::from_raw_fd(descriptor) })
}

impl Watch {
    /// Blocks SIGTERM and SIGINT in the calling thread and opens the signalfd and the inotify watch of the folder. The service
    /// opens the watch on its main thread before it starts its threads, which inherit the mask, so no thread takes the signals;
    /// the session processes that std::process::Command starts begin with an empty mask.
    pub fn open(dir: &Path) -> Result<Watch, String> {
        // SAFETY: the set is initialized by sigemptyset before it is read, and every call takes valid pointers.
        let signals = unsafe {
            let mut set = MaybeUninit::<libc::sigset_t>::uninit();
            libc::sigemptyset(set.as_mut_ptr());
            libc::sigaddset(set.as_mut_ptr(), libc::SIGTERM);
            libc::sigaddset(set.as_mut_ptr(), libc::SIGINT);
            let set = set.assume_init();
            let status = libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            if status != 0 {
                return Err(format!(
                    "pthread_sigmask: {}",
                    std::io::Error::from_raw_os_error(status)
                ));
            }
            owned(libc::signalfd(-1, &set, libc::SFD_CLOEXEC), "signalfd")?
        };
        // SAFETY: the call takes no pointer.
        let folder = owned(
            unsafe { libc::inotify_init1(libc::IN_CLOEXEC) },
            "inotify_init1",
        )?;
        let path = CString::new(dir.as_os_str().as_encoded_bytes())
            .map_err(|_| format!("{}: the service folder holds a NUL", dir.display()))?;
        let mask = libc::IN_CREATE
            | libc::IN_DELETE
            | libc::IN_MOVED_FROM
            | libc::IN_MOVED_TO
            | libc::IN_DELETE_SELF
            | libc::IN_MOVE_SELF
            | libc::IN_ONLYDIR;
        // SAFETY: the descriptor is open and the path is NUL-terminated.
        if unsafe { libc::inotify_add_watch(folder.as_raw_fd(), path.as_ptr(), mask) } < 0 {
            return Err(format!(
                "{}: the service folder cannot be watched: {}",
                dir.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok(Watch {
            signals: File::from(signals),
            folder: File::from(folder),
        })
    }

    /// Waits for the next signal or change of the folder.
    pub fn next(&mut self) -> Result<Change, String> {
        loop {
            let mut fds = [
                libc::pollfd {
                    fd: self.signals.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.folder.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: the array of descriptors lives through the call.
            if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) } < 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(format!("poll: {error}"));
            }
            if fds[0].revents != 0 {
                let mut info = [0u8; size_of::<libc::signalfd_siginfo>()];
                self.signals
                    .read_exact(&mut info)
                    .map_err(|error| format!("signalfd: {error}"))?;
                // ssi_signo is the first member of signalfd_siginfo, a u32 in the byte order of the machine.
                let signal = u32::from_ne_bytes(info[..4].try_into().expect("four bytes"));
                return Ok(Change::Signal(if signal == libc::SIGTERM as u32 {
                    "SIGTERM"
                } else {
                    "SIGINT"
                }));
            }
            if fds[1].revents != 0 {
                // The events only end the wait, and the caller judges the folder itself: a read takes the queued events, and
                // events that the buffer does not hold end the next wait.
                let mut events = [0u8; 4096];
                self.folder
                    .read(&mut events)
                    .map_err(|error| format!("inotify: {error}"))?;
                return Ok(Change::Folder);
            }
        }
    }
}
