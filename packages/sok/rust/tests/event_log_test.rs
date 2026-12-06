//! Checks the event file of the tool (docs/spec/cli.md#event-log, docs/spec/logging.md): every run writes
//! logs/sok-<boot>.jsonl in the configuration directory it targets, with the command and its result, and a panic with its
//! stack.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use soksak_sok::{Options, PANIC_STATUS};

#[path = "support/folder.rs"]
mod folder;

use folder::Folder;

type Command2<'a> = &'a dyn Fn(&[String], &mut dyn Write, &mut dyn Write, &Options) -> i32;

fn logged(config: &Path, command: Command2, args: &[&str]) -> (i32, String) {
    let mut all: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    all.push("--config-dir".into());
    all.push(config.to_str().unwrap().into());
    let options = Options {
        identifier: "com.soksak.test",
        core_version: "0.0.2",
        config_dir_variable: None,
    };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = soksak_sok::logged(&all, &mut stdout, &mut stderr, &options, command);
    (code, String::from_utf8(stderr).unwrap())
}

/// Reads the events that a run left in the logs folder of config: the main file and, when the run stored a debug event, the debug
/// file, in the order of `seq`.
fn events_of(config: &Path) -> Vec<Value> {
    let files: Vec<PathBuf> = match std::fs::read_dir(config.join("logs")) {
        Ok(entries) => entries
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                let name = path.file_name().unwrap().to_string_lossy();
                name.starts_with("sok-") && name.ends_with(".jsonl")
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    let debug = |path: &PathBuf| path.to_string_lossy().ends_with(".debug.jsonl");
    assert!(
        files.iter().filter(|path| !debug(path)).count() == 1 && files.len() <= 2,
        "logs/ of {} holds the event files {files:?} of the tool, want one main file and at most one debug file",
        config.display()
    );
    let mut events: Vec<Value> = files
        .iter()
        .flat_map(|file| {
            std::fs::read_to_string(file)
                .unwrap()
                .lines()
                .map(|line| {
                    serde_json::from_str(line)
                        .unwrap_or_else(|_| panic!("{line:?} is not an event"))
                })
                .collect::<Vec<Value>>()
        })
        .collect();
    events.sort_by_key(|event| event["seq"].as_u64().unwrap());
    events
}

fn named<'a>(events: &'a [Value], name: &str) -> Vec<&'a Value> {
    events
        .iter()
        .filter(|event| event["event"] == name)
        .collect()
}

#[path = "support/policy.rs"]
mod support;

// contract: cli.log.records-each-command-with-its-result
#[test]
fn each_command_is_recorded_with_its_result() {
    let config = Folder::new("log");
    support::store_every_level(config.path());
    let (code, stderr) = logged(config.path(), &soksak_sok::run, &["nothing"]);
    assert_eq!(code, 2, "stderr {stderr:?}");
    let events = events_of(config.path());
    assert!(
        events[0]["event"] == "log.open" && events[0]["layer"] == "sok" && events[0]["seq"] == 1,
        "the first line is {}, want log.open of the layer sok with seq 1",
        events[0]
    );
    for event in &events {
        assert!(
            event["layer"] == "sok"
                && event["mono_ns"].as_u64().unwrap_or(0) > 0
                && event["ts_us"].as_u64().unwrap_or(0) > 0,
            "{event} lacks the layer sok or a clock"
        );
    }
    let commands = named(&events, "sok.command");
    assert_eq!(commands.len(), 1, "sok.command events in {events:?}");
    let command = commands[0];
    let fields = &command["fields"];
    assert!(
        command["level"] == "warn"
            && fields["name"] == "nothing"
            && fields["ok"] == false
            && fields["status"] == 2
            && fields["error"] == "sok: unknown command: nothing"
            && fields["micros"].is_number(),
        "sok.command = {command}"
    );
    assert_eq!(
        fields["args"],
        format!("nothing --config-dir {}", config.path().display())
    );

    let passing = Folder::new("log");
    support::store_every_level(passing.path());
    let (code, stderr) = logged(passing.path(), &soksak_sok::run, &["skill", "print"]);
    assert_eq!(code, 0, "stderr {stderr:?}");
    let events = events_of(passing.path());
    let ok = named(&events, "sok.command");
    assert!(
        ok.len() == 1
            && ok[0]["level"] == "debug"
            && ok[0]["fields"]["ok"] == true
            && ok[0]["fields"]["status"] == 0
            && ok[0]["fields"].get("error").is_none(),
        "sok.command of a command that succeeded = {ok:?}"
    );
}

