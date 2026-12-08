#![cfg(windows)]
//! The watch of a file of the Rust host on Windows. The host watches the log policy and the plugin folders with the file watch
//! library (src/log_policy.rs, src/plugins.rs), which watches a file through its folder with ReadDirectoryChangesW; the test
//! watches a file that does not exist yet, as the watch of the log policy does, and changes it the ways a person or a program
//! changes the policy.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use soksak_host_test_support::folder::Folder;
use soksak_watch::{Watch, Watcher};

/// The bound of an event of the contract cases (eventBoundMs of docs/spec/cases/file-watch/cases.json): a change that gives no
/// event within it gives none, so the test fails with the change instead of waiting for the limit of the runner.
const EVENT_BOUND: Duration = Duration::from_millis(2000);

/// The time after an event in which the further events of the same change arrive: a write in place and a replacement each give
/// the folder more than one notice.
const SETTLE: Duration = Duration::from_millis(200);

/// The path of the folder without the `\\?\` prefix of `canonicalize`, with the long names of its parts, as the system names the
/// paths of its notices: the temporary folder of the system can be named by a short name.
fn long_path(path: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(path).expect("the folder has a canonical path");
    let text = canonical.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text).to_string())
}

/// Waits for the first event after `what` and takes the further events of the same change.
fn next_event(events: &Receiver<Watch>, what: &str) {
    match events.recv_timeout(EVENT_BOUND) {
        Ok(_) => {}
        Err(RecvTimeoutError::Timeout) => panic!("no event after {what} within {EVENT_BOUND:?}"),
        Err(RecvTimeoutError::Disconnected) => panic!("the watch ended before {what}"),
    }
    while events.recv_timeout(SETTLE).is_ok() {}
}

// contract: platform.windows.watch.change-creation-removal-is-delivered
#[test]
fn a_creation_a_write_a_replacement_and_a_removal_of_the_watched_file_are_delivered() {
    let folder = Folder::new();
    let file = long_path(folder.path()).join("log-policy.json");
    let (sender, events) = channel();
    let sender = Mutex::new(sender);
    let errors = Arc::new(Mutex::new(Vec::new()));
    let failed = errors.clone();
    let watcher = Watcher::new(
        // The test closes the watcher before it drops the receiver, so every event finds the receiver.
        move |watch| {
            sender
                .lock()
                .unwrap()
                .send(watch)
                .expect("the test receives the events")
        },
        move |error| failed.lock().unwrap().push(error),
    )
    .expect("the watcher starts");
    watcher
        .watch(std::slice::from_ref(&file), false)
        .expect("the file is watched");
    std::fs::write(&file, "{}\n").expect("create the file");
    next_event(&events, "its creation");
    {
        use std::io::Write;
        let mut appended = std::fs::OpenOptions::new()
            .append(true)
            .open(&file)
            .expect("open the file to append");
        appended.write_all(b"{}\n").expect("append to the file");
    }
    next_event(&events, "a write in place");
    let replacement = file.with_extension("json.new");
    std::fs::write(&replacement, "{\"a\":1}\n").expect("write the replacement");
    std::fs::rename(&replacement, &file).expect("rename the replacement over the file");
    next_event(&events, "its replacement");
    std::fs::remove_file(&file).expect("remove the file");
    next_event(&events, "its removal");
    watcher.close().expect("the watcher closes");
    assert_eq!(*errors.lock().unwrap(), Vec::<String>::new());
}
