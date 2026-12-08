//! The policy of the event log (docs/spec/logging.md#classes-and-policy): the file log-policy.json says for each class the least
//! severe level that is stored; the gate at the producers builds nothing for an event the policy refuses and counts it. The same
//! cases run in the Go host.

use soksak_host_test_support::folder;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use soksak_host::event_log::{self, EventLog, Level, Options};
use soksak_host::event_relay::log_command;
use soksak_host::log_policy::{Class, LogPolicy, log_policy_announcer, start_log_policy};

const EVERYTHING: &str = r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}"#;

fn read(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn options(directory: &Path, policy_path: Option<std::path::PathBuf>) -> Options {
    Options {
        directory: directory.to_path_buf(),
        role: "host".into(),
        boot: "b1".into(),
        queue_events: 64,
        queue_bytes: 64 * 1024,
        batch_interval: Duration::from_millis(20),
        rotate_bytes: 1 << 30,
        pull: None,
        wake: None,
        pull_loss: None,
        policy_path,
        retention_bytes: 1 << 40,
    }
}

fn start_with_policy(policy: &str) -> (folder::Folder, EventLog) {
    let directory = folder::Folder::new();
    let log = event_log::start(options(directory.path(), None)).unwrap();
    log.set_policy(
        LogPolicy::parse("policy", policy.as_bytes()).unwrap(),
        "file",
    );
    (directory, log)
}

// contract: log.policy.file-names-every-class-and-nothing-else
#[test]
fn a_policy_file_names_every_class_with_a_level_and_nothing_else() {
    let policy = LogPolicy::parse("config/log-policy.json", EVERYTHING.as_bytes()).unwrap();
    for class in Class::ALL {
        for level in [
            Level::Error,
            Level::Warn,
            Level::Info,
            Level::Debug,
            Level::Trace,
        ] {
            assert!(policy.allows(class, level), "{class:?} {level:?}");
        }
    }
    let narrow = LogPolicy::parse(
        "config/log-policy.json",
        br#"{"schema":1,"classes":{"lifecycle":"trace","input":"debug","call":"info","io":"off","frame":"error"}}"#,
    )
    .unwrap();
    for (class, level, want) in [
        (Class::Input, Level::Debug, true),
        (Class::Input, Level::Trace, false),
        (Class::Call, Level::Info, true),
        (Class::Call, Level::Debug, false),
        (Class::Io, Level::Error, false),
        (Class::Frame, Level::Error, true),
        (Class::Frame, Level::Warn, false),
        (Class::Lifecycle, Level::Trace, true),
    ] {
        assert_eq!(narrow.allows(class, level), want, "{class:?} {level:?}");
    }
    for (text, message) in [
        (
            r#"{"schema":2,"classes":{}}"#,
            "config/log-policy.json: schema 2 is not 1",
        ),
        (
            r#"{"schema":1}"#,
            "config/log-policy.json: classes must be an object that names every class",
        ),
        (
            r#"{"schema":1,"classes":{"lifecycle":"trace"}}"#,
            "config/log-policy.json: the class input is missing",
        ),
        (
            r#"{"schema":1,"classes":{"lifecycle":"trace","input":"loud","call":"trace","io":"trace","frame":"trace"}}"#,
            r#"config/log-policy.json: the level "loud" of the class input is not one of off, error, warn, info, debug, trace"#,
        ),
        (
            r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace","audio":"trace"}}"#,
            "config/log-policy.json: the class audio is not one of lifecycle, input, call, io, frame",
        ),
        (
            r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"},"note":1}"#,
            "config/log-policy.json: the member note is not one of schema, classes",
        ),
        ("{broken", "config/log-policy.json: not JSON"),
    ] {
        let error = LogPolicy::parse("config/log-policy.json", text.as_bytes()).expect_err(text);
        assert!(
            error.contains(message),
            "{text}: {error:?}, want {message:?}"
        );
    }
}

fn gated_counts(log: &EventLog) -> BTreeMap<String, u64> {
    log.flush().unwrap();
    let mut counts = BTreeMap::new();
    for event in read(log.path()) {
        if event["event"] == "log.gated" {
            let fields = &event["fields"];
            *counts
                .entry(format!(
                    "{}/{}",
                    fields["class"].as_str().unwrap(),
                    fields["level"].as_str().unwrap()
                ))
                .or_default() += fields["count"].as_u64().unwrap();
            assert_eq!(event["class"], "lifecycle", "{event}");
            assert_eq!(event["level"], "info", "{event}");
        }
    }
    counts
}

// contract: log.policy.gate-counts-what-it-did-not-build
#[test]
fn a_closed_gate_stores_nothing_and_counts_what_the_producer_did_not_build() {
    let (_directory, log) = start_with_policy(
        r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"off","frame":"trace"}}"#,
    );
    assert!(
        !log.enabled(Class::Call, Level::Debug)
            && log.enabled(Class::Call, Level::Warn)
            && !log.enabled(Class::Io, Level::Error),
        "enabled does not follow the policy"
    );
    // `enabled` does not count; `gate` counts the event that the producer then does not build.
    for _ in 0..5 {
        assert!(!log.gate(Class::Call, Level::Debug));
    }
    assert!(log.gate(Class::Call, Level::Info));
    // An event that reaches the writer through a closed gate is not stored and counted too.
    for _ in 0..3 {
        assert!(!log.emit(
            Level::Debug,
            "host.binding.call",
            &json!({"name": "x", "args": "[]", "micros": 1, "ok": true, "truncated": false})
        ));
    }
    assert!(log.emit(Level::Info, "host.app.event", &json!({"kind": "started"})));
    assert!(!log.emit(
        Level::Error,
        "host.sidecar.request",
        &json!({"name": "n", "surface": "s", "bytes": 1})
    ));
    // An event of a name that the catalog does not declare has no class, so no gate refuses it.
    assert!(log.emit(Level::Debug, "host.test.event", &json!({})));
    let counts = gated_counts(&log);
    assert_eq!(counts.len(), 2, "{counts:?}");
    assert_eq!(counts["call/debug"], 8, "5 gates and 3 emits");
    assert_eq!(counts["io/error"], 1);
    let stored = read(log.path())
        .iter()
        .filter(|event| {
            matches!(
                event["event"].as_str(),
                Some("host.binding.call" | "host.sidecar.request")
            )
        })
        .count();
    assert_eq!(stored, 0, "gated events were stored");
}

