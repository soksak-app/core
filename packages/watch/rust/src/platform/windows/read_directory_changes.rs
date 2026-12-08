//! The system watch of folders on Windows through the ReadDirectoryChangesWatcher of notify 9.0.0, which asks ReadDirectoryChangesW
//! for the names, the sizes, the writes, the attributes, the creation times and the security of the entries of each held folder:
//! it reports the entries of the folder, the writes of the files directly in it, and the removal of the folder itself, which
//! ReadDirectoryChangesW answers with ERROR_ACCESS_DENIED. None of these is an access, so an opening, a read or a close of an entry
//! makes no event, and a reader that reads the folder at each event does not wake the watcher with its reads. Its handler runs on
//! the event thread of notify, which also serves each watch and unwatch, so the handler only sends the events on.

use std::path::Path;
use std::sync::mpsc::Sender;

use notify::event::{EventKind, ModifyKind, RenameMode};
use notify::{Config, EventKindMask, ReadDirectoryChangesWatcher, RecursiveMode, Watcher};

use super::super::{Op, System, SystemError, SystemEvent};

pub(crate) struct ReadDirectoryChanges {
    watcher: ReadDirectoryChangesWatcher,
}

pub(crate) fn start(events: Sender<SystemEvent>) -> Result<Box<dyn System>, String> {
    let watcher = ReadDirectoryChangesWatcher::new(
        move |result: notify::Result<notify::Event>| {
            for event in translate(result) {
                // The receiver is gone only when the watcher ended.
                if events.send(event).is_err() {
                    return;
                }
            }
        },
        Config::default().with_event_kinds(EventKindMask::CORE),
    )
    .map_err(|error| format!("ReadDirectoryChangesW: {error}"))?;
    Ok(Box::new(ReadDirectoryChanges { watcher }))
}

fn translate(result: notify::Result<notify::Event>) -> Vec<SystemEvent> {
    let event = match result {
        Ok(event) => event,
        Err(error) => {
            return vec![SystemEvent::Failed(format!(
                "ReadDirectoryChangesW: {error}"
            ))];
        }
    };
    // The buffer of ReadDirectoryChangesW overflowed (ERROR_NOTIFY_ENUM_DIR), so the changes of the folder are unknown.
    if event.need_rescan() {
        return vec![SystemEvent::Overflow];
    }
    let change = |path: &Path, op: Op| SystemEvent::Change {
        path: path.to_path_buf(),
        op,
    };
    let each =
        |op: Op| -> Vec<SystemEvent> { event.paths.iter().map(|path| change(path, op)).collect() };
    match event.kind {
        EventKind::Create(_) => each(Op::Create),
        EventKind::Remove(_) => each(Op::Remove),
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => each(Op::Rename),
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => each(Op::Create),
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
        EventKind::Modify(_) | EventKind::Any | EventKind::Other => each(Op::Write),
        // The watcher asks for no access, and a read of a file changes nothing.
        EventKind::Access(_) => Vec::new(),
    }
}

impl System for ReadDirectoryChanges {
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
