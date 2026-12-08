//! Checks that a stop of the sidecars waits for no image present that waits for the main thread, and the close of the
//! owner of a replacement (docs/spec/sidecars.md#declaration-and-startup, docs/spec/persistent-services.md#updates).

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;

use super::{Failure, Message, Owner, ProcessExit, Replacement, Sidecars, await_replaced_service};
use crate::event_record::buffered_fields;

#[derive(Clone)]
struct StopOwner;

impl Owner for StopOwner {
    fn key(&self) -> String {
        "window-a".to_string()
    }
    fn root(&self) -> Result<String, String> {
        Ok("/".to_string())
    }
    fn deliver(&self, _message: Message) {}
    fn deliver_failure(&self, _failure: Failure) {}
}

// The stop of the sidecars refuses the image presents of its sidecars, so a present after the stop does not reach the main thread
// that runs the stop.
// contract: images.presentation.ends-with-the-sidecar-stop
#[test]
fn a_stop_refuses_the_image_presents_of_its_sidecars() {
    let folder = crate::test_folder::Folder::new();
    let sidecars = Sidecars::<StopOwner>::new(&[], folder.path().to_path_buf()).unwrap();
    sidecars.stop();
    assert_eq!(
        crate::images::present_on_ui(
            Box::new(|| panic!("a present after the stop ran")),
            |_| panic!("a present after the stop was enqueued"),
            sidecars.presents(),
        ),
        Err(crate::images::PRESENTS_REFUSED.to_string())
    );
}

// A stop ends the wait of a replacement for the end of the process of the replaced service: the wait returns while that
// process runs, and the replacement ends (docs/spec/persistent-services.md#updates).
// contract: sidecars-transport.replace.waits-for-the-end-of-the-service-process
#[test]
fn a_stop_ends_the_wait_of_a_replacement() {
    let folder = crate::test_folder::Folder::new();
    let sidecars = Sidecars::<StopOwner>::new(&[], folder.path().to_path_buf()).unwrap();
    // The process of the replaced service reads its input, whose write end the Child holds, so it runs until the check
    // ends it and ends with the check process also when the check is killed.
    let mut service = Command::new("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    sidecars.core.state.lock().unwrap().replacing.insert(
        "fixture".to_string(),
        Replacement {
            running: Some("0.0.6".to_string()),
            installed: Some("0.0.7".to_string()),
            pid: service.id(),
        },
    );
    thread::scope(|scope| {
        let waiting = scope.spawn(|| await_replaced_service(&sidecars.core, "fixture"));
        // A stop that does not end the wait leaves it waiting, and the check stops at the limit of its runner.
        sidecars.stop();
        waiting.join().unwrap();
    });
    assert!(
        !sidecars
            .core
            .state
            .lock()
            .unwrap()
            .replacing
            .contains_key("fixture"),
        "the replacement that the stop ended is still recorded"
    );
    assert!(
        service.try_wait().unwrap().is_none(),
        "the wait ended by the exit of the service process and not by the stop"
    );
    service.kill().unwrap();
    service.wait().unwrap();
}

// The exit wait of a sidecar ends the process group of the exited process before it reaps that process, so while the group
// ends the leader is a process of the host that no one reaped and its pid names its group and no other process
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.group-ends-before-leader-reap
#[test]
fn a_group_ends_before_its_leader_is_reaped() {
    let platform = crate::platform::current().unwrap();
    // The leader is this test binary in a program child role that exits at once (program_child_test.rs).
    let program = crate::program_child_test::child_program();
    let crate::platform::StartedProgram {
        process: mut leader,
        mut stdout,
        ..
    } = platform
        .start_process_group(crate::platform::ProgramStart {
            path: &program,
            name: program.as_os_str(),
            args: &[],
            directory: None,
            environment: &crate::program_child_test::child_environment(
                "say:ended",
                std::env::vars_os().collect(),
            ),
            input: crate::platform::ProgramInput::Null,
        })
        .unwrap();
    let pid = leader.id();
    // The test system judges the reap: on macOS and Linux the signal 0 reaches a zombie that no one reaped, and on Windows the
    // host holds the handle of the process until the wait closes it; after the reap the pid names no process of the host.
    let exists = || !crate::test_system::process_reaped(i32::try_from(pid).unwrap());
    let exit = ProcessExit::new();
    let status = thread::scope(|scope| {
        // The reap waits for the end of the group.
        let reap = scope.spawn(|| exit.reap(&mut leader));
        platform.wait_process_exit(pid).unwrap();
        // The test reads the line of the leader to the end of its output and closes it: on Windows the pipe of an output holds
        // the process that writes it until its read end closes, which no reap of the host ends.
        let mut line = String::new();
        stdout.read_to_string(&mut line).unwrap();
        assert_eq!(
            line,
            "ended
"
        );
        drop(stdout);
        let mut ended = false;
        exit.end_group(|| {
            ended = true;
            assert!(
                exists(),
                "the leader {pid} was reaped before the end of its group"
            );
            platform.end_process_group(pid)
        })
        .unwrap();
        assert!(ended, "the exit wait did not end the group");
        reap.join().unwrap().unwrap()
    });
    assert!(status.success(), "the leader {pid} ended with {status}");
    assert!(
        !exists(),
        "the leader {pid} is not reaped after the exit wait"
    );
    exit.signal_group(|| panic!("a signal reached the group after its end"))
        .unwrap();
}