// contract: log.policy.change-is-an-event
#[test]
fn a_policy_change_is_an_event_and_the_same_policy_is_not() {
    let (_directory, log) = start_with_policy(EVERYTHING);
    let narrow = LogPolicy::parse(
        "policy",
        br#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"trace","frame":"trace"}}"#,
    )
    .unwrap();
    log.set_policy(narrow, "file");
    log.set_policy(narrow, "file");
    log.flush().unwrap();
    let changes: Vec<Value> = read(log.path())
        .into_iter()
        .filter(|event| event["event"] == "log.policy")
        .collect();
    assert_eq!(
        changes.len(),
        2,
        "one for the first policy and one for the change: {changes:?}"
    );
    let last = &changes[1];
    assert_eq!(last["fields"]["source"], "file");
    assert_eq!(last["fields"]["classes"]["call"], "info");
    assert_eq!(last["fields"]["classes"]["lifecycle"], "trace");
    assert_eq!(last["fields"]["classes"].as_object().unwrap().len(), 5);
    assert_eq!(last["class"], "lifecycle");
}

// contract: log.policy.gate-passes-the-events-of-the-writer-itself
#[test]
fn the_events_of_the_writer_itself_pass_a_gate_that_turns_the_lifecycle_off() {
    let (_directory, log) = start_with_policy(
        r#"{"schema":1,"classes":{"lifecycle":"off","input":"trace","call":"off","io":"trace","frame":"trace"}}"#,
    );
    log.gate(Class::Call, Level::Debug);
    log.flush().unwrap();
    let names: Vec<String> = read(log.path())
        .iter()
        .map(|event| event["event"].as_str().unwrap().to_string())
        .collect();
    for want in ["log.open", "log.policy", "log.gated"] {
        assert!(
            names.iter().any(|name| name == want),
            "the writer stored {names:?} although the policy turns the class lifecycle off"
        );
    }
}

