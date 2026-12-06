//! The file watch library of core in Rust (docs/spec/file-watch.md): a watcher holds watches of absolute paths, recursive or not,
//! and calls a function with the watch whose paths changed.
//!
//! The system watch of the platform (`platform/<os>/`) watches each held folder alone. This module holds the rest of the contract,
//! as the Go package does over fsnotify, each part named by the cases that the libraries fail
//! (docs/spec/cases/file-watch/cases.json):
//!
//! - append-to-an-open-file-in-a-subfolder, rename-into-and-out-of-a-watched-folder and a-recursive-watch-of-a-large-tree: a
//!   recursive watch holds every folder below its path, and a folder created or moved into it.
//! - missing-file-appears-several-levels-deep and missing-folder-appears-several-levels-deep: a missing path is watched through its
//!   nearest existing folder and taken over when it appears.
//! - delete-and-create-again-of-a-watched-file, delete-and-create-again-of-a-recursive-folder and, on Linux,
//!   atomic-replace-of-a-watched-file: a file is watched through its folder, and a removed path is watched again through its nearest
//!   existing folder.
//! - two-watches-of-the-same-paths-then-one-unwatch and two-watches-that-share-a-path-then-one-unwatch: the same paths and
//!   recursion give one watch, and the system watch of a path is counted by reference.
//! - the-held-paths-are-one-system-watch-per-path: the watcher answers the paths whose system watch it holds, which no backend
//!   answers for the watches of the contract.
//! - a-relative-path-is-refused: a path that is not absolute and clean is refused.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

#[path = "platform/platform.rs"]
mod platform;

#[cfg(feature = "cases")]
#[path = "../cases/runner.rs"]
pub mod cases;

use platform::{Op, System, SystemError, SystemEvent};

/// One watch of a watcher: the same paths and recursion give the same watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Watch(pub u64);

type Changed = Box<dyn Fn(Watch) + Send + Sync>;
type Failed = Box<dyn Fn(String) + Send + Sync>;

/// Holds the watches of one consumer. Each change of a watched path calls `changed` with the watch, on the thread of the watcher,
/// one call at a time; `failed` receives each error of the system watch that no call returns. Neither may call the watcher:
/// `unwatch` waits for a call of `changed` that is running.
pub struct Watcher {
    inner: Arc<Inner>,
    dispatcher: Option<JoinHandle<()>>,
}

struct Inner {
    state: Mutex<State>,
    /// Held during each call of `changed`, so `unwatch` returns after a call that names its watch.
    delivery: Mutex<()>,
    changed: Changed,
    failed: Failed,
}

struct State {
    system: Option<Box<dyn System>>,
    next: u64,
    by_key: HashMap<String, u64>,
    by_id: HashMap<u64, WatchState>,
    held: HashMap<PathBuf, usize>,
    closing: bool,
}

struct WatchState {
    key: String,
    roots: Vec<PathBuf>,
    recursive: bool,
    refs: usize,
    /// The paths whose system watch this watch holds, one reference each.
    holds: HashSet<PathBuf>,
    /// Whether each root existed at the last reconcile, so a root that appears or disappears is a change.
    present: HashMap<PathBuf, bool>,
}

/// The error of the state of a watcher that a panic left while it was held: the holds of the interrupted change cannot be trusted,
/// so the lock is not recovered.
fn poisoned<T>(_: PoisonError<T>) -> String {
    "file watch: the state of the watcher was left by a panic".into()
}

impl Watcher {
    /// Starts a watcher.
    pub fn new(
        changed: impl Fn(Watch) + Send + Sync + 'static,
        failed: impl Fn(String) + Send + Sync + 'static,
    ) -> Result<Watcher, String> {
        platform::raise_descriptor_limit().map_err(|error| format!("file watch: {error}"))?;
        let (sender, receiver) = channel();
        let system = platform::start(sender).map_err(|error| format!("file watch: {error}"))?;
        let inner = Arc::new(Inner {
            state: Mutex::new(State {
                system: Some(system),
                next: 0,
                by_key: HashMap::new(),
                by_id: HashMap::new(),
                held: HashMap::new(),
                closing: false,
            }),
            delivery: Mutex::new(()),
            changed: Box::new(changed),
            failed: Box::new(failed),
        });
        let dispatch = inner.clone();
        let dispatcher = std::thread::Builder::new()
            .name("file-watch-events".into())
            .spawn(move || {
                // The channel ends when the system watch is dropped by close.
                while let Ok(event) = receiver.recv() {
                    let delivered = dispatch.handle(event).and_then(|ids| dispatch.notify(ids));
                    if let Err(error) = delivered {
                        (dispatch.failed)(error);
                        return;
                    }
                }
            })
            .map_err(|error| format!("file watch: {error}"))?;
        Ok(Watcher {
            inner,
            dispatcher: Some(dispatcher),
        })
    }

