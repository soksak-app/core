//! The system watch of folders on macOS through the kqueue of the kernel. No Rust library passes the cases that it serves
//! (docs/spec/cases/file-watch/cases.json): the FSEvents watcher of notify 9.0.0 and 8.2.1 delivered no event for the second
//! append to an open file (append-to-an-open-file-in-a-subfolder, append-to-an-open-file-of-a-watched-file) and lost the events of
//! a watch while a new watch restarted its stream (a-new-watch-keeps-the-events-of-a-watch-that-exists); their kqueue watcher
//! delivered no event for a write to a file of a folder watched alone (write-to-a-file-of-a-folder-that-is-watched-alone) and lost
//! a file name that was created and removed at once (a-file-created-and-removed-at-once-many-times).
//!
//! A held folder is registered with its regular files: the folder reports its entries, and each file its writes. A change of the
//! entries of a folder is read again against the entries that it held, so a new entry is a `Create`, a gone entry a `Remove`, and a
//! file whose inode changed under its name (an atomic replace) is registered again and is a `Write`. Each registration carries a
//! token of its own in the event, so an event of a closed registration whose descriptor the system gave to another file names no
//! registration. A file whose link count is zero after its registration was removed before it and is not held.

use std::collections::HashMap;
use std::ffi::{CString, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use super::super::{Op, System, SystemError, SystemEvent};

/// O_EVTONLY: the descriptor is only for the notifications of the kernel and keeps neither the volume busy nor the file open for
/// reading.
const OPEN_EVENT_ONLY: libc::c_int = 0x8000;

/// The token of the user event that ends the watch; registration tokens start after it.
const STOP_TOKEN: usize = 1;

/// The changes of a file or folder that the watch reports.
const VNODE_EVENTS: u32 = libc::NOTE_WRITE
    | libc::NOTE_EXTEND
    | libc::NOTE_ATTRIB
    | libc::NOTE_LINK
    | libc::NOTE_DELETE
    | libc::NOTE_RENAME
    | libc::NOTE_REVOKE;

const GONE: u32 = libc::NOTE_DELETE | libc::NOTE_RENAME | libc::NOTE_REVOKE;

struct Registration {
    descriptor: libc::c_int,
    path: PathBuf,
    /// The inode of the registered file, so a file of the same name with another inode is registered again.
    inode: u64,
    /// The token of the folder that holds this file; none for a held folder.
    folder: Option<usize>,
}

struct HeldFolder {
    token: usize,
    /// The entries of the folder at its last read, with the token of each registered regular file.
    entries: HashMap<OsString, Option<usize>>,
}

struct Table {
    queue: libc::c_int,
    next: usize,
    registrations: HashMap<usize, Registration>,
    folders: HashMap<PathBuf, HeldFolder>,
}

pub(crate) struct Kqueue {
    table: Arc<Mutex<Table>>,
    queue: libc::c_int,
    thread: Option<JoinHandle<()>>,
}

/// The error of a table that a panic left while it was held.
const POISONED: &str = "kqueue: the table of registrations was left by a panic";

fn kevent(ident: usize, filter: i16, flags: u16, fflags: u32, token: usize) -> libc::kevent {
    libc::kevent {
        ident,
        filter,
        flags,
        fflags,
        data: 0,
        udata: token as *mut libc::c_void,
    }
}

fn submit(queue: libc::c_int, change: &libc::kevent) -> std::io::Result<()> {
    if unsafe { libc::kevent(queue, change, 1, std::ptr::null_mut(), 0, std::ptr::null()) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn other(path: &Path, error: impl std::fmt::Display) -> SystemError {
    SystemError::Other(format!("{}: {error}", path.display()))
}

impl Table {
    /// Opens and registers `path`. `Absent` is a path that does not exist or was removed before its registration.
    fn register(
        &mut self,
        path: &Path,
        folder: Option<usize>,
    ) -> Result<(usize, libc::stat), SystemError> {
        let text = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| other(path, "the path holds a NUL character"))?;
        let descriptor = unsafe { libc::open(text.as_ptr(), OPEN_EVENT_ONLY | libc::O_CLOEXEC) };
        if descriptor < 0 {
            let error = std::io::Error::last_os_error();
            return Err(match error.raw_os_error() {
                Some(libc::ENOENT) | Some(libc::ENOTDIR) => SystemError::Absent,
                _ => other(path, error),
            });
        }
        self.next += 1;
        let token = self.next;
        let registered = submit(
            self.queue,
            &kevent(
                descriptor as usize,
                libc::EVFILT_VNODE,
                libc::EV_ADD | libc::EV_CLEAR,
                VNODE_EVENTS,
                token,
            ),
        );
        let mut status: libc::stat = unsafe { std::mem::zeroed() };
        let stated = unsafe { libc::fstat(descriptor, &mut status) };
        if let Err(error) = registered {
            unsafe { libc::close(descriptor) };
            return Err(other(path, error));
        }
        if stated < 0 {
            let error = std::io::Error::last_os_error();
            unsafe { libc::close(descriptor) };
            return Err(other(path, error));
        }
        // A file unlinked between its open and its registration has no NOTE_DELETE: its link count is zero, so it is not held.
        if status.st_nlink == 0 {
            unsafe { libc::close(descriptor) };
            return Err(SystemError::Absent);
        }
        self.registrations.insert(
            token,
            Registration {
                descriptor,
                path: path.to_path_buf(),
                inode: status.st_ino,
                folder,
            },
        );
        Ok((token, status))
    }

    /// Closes a registration; closing its descriptor removes its kevent.
    fn close(&mut self, token: usize) {
        if let Some(registration) = self.registrations.remove(&token) {
            unsafe { libc::close(registration.descriptor) };
        }
    }

    fn add_folder(&mut self, path: &Path) -> Result<(), SystemError> {
        if self.folders.contains_key(path) {
            return Err(other(path, "the folder is held already"));
        }
        let (token, status) = self.register(path, None)?;
        if status.st_mode & libc::S_IFMT != libc::S_IFDIR {
            self.close(token);
            return Err(other(path, "is not a folder"));
        }
        self.folders.insert(
            path.to_path_buf(),
            HeldFolder {
                token,
                entries: HashMap::new(),
            },
        );
        // The folder is registered before it is read, so an entry created after the read gives an event.
        let mut events = Vec::new();
        self.read_folder(path, false, &mut events);
        let failures: Vec<String> = events
            .into_iter()
            .filter_map(|event| match event {
                SystemEvent::Failed(error) => Some(error),
                _ => None,
            })
            .collect();
        if !failures.is_empty() {
            let mut failures = failures;
            if let Err(SystemError::Other(error)) = self.remove_folder(path) {
                failures.push(error);
            }
            return Err(SystemError::Other(failures.join("; ")));
        }
        Ok(())
    }

    fn remove_folder(&mut self, path: &Path) -> Result<(), SystemError> {
        let Some(folder) = self.folders.remove(path) else {
            return Err(SystemError::Absent);
        };
        for token in folder.entries.values().flatten() {
            self.close(*token);
        }
        self.close(folder.token);
        Ok(())
    }

    /// Reads the entries of a held folder against the entries that it held. With `report`, a new entry is a `Create`, a gone entry
    /// a `Remove`, and a file registered again under its name a `Write`.
    fn read_folder(&mut self, path: &Path, report: bool, events: &mut Vec<SystemEvent>) {
        let Some(folder) = self.folders.get(path) else {
            return;
        };
        let folder_token = folder.token;
        let mut held = folder.entries.clone();
        let mut entries = HashMap::new();
        let listing = match std::fs::read_dir(path) {
            Ok(listing) => listing,
            // A folder that is gone is reported by its own NOTE_DELETE or NOTE_RENAME.
            Err(_) => return,
        };
        for entry in listing {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    events.push(SystemEvent::Failed(format!(
                        "read {}: {error}",
                        path.display()
                    )));
                    continue;
                }
            };
            let name = entry.file_name();
            let child = path.join(&name);
            let previous = held.remove(&name);
            // An entry removed after the listing is a gone entry: it keeps no place in the entries, and the next read of the
            // folder does not report it again.
            let Ok(metadata) = std::fs::symlink_metadata(&child) else {
                if let Some(Some(token)) = previous {
                    self.close(token);
                }
                if report && previous.is_some() {
                    events.push(SystemEvent::Change {
                        path: child,
                        op: Op::Remove,
                    });
                }
                continue;
            };
            let mut token = previous.flatten();
            if metadata.is_file() {
                let inode = std::os::unix::fs::MetadataExt::ino(&metadata);
                let current = token
                    .and_then(|token| self.registrations.get(&token))
                    .map(|registration| registration.inode);
                if current != Some(inode) {
                    if let Some(old) = token.take() {
                        self.close(old);
                    }
                    match self.register(&child, Some(folder_token)) {
                        Ok((registered, _)) => token = Some(registered),
                        // A file removed before its registration is a gone entry at the next read.
                        Err(SystemError::Absent) => {}
                        Err(SystemError::Other(error)) => events.push(SystemEvent::Failed(error)),
                    }
                    if report && previous.is_some() {
                        events.push(SystemEvent::Change {
                            path: child.clone(),
                            op: Op::Write,
                        });
                    }
                }
            } else if let Some(old) = token.take() {
                self.close(old);
            }
            if report && previous.is_none() {
                events.push(SystemEvent::Change {
                    path: child,
                    op: Op::Create,
                });
            }
            entries.insert(name, token);
        }
        for (name, token) in held {
            if let Some(token) = token {
                self.close(token);
            }
            if report {
                events.push(SystemEvent::Change {
                    path: path.join(name),
                    op: Op::Remove,
                });
            }
        }
        if let Some(folder) = self.folders.get_mut(path) {
            folder.entries = entries;
        }
    }

    /// Turns a kevent of a registration into the events of the system.
    fn receive(&mut self, token: usize, flags: u32, events: &mut Vec<SystemEvent>) {
        let Some(registration) = self.registrations.get(&token) else {
            return;
        };
        let path = registration.path.clone();
        match registration.folder {
            None => {
                if flags & GONE != 0 {
                    // The held folder ended; the caller removes it and holds what the paths need now.
                    let op = if flags & libc::NOTE_RENAME != 0 {
                        Op::Rename
                    } else {
                        Op::Remove
                    };
                    if let Err(SystemError::Other(error)) = self.remove_folder(&path) {
                        events.push(SystemEvent::Failed(error));
                    }
                    events.push(SystemEvent::Change { path, op });
                } else if flags & (libc::NOTE_WRITE | libc::NOTE_LINK) != 0 {
                    self.read_folder(&path, true, events);
                }
            }
            Some(folder) => {
                if flags & GONE != 0 {
                    // The file left its name: the read of its folder reports the gone entry or the file now at the name.
                    self.close(token);
                    if let Some(folder_path) = self
                        .registrations
                        .get(&folder)
                        .map(|registration| registration.path.clone())
                    {
                        if let Some(held) = self.folders.get_mut(&folder_path)
                            && let Some(name) = path.file_name()
                            && let Some(entry) = held.entries.get_mut(name)
                        {
                            *entry = None;
                        }
                        self.read_folder(&folder_path, true, events);
                    }
                } else {
                    events.push(SystemEvent::Change {
                        path,
                        op: Op::Write,
                    });
                }
            }
        }
    }
}

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    let queue = unsafe { libc::kqueue() };
    if queue < 0 {
        return Err(format!("kqueue: {}", std::io::Error::last_os_error()));
    }
    if let Err(error) = submit(
        queue,
        &kevent(
            STOP_TOKEN,
            libc::EVFILT_USER,
            libc::EV_ADD | libc::EV_CLEAR,
            0,
            STOP_TOKEN,
        ),
    ) {
        unsafe { libc::close(queue) };
        return Err(format!("kqueue: {error}"));
    }
    let table = Arc::new(Mutex::new(Table {
        queue,
        next: STOP_TOKEN,
        registrations: HashMap::new(),
        folders: HashMap::new(),
    }));
    let reader = table.clone();
    let thread = std::thread::Builder::new()
        .name("file-watch".into())
        .spawn(move || {
            let mut received: [libc::kevent; 64] = unsafe { std::mem::zeroed() };
            loop {
                let count = unsafe {
                    libc::kevent(
                        queue,
                        std::ptr::null(),
                        0,
                        received.as_mut_ptr(),
                        received.len() as libc::c_int,
                        std::ptr::null(),
                    )
                };
                if count < 0 {
                    let error = std::io::Error::last_os_error();
                    if error.raw_os_error() == Some(libc::EINTR) {
                        continue;
                    }
                    // The receiver is gone only when the watcher ended; the error then goes to standard error.
                    if events
                        .send(SystemEvent::Failed(format!("kevent: {error}")))
                        .is_err()
                    {
                        eprintln!("file watch: kevent: {error}");
                    }
                    return;
                }
                let mut produced = Vec::new();
                match receive_batch(&reader, &received[..count as usize], &mut produced) {
                    Ok(true) => {}
                    Ok(false) => return,
                    Err(error) => {
                        if events.send(SystemEvent::Failed(error.clone())).is_err() {
                            eprintln!("file watch: {error}");
                        }
                        return;
                    }
                }
                for event in produced {
                    if events.send(event).is_err() {
                        return;
                    }
                }
            }
        })
        .map_err(|error| {
            unsafe { libc::close(queue) };
            format!("file watch thread: {error}")
        })?;
    Ok(Box::new(Kqueue {
        table,
        queue,
        thread: Some(thread),
    }))
}