// contract: log.policy.gate-passes-the-start-of-the-workbench
#[test]
fn the_start_of_the_workbench_passes_a_gate_that_turns_the_lifecycle_off() {
    let (_directory, log) = start_with_policy(
        r#"{"schema":1,"classes":{"lifecycle":"off","input":"trace","call":"off","io":"trace","frame":"trace"}}"#,
    );
    let start = json!({"ts_us": 1_791_000_000_000_001u64, "mono_ns": 5_000_000_001u64, "level": "info", "event": "workbench.start",
        "start": "1791948729050", "fields": {"started_at": 1_791_948_729_050u64, "url": "fixture://localhost"}});
    log_command(&log, json!({"action": "batch", "events": [start]})).unwrap();
    log.flush().unwrap();
    let names: Vec<String> = read(log.path())
        .iter()
        .map(|event| event["event"].as_str().unwrap().to_string())
        .collect();
    assert!(
        names.iter().any(|name| name == "workbench.start"),
        "the writer stored {names:?} although workbench.start passes every gate"
    );
}

// contract: log.policy.file-is-watched, log.policy.default-stores-errors
#[test]
fn the_policy_file_is_watched_and_every_change_is_applied_once() {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = Arc::new(
        event_log::start(options(
            &config.path().join("logs"),
            Some(policy_path.clone()),
        ))
        .unwrap(),
    );
    let (sender, applied) = channel::<(String, String)>();
    let sender = std::sync::Mutex::new(sender);
    let watch = start_log_policy(
        &log,
        Some(Box::new(move |source: &str, detail: &str| {
            sender
                .lock()
                .unwrap()
                .send((source.to_string(), detail.to_string()))
                .unwrap();
        })),
    )
    .unwrap();
    // The step names the change that the check made, so a failure states which change gave which source and detail.
    let wait = |step: &str, want: &str| {
        let (got, detail) = applied
            .recv()
            .unwrap_or_else(|_| panic!("{step}: the policy {want:?} was not applied"));
        assert_eq!(got, want, "{step}: applied {got:?} ({detail})");
    };
    // The file does not exist: the default policy, which stores only errors, is in force.
    wait("start without a file", "default");
    assert_default_gate(&log, "start without a file");
    let narrow = r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"trace","frame":"trace"}}"#;
    // An atomic replacement (a new file renamed over the path) is applied.
    let temporary = config.path().join(".log-policy.tmp");
    fs::write(&temporary, narrow).unwrap();
    fs::rename(&temporary, &policy_path).unwrap();
    wait("atomic replacement", "file");
    assert!(!log.enabled(Class::Call, Level::Debug));
    // A write in place is applied too.
    fs::write(&policy_path, EVERYTHING).unwrap();
    wait("write in place", "file");
    assert!(log.enabled(Class::Call, Level::Debug));
    // A file that breaks the format is an error record that names the file, and the policy in force stays.
    fs::write(&policy_path, r#"{"schema":9}"#).unwrap();
    wait("refused file", "error");
    assert!(log.enabled(Class::Call, Level::Debug));
    // The removal of the file returns to the default policy.
    fs::remove_file(&policy_path).unwrap();
    wait("removal", "default");
    assert_default_gate(&log, "removal");
    drop(watch);
}

