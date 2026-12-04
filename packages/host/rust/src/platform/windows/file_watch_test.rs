//! The watcher of the file watch reports the changes of the entries and no access to them (docs/spec/logging.md#classes-and-policy):
//! a read of the watched file or a listing of the watched folder is no change. The checks read and list the entries with the real
//! ReadDirectoryChangesW watcher, then create a marker entry in the watched folder; the watcher delivers the events of one folder
//! in their order, so every event of the reads arrives before the creation of the marker. The watch delivers a creation, a write,
//! a replacement and a removal of the watched file to its function.

use std::io::Write;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use super::entry_watcher;
use crate::platform::Platform;

/// The events that the watcher delivered before the creation of `marker`; the bound of the wait only ends a check that hangs.
fn events_before(
    events: &mpsc::Receiver<notify::Result<notify::Event>>,
    marker: &Path,
) -> Vec<notify::Event> {
    let mut before = Vec::new();
    loop {
        let event = events
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| {
                panic!(
                    "no event of the creation of {} within 10 s",
                    marker.display()
                )
            })
            .unwrap_or_else(|error| panic!("watch: {error}"));
        if event.paths.iter().any(|path| path == marker) {
            return before;
        }
        before.push(event);
    }
}

/// Takes the events of the changes that the check made before the watch: NTFS updates the time of a folder whose entries changed
/// after the change, and ReadDirectoryChangesW reports that update as a change of the folder entry after the watch started. The
/// first marker follows every such event.
fn settle(events: &mpsc::Receiver<notify::Result<notify::Event>>, folder: &Path) {
    let marker = folder.join("settled");
    std::fs::write(&marker, "").unwrap();
    events_before(events, &marker);
}

// contract: platform.windows.watch.access-is-no-change
#[test]
fn a_read_of_the_watched_file_is_no_change() {
    let folder = crate::test_folder::Folder::new();
    let file = folder.path().join("log-policy.json");
    std::fs::write(&file, "{}\n").unwrap();
    let (sender, events) = mpsc::channel();
    let _watcher = entry_watcher(folder.path(), &file, sender).unwrap();
    settle(&events, folder.path());
    for _ in 0..3 {
        assert_eq!(std::fs::read(&file).unwrap(), b"{}\n");
    }
    let marker = folder.path().join("marker");
    std::fs::write(&marker, "").unwrap();
    let before = events_before(&events, &marker);
    assert!(
        before.is_empty(),
        "the reads of the watched file were reported as {before:?}"
    );
}

// contract: platform.windows.watch.access-is-no-change
#[test]
fn a_listing_of_the_watched_folder_is_no_change() {
    let folder = crate::test_folder::Folder::new();
    let plugins = folder.path().join("plugins");
    std::fs::create_dir(&plugins).unwrap();
    std::fs::create_dir(plugins.join("probe")).unwrap();
    let (sender, events) = mpsc::channel();
    let _watcher = entry_watcher(folder.path(), &plugins, sender).unwrap();
    settle(&events, folder.path());
    for _ in 0..3 {
        let entries = std::fs::read_dir(&plugins)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(entries.len(), 1);
    }
    let marker = folder.path().join("marker");
    std::fs::write(&marker, "").unwrap();
    let before = events_before(&events, &marker);
    assert!(
        before.is_empty(),
        "the listings of the watched folder were reported as {before:?}"
    );
}

/// Waits until the watch calls its function, or fails after 10 s, which only ends a check that hangs.
fn wait_change(changes: &mpsc::Receiver<()>, what: &str) {
    changes
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|_| panic!("no change of the watched file after {what} within 10 s"));
}

// contract: platform.windows.watch.change-creation-removal-is-delivered
#[test]
fn a_write_a_creation_a_replacement_and_a_removal_of_the_watched_file_are_delivered() {
    let folder = crate::test_folder::Folder::new();
    let file = folder.path().join("log-policy.json");
    let (sender, changes) = mpsc::channel();
    let sender = std::sync::Mutex::new(sender);
    let stop = super::super::Windows
        .watch_file(
            &file,
            std::sync::Arc::new(move || {
                sender
                    .lock()
                    .expect("sender")
                    .send(())
                    .expect("send the change");
            }),
        )
        .expect("watch");
    std::fs::write(&file, "{}\n").unwrap();
    wait_change(&changes, "its creation");
    while changes.try_recv().is_ok() {}
    std::fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .unwrap()
        .write_all(b"{}\n")
        .unwrap();
    wait_change(&changes, "a write in place");
    let replacement = folder.path().join("log-policy.json.new");
    std::fs::write(&replacement, "{\"a\":1}\n").unwrap();
    std::fs::rename(&replacement, &file).unwrap();
    wait_change(&changes, "its replacement");
    while changes.try_recv().is_ok() {}
    std::fs::remove_file(&file).unwrap();
    wait_change(&changes, "its removal");
    stop();
}