    /// Answers the watch of `paths` after the system holds every path. The same paths and recursion give the same watch, and each
    /// answer counts one reference of it.
    pub fn watch(&self, paths: &[PathBuf], recursive: bool) -> Result<Watch, String> {
        if paths.is_empty() {
            return Err("file watch: no paths".into());
        }
        for path in paths {
            if !path.is_absolute() {
                return Err(format!(
                    "file watch: {} is not an absolute path",
                    path.display()
                ));
            }
            if !clean(path) {
                return Err(format!(
                    "file watch: {} is not a clean path",
                    path.display()
                ));
            }
        }
        let mut roots = paths.to_vec();
        roots.sort();
        roots.dedup();
        let key = format!(
            "{recursive}\0{}",
            roots
                .iter()
                .map(|root| root.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\0")
        );
        let mut state = self.inner.state.lock().map_err(poisoned)?;
        if state.closing {
            return Err("file watch: the watcher is closed".into());
        }
        if let Some(id) = state.by_key.get(&key).copied() {
            state.by_id.get_mut(&id).unwrap().refs += 1;
            return Ok(Watch(id));
        }
        state.next += 1;
        let id = state.next;
        state.by_id.insert(
            id,
            WatchState {
                key: key.clone(),
                roots,
                recursive,
                refs: 1,
                holds: HashSet::new(),
                present: HashMap::new(),
            },
        );
        if let Err(error) = state.reconcile(id) {
            let released = state.release_all(id);
            state.by_id.remove(&id);
            return Err(match released {
                Ok(()) => error,
                Err(release) => format!("{error}; {release}"),
            });
        }
        state.by_key.insert(key, id);
        Ok(Watch(id))
    }

    /// Releases one reference of a watch; the last releases the system watches that only it held. No call of `changed` names the
    /// watch after the last `unwatch` returned.
    pub fn unwatch(&self, watch: Watch) -> Result<(), String> {
        let released = {
            let mut state = self.inner.state.lock().map_err(poisoned)?;
            let Some(existing) = state.by_id.get_mut(&watch.0) else {
                return Err(format!("file watch: no watch {}", watch.0));
            };
            existing.refs -= 1;
            if existing.refs > 0 {
                return Ok(());
            }
            let released = state.release_all(watch.0);
            let key = state.by_id.remove(&watch.0).unwrap().key;
            state.by_key.remove(&key);
            released
        };
        // A call of `changed` that began before the watch ended ends before `unwatch` returns.
        drop(self.inner.delivery());
        released
    }

    /// Answers the paths whose system watch the watcher holds, each once and in order, however many watches share it: a folder of
    /// a watch, each folder below a recursive watch, the folder of a watched file and the nearest existing folder of a missing
    /// path.
    pub fn held(&self) -> Result<Vec<PathBuf>, String> {
        let state = self.inner.state.lock().map_err(poisoned)?;
        let mut held: Vec<PathBuf> = state.held.keys().cloned().collect();
        held.sort();
        Ok(held)
    }

    /// Releases every system watch and returns after the last call of `changed`.
    pub fn close(mut self) -> Result<(), String> {
        self.end()
    }

    fn end(&mut self) -> Result<(), String> {
        let Some(dispatcher) = self.dispatcher.take() else {
            return Ok(());
        };
        let system = {
            let mut state = self.inner.state.lock().map_err(poisoned)?;
            state.closing = true;
            state.by_id.clear();
            state.by_key.clear();
            state.held.clear();
            state.system.take()
        };
        // The drop of the system watch closes its descriptors and its channel, which ends the dispatcher.
        drop(system);
        dispatcher
            .join()
            .map_err(|_| "file watch: the event thread ended with a panic".to_string())
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if let Err(error) = self.end() {
            eprintln!("{error}");
        }
    }
}

impl Inner {
    /// The lock that a call of `changed` holds, so that `unwatch` returns after a call that began before it.
    fn delivery(&self) -> MutexGuard<'_, ()> {
        // default: the lock guards no state, so a panic of `changed` that poisoned it leaves nothing that a later call distrusts.
        self.delivery.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn notify(&self, ids: Vec<u64>) -> Result<(), String> {
        let _delivery = self.delivery();
        for id in ids {
            let live = self.state.lock().map_err(poisoned)?.by_id.contains_key(&id);
            if live {
                (self.changed)(Watch(id));
            }
        }
        Ok(())
    }