// F1130 (docs/spec/logging.md#policy): a write in place is read whole or not at all; a load that overlaps the write is no
// refused file, because the completion of the write gives the next notification.
/// The stop of the watch returns after every load that a notification started, so no load applies a policy or calls `applied`
/// after the stop (docs/spec/logging.md#policy). The second load blocks in `applied` until the stop has begun; a stop that does
/// not wait returns while that load still runs.
// contract: log.policy.file-is-watched
#[test]
fn the_stop_of_the_watch_returns_after_the_loads_that_it_started() {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = Arc::new(
        event_log::start(options(
            &config.path().join("logs"),
            Some(policy_path.clone()),
        ))
        .unwrap(),
    );
    let loads = Arc::new((AtomicUsize::new(0), AtomicUsize::new(0)));
    let (entered_sender, entered) = channel::<()>();
    let (release_sender, release) = channel::<()>();
    let (entered_sender, release) = (Mutex::new(entered_sender), Mutex::new(release));
    let counted = Arc::clone(&loads);
    let watch = start_log_policy(
        &log,
        Some(Box::new(move |_source: &str, _detail: &str| {
            // The first call is the load of the start, which runs before start_log_policy returns.
            if counted.0.fetch_add(1, Ordering::SeqCst) == 1 {
                entered_sender.lock().unwrap().send(()).unwrap();
                release.lock().unwrap().recv().unwrap();
            }
            counted.1.fetch_add(1, Ordering::SeqCst);
        })),
    )
    .unwrap();
    let replacement = config.path().join("log-policy.json.new");
    fs::write(&replacement, EVERYTHING).unwrap();
    fs::rename(&replacement, &policy_path).unwrap();
    entered.recv().unwrap();
    let (stopping_sender, stopping) = channel::<()>();
    let releaser = std::thread::spawn(move || {
        stopping.recv().unwrap();
        // The yields let a stop that does not wait return before the release; a stop that waits holds the release order.
        for _ in 0..10000 {
            std::thread::yield_now();
        }
        release_sender.send(()).unwrap();
    });
    stopping_sender.send(()).unwrap();
    drop(watch);
    let (started, finished) = (
        loads.0.load(Ordering::SeqCst),
        loads.1.load(Ordering::SeqCst),
    );
    releaser.join().unwrap();
    assert_eq!(
        started, finished,
        "the stop of the watch returned while a load still ran"
    );
}

/// A load that panics ends as a running load too, so the stop of the watch returns after it (docs/spec/logging.md#policy). The load
/// of a notification panics in `applied`; a count of the running loads that the panic leaves up makes the stop wait without end,
/// and the limit of the runner reports it. In the host the panic hook records the panic and ends the process.
// contract: log.policy.file-is-watched
#[test]
fn the_stop_of_the_watch_returns_after_a_load_that_panicked() {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = Arc::new(
        event_log::start(options(
            &config.path().join("logs"),
            Some(policy_path.clone()),
        ))
        .unwrap(),
    );
    let loads = Arc::new(AtomicUsize::new(0));
    let (entered_sender, entered) = channel::<()>();
    let entered_sender = Mutex::new(entered_sender);
    let counted = Arc::clone(&loads);
    let watch = start_log_policy(
        &log,
        Some(Box::new(move |_source: &str, _detail: &str| {
            // The first call is the load of the start, which runs before start_log_policy returns.
            if counted.fetch_add(1, Ordering::SeqCst) == 1 {
                entered_sender.lock().unwrap().send(()).unwrap();
                panic!("the load of the test panics");
            }
        })),
    )
    .unwrap();
    let replacement = config.path().join("log-policy.json.new");
    fs::write(&replacement, EVERYTHING).unwrap();
    soksak_sok::platform::replace_file(&replacement, &policy_path).unwrap();
    entered.recv().unwrap();
    drop(watch);
}

