// The wait of the service for SIGTERM, SIGINT and the changes of its service folder on macOS: one kqueue with EVFILT_SIGNAL for
// both signals, which the process ignores so that only the queue reports them, and EVFILT_VNODE for the folder.
use std::ffi::CString;
use std::path::Path;

/// What ended a wait.
pub enum Change {
    /// The signal of this name arrived.
    Signal(&'static str),
    /// The entries of the service folder changed, or the folder was removed or renamed.
    Folder,
}

pub struct Watch {
    queue: i32,
}

impl Watch {
    /// Ignores SIGTERM and SIGINT and registers them and the service folder with a new kqueue. The service opens the watch before
    /// it starts its threads.
    pub fn open(dir: &Path) -> Result<Watch, String> {
        let path = CString::new(dir.as_os_str().as_encoded_bytes())
            .map_err(|_| format!("{}: the service folder holds a NUL", dir.display()))?;
        // SAFETY: the calls take valid descriptors and kevent structures that live through each call.
        unsafe {
            libc::signal(libc::SIGTERM, libc::SIG_IGN);
            libc::signal(libc::SIGINT, libc::SIG_IGN);
            let queue = libc::kqueue();
            if queue < 0 {
                return Err("kqueue failed".into());
            }
            let folder = libc::open(path.as_ptr(), libc::O_EVTONLY);
            if folder < 0 {
                return Err("the service folder cannot be watched".into());
            }
            let change = |ident: usize, filter: i16, fflags: u32| libc::kevent {
                ident,
                filter,
                flags: libc::EV_ADD | libc::EV_ENABLE | libc::EV_CLEAR,
                fflags,
                data: 0,
                udata: std::ptr::null_mut(),
            };
            let changes = [
                change(libc::SIGTERM as usize, libc::EVFILT_SIGNAL, 0),
                change(libc::SIGINT as usize, libc::EVFILT_SIGNAL, 0),
                change(
                    folder as usize,
                    libc::EVFILT_VNODE,
                    libc::NOTE_WRITE | libc::NOTE_DELETE | libc::NOTE_RENAME | libc::NOTE_REVOKE,
                ),
            ];
            if libc::kevent(
                queue,
                changes.as_ptr(),
                changes.len() as i32,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            ) < 0
            {
                return Err("kevent registration failed".into());
            }
            Ok(Watch { queue })
        }
    }

    /// Waits for the next signal or change of the folder.
    pub fn next(&mut self) -> Result<Change, String> {
        loop {
            // SAFETY: the queue is open and the event lives through the call.
            let event = unsafe {
                let mut event: libc::kevent = std::mem::zeroed();
                let count = libc::kevent(
                    self.queue,
                    std::ptr::null(),
                    0,
                    &mut event,
                    1,
                    std::ptr::null(),
                );
                if count <= 0 {
                    continue;
                }
                event
            };
            if event.filter == libc::EVFILT_SIGNAL {
                return Ok(Change::Signal(if event.ident == libc::SIGTERM as usize {
                    "SIGTERM"
                } else {
                    "SIGINT"
                }));
            }
            return Ok(Change::Folder);
        }
    }
}