    /// Applies an event of the system to the holds of the watches and returns the watches that it changed.
    fn handle(&self, event: SystemEvent) -> Result<Vec<u64>, String> {
        let mut state = self.state.lock().map_err(poisoned)?;
        let (name, op) = match event {
            SystemEvent::Change { path, op } => (path, op),
            SystemEvent::Overflow => {
                // The system dropped events, so every watch may have missed a change: each is reconciled and changed.
                let ids: Vec<u64> = state.by_id.keys().copied().collect();
                for id in &ids {
                    if let Err(error) = state.reconcile(*id) {
                        (self.failed)(error);
                    }
                }
                return Ok(ids);
            }
            SystemEvent::Failed(error) => {
                (self.failed)(format!("file watch: {error}"));
                return Ok(Vec::new());
            }
        };
        let removed = op == Op::Remove || op == Op::Rename;
        let created = op == Op::Create;
        if removed {
            // The system watch of a removed or renamed folder ends with it, and the folders below it went with it.
            let gone: Vec<PathBuf> = state
                .held
                .keys()
                .filter(|path| **path == name || path.starts_with(&name))
                .cloned()
                .collect();
            let ids: Vec<u64> = state.by_id.keys().copied().collect();
            for path in gone {
                for id in &ids {
                    if let Err(error) = state.release(*id, &path) {
                        (self.failed)(error);
                    }
                }
            }
        }
        let mut changed = Vec::new();
        let ids: Vec<u64> = state.by_id.keys().copied().collect();
        for id in ids {
            let mut related = false;
            // chain: the event names a root or a folder above a root, so the root may have appeared or gone.
            let mut chain = false;
            let mut below = false;
            let watch = &state.by_id[&id];
            for root in &watch.roots {
                if name == *root || root.starts_with(&name) {
                    chain = true;
                }
                if watch.recursive && name != *root && name.starts_with(root) {
                    below = true;
                }
                if name == *root || below || name.parent() == Some(root.as_path()) {
                    related = true;
                }
            }
            let before = watch.present.clone();
            if chain && (created || removed) {
                if let Err(error) = state.reconcile(id) {
                    (self.failed)(error);
                }
                if state.by_id[&id].present != before {
                    related = true;
                }
            } else if below && created {
                // A folder created or moved into a recursive watch is held with the folders below it.
                if let Err(error) = state.hold_tree(id, &name) {
                    (self.failed)(error);
                }
            }
            if related {
                changed.push(id);
            }
        }
        Ok(changed)
    }
}

impl State {
    fn system(&mut self) -> &mut dyn System {
        self.system
            .as_deref_mut()
            .expect("the system watch lives while a watch lives")
    }

    /// Holds the system watches that the roots of a watch need now and releases the others. It reads the folders again after each
    /// new hold, so a folder created between a read and its hold is held and read too.
    fn reconcile(&mut self, id: u64) -> Result<(), String> {
        loop {
            let (want, present) = wanted(&self.by_id[&id])?;
            self.by_id.get_mut(&id).unwrap().present = present;
            let mut changed = false;
            for path in &want {
                if self.by_id[&id].holds.contains(path) {
                    continue;
                }
                match self.hold(id, path) {
                    Ok(()) => changed = true,
                    // The folder went away between the read and the hold; the next read finds its nearest existing folder.
                    Err(SystemError::Absent) => changed = true,
                    Err(SystemError::Other(error)) => {
                        return Err(format!("file watch: watch {error}"));
                    }
                }
            }
            let extra: Vec<PathBuf> = self.by_id[&id]
                .holds
                .iter()
                .filter(|path| !want.contains(*path))
                .cloned()
                .collect();
            for path in extra {
                self.release(id, &path)?;
            }
            if !changed {
                return Ok(());
            }
        }
    }

