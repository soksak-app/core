//! The system watch of folders on Linux through the INotifyWatcher of notify 9.0.0, which the cases chose
//! (docs/spec/file-watch.md#backends): it passes every case of a folder watched alone, and the library holds the rest of the
//! contract above it, so the crate has no inotify code of its own. It watches each held folder alone: it reports the entries of the
//! folder, the writes of the files directly in it, and the removal or move of the folder itself. It asks for no open and no read
//! close, which change nothing: a reader that reads the folder at each event would otherwise wake the watcher at each read. Its
//! handler runs on the event thread of notify, which also serves each watch and unwatch, so the handler only sends the events on.

use std::path::Path;
use std::sync::mpsc::Sender;

use notify::event::{AccessKind, AccessMode, EventKind, ModifyKind, RenameMode};
use notify::{Config, EventKindMask, INotifyWatcher, RecursiveMode, Watcher};

use super::super::{Op, System, SystemError, SystemEvent};

pub(crate) struct Inotify {
    watcher: INotifyWatcher,
}

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    let watcher = INotifyWatcher::new(
        move |result: notify::Result<notify::Event>| {
            for event in translate(result) {
                // The receiver is gone only when the watcher ended.
                if events.send(event).is_err() {
                    return;
                }
            }
        },
        Config::default().with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE),
    )
    .map_err(|error| format!("inotify: {error}"))?;
    Ok(Box::new(Inotify { watcher }))
}

fn translate(result: notify::Result<notify::Event>) -> Vec<SystemEvent> {
    let event = match result {
        Ok(event) => event,
        Err(error) => return vec![SystemEvent::Failed(format!("inotify: {error}"))],
    };
    if event.need_rescan() {
        return vec![SystemEvent::Overflow];
    }
    let change = |path: &Path, op| SystemEvent::Change {
        path: path.to_path_buf(),
        op,
    };
    match event.kind {
        EventKind::Create(_) => event
            .paths
            .iter()
            .map(|path| change(path, Op::Create))
            .collect(),
        EventKind::Remove(_) => event
            .paths
            .iter()
            .map(|path| change(path, Op::Remove))
            .collect(),
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => event
            .paths
            .iter()
            .map(|path| change(path, Op::Rename))
            .collect(),
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => event
            .paths
            .iter()
            .map(|path| change(path, Op::Create))
            .collect(),
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
            let mut events = Vec::new();
            if let Some(from) = event.paths.first() {
                events.push(change(from, Op::Rename));
            }
            if let Some(to) = event.paths.get(1) {
                events.push(change(to, Op::Create));
            }
            events
        }
        EventKind::Access(AccessKind::Close(AccessMode::Write))
        | EventKind::Modify(_)
        | EventKind::Any
        | EventKind::Other => event
            .paths
            .iter()
            .map(|path| change(path, Op::Write))
            .collect(),
        // A read of a file changes nothing.
        EventKind::Access(_) => Vec::new(),
    }
}

impl System for Inotify {
    fn add(&mut self, path: &Path) -> Result<(), SystemError> {
        self.watcher
            .watch(path, RecursiveMode::NonRecursive)
            .map_err(|error| match error.kind {
                notify::ErrorKind::PathNotFound => SystemError::Absent,
                notify::ErrorKind::Io(ref io) if io.kind() == std::io::ErrorKind::NotFound => {
                    SystemError::Absent
                }
                _ => SystemError::Other(format!("{}: {error}", path.display())),
            })
    }

    fn remove(&mut self, path: &Path) -> Result<(), SystemError> {
        self.watcher
            .unwatch(path)
            .map_err(|error| match error.kind {
                notify::ErrorKind::WatchNotFound => SystemError::Absent,
                _ => SystemError::Other(format!("{}: {error}", path.display())),
            })
    }
}
