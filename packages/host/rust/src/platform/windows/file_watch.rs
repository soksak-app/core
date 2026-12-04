//! The watch of a file through ReadDirectoryChangesW (docs/spec/logging.md#classes-and-policy), with its watcher in notify: the folder
//! of the file is watched for the creation, the replacement, the removal, the writes and the attribute changes of its entries, and
//! the path itself while it exists, so that a folder at the path reports the changes of its entries. An opening, a read or a close
//! of an entry is no change and is not reported. No timer reads the file.
//!
//! notify calls its event handler on the thread of its event loop, and a watch that the handler added would wait for that loop,
//! so the handler only passes each event to the thread of the watch, which renews the watch of the path after a replacement and
//! calls the function of the watch.

use std::path::Path;
#[cfg(feature = "diagnostics")]
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;

use notify::{EventKind, RecursiveMode, Watcher};

/// A message to the thread of the watch.
enum Message {
    Event(notify::Result<notify::Event>),
    Stop,
}

/// Watches path while it exists. A path that does not exist is not an error: the watch of the folder reports its creation.
fn watch_path(
    watcher: &mut notify::ReadDirectoryChangesWatcher,
    path: &Path,
) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    watcher
        .watch(path, RecursiveMode::NonRecursive)
        .map_err(|error| error.to_string())
}

/// The ReadDirectoryChangesW watcher of `directory` and of `path` while it exists, which passes each event to `handler`.
fn entry_watcher(
    directory: &Path,
    path: &Path,
    handler: impl notify::EventHandler,
) -> Result<notify::ReadDirectoryChangesWatcher, String> {
    // A read, a listing and a close open and close the entry and change nothing, so the watcher asks for the creation, the
    // removal, the rename, the writes and the attribute changes of the entries only. A process that reads the file after each
    // notification would otherwise notify itself again with each read. The
    // watcher of Windows asks ReadDirectoryChangesW for the names, the sizes, the writes, the attributes and the security of the
    // entries, which hold no access, and the mask is the configuration of every watcher of notify.
    let config = notify::Config::default().with_event_kinds(notify::EventKindMask::CORE);
    let mut watcher = notify::ReadDirectoryChangesWatcher::new(handler, config)
        .map_err(|error| error.to_string())?;
    watcher
        .watch(directory, RecursiveMode::NonRecursive)
        .map_err(|error| error.to_string())?;
    watch_path(&mut watcher, path)?;
    Ok(watcher)
}

/// Calls `changed` on a thread of the watch after the file at `path` was created, written, replaced, renamed or removed. A
/// notification can follow another that already led to a read, so the reader of `changed` compares what it reads with what it
/// holds. The result stops the watch and waits until its thread ended.
pub fn watch_file(
    path: &Path,
    changed: Arc<dyn Fn() + Send + Sync>,
) -> Result<Box<dyn FnOnce() + Send>, String> {
    let fail = |error: String| format!("watch {}: {error}", path.display());
    let directory = path
        .parent()
        .ok_or_else(|| fail("the path has no folder".into()))?
        .to_path_buf();
    if !directory.is_dir() {
        return Err(fail(format!("{} does not exist", directory.display())));
    }
    let watched = path.to_path_buf();
    let (sender, receiver) = mpsc::channel();
    let events = sender.clone();
    let mut watcher = entry_watcher(&directory, &watched, move |event| {
        // The receiver ends only with the thread of the watch, after its stop, so an event after the stop has no reader and is
        // reported.
        if let Err(mpsc::SendError(Message::Event(event))) = events.send(Message::Event(event)) {
            eprintln!("file watch: an event after the stop of the watch: {event:?}");
        }
    })
    .map_err(fail)?;
    let thread_path = watched.clone();
    let handle = crate::routine::spawn_named("file-watch", move || {
        for message in receiver {
            let event = match message {
                Message::Stop => break,
                Message::Event(Err(error)) => {
                    eprintln!("watch {}: {error}", thread_path.display());
                    continue;
                }
                Message::Event(Ok(event)) => event,
            };
            let at_path = event.paths.iter().any(|changed| changed == &thread_path);
            let in_path = event
                .paths
                .iter()
                .any(|changed| changed.parent() == Some(thread_path.as_path()));
            if !at_path && !in_path {
                continue;
            }
            // The entry at the path is another entry after a creation, a rename or a removal, so the watch of the path is renewed.
            if at_path
                && matches!(
                    event.kind,
                    EventKind::Create(_)
                        | EventKind::Remove(_)
                        | EventKind::Modify(notify::event::ModifyKind::Name(_))
                )
            {
                match watcher.unwatch(&thread_path) {
                    // A removed path has no watch any more, which the watcher ended with the entry.
                    Ok(())
                    | Err(notify::Error {
                        kind: notify::ErrorKind::WatchNotFound,
                        ..
                    }) => {}
                    Err(error) => eprintln!("watch {}: {error}", thread_path.display()),
                }
                if let Err(error) = watch_path(&mut watcher, &thread_path) {
                    eprintln!("watch {}: {error}", thread_path.display());
                }
            }
            #[cfg(feature = "diagnostics")]
            {
                let mut held: Vec<PathBuf> = vec![directory.clone()];
                if thread_path.exists() {
                    held.push(thread_path.clone());
                }
                crate::log_policy_watch_hook::observe(&held);
            }
            changed();
        }
    });
    Ok(Box::new(move || {
        if sender.send(Message::Stop).is_err() {
            eprintln!(
                "watch {}: the thread of the watch ended before its stop",
                watched.display()
            );
        }
        if handle.join().is_err() {
            eprintln!(
                "watch {}: the thread of the watch ended with a panic",
                watched.display()
            );
        }
    }))
}

#[cfg(test)]
#[path = "file_watch_test.rs"]
mod file_watch_test;
