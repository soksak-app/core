//! The start of a host ends no process of another application.

use soksak_host_test_support::folder;
use soksak_host_test_support::test_system::ended_by_kill;

/// The start of a host ends no process: a WebKit process of another application, listed in the record file that an
/// earlier run of the host wrote with the host of that run ended, stays alive after the configuration directory is
/// prepared. macOS ends the WebKit services of a host when the host ends, so the host keeps no record of them
/// (docs/spec/hosts.md).
// contract: startup.ends-no-process
#[test]
fn the_start_ends_no_process_of_another_application() {
    // The record of an earlier run named each child with its start time in the form of ps lstart, in the local time of the system.
    let lstart = jiff::ZonedDateTime::now()
        .strftime("%a %b %e %H:%M:%S %Y")
        .to_string();
    let platform = soksak_host::platform::current().unwrap();
    let directory = folder::Folder::new();
    let foreign = platform
        .start_process_group(soksak_host::platform::ProgramStart {
            path: std::path::Path::new("/bin/sleep"),
            name: std::ffi::OsStr::new("com.apple.WebKit.Networking"),
            args: &["30".into()],
            directory: Some(directory.path()),
            environment: &[],
            input: soksak_host::platform::ProgramInput::Null,
        })
        .unwrap();
    let mut foreign = foreign.process;
    let mut ended = std::process::Command::new("/usr/bin/true").spawn().unwrap();
    ended.wait().unwrap();
    let pid = foreign.id();
    let config = folder::Folder::new();
    std::fs::write(
        config.path().join("webkit-children.json"),
        serde_json::json!({"host_pid": ended.id(), "children": [{"pid": pid, "kind": "Networking",
            "lstart": lstart}]})
        .to_string(),
    )
    .unwrap();
    soksak_host::workspace::prepare_config_directory(config.path(), |_| Ok(())).unwrap();
    // The process ends only by a signal. The test sends SIGKILL now, so the wait status names SIGKILL unless the start sent
    // an earlier signal that ended it.
    platform.end_process_group(pid).unwrap();
    let status = foreign.wait().unwrap();
    assert!(
        ended_by_kill(status),
        "the start ended process {pid} of another application (wait status {status})"
    );
}