/// Writes 200 policies that alternate between two, and then a third, with `write`, and returns what the loads applied up to the
/// load that put the third in force. The third policy differs from the two, so only a load of its whole file applies it.
fn write_policies(write: impl Fn(&Path, &str)) -> Vec<(String, String)> {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = Arc::new(
        event_log::start(options(
            &config.path().join("logs"),
            Some(policy_path.clone()),
        ))
        .unwrap(),
    );
    let (sender, applied) = channel::<(String, String)>();
    let sender = Mutex::new(sender);
    let watch = start_log_policy(
        &log,
        Some(Box::new(move |source: &str, detail: &str| {
            sender
                .lock()
                .unwrap()
                .send((source.to_string(), detail.to_string()))
                .unwrap();
        })),
    )
    .unwrap();
    let narrow = r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"trace","frame":"trace"}}"#;
    let last = r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"debug","io":"trace","frame":"trace"}}"#;
    for round in 0..200 {
        write(
            &policy_path,
            if round % 2 == 0 { EVERYTHING } else { narrow },
        );
    }
    write(&policy_path, last);
    let want = LogPolicy::parse("last", last.as_bytes()).unwrap().to_json();
    let mut loads = Vec::new();
    loop {
        let load = applied
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|error| {
                panic!(
                    "the last policy was not put in force ({error}); the loads applied {loads:?}"
                )
            });
        let done = load.0 == "file" && load.1 == want;
        loads.push(load);
        if done {
            break;
        }
    }
    drop(watch);
    loads
}

// A write in place can be read in part; that read is refused as a file that is not JSON, and the end of the write gives the
// notification whose load puts the whole file in force (docs/spec/logging.md#policy).
// contract: log.policy.file-is-watched
#[test]
fn a_write_in_place_puts_the_whole_file_in_force_at_its_end() {
    let loads = write_policies(|path, policy| fs::write(path, policy).unwrap());
    let refused: Vec<&String> = loads
        .iter()
        .filter(|(source, detail)| source == "error" && !detail.contains(": not JSON: "))
        .map(|(_, detail)| detail)
        .collect();
    assert!(
        refused.is_empty(),
        "writes in place were refused for another reason than a file that is not JSON: {refused:?}"
    );
}

// A writer that replaces the file through a rename gives every read the whole previous or the whole new file
// (docs/spec/logging.md#policy). The rename is the one of the platform, which renames with POSIX semantics on Windows, where a
// rename of std::fs::rename fails while a read holds the file.
// contract: log.policy.file-is-watched
#[test]
fn a_replacement_through_a_rename_is_never_refused() {
    let loads = write_policies(|path, policy| {
        let new = path.with_extension("json.new");
        fs::write(&new, policy).unwrap();
        soksak_sok::platform::replace_file(&new, path).unwrap();
    });
    let refused: Vec<&String> = loads
        .iter()
        .filter(|(source, _)| source == "error")
        .map(|(_, detail)| detail)
        .collect();
    assert!(refused.is_empty(), "replacements were refused: {refused:?}");
}

/// Checks the gate of a writer under the default policy: an error event of every class is stored and an event of every class below
/// error is refused.
fn assert_default_gate(log: &EventLog, step: &str) {
    for class in Class::ALL {
        assert!(
            log.enabled(class, Level::Error),
            "{step}: the default policy refuses an error event of the class {class:?}"
        );
        for level in [Level::Warn, Level::Info, Level::Debug, Level::Trace] {
            assert!(
                !log.enabled(class, level),
                "{step}: the default policy stores a {level:?} event of the class {class:?}"
            );
        }
    }
}