// contract: cli.log.records-a-panic-with-its-stack
#[test]
fn a_panic_of_a_command_is_recorded_with_its_stack() {
    let config = Folder::new("log");
    let panics = |_: &[String], _: &mut dyn Write, _: &mut dyn Write, _: &Options| -> i32 {
        panic!("the command broke")
    };
    support::store_every_level(config.path());
    let result = std::panic::catch_unwind(|| logged(config.path(), &panics, &["plugin", "list"]));
    let (status, stderr) = result.unwrap_or_else(|_| panic!("the panic reached the caller"));
    assert!(
        status == PANIC_STATUS && stderr.starts_with("sok: panic: the command broke\n"),
        "status {status} stderr {stderr:?}"
    );
    let events = events_of(config.path());
    let found = named(&events, "sok.panic");
    assert!(
        found.len() == 1
            && found[0]["level"] == "error"
            && found[0]["fields"]["name"] == "main"
            && found[0]["fields"]["text"] == "the command broke",
        "sok.panic events = {found:?}"
    );
    let stack = found[0]["fields"]["stack"].as_str().unwrap_or("");
    assert!(
        stack.contains("a_panic_of_a_command_is_recorded_with_its_stack"),
        "the stack does not name the test that panicked: {stack:?}"
    );
    let commands = named(&events, "sok.command");
    assert!(
        commands.len() == 1
            && commands[0]["fields"]["ok"] == false
            && commands[0]["fields"]["status"] == PANIC_STATUS
            && commands[0]["fields"]["name"] == "plugin",
        "sok.command = {commands:?}"
    );
}

// contract: cli.log.records-a-panic-of-a-routine-and-ends-the-process
#[test]
fn a_panic_of_a_routine_is_recorded_and_ends_the_process() {
    // The test starts itself as the child that panics, so the panic of the routine ends a process of its own.
    if let Some(config) = std::env::var_os("SOK_ROUTINE_PANIC_CONFIG") {
        let waits = |_: &[String], _: &mut dyn Write, _: &mut dyn Write, _: &Options| -> i32 {
            let worker = soksak_sok::routine::spawn_named("worker", || panic!("the routine broke"));
            // The routine ends the process; a join that returns means it did not.
            worker.join().unwrap();
            0
        };
        logged(Path::new(&config), &waits, &["windows"]);
        return;
    }
    let config = Folder::new("log");
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_panic_of_a_routine_is_recorded_and_ends_the_process",
            "--nocapture",
        ])
        .env("SOK_ROUTINE_PANIC_CONFIG", config.path())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(PANIC_STATUS),
        "the child ended with {:?}; stderr {stderr:?}",
        output.status
    );
    let events = events_of(config.path());
    let found = named(&events, "sok.panic");
    assert!(
        found.len() == 1
            && found[0]["fields"]["name"] == "worker"
            && found[0]["fields"]["text"] == "the routine broke",
        "sok.panic events = {found:?}; stderr {stderr:?}"
    );
    let stack = found[0]["fields"]["stack"].as_str().unwrap_or("");
    assert!(
        stack.contains("a_panic_of_a_routine_is_recorded_and_ends_the_process"),
        "the stack does not name the function that panicked: {stack:?}"
    );
}