    /// Holds the system watch of each folder at and below `path`. Each folder is held before it is read, so a folder created in it
    /// after the read gives an event, and one created before the read is read.
    fn hold_tree(&mut self, id: u64, path: &Path) -> Result<(), String> {
        let mut folders = vec![path.to_path_buf()];
        while let Some(folder) = folders.pop() {
            match std::fs::symlink_metadata(&folder) {
                Ok(metadata) if metadata.is_dir() => {}
                // A path removed before it was read, or one that is no folder, is no folder to hold.
                _ => continue,
            }
            if !self.by_id[&id].holds.contains(&folder) {
                match self.hold(id, &folder) {
                    Ok(()) => {}
                    Err(SystemError::Absent) => continue,
                    Err(SystemError::Other(error)) => {
                        return Err(format!("file watch: watch {error}"));
                    }
                }
            }
            let listing = match std::fs::read_dir(&folder) {
                Ok(listing) => listing,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(format!("file watch: read {}: {error}", folder.display()));
                }
            };
            for entry in listing {
                let entry = entry
                    .map_err(|error| format!("file watch: read {}: {error}", folder.display()))?;
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(entry.path());
                }
            }
        }
        Ok(())
    }

    fn hold(&mut self, id: u64, path: &Path) -> Result<(), SystemError> {
        // A path leaves `held` when its count reaches zero, so a path that is absent has no system watch.
        if !self.held.contains_key(path) {
            self.system().add(path)?;
        }
        *self.held.entry(path.to_path_buf()).or_insert(0) += 1;
        self.by_id
            .get_mut(&id)
            .unwrap()
            .holds
            .insert(path.to_path_buf());
        Ok(())
    }

    fn release(&mut self, id: u64, path: &Path) -> Result<(), String> {
        if !self.by_id.get_mut(&id).unwrap().holds.remove(path) {
            return Ok(());
        }
        let count = self
            .held
            .get_mut(path)
            .expect("a hold of a watch is counted");
        *count -= 1;
        if *count > 0 {
            return Ok(());
        }
        self.held.remove(path);
        // The system ends the watch of a removed folder by itself; the removal of a watch that the system ended is no error.
        match self.system().remove(path) {
            Ok(()) | Err(SystemError::Absent) => Ok(()),
            Err(SystemError::Other(error)) => Err(format!("file watch: unwatch {error}")),
        }
    }

    fn release_all(&mut self, id: u64) -> Result<(), String> {
        let holds: Vec<PathBuf> = self.by_id[&id].holds.iter().cloned().collect();
        let errors: Vec<String> = holds
            .iter()
            .filter_map(|path| self.release(id, path).err())
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}

/// Reads the folders whose system watch the roots of a watch need: a folder root and, for a recursive watch, every folder below
/// it; the folder of a file root; the nearest existing folder of a missing root.
fn wanted(watch: &WatchState) -> Result<(HashSet<PathBuf>, HashMap<PathBuf, bool>), String> {
    let mut want = HashSet::new();
    let mut present = HashMap::new();
    for root in &watch.roots {
        match std::fs::metadata(root) {
            Ok(metadata) if metadata.is_dir() => {
                present.insert(root.clone(), true);
                want.insert(root.clone());
                if watch.recursive {
                    let mut folders = vec![root.clone()];
                    while let Some(folder) = folders.pop() {
                        let listing = match std::fs::read_dir(&folder) {
                            Ok(listing) => listing,
                            // A folder removed during the read is read again at its event.
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                            Err(error) => {
                                return Err(format!(
                                    "file watch: read {}: {error}",
                                    folder.display()
                                ));
                            }
                        };
                        for entry in listing {
                            let entry = entry.map_err(|error| {
                                format!("file watch: read {}: {error}", folder.display())
                            })?;
                            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                                want.insert(entry.path());
                                folders.push(entry.path());
                            }
                        }
                    }
                }
            }
            Ok(_) => {
                present.insert(root.clone(), true);
                // default: a file has a folder; only the root of the file system has no parent, and it is a folder.
                want.insert(root.parent().unwrap_or(root).to_path_buf());
            }
            // A path below a file is missing as a path below a folder is.
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                want.insert(nearest_folder(root));
            }
            Err(error) => return Err(format!("file watch: read {}: {error}", root.display())),
        }
    }
    Ok((want, present))
}

/// The nearest ancestor of `path` that is an existing folder.
fn nearest_folder(path: &Path) -> PathBuf {
    let mut current = path;
    while let Some(parent) = current.parent() {
        if std::fs::metadata(parent).is_ok_and(|metadata| metadata.is_dir()) {
            return parent.to_path_buf();
        }
        current = parent;
    }
    current.to_path_buf()
}

/// Whether an absolute path has no `.` or `..` element and no repeated or trailing separator: the path that its components
/// build is the path itself.
fn clean(path: &Path) -> bool {
    let rebuilt: PathBuf = path.components().collect();
    rebuilt.as_os_str() == path.as_os_str()
        && path
            .components()
            .all(|component| !matches!(component, Component::CurDir | Component::ParentDir))
}