// contract: log.policy.page-sets-the-file
#[test]
fn the_page_sets_the_policy_through_the_log_call_and_the_host_writes_the_file() {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = event_log::start(options(
        &config.path().join("logs"),
        Some(policy_path.clone()),
    ))
    .unwrap();
    let request = json!({"action": "policy", "classes": {"lifecycle": "trace", "input": "trace", "call": "warn", "io": "trace", "frame": "off"}});
    log_command(&log, request.clone()).unwrap();
    let written = LogPolicy::parse(
        &policy_path.display().to_string(),
        &fs::read(&policy_path).unwrap(),
    )
    .unwrap();
    assert!(!written.allows(Class::Call, Level::Info));
    assert!(written.allows(Class::Call, Level::Warn));
    assert!(!written.allows(Class::Frame, Level::Error));
    assert_eq!(
        soksak_host::platform::current()
            .unwrap()
            .file_mode(&policy_path)
            .unwrap()
            & 0o777,
        0o600
    );
    // A request that leaves a class out, names a class that does not exist or a level outside the contract is refused and writes
    // nothing.
    for (name, bad) in [
        ("a missing class", json!({"lifecycle": "trace"})),
        (
            "an unknown class",
            json!({"lifecycle": "trace", "input": "trace", "call": "trace", "io": "trace", "frame": "trace", "audio": "trace"}),
        ),
        (
            "an unknown level",
            json!({"lifecycle": "trace", "input": "loud", "call": "trace", "io": "trace", "frame": "trace"}),
        ),
        (
            "a level that is not text",
            json!({"lifecycle": 4, "input": "trace", "call": "trace", "io": "trace", "frame": "trace"}),
        ),
    ] {
        let _ = fs::remove_file(&policy_path);
        assert!(
            log_command(&log, json!({"action": "policy", "classes": bad})).is_err(),
            "{name} was accepted"
        );
        assert!(!policy_path.exists(), "{name} wrote the file");
    }
    let bare_directory = folder::Folder::new();
    let bare = event_log::start(options(bare_directory.path(), None)).unwrap();
    let error = log_command(&bare, request).expect_err("a writer without a policy file");
    assert!(error.contains("policy file"), "{error}");
}

// contract: log.policy.read-answers-the-policy-in-force
#[test]
fn the_action_policy_read_answers_the_classes_of_the_policy_in_force() {
    let directory = folder::Folder::new();
    let log = event_log::start(options(directory.path(), None)).unwrap();
    let reply = log_command(&log, json!({"action": "policy-read"})).unwrap();
    assert_eq!(
        reply.classes.map(Value::Object),
        Some(
            json!({"lifecycle": "error", "input": "error", "call": "error", "io": "error", "frame": "error"})
        )
    );
    let policy = LogPolicy::parse("policy", EVERYTHING.as_bytes()).unwrap();
    log.set_policy(policy, "file");
    let reply = log_command(&log, json!({"action": "policy-read"})).unwrap();
    assert_eq!(reply.classes, Some(policy.classes()));
}

