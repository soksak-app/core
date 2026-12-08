//! The surface of a process (docs/spec/sidecars.md#process-identity), checked with real processes. The process sidecar is the
//! binary process-sidecar of this package (tests/fixtures/process-sidecar/main.rs), which cargo builds before the tests; it
//! starts real processes for surfaces and answers the process queries.

use soksak_host_test_support::folder;
use soksak_host_test_support::sidecar_recorder;

use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use serde_json::value::RawValue;
use sidecar_recorder::{SendAsRecorder, SidecarRecorder, owner};
use soksak_host::sidecars::{ProcessSurfaceError, SidecarDeclaration, Sidecars};

const SIDECAR: &str = "@fixture/process-sidecar";

/// The program of the process sidecar, which cargo builds for the tests of this package.
const PROCESS_SIDECAR: &str = env!("CARGO_BIN_EXE_process-sidecar");

/// Ends `child` and waits for it; the end of a sleeper that a test started is not a failure.
fn end(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Declares the process sidecar in `folder` with the declaration `manifest`, whose executable is `role`: a copy of the program
/// of the process sidecar under the program file of that name, as the sidecar fixture is installed (folder.rs).
fn process_sidecars(folder: &Path, manifest: &str) -> Sidecars<SidecarRecorder> {
    let role = soksak_sok::platform::current()
        .unwrap()
        .program_file(&folder.join("role"));
    std::fs::copy(PROCESS_SIDECAR, &role).unwrap();
    Sidecars::new(
        &[SidecarDeclaration {
            name: SIDECAR.to_string(),
            folder: folder.to_path_buf(),
            data: manifest.as_bytes().to_vec(),
            error: None,
            version: "0.0.1".to_string(),
            dependents: Vec::new(),
        }],
        folder.to_path_buf(),
    )
    .unwrap()
}

const WITH_PROCESSES: &str =
    r#"{"executable":"role","displayName":"soksak://sidecar/probe","protocol":1,"processes":true}"#;
const WITHOUT_PROCESSES: &str =
    r#"{"executable":"role","displayName":"soksak://sidecar/probe","protocol":1}"#;

/// Sends {"start": kind} for `surface` and returns the pids of the answer.
fn started_pids(
    sidecars: &Sidecars<SidecarRecorder>,
    surface: &str,
    kind: &str,
) -> HashMap<String, u32> {
    let (window, messages) = owner(surface, "/projects/a");
    let body = RawValue::from_string(format!(r#"{{"start":"{kind}"}}"#)).unwrap();
    sidecars.send_as(&window, SIDECAR, surface, &body).unwrap();
    let message = messages.recv().unwrap();
    assert_eq!(message.surface, surface);
    serde_json::from_str(message.body.get()).unwrap()
}

/// Stops sidecars and ends each process of the answers started of the process sidecar, waiting for its end, so no process
/// runs the copy of the program in the folder of the test when the folder is removed.
fn stop(sidecars: &Sidecars<SidecarRecorder>, started: &[&HashMap<String, u32>]) {
    sidecars.stop();
    for (name, pid) in started.iter().flat_map(|answer| answer.iter()) {
        soksak_host_test_support::test_system::kill_and_reap(*pid as i32, name).unwrap();
    }
}

/// The text of a refusal of `process_surface`; another result fails the test.
fn refusal(result: Result<String, ProcessSurfaceError>) -> String {
    match result {
        Err(ProcessSurfaceError::Refused(text)) => text,
        other => panic!("process_surface = {other:?}, want a refusal"),
    }
}

// contract: sidecars.process-identity.answers-the-surface-of-the-process-chain
#[test]
fn the_surface_of_a_process_is_the_surface_of_the_nearest_sidecar_child() {
    let folder = folder::Folder::new();
    let sidecars = process_sidecars(folder.path(), WITH_PROCESSES);
    let first = started_pids(&sidecars, "tab-a", "surface");
    let second = started_pids(&sidecars, "tab-b", "surface");
    for (pid, want) in [
        (first["root"], "tab-a"),
        (first["child"], "tab-a"),
        (second["child"], "tab-b"),
    ] {
        assert_eq!(
            sidecars.process_surface(pid),
            Ok(want.to_string()),
            "process {pid}"
        );
    }
    stop(&sidecars, &[&first, &second]);
}

// contract: sidecars.process-identity.refuses-a-process-outside-every-surface
#[test]
fn the_surface_of_a_process_outside_every_surface_is_refused() {
    let folder = folder::Folder::new();
    let sidecars = process_sidecars(folder.path(), WITH_PROCESSES);
    let surface = started_pids(&sidecars, "tab-a", "surface");
    let outside = Command::new(PROCESS_SIDECAR)
        .env("SOKSAK_TEST_PROCESS_CHILD", "sleeper")
        .spawn()
        .unwrap();
    let pid = outside.id();
    let text = refusal(sidecars.process_surface(pid));
    end(outside);
    assert_eq!(
        text,
        format!(
            "process {pid} is not a process of a surface: no parent process of it is a running sidecar of the application that started it for a surface"
        )
    );
    stop(&sidecars, &[&surface]);
}

// A process whose parent has ended is outside every surface: Windows keeps the id of the ended parent, which the process table
// no longer lists, and macOS and Linux give the process to another parent (docs/spec/sidecars.md#process-identity). The
// sidecar fixture program starts a holder that reads the held FIFO, writes its id and exits, so the holder outlives its parent.
// contract: sidecars.process-identity.refuses-a-process-outside-every-surface
#[test]
fn the_surface_of_a_process_whose_parent_ended_is_refused() {
    let folder = folder::Folder::new();
    let mut hold = soksak_host_test_support::test_system::fifo(folder.path(), "hold").unwrap();
    hold.hold().unwrap();
    let pid_file = folder.path().join("holder.pid");
    folder.fixture(
        "parent",
        &format!(
            "holder {} {}\nexit 0\n",
            hold.path().display(),
            pid_file.display()
        ),
    );
    let program = soksak_sok::platform::current()
        .unwrap()
        .program_file(&folder.path().join("parent"));
    let status = Command::new(program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "the parent exited with {status}");
    let pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let sidecars = process_sidecars(folder.path(), WITH_PROCESSES);
    let result = sidecars.process_surface(pid);
    // The holder ends before the folder of its program, which a running process keeps on Windows.
    if let Err(error) = soksak_host_test_support::test_system::kill_and_reap(pid as i32, "holder") {
        eprintln!("{error}");
    }
    sidecars.stop();
    assert_eq!(
        refusal(result),
        format!(
            "process {pid} is not a process of a surface: no parent process of it is a running sidecar of the application that started it for a surface"
        )
    );
}

// contract: sidecars.process-identity.refuses-a-helper-of-the-sidecar
#[test]
fn the_surface_of_a_process_that_the_sidecar_started_for_no_surface_is_refused() {
    let folder = folder::Folder::new();
    let sidecars = process_sidecars(folder.path(), WITH_PROCESSES);
    let started = started_pids(&sidecars, "tab-a", "helper");
    let helper = started["helper"];
    assert_eq!(
        refusal(sidecars.process_surface(helper)),
        format!(
            "process {helper} is not a process of a surface: sidecar {SIDECAR} did not start process {helper} for a surface"
        )
    );
    stop(&sidecars, &[&started]);
}

// contract: sidecars.process-identity.asks-only-a-sidecar-that-declares-processes
#[test]
fn the_surface_of_a_process_of_a_sidecar_without_processes_is_refused() {
    let folder = folder::Folder::new();
    let sidecars = process_sidecars(folder.path(), WITHOUT_PROCESSES);
    let started = started_pids(&sidecars, "tab-a", "surface");
    let child = started["child"];
    assert_eq!(
        refusal(sidecars.process_surface(child)),
        format!(
            "process {child} is a process of sidecar {SIDECAR}, which declares no processes of surfaces"
        )
    );
    stop(&sidecars, &[&started]);
}
