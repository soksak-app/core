//! Checks the process, clock, lock, owner and key operations of the Linux module of the platform interface of sok against the
//! system that runs the test.

#![cfg(target_os = "linux")]

#[path = "../../support/platform/linux/foreign_owner.rs"]
mod foreign_owner;

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;

use soksak_sok::platform;

fn current() -> std::sync::Arc<dyn platform::Platform + Send + Sync> {
    platform::current().expect("platform")
}

/// Reads CLOCK_MONOTONIC in nanoseconds.
fn monotonic() -> u64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime writes only the timespec that is passed.
    assert_eq!(
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) },
        0,
        "clock_gettime: {}",
        std::io::Error::last_os_error()
    );
    now.tv_sec as u64 * 1_000_000_000 + now.tv_nsec as u64
}

/// Answers whether flock(LOCK_EX|LOCK_NB) finds the lock of the file held by another open file.
fn held_by_another(file: &std::fs::File) -> bool {
    // SAFETY: flock only reads the descriptor of the open file.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return false;
    }
    let error = std::io::Error::last_os_error();
    assert_eq!(
        error.raw_os_error(),
        Some(libc::EWOULDBLOCK),
        "flock: {error}"
    );
    true
}

// The process table answers which processes run: the test process, a child that runs, and a process of another user run,
// and a child that ended and was reaped does not, with an error that names its pid.
// contract: sok.linux.process-running-answers-the-process-table
#[test]
fn process_running_answers_the_process_table() {
    let platform = current();
    platform
        .process_running(std::process::id() as i32)
        .expect("the test process is running");
    // SAFETY: geteuid reads the effective user of this process.
    let root = unsafe { libc::geteuid() } == 0;
    let mut command = std::process::Command::new("sleep");
    command.arg("30");
    if root {
        // Root starts the process of another user as the user nobody (65534); any other user has init, which root runs.
        command.uid(65534).gid(65534);
    }
    let mut child = command.spawn().expect("spawn sleep");
    let pid = child.id() as i32;
    let foreign = if root { pid } else { 1 };
    let running = platform.process_running(pid);
    let foreign_running = platform.process_running(foreign);
    child.kill().expect("kill sleep");
    child.wait().expect("reap sleep");
    running.expect("a running child is running");
    foreign_running
        .unwrap_or_else(|error| panic!("process {foreign} of another user is running: {error}"));
    assert_eq!(
        platform.process_running(pid),
        Err(format!("process {pid} is not running: no such process"))
    );
}

// A pid that names no single process is not running: kill(2) sends to the process group of the caller for 0 and to every
// process that the caller may signal for -1. The pid of the Rust operation is 32-bit, as the pid of the kernel is.
// contract: sok.linux.pid-of-no-single-process-is-not-running
#[test]
fn a_pid_of_no_single_process_is_not_running() {
    let answers: Vec<_> = [0, -1]
        .into_iter()
        .map(|pid| (pid, current().process_running(pid)))
        .collect();
    assert_eq!(
        answers,
        [0, -1].map(|pid| (
            pid,
            Err(format!(
                "process {pid} is not running: no process has this pid"
            ))
        ))
    );
}

// The monotonic clock of the events is CLOCK_MONOTONIC: a read lies between two reads of that clock by the test.
// contract: sok.linux.monotonic-clock-is-clock-monotonic
#[test]
fn the_monotonic_clock_is_clock_monotonic() {
    let before = monotonic();
    let read = current().monotonic_nanos().expect("monotonic clock");
    let after = monotonic();
    assert!(
        (before..=after).contains(&read),
        "the monotonic clock read {read}, want a value from {before} to {after}"
    );
}