// contract: log.policy.event-reaches-every-document
#[test]
fn each_applied_policy_is_the_event_log_policy_and_a_refused_file_is_not() {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = Arc::new(
        event_log::start(options(
            &config.path().join("logs"),
            Some(policy_path.clone()),
        ))
        .unwrap(),
    );
    let (sender, sent) = channel::<(String, Value)>();
    let sender = std::sync::Mutex::new(sender);
    let watch = start_log_policy(
        &log,
        Some(log_policy_announcer(
            &log,
            move |name: &str, payload: Value| {
                sender
                    .lock()
                    .unwrap()
                    .send((name.to_string(), payload))
                    .unwrap();
            },
        )),
    )
    .unwrap();
    let wait = |step: &str, want: Value| {
        let (name, payload) = sent
            .recv()
            .unwrap_or_else(|_| panic!("{step}: no event log-policy"));
        assert_eq!(
            (name.as_str(), payload),
            ("log-policy", json!({"classes": want})),
            "{step}"
        );
    };
    wait(
        "start without a file",
        Value::Object(LogPolicy::default().classes()),
    );
    fs::write(&policy_path, r#"{"schema":9}"#).unwrap();
    fs::write(&policy_path, EVERYTHING).unwrap();
    // A refused file emits nothing, so the next event is the policy of the file.
    wait(
        "write in place",
        Value::Object(
            LogPolicy::parse("policy", EVERYTHING.as_bytes())
                .unwrap()
                .classes(),
        ),
    );
    drop(watch);
}

// contract: log.policy.carries-the-cids-of-the-change
#[test]
fn the_policy_that_a_page_change_writes_carries_the_cids_of_the_change() {
    let config = folder::Folder::new();
    let policy_path = config.path().join("log-policy.json");
    let log = Arc::new(
        event_log::start(options(
            &config.path().join("logs"),
            Some(policy_path.clone()),
        ))
        .unwrap(),
    );
    let (sender, applied) = channel::<(String, String)>();
    let sender = std::sync::Mutex::new(sender);
    let watch = start_log_policy(
        &log,
        Some(Box::new(move |source: &str, detail: &str| {
            sender
                .lock()
                .unwrap()
                .send((source.to_string(), detail.to_string()))
                .unwrap();
        })),
    )
    .unwrap();
    let wait = |step: &str, want: &str| {
        let (got, detail) = applied
            .recv()
            .unwrap_or_else(|_| panic!("{step}: the policy {want:?} was not applied"));
        assert_eq!(got, want, "{step}: applied {got:?} ({detail})");
    };
    wait("start without a file", "default");
    let narrow = json!({"lifecycle": "trace", "input": "trace", "call": "info", "io": "trace", "frame": "trace"});
    let everything = json!({"lifecycle": "trace", "input": "trace", "call": "trace", "io": "trace", "frame": "trace"});
    // The policy of a change carries the cids of that change.
    log_command(
        &log,
        json!({"action": "policy", "classes": narrow, "cids": ["p1.2"]}),
    )
    .unwrap();
    wait("the change p1.2", "file");
    // The same policy again stores nothing, and its cids do not reach a later policy that another writer of the file brings.
    log_command(
        &log,
        json!({"action": "policy", "classes": narrow, "cids": ["p2.2"]}),
    )
    .unwrap();
    fs::write(&policy_path, EVERYTHING).unwrap();
    wait("a write of another writer", "file");
    // A policy that a request without cids writes carries none.
    log_command(&log, json!({"action": "policy", "classes": narrow})).unwrap();
    wait("a request without cids", "file");
    log_command(
        &log,
        json!({"action": "policy", "classes": everything, "cids": ["p3.2"]}),
    )
    .unwrap();
    wait("the change p3.2", "file");
    // A list that a line cannot hold is refused and writes nothing.
    for (name, bad) in [
        ("an identifier with a quote", json!(["p\"4.2"])),
        ("an empty identifier", json!([""])),
        ("a list of numbers", json!([4])),
        ("a text", json!("p4.2")),
    ] {
        let error = log_command(
            &log,
            json!({"action": "policy", "classes": narrow, "cids": bad}),
        )
        .expect_err(name);
        assert!(error.contains("cids"), "{name}: {error}");
    }
    log.flush().unwrap();
    let policies: Vec<(Value, Value)> = read(log.path())
        .into_iter()
        .filter(|event| event["event"] == "log.policy")
        .map(|event| {
            (
                event["fields"]["classes"]["call"].clone(),
                event["cids"].clone(),
            )
        })
        .collect();
    assert_eq!(
        policies,
        vec![
            (json!("error"), Value::Null),
            (json!("info"), json!(["p1.2"])),
            (json!("trace"), Value::Null),
            (json!("info"), Value::Null),
            (json!("trace"), json!(["p3.2"])),
        ]
    );
    let written = LogPolicy::parse(
        &policy_path.display().to_string(),
        &fs::read(&policy_path).unwrap(),
    )
    .unwrap();
    assert!(
        written.allows(Class::Call, Level::Trace),
        "a refused request wrote the file"
    );
    drop(watch);
}
