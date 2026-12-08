//! The start of a host ends no process of another application.

use soksak_host_test_support::child;
use soksak_host_test_support::folder;
use soksak_host_test_support::test_system::ended_by_kill;

/// The start of a host ends no process: a WebKit process of another application, listed in the record file that an
/// earlier run of the host wrote with the host of that run ended, stays alive after the configuration directory is
/// prepared. macOS ends the WebKit services of a host when the host ends, so the host keeps no record of them
/// (docs/spec/hosts.md).
// contract: startup.ends-no-process
#[test]
fn the_start_ends_no_process_of_another_application() {
    // The foreign process is the sidecar fixture program with an empty control, which reads its standard input until its end;
    // the test holds the write end, so it runs until the test ends it, and the same program runs on every system.
    let program = folder::Folder::new();
    program.fixture("foreign", "");
    let platform = soksak_host::platform::current().unwrap();
    let directory = folder::Folder::new();
    let path = soksak_sok::platform::current()
        .unwrap()
        .program_file(&program.path().join("foreign"));
    let started = jiff::ZonedDateTime::now();
    let foreign = platform
        .start_process_group(soksak_host::platform::ProgramStart {
            path: &path,
            name: std::ffi::OsStr::new("com.apple.WebKit.Networking"),
            args: &[],
            directory: Some(directory.path()),
            environment: &[],
            input: soksak_host::platform::ProgramInput::Pipe,
        })
        .unwrap();
    let _input = foreign.stdin;
    let mut foreign = foreign.process;
    let ended = child::ended_pid();
    // The record of an earlier run named each child with its start time in the form of ps lstart.
    let lstart = started.strftime("%a %b %e %H:%M:%S %Y").to_string();
    let pid = foreign.id();
    let config = folder::Folder::new();
    std::fs::write(
        config.path().join("webkit-children.json"),
        serde_json::json!({"host_pid": ended, "children": [{"pid": pid, "kind": "Networking",
            "lstart": lstart}]})
        .to_string(),
    )
    .unwrap();
    soksak_host::workspace::prepare_config_directory(config.path(), |_| Ok(())).unwrap();
    // The process ends only by the force end of its group. The test ends the group now, so the wait status names that end unless
    // the start ended the process earlier.
    platform.end_process_group(pid).unwrap();
    let status = foreign.wait().unwrap();
    assert!(
        ended_by_kill(status),
        "the start ended process {pid} of another application (wait status {status})"
    );
}
