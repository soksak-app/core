//! The watcher of the file watch reports the changes of the entries and no access to them (docs/spec/logging.md#classes-and-policy):
//! a read of the watched file or a listing of the watched folder is no change. The checks read and list the entries with the real
//! inotify watcher, then create a marker entry in the watched folder; inotify delivers the events of one watcher in their order, so
//! every event of the reads arrives before the creation of the marker.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use super::entry_watcher;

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

// contract: log.policy.watch-takes-no-access-as-a-change
#[test]
fn a_read_of_the_watched_file_is_no_change() {
    let folder = crate::test_folder::Folder::new();
    let file = folder.path().join("log-policy.json");
    std::fs::write(&file, "{}\n").unwrap();
    let (sender, events) = mpsc::channel();
    let _watcher = entry_watcher(folder.path(), &file, sender).unwrap();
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

// contract: log.policy.watch-takes-no-access-as-a-change
#[test]
fn a_listing_of_the_watched_folder_is_no_change() {
    let folder = crate::test_folder::Folder::new();
    let plugins = folder.path().join("plugins");
    std::fs::create_dir(&plugins).unwrap();
    std::fs::create_dir(plugins.join("probe")).unwrap();
    let (sender, events) = mpsc::channel();
    let _watcher = entry_watcher(folder.path(), &plugins, sender).unwrap();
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
