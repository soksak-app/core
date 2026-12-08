//! The end of a sidecar whose process left its process group on macOS and Linux: a process of a sidecar leaves the group with
//! setsid there, and a process of a sidecar on Windows cannot leave the job of its group (docs/spec/sidecars.md#declaration-and-startup).
#![cfg(unix)]

use soksak_host_test_support::folder;
use soksak_host_test_support::sidecar_recorder::{SendAsRecorder, SidecarRecorder, failing_owner};
use soksak_host_test_support::test_system::{self, Fifo};

use serde_json::value::RawValue;
use soksak_host::sidecars::{SidecarDeclaration, Sidecars};

const ECHO: &str = "@fixture/sidecar-echo";

/// Ends the sidecars in drop so that no sidecar process remains even if the check fails.
struct Stopping(Sidecars<SidecarRecorder>);

impl Drop for Stopping {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// Kills the process when the check ends, so that no process of a check remains.
struct Killed(i32);

impl Drop for Killed {
    fn drop(&mut self) {
        if let Err(error) = test_system::kill_process(self.0) {
            eprintln!("end the process {}: {error}", self.0);
        }
    }
}

/// Makes the FIFO name of the check in directory.
fn make_fifo(directory: &std::path::Path, name: &str) -> Fifo {
    test_system::fifo(directory, name)
        .unwrap_or_else(|error| panic!("make the FIFO {name}: {error}"))
}

// A process that left the process group of the sidecar and keeps its output open does not hold the end of the sidecar
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.is-the-process-exit
#[test]
fn a_sidecar_that_exits_fails_while_a_process_outside_its_group_keeps_the_output() {
    let directory = folder::Folder::new();
    let mut hold = make_fifo(directory.path(), "hold");
    hold.hold().expect("hold the FIFO hold");
    let child = make_fifo(directory.path(), "child");
    directory.fixture(
        "fixture",
        &format!(
            "record-pid {}\ndetached {} {}\nskip-line\nexit 3\n",
            directory.path().join("pid").display(),
            hold.path().display(),
            child.path().display()
        ),
    );
    let declaration = SidecarDeclaration {
        name: ECHO.to_string(),
        folder: directory.path().to_path_buf(),
        data: br#"{"executable":"fixture","displayName":"soksak://sidecar/probe","protocol":1}"#
            .to_vec(),
        error: None,
        version: "0.0.1".to_string(),
        dependents: Vec::new(),
    };
    let sidecars = Stopping(Sidecars::new(&[declaration], directory.path().to_path_buf()).unwrap());
    let (window, _events, failures) = failing_owner("a", "/projects/a");
    sidecars
        .0
        .send_as(
            &window,
            ECHO,
            "s1",
            &RawValue::from_string(r#"{"operation":"open"}"#.into()).unwrap(),
        )
        .unwrap();
    let text = String::from_utf8(child.read_all().unwrap()).unwrap();
    let pid = text.trim().parse::<i32>().unwrap();
    assert!(pid > 0, "the sidecar wrote {text:?} as a process id");
    let killed = Killed(pid);
    let failure = failures
        .recv()
        .expect("the sidecar ended without a failure");
    assert_eq!(failure.surface, "s1");
    assert_eq!(failure.reason, "output closed: exit status 3");
    drop(killed);
}