/// Hands a batch of kernel events to the table and returns whether the thread goes on: the user event of the drop ends it. A panic
/// while the table was held left registrations that cannot be trusted, so the lock is not recovered and the watch ends with the
/// error.
fn receive_batch(
    reader: &Mutex<Table>,
    received: &[libc::kevent],
    produced: &mut Vec<SystemEvent>,
) -> Result<bool, String> {
    let mut table = reader.lock().map_err(|_| POISONED.to_string())?;
    for event in received {
        if event.filter == libc::EVFILT_USER {
            return Ok(false);
        }
        table.receive(event.udata as usize, event.fflags, produced);
    }
    Ok(true)
}

impl System for Kqueue {
    fn add(&mut self, path: &Path) -> Result<(), SystemError> {
        self.table
            .lock()
            .map_err(|_| SystemError::Other(POISONED.into()))?
            .add_folder(path)
    }

    fn remove(&mut self, path: &Path) -> Result<(), SystemError> {
        self.table
            .lock()
            .map_err(|_| SystemError::Other(POISONED.into()))?
            .remove_folder(path)
    }
}

impl Drop for Kqueue {
    fn drop(&mut self) {
        // The user event ends the thread, which holds the table only while it handles a batch.
        match submit(
            self.queue,
            &kevent(
                STOP_TOKEN,
                libc::EVFILT_USER,
                0,
                libc::NOTE_TRIGGER,
                STOP_TOKEN,
            ),
        ) {
            Ok(()) => {
                if let Some(thread) = self.thread.take()
                    && thread.join().is_err()
                {
                    eprintln!("file watch: the kqueue thread ended with a panic");
                }
            }
            // The thread keeps waiting on the queue, so its descriptors stay open with it.
            Err(error) => {
                eprintln!("file watch: the stop of the kqueue thread was not delivered: {error}");
                return;
            }
        }
        // default: the drop closes every descriptor that the table holds, which a transition that a panic interrupted leaves
        // as safe to close as before; a descriptor that the transition had not stored yet stays open with no record of it.
        let mut table = self.table.lock().unwrap_or_else(PoisonError::into_inner);
        let tokens: Vec<usize> = table.registrations.keys().copied().collect();
        for token in tokens {
            table.close(token);
        }
        table.folders.clear();
        unsafe { libc::close(self.queue) };
    }
}