// The lock of a file excludes the other open files of the same file until its file closes: another open file finds the lock
// held while the lock is held, and the lock of that file succeeds after the close.
// contract: sok.linux.lock-excludes-the-other-open-files
#[test]
fn the_lock_excludes_the_other_open_files() {
    let platform = current();
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("index.lock");
    let open = || {
        platform
            .open_process_lock_file(&path)
            .expect("open the lock file")
    };
    let (holder, waiter, other) = (open(), open(), open());
    platform.lock_file(&holder).expect("lock the holder");
    assert!(held_by_another(&waiter), "another open file holds the lock");
    platform
        .close_file(holder, &path)
        .expect("close the holder");
    platform
        .lock_file(&waiter)
        .expect("the lock after the close of the holder");
    assert!(
        held_by_another(&other),
        "the second open file holds the lock"
    );
}

// The owner check reads the owner of the path itself: a folder of the test is owned, a folder of another user is not, and a
// symbolic link of the test to that folder is owned, because the check does not follow it; a missing path is an error that
// names it.
// contract: sok.linux.owner-check-reads-the-path-itself
#[test]
fn the_owner_check_reads_the_path_itself() {
    let platform = current();
    let folder = tempfile::tempdir().expect("temporary folder");
    let foreign = foreign_owner::foreign_owner_directory(folder.path());
    let link = folder.path().join("link");
    std::os::unix::fs::symlink(&foreign, &link).expect("link to the foreign folder");
    for (path, want) in [
        (folder.path(), true),
        (foreign.as_path(), false),
        (link.as_path(), true),
    ] {
        assert_eq!(
            platform.owns_folder(path),
            Ok(want),
            "owns_folder({})",
            path.display()
        );
    }
    let missing = folder.path().join("missing");
    assert_eq!(
        platform.owns_folder(&missing),
        Err(format!("{}: no such file or directory", missing.display()))
    );
}

// The release key names the machine that uname(2) reports: x86_64 is linux-x64 and aarch64 is linux-arm64.
// contract: sok.linux.release-key-names-the-machine
#[test]
fn the_release_key_names_the_machine() {
    // SAFETY: utsname is plain data, for which zero bytes are a valid value.
    let mut name: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: uname writes only the utsname that is passed.
    assert_eq!(
        unsafe { libc::uname(&mut name) },
        0,
        "uname: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: uname ends the machine name with a NUL byte inside its array.
    let machine = unsafe { std::ffi::CStr::from_ptr(name.machine.as_ptr()) }
        .to_str()
        .expect("the machine name is UTF-8")
        .to_string();
    let want = match machine.as_str() {
        "x86_64" => "linux-x64",
        "aarch64" => "linux-arm64",
        other => panic!("the machine {other} has no release key"),
    };
    assert_eq!(current().key(), Ok(want.to_string()));
}

// The setup lock is created with mode 0600, a symbolic link at its path is refused, and a FIFO at its path opens without
// waiting for a writer.
// contract: sok.linux.setup-lock-refuses-a-link
#[test]
fn the_setup_lock_refuses_a_link() {
    let platform = current();
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("setup.lock");
    let file = platform
        .open_agent_setup_lock_file(&path)
        .expect("open the setup lock");
    platform
        .close_file(file, &path)
        .expect("close the setup lock");
    let mode = std::fs::metadata(&path)
        .expect("setup lock")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "setup lock mode {mode:o}");
    let link = folder.path().join("link.lock");
    std::os::unix::fs::symlink(&path, &link).expect("link to the setup lock");
    assert_eq!(
        platform.open_agent_setup_lock_file(&link).map(|_| ()),
        Err(format!(
            "{}: too many levels of symbolic links",
            link.display()
        ))
    );
    let fifo = folder.path().join("fifo.lock");
    let name = CString::new(fifo.as_os_str().as_bytes()).expect("FIFO path");
    // SAFETY: the name is a valid C string that lives for the call.
    assert_eq!(
        unsafe { libc::mkfifo(name.as_ptr(), 0o600) },
        0,
        "mkfifo {}: {}",
        fifo.display(),
        std::io::Error::last_os_error()
    );
    let file = platform
        .open_agent_setup_lock_file(&fifo)
        .expect("the open of a FIFO");
    platform.close_file(file, &fifo).expect("close the FIFO");
}
