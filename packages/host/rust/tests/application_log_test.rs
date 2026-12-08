//! Application log tests (docs/spec/hosts.md#application-log). Replacing the standard error affects the whole process,
//! so it is checked in a child process.

use soksak_host_test_support::child;
use soksak_host_test_support::folder;

use std::io::Write;
use std::process::{Command, Stdio};

use soksak_host_test_support::records;

use soksak_host::application_log::{log_error, open_log, start_standard_error};

/// The environment variable that tells the child process the configuration directory.
const CHILD: &str = "SOKSAK_APPLICATION_LOG_CHILD";

/// The environment variable that makes this test binary a process that writes `child line` to its standard error, the child of the
/// child of the standard error test, as the child role stderr-line of the Go test.
const STANDARD_ERROR_LINE: &str = "SOKSAK_TEST_STANDARD_ERROR_LINE";

const NAME: &str = "start_standard_error_writes_the_start_line_and_takes_the_standard_error_of_the_process_and_its_children";

// contract: log.open.rotates-at-100mb
#[test]
fn open_log_moves_a_file_of_one_hundred_megabytes_to_the_earlier_generation() {
    let directory = folder::Folder::new();
    let path = directory.path().join("logs").join("application.log");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let full = "x".repeat(100 * 1024 * 1024);
    std::fs::write(&path, &full).unwrap();
    let earlier = directory.path().join("logs").join("application.log.1");
    std::fs::write(&earlier, "older\n").unwrap();
    for generation in 2..=5 {
        let path = directory
            .path()
            .join("logs")
            .join(format!("application.log.{generation}"));
        std::fs::write(path, format!("generation {generation}\n")).unwrap();
    }
    let mut file = open_log(&path).unwrap();
    file.write_all(b"new\n").unwrap();
    drop(file);
    // The earlier generations move up by one and the fifth one is dropped.
    for (generation, want) in [
        (2, "older\n"),
        (3, "generation 2\n"),
        (4, "generation 3\n"),
        (5, "generation 4\n"),
    ] {
        let moved = directory
            .path()
            .join("logs")
            .join(format!("application.log.{generation}"));
        assert_eq!(std::fs::read_to_string(moved).unwrap(), want);
    }
    assert!(
        !directory
            .path()
            .join("logs")
            .join("application.log.6")
            .exists()
    );
    assert_eq!(
        std::fs::metadata(&earlier).unwrap().len(),
        full.len() as u64
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new\n");
}

// contract: log.open.appends-below-bound
#[test]
fn open_log_appends_to_a_smaller_file_and_creates_a_private_file() {
    let directory = folder::Folder::new();
    let path = directory.path().join("logs").join("application.log");
    for line in ["first\n", "second\n"] {
        let mut file = open_log(&path).unwrap();
        file.write_all(line.as_bytes()).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "first\nsecond\n");
    assert_eq!(
        soksak_host::platform::current()
            .unwrap()
            .file_mode(&path)
            .unwrap()
            & 0o777,
        0o600
    );
    assert!(
        !directory
            .path()
            .join("logs")
            .join("application.log.1")
            .exists(),
        "a file below the bound was rotated"
    );
}

// contract: log.application.start-replaces-standard-error
#[test]
fn start_standard_error_writes_the_start_line_and_takes_the_standard_error_of_the_process_and_its_children()
 {
    if std::env::var_os(STANDARD_ERROR_LINE).is_some() {
        eprintln!("child line");
        return;
    }
    if let Some(config) = std::env::var_os(CHILD) {
        let writer = records::start_writer(std::path::Path::new(&config));
        if let Err(error) = start_standard_error(std::path::Path::new(&config), "com.soksak.test") {
            println!("{error}");
            std::process::exit(2);
        }
        let mut standard_error = std::io::stderr();
        standard_error.write_all(b"host line\n").unwrap();
        // The child is this test binary in the role that writes a line to its standard error, a program of every system; its
        // standard output, where the harness writes, is discarded.
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
            .env(STANDARD_ERROR_LINE, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
        writer.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
        .env(CHILD, config.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    child::require_success(&output, config.path());
    // The raw standard error of the process and its children is in the stderr file of the run, beside the event log.
    assert_eq!(
        records::standard_error_text(config.path()),
        "host line\nchild line\n"
    );
    // The run record is an event of the event log, not a line of the stderr file.
    // The activity observers that the writer installs store native events of their own; these checks concern the host.
    let events: Vec<_> = records::read_events(&records::event_log_path(config.path()))
        .into_iter()
        .filter(|event| event["layer"] != "native")
        .collect();
    let run = events.last().unwrap();
    assert!(
        run["event"] == "host.record.info"
            && run["fields"]["where"] == "run"
            && run["fields"]["text"]
                .as_str()
                .unwrap()
                .starts_with("com.soksak.test pid "),
        "event log {events:?}"
    );
}

// contract: log.error.line-form
#[test]
fn log_error_writes_an_error_event_to_the_event_log() {
    if let Some(config) = std::env::var_os(CHILD) {
        if let Err(error) = start_standard_error(std::path::Path::new(&config), "com.soksak.test") {
            println!("{error}");
            std::process::exit(2);
        }
        let log = records::start_writer(std::path::Path::new(&config));
        log_error("surface input", "the window has no content view");
        log.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "log_error_writes_an_error_event_to_the_event_log",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, config.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    child::require_success(&output, config.path());
    // The activity observers that the writer installs store native events of their own; these checks concern the host.
    let events: Vec<_> = records::read_events(&records::event_log_path(config.path()))
        .into_iter()
        .filter(|event| event["layer"] != "native")
        .collect();
    // The run record precedes it.
    let record = events.last().unwrap();
    assert!(
        events.len() == 4
            && record["event"] == "host.record.error"
            && record["level"] == "error"
            && record["fields"]["where"] == "surface input"
            && record["fields"]["text"] == "the window has no content view",
        "event log {events:?}"
    );
}

// contract: log.record.one-line
#[test]
fn a_record_is_one_line_and_escapes_a_line_feed() {
    assert_eq!(
        soksak_host::application_log::entry_line("error", "workbench", "start", "first\nsecond"),
        r"error workbench start: first\nsecond"
    );
    let entry = soksak_host::application_log::Entry::new("info", "host", "w", "a\nb");
    assert!(
        !entry.line().contains('\n'),
        "a record holds a line feed: {:?}",
        entry.line()
    );
}

// contract: log.info.record-form
#[test]
fn log_info_writes_an_info_event_to_the_event_log() {
    if let Some(config) = std::env::var_os(CHILD) {
        if let Err(error) = start_standard_error(std::path::Path::new(&config), "com.soksak.test") {
            println!("{error}");
            std::process::exit(2);
        }
        let log = records::start_writer(std::path::Path::new(&config));
        soksak_host::application_log::log_info("webkit children", "pid 7: gone");
        log.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "log_info_writes_an_info_event_to_the_event_log",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, config.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    child::require_success(&output, config.path());
    // The activity observers that the writer installs store native events of their own; these checks concern the host.
    let events: Vec<_> = records::read_events(&records::event_log_path(config.path()))
        .into_iter()
        .filter(|event| event["layer"] != "native")
        .collect();
    // The run record precedes it.
    let record = events.last().unwrap();
    assert!(
        events.len() == 4
            && record["event"] == "host.record.info"
            && record["level"] == "info"
            && record["fields"]["where"] == "webkit children"
            && record["fields"]["text"] == "pid 7: gone",
        "event log {events:?}"
    );
}

// A line of the diagnostic transcript of a window also reaches the application log.
// contract: log.transcript.line-reaches-the-application-log
#[test]
fn transcript_lines_reach_the_application_log() {
    assert_eq!(
        soksak_host::application_log::transcript_entry("main", "diagnostics: modal rendered m1")
            .line(),
        "info host transcript main: diagnostics: modal rendered m1"
    );
}
