//! An access to a watched path is no change (docs/spec/file-watch.md): a read of a watched file and a listing of a watched folder
//! call no function of the watch, so a reader that reads a file after each change does not notify itself again. The check reads and
//! lists the watched paths, then creates a file in a folder of another watch; the watcher delivers the events of its system watcher
//! in their order, so a change that a read gave arrives before the change of the other watch.

use soksak_watch::{Watch, Watcher};
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The bound of an event of the contract cases (eventBoundMs of docs/spec/cases/file-watch/cases.json); it only ends a check that
/// hangs.
const EVENT_BOUND: Duration = Duration::from_millis(2000);

// contract: file-watch.library.an-access-is-no-change
#[test]
fn a_read_of_a_watched_file_and_a_listing_of_a_watched_folder_are_no_change() {
    let temporary = tempfile::tempdir().expect("temporary folder");
    let root: PathBuf = dunce::canonicalize(temporary.path()).expect("canonical folder");
    let watched = root.join("watched");
    let file = watched.join("policy.json");
    let marker = root.join("marker");
    std::fs::create_dir(&watched).expect("create the watched folder");
    std::fs::create_dir(&marker).expect("create the marker folder");
    std::fs::write(&file, "{}\n").expect("write the watched file");
    let (changes, changed) = channel::<Watch>();
    let changes = Mutex::new(changes);
    let errors = Arc::new(Mutex::new(Vec::new()));
    let failed = errors.clone();
    let watcher = Watcher::new(
        move |watch: Watch| {
            let _ = changes.lock().unwrap().send(watch);
        },
        move |error| failed.lock().unwrap().push(error),
    )
    .expect("watcher");
    // The log policy watches its file; the plugins watch watches its folder.
    let of_file = watcher
        .watch(std::slice::from_ref(&file), false)
        .expect("watch the file");
    let of_folder = watcher
        .watch(std::slice::from_ref(&watched), false)
        .expect("watch the folder");
    let of_marker = watcher
        .watch(std::slice::from_ref(&marker), false)
        .expect("watch the marker folder");
    for _ in 0..3 {
        assert_eq!(
            std::fs::read_to_string(&file).expect("read the watched file"),
            "{}\n"
        );
        assert_eq!(
            std::fs::read_dir(&watched)
                .expect("list the watched folder")
                .count(),
            1
        );
    }
    std::fs::write(marker.join("created"), "").expect("create a file in the marker folder");
    // The first change must be the one of the marker folder: a change of the other watches before it came from a read or a listing.
    match changed.recv_timeout(EVENT_BOUND) {
        Ok(watch) if watch == of_marker => {}
        Ok(watch) if watch == of_file => {
            panic!("the reads of the watched file were reported as a change of its watch")
        }
        Ok(watch) if watch == of_folder => {
            panic!("the listings of the watched folder were reported as a change of its watch")
        }
        Ok(watch) => panic!("a change of the unknown watch {watch:?}"),
        Err(RecvTimeoutError::Timeout) => panic!(
            "no change of the marker folder within {EVENT_BOUND:?} after the creation of a file in it"
        ),
        Err(RecvTimeoutError::Disconnected) => panic!("the watcher ended"),
    }
    watcher.close().expect("close");
    let errors = errors.lock().unwrap();
    assert!(errors.is_empty(), "the watcher reported errors: {errors:?}");
}