// The stop of the exit returns after each start that began before it ended, and writes that it waits for it: a start that a
// reader thread began before the stop, such as the revival of a lost persistent connection, registers nothing and stops its own
// process, and the check process exits only after that (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.stop.waits-for-earlier-starts
#[test]
fn a_stop_returns_after_the_starts_that_began_before_it() {
    let folder = crate::test_folder::Folder::new();
    let sidecars = Sidecars::<StopOwner>::new(&[], folder.path().to_path_buf()).unwrap();
    // The start of this check stands for a start that began before the stop and has not ended.
    let name = "stop-waits-fixture";
    sidecars
        .core
        .state
        .lock()
        .unwrap()
        .starting
        .insert(name.to_string());
    let waits = || {
        buffered_fields("host.record.info").iter().any(|fields| {
            fields["where"] == format!("sidecar {name}")
                && fields["text"] == "the stop waits for its start"
        })
    };
    thread::scope(|scope| {
        let stopping = scope.spawn(|| {
            sidecars.stop();
            sidecars.core.state.lock().unwrap().starting.contains(name)
        });
        // The record of the wait, or the return of a stop that does not wait, ends this wait.
        while !waits() && !stopping.is_finished() {
            thread::yield_now();
        }
        let waited = waits();
        {
            // The start ends as a start after the stop ends: it registers nothing and wakes the waits of the starts.
            let mut state = sidecars.core.state.lock().unwrap();
            state.starting.remove(name);
            sidecars.core.started.notify_all();
        }
        let in_flight = stopping.join().unwrap();
        assert!(
            waited && !in_flight,
            "the stop returned while a start that began before it was in flight"
        );
    });
}

// The quit stop ends after each start that began before it: with no running process it answers that the application does not
// exit yet, writes that it waits for the start, and runs ended after the start ended
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.quit-stop.waits-for-earlier-starts
#[test]
fn a_quit_stop_ends_after_the_starts_that_began_before_it() {
    let folder = crate::test_folder::Folder::new();
    let sidecars = Sidecars::<StopOwner>::new(&[], folder.path().to_path_buf()).unwrap();
    // The start of this check stands for a start that began before the quit and has not ended.
    let name = "quit-waits-fixture";
    sidecars
        .core
        .state
        .lock()
        .unwrap()
        .starting
        .insert(name.to_string());
    let (ended, quit_ended) = std::sync::mpsc::channel();
    assert!(
        !sidecars.quit_stop(move || ended.send(()).unwrap()),
        "the quit stop answered that the application exits while a start that began before it was in flight"
    );
    // The record of the wait, or the end of a quit stop that does not wait, ends this wait.
    let waits = || {
        buffered_fields("host.record.info").iter().any(|fields| {
            fields["where"] == format!("sidecar {name}")
                && fields["text"] == "the stop waits for its start"
        })
    };
    while !waits() {
        assert!(
            quit_ended.try_recv().is_err(),
            "the quit stop ended while a start that began before it was in flight"
        );
        thread::yield_now();
    }
    assert!(
        quit_ended.try_recv().is_err(),
        "the quit stop ended while a start that began before it was in flight"
    );
    {
        // The start ends as a start after the stop ends: it registers nothing and wakes the waits of the starts.
        let mut state = sidecars.core.state.lock().unwrap();
        state.starting.remove(name);
        sidecars.core.started.notify_all();
    }
    quit_ended.recv().unwrap();
    assert!(
        sidecars.quit_stop(|| panic!("a quit after the end of the quit stop ran ended again")),
        "a quit after the end of the quit stop answered that the application does not exit"
    );
}
