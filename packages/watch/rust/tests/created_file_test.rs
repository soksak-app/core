//! A file that appears in a watched folder is held by the system before its change is delivered, so a write that the reader makes
//! right after that change gives a change of its own (F1933).

use soksak_watch::{Watch, Watcher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The bound of an event of the contract cases (eventBoundMs of docs/spec/cases/file-watch/cases.json): a change that gives no
/// event within it gives none, so the test fails with the change instead of waiting for the limit of the runner.
const EVENT_BOUND: Duration = Duration::from_millis(2000);

const WRITTEN: &str = "written at the event";

// contract: file-watch.library.a-write-at-the-event-of-a-created-file-gives-an-event
#[test]
fn a_write_at_the_event_of_a_created_file_gives_an_event() {
    for round in 0..50 {
        let temporary = tempfile::tempdir().expect("temporary folder");
        let folder: PathBuf = dunce::canonicalize(temporary.path()).expect("canonical folder");
        let file = folder.join("file");
        // reads holds the content of the file that each change of the watch reads; the first change reads the file and then
        // writes it, as a writer that writes a file right after creating it does while its reader reads the creation, so the
        // write lands right after the change of the creation.
        let (reads, read) = channel::<String>();
        let reads = Mutex::new(reads);
        let wrote = AtomicBool::new(false);
        let errors = Arc::new(Mutex::new(Vec::new()));
        let failed = errors.clone();
        let target = file.clone();
        let watcher = Watcher::new(
            move |_: Watch| {
                let content = std::fs::read_to_string(&target).unwrap_or_default();
                let _ = reads.lock().unwrap().send(content);
                if !wrote.swap(true, Ordering::SeqCst) {
                    std::fs::write(&target, WRITTEN).expect("write at the change");
                }
            },
            move |error| failed.lock().unwrap().push(error),
        )
        .expect("watcher");
        watcher
            .watch(std::slice::from_ref(&folder), false)
            .expect("watch");
        std::fs::write(&file, "").expect("create the file");
        // The first change reads the file before its write; a change after the write reads it.
        let first = read.recv().expect("the change of the creation");
        let deadline = Instant::now() + EVENT_BOUND;
        let mut current = first.clone();
        while current != WRITTEN {
            match read.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(content) => current = content,
                Err(RecvTimeoutError::Timeout) => panic!(
                    "round {round}: no change within {EVENT_BOUND:?} after a write at the change of the created file (the first change read {first:?})"
                ),
                Err(RecvTimeoutError::Disconnected) => panic!("round {round}: the watcher ended"),
            }
        }
        watcher.close().expect("close");
        let errors = errors.lock().unwrap();
        assert!(
            errors.is_empty(),
            "round {round}: the watcher reported errors: {errors:?}"
        );
    }
}
