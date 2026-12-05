//! The fault point of the sample of a stall in a diagnostic build. The point is read from the environment of the process, so each case
//! runs its sample in a child of the test executable that starts with the point set (docs/operations/examples.md#test-kinds).

use std::ffi::CString;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use super::{FAULT_STALL_SAMPLE, sample_fault};

const CHILD: &str = "SOKSAK_STALL_FAULT_CHILD";
const HELD: &str = "stall_watch::fault::stall_fault_test::a_sample_holds_until_the_writer_of_the_fault_point_closes_it";
const MISSING: &str = "stall_watch::fault::stall_fault_test::a_fault_point_that_names_no_file_fails_the_sample_with_its_name";

/// Runs the sample in a child that runs only the test name with the fault point at point; the child prints the answer.
fn sample_in_child(name: &str, point: &Path) -> Child {
    Command::new(std::env::current_exe().expect("test executable"))
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env(FAULT_STALL_SAMPLE, point)
        .stdout(Stdio::piped())
        .spawn()
        .expect("the child of the sample")
}

/// The answer that the child printed.
fn answer_of(child: Child) -> String {
    let output = child.wait_with_output().expect("the end of the child");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "the child ended with {}: {text}",
        output.status
    );
    text
}

// The sample does not end while the writer of the FIFO that the fault point names holds it, and ends when the writer closes it.
// contract: diagnostics.stall-fault.sample-holds-until-the-writer-closes
#[test]
fn a_sample_holds_until_the_writer_of_the_fault_point_closes_it() {
    if std::env::var_os(CHILD).is_some() {
        println!("sample={:?}", sample_fault());
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let fifo = folder.path().join("sample");
    let path = CString::new(fifo.as_os_str().as_bytes()).unwrap();
    // SAFETY: path is a live NUL-terminated text.
    let made = unsafe { libc::mkfifo(path.as_ptr(), 0o600) };
    assert_eq!(made, 0, "mkfifo: {}", std::io::Error::last_os_error());
    let mut child = sample_in_child(HELD, &fifo);
    // The open returns once the sample of the child opened the FIFO for its read.
    let mut writer = std::fs::OpenOptions::new().write(true).open(&fifo).unwrap();
    writer.write_all(b"held").unwrap();
    assert!(
        child.try_wait().unwrap().is_none(),
        "the sample ended while the writer held the fault point"
    );
    drop(writer);
    let text = answer_of(child);
    assert!(text.contains("sample=Ok(())"), "the child printed {text}");
}

// A fault point that names no file fails the sample with the name of the point, and a process without the point samples at once.
// contract: diagnostics.stall-fault.point-without-a-file-fails-the-sample
#[test]
fn a_fault_point_that_names_no_file_fails_the_sample_with_its_name() {
    if std::env::var_os(CHILD).is_some() {
        println!("sample={:?}", sample_fault());
        return;
    }
    assert_eq!(
        sample_fault(),
        Ok(()),
        "a process without the point held its sample"
    );
    let folder = tempfile::tempdir().unwrap();
    let text = answer_of(sample_in_child(MISSING, &folder.path().join("missing")));
    assert!(
        text.contains(&format!("sample=Err(\"{FAULT_STALL_SAMPLE}: ")),
        "the child printed {text}"
    );
}
