//! Checks the Unix privacy modes of event-log, process-lock and replacement files.

#![cfg(target_os = "linux")]

#[path = "../../support/folder.rs"]
mod folder;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use folder::Folder;
use soksak_sok::event_log::{EventLog, Level, Options};
use soksak_sok::platform;

fn options(directory: &Path) -> Options {
    Options {
        directory: directory.to_path_buf(),
        role: "probe".into(),
        boot: "private-files".into(),
        layer: "sok",
        clock: || 42,
        spawn: |body| {
            std::thread::Builder::new()
                .name("private-file-writer".into())
                .spawn(body)
                .map_err(|error| error.to_string())
        },
        queue_events: 64,
        queue_bytes: 1 << 20,
        batch_interval: Duration::from_millis(10),
        rotate_bytes: 1 << 20,
        pull: None,
        wake: None,
        policy_path: None,
        prune: None,
    }
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("file metadata")
        .permissions()
        .mode()
        & 0o777
}

// contract: log.writer.files-are-private
#[test]
fn event_log_enforces_private_directory_and_file_modes() {
    let folder = Folder::new("event-log-private");
    let directory = folder.path().join("logs");
    std::fs::create_dir(&directory).expect("create existing logs directory");
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o750))
        .expect("set existing logs directory mode");

    let log = EventLog::start(options(&directory)).expect("start event log");
    assert_eq!(mode(&directory), 0o700, "the logs directory is private");
    assert_eq!(mode(log.path()), 0o600, "the event file is private");
    assert!(log.emit(Level::Debug, "sok.private.probe", &serde_json::json!({})));
    log.flush().expect("flush debug event");
    assert_eq!(mode(log.debug_path()), 0o600, "the debug file is private");
    log.close();
}

// contract: log.writer.files-are-private
#[test]
fn event_log_creates_missing_directory_privately() {
    let folder = Folder::new("event-log-private-created");
    let directory = folder.path().join("nested/logs");
    let log = EventLog::start(options(&directory)).expect("start event log");
    assert_eq!(mode(&directory), 0o700, "a new logs directory is private");
    assert_eq!(mode(log.path()), 0o600, "a new event file is private");
    log.close();
}

// contract: platform.private.creates-new-owner-only-file, platform.private.answers-by-its-implementation
#[test]
fn a_new_process_lock_file_is_private() {
    let folder = Folder::new("process-lock-private");
    let path = folder.path().join("process.lock");
    let file = platform::current()
        .expect("select platform")
        .open_process_lock_file(&path)
        .expect("create process lock");
    assert_eq!(mode(&path), 0o600, "the process lock file is private");
    drop(file);
}

// The append operation creates a missing file with mode 0600, appends to an existing file, and keeps the mode of an existing
// file.
// contract: platform.private.appends-owner-only-file
#[test]
fn an_appended_file_is_private_and_keeps_the_mode_of_an_existing_file() {
    use std::io::Write;
    let folder = Folder::new("append-private");
    let path = folder.path().join("sok.stderr");
    let system = platform::current().expect("select platform");
    for text in ["first\n", "second\n"] {
        let mut file = system.append_log_file(&path).expect("append file");
        file.write_all(text.as_bytes()).expect("append text");
    }
    assert_eq!(
        std::fs::read_to_string(&path).expect("read appended file"),
        "first\nsecond\n"
    );
    assert_eq!(mode(&path), 0o600, "a new appended file is private");
    let shared = folder.path().join("shared.log");
    std::fs::write(&shared, b"").expect("create existing file");
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o644))
        .expect("set existing file mode");
    drop(
        system
            .append_log_file(&shared)
            .expect("append existing file"),
    );
    assert_eq!(
        mode(&shared),
        0o644,
        "an existing appended file keeps its mode"
    );
}

// The process lock of a configuration directory is created with mode 0600, and an existing lock file keeps its mode.
// contract: endpoint.process.lock-mode-0600
#[test]
fn a_process_lock_file_is_created_private_and_keeps_the_mode_of_an_existing_file() {
    let folder = Folder::new("process-lock-mode");
    let path = folder.path().join("process.lock");
    let system = platform::current().expect("select platform");
    drop(
        system
            .open_process_lock_file(&path)
            .expect("create process lock"),
    );
    assert_eq!(mode(&path), 0o600, "a new process lock file is private");
    let shared = folder.path().join("existing.lock");
    std::fs::write(&shared, b"").expect("create existing lock file");
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o644))
        .expect("set existing lock file mode");
    drop(
        system
            .open_process_lock_file(&shared)
            .expect("open existing process lock"),
    );
    assert_eq!(
        mode(&shared),
        0o644,
        "an existing process lock file keeps its mode"
    );
}

// contract: cli.output.replacement-file-is-private, platform.private.answers-by-its-implementation
#[test]
fn a_replacement_file_is_private_and_beside_its_destination() {
    let folder = Folder::new("replacement-private");
    let path = folder.path().join("state.json");
    let (file, temp) = platform::current()
        .expect("select platform")
        .create_replacement_file(&path)
        .expect("create replacement file");
    drop(file);
    assert_eq!(
        temp.parent(),
        Some(folder.path()),
        "the file is beside its destination"
    );
    assert_ne!(temp, path, "the file is not the destination");
    assert_eq!(mode(&temp), 0o600, "the replacement file is private");
    let missing = folder.path().join("missing").join("state.json");
    assert_eq!(
        platform::current()
            .expect("select platform")
            .create_replacement_file(&missing)
            .expect_err("the folder is missing"),
        format!("{}: no such file or directory", missing.display())
    );
}
