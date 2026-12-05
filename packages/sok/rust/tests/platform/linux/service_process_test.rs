//! Checks the publisher rule of a persistent service endpoint (docs/spec/persistent-services.md#endpoint-publisher).

#![cfg(target_os = "linux")]

#[path = "../../support/folder.rs"]
mod folder;

use std::os::unix::process::CommandExt;
use std::time::{Duration, SystemTime};

// contract: sidecars-transport.endpoint.zombie-service-does-not-exist
#[test]
fn a_zombie_service_process_does_not_exist() {
    // A spawn that was not awaited remains as a zombie. kill(pid, 0) passes a zombie (V5-106), so a zombie does not
    // exist: the decision to discard a stale endpoint and respawn must not be blocked by a zombie.
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("spawn sleep");
    let pid = child.id();
    child.kill().expect("kill sleep");
    let platform = soksak_sok::platform::current().expect("platform");
    // The end of the process makes it a zombie: the parent did not wait, so it remains in the table after it died.
    platform
        .wait_process_end(pid as i32)
        .expect("wait for the end of the process");
    let exists = platform
        .service_process_exists(pid, SystemTime::now())
        .expect("inspect");
    if exists {
        // The state of the table at the failure: field 3 of stat is the state, and field 9 the flags.
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
        panic!("a process that ended must not exist after its end: stat {stat:?}");
    }
    child.wait().expect("reap sleep");
}

// A process of another user did not publish the endpoint, although it started before the publication, because the
// service runs as the user of the host.
// contract: sidecars-transport.endpoint.foreign-process-is-not-the-publisher
#[test]
fn a_process_of_another_user_is_not_the_publisher() {
    let platform = soksak_sok::platform::current().expect("platform");
    // SAFETY: geteuid reads the effective user of this process.
    if unsafe { libc::geteuid() } != 0 {
        // 1 is the init process, which root runs.
        let exists = platform
            .service_process_exists(1, SystemTime::now())
            .expect("inspect process 1");
        assert!(
            !exists,
            "process 1 of another user is not the publisher of an endpoint"
        );
        return;
    }
    // Root starts a process of the user nobody (65534).
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .uid(65534)
        .gid(65534)
        .spawn()
        .expect("spawn sleep as nobody");
    let pid = child.id();
    let exists = platform
        .service_process_exists(pid, SystemTime::now() + Duration::from_secs(60))
        .expect("inspect the process of nobody");
    child.kill().expect("kill sleep");
    child.wait().expect("reap sleep");
    assert!(
        !exists,
        "process {pid} of another user is not the publisher of an endpoint"
    );
}

// A process that started later than the publication received the pid after the publisher ended, and a process of the
// user that started before the publication is the publisher. The publication precedes the start by a second, more than
// the clock tick in which Linux records a start time.
// contract: sok.linux.later-process-is-not-the-publisher
#[test]
fn a_process_that_started_after_the_publication_is_not_the_publisher() {
    let platform = soksak_sok::platform::current().expect("platform");
    let published = SystemTime::now() - Duration::from_secs(1);
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("spawn sleep");
    let pid = child.id();
    let later = platform
        .service_process_exists(pid, published)
        .expect("inspect the later process");
    let earlier = platform
        .service_process_exists(pid, SystemTime::now() + Duration::from_secs(60))
        .expect("inspect the earlier process");
    child.kill().expect("kill sleep");
    child.wait().expect("reap sleep");
    assert!(
        !later,
        "process {pid} started after the publication, so it is not the publisher"
    );
    assert!(
        earlier,
        "process {pid} of the user started before the publication, so it is the publisher"
    );
}

// A service publishes its endpoint at once after its start, and the modification time of the endpoint file is its
// publication. The kernel stamps a file with its coarse clock, which holds the time of its last update by the timer
// interrupt, so the stamp of a file written in the clock tick of the start can lie before the start that the process table
// records. Each of the publications that follow a start at once names its process.
// contract: sok.linux.endpoint-written-after-the-start-names-its-process
#[test]
fn an_endpoint_written_at_once_after_the_start_names_its_process() {
    let platform = soksak_sok::platform::current().expect("platform");
    let folder = folder::Folder::new("publisher");
    let endpoint = folder.join("endpoint.json");
    for round in 0..200 {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id();
        let written = std::fs::write(&endpoint, pid.to_string())
            .and_then(|()| std::fs::metadata(&endpoint))
            .and_then(|info| info.modified());
        let exists = written
            .as_ref()
            .map_err(|error| error.to_string())
            .and_then(|published| platform.service_process_exists(pid, *published));
        child.kill().expect("kill sleep");
        child.wait().expect("reap sleep");
        let published = written.expect("write the endpoint and read its modification time");
        assert!(
            exists.expect("inspect the publisher"),
            "round {round}: process {pid} wrote its endpoint at {published:?} after its start, so it is the publisher"
        );
    }
}

// A pid that no process has names no publisher.
// contract: sok.linux.pid-without-a-process-is-not-the-publisher
#[test]
fn a_pid_without_a_process_is_not_the_publisher() {
    let platform = soksak_sok::platform::current().expect("platform");
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    child.wait().expect("reap true");
    assert!(
        !platform
            .service_process_exists(pid, SystemTime::now())
            .expect("inspect the reaped pid"),
        "the reaped pid {pid} names no process"
    );
    assert!(
        !platform
            .service_process_exists(0, SystemTime::now())
            .expect("inspect pid 0"),
        "pid 0 names no process"
    );
}