// The thread of a signal ends the run while the command ends by itself, as a watch does after SIGTERM closed its connection
// (docs/spec/cli.md#event-log): the run stores its command once, flushes the event file once, and reports no failure of the
// flush, in either order of the two ends. The recorder writes its report on the standard error of the process, so each order
// runs in a child process of the test.
// contract: cli.log.an-interrupt-and-the-end-of-the-command-close-the-record-once
#[test]
fn an_interrupt_and_the_end_of_the_command_close_the_record_once() {
    const NAME: &str = "an_interrupt_and_the_end_of_the_command_close_the_record_once";
    if let (Some(order), Some(config)) = (
        std::env::var_os("SOK_INTERRUPT_ORDER"),
        std::env::var_os("SOK_INTERRUPT_CONFIG"),
    ) {
        let after = std::cell::RefCell::new(None);
        let command = |_: &[String], _: &mut dyn Write, _: &mut dyn Write, _: &Options| -> i32 {
            let record = soksak_sok::routine::interrupt_recorder()
                .expect("the run installed no recorder of an interrupt");
            if order == "before" {
                // The thread of the signal closes the file while the command has not ended yet.
                record(1, "sok: the connection closed");
            } else {
                // The thread of the signal took the recorder before the command ended and stores after the end of the
                // command closed the file.
                *after.borrow_mut() = Some(record);
            }
            1
        };
        let (code, stderr) = logged(
            Path::new(&config),
            &command,
            &["status", "host.window", "--watch"],
        );
        eprint!("{stderr}");
        if let Some(record) = after.take() {
            record(1, "sok: the connection closed");
        }
        assert_eq!(code, 1, "the run ended with {code}");
        return;
    }
    for order in ["after", "before"] {
        let config = Folder::new("log");
        support::store_every_level(config.path());
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture"])
            .env("SOK_INTERRUPT_ORDER", order)
            .env("SOK_INTERRUPT_CONFIG", config.path())
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && !stderr.contains("sok: event log:"),
            "interrupt {order} the end of the command: the child ended with {:?}; stderr {stderr:?}",
            output.status
        );
        let events = events_of(config.path());
        let commands = named(&events, "sok.command");
        assert!(
            commands.len() == 1 && commands[0]["fields"]["status"] == 1,
            "interrupt {order} the end of the command: sok.command = {commands:?}"
        );
    }
}

// A panic of a thread ends the run while the command ends by itself (docs/spec/cli.md#event-log): a panic that the thread
// records before the end of the command stores `sok.panic` and `sok.command` with the status 4 once and reports no failure of
// the flush; a panic that the thread records after the end of the command closed the file reports that the panic was not
// stored, instead of a failure of the flush. The recorder writes its report on the standard error of the process, so each
// order runs in a child process of the test.
// contract: cli.log.a-panic-of-a-routine-and-the-end-of-the-command-close-the-record-once
#[test]
fn a_panic_of_a_routine_and_the_end_of_the_command_close_the_record_once() {
    const NAME: &str = "a_panic_of_a_routine_and_the_end_of_the_command_close_the_record_once";
    let broke = soksak_sok::routine::Panic {
        name: "worker".into(),
        text: "the routine broke".into(),
        stack: "stack".into(),
    };
    if let (Some(order), Some(config)) = (
        std::env::var_os("SOK_PANIC_ORDER"),
        std::env::var_os("SOK_PANIC_CONFIG"),
    ) {
        let after = std::cell::RefCell::new(None);
        let command = |_: &[String], _: &mut dyn Write, _: &mut dyn Write, _: &Options| -> i32 {
            let record =
                soksak_sok::routine::recorder().expect("the run installed no recorder of a panic");
            if order == "before" {
                record(&broke);
            } else {
                *after.borrow_mut() = Some(record);
            }
            0
        };
        let (_, stderr) = logged(Path::new(&config), &command, &["windows"]);
        eprint!("{stderr}");
        if let Some(record) = after.take() {
            record(&broke);
        }
        return;
    }
    for (order, want) in [
        ("before", ""),
        (
            "after",
            "sok: event log: the panic of worker was not stored: the run had ended its event file\n",
        ),
    ] {
        let config = Folder::new("log");
        support::store_every_level(config.path());
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture"])
            .env("SOK_PANIC_ORDER", order)
            .env("SOK_PANIC_CONFIG", config.path())
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stderr == want,
            "panic {order} the end of the command: the child ended with {:?}; stderr {stderr:?}, want {want:?}",
            output.status
        );
        if order == "before" {
            let events = events_of(config.path());
            let commands = named(&events, "sok.command");
            let panics = named(&events, "sok.panic");
            assert!(
                commands.len() == 1
                    && commands[0]["fields"]["status"] == PANIC_STATUS
                    && panics.len() == 1,
                "panic {order} the end of the command: sok.command = {commands:?}, sok.panic = {panics:?}"
            );
        }
    }
}

// contract: cli.log.reports-a-folder-that-cannot-be-written
#[test]
fn a_folder_that_cannot_be_written_is_reported_and_the_command_runs() {
    let parent = Folder::new("log");
    let config = parent.path().join("file");
    std::fs::write(&config, "x").unwrap();
    let (code, stderr) = logged(&config, &soksak_sok::run, &["skill", "print"]);
    assert!(
        code == 0
            && stderr.starts_with("sok: event log: ")
            && stderr.contains(config.to_str().unwrap()),
        "code {code} stderr {stderr:?}"
    );
}
