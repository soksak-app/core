//! A build without diagnostics has no fault point of the sample of a stall. The point is read from the environment of the process,
//! so the case runs its sample in a child of the test executable that starts with the point set.

use std::process::Command;

use super::sample_fault;

const CHILD: &str = "SOKSAK_STALL_FAULT_CHILD";
const NAME: &str = "stall_watch::fault::stall_fault_release_test::a_sample_of_a_release_build_ignores_the_fault_point";

// A sample of a build without diagnostics ends at once whatever the environment names, even a file that does not exist.
// contract: diagnostics.stall-fault.release-build-ignores-the-point
#[test]
fn a_sample_of_a_release_build_ignores_the_fault_point() {
    if std::env::var_os(CHILD).is_some() {
        println!("sample={:?}", sample_fault());
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let output = Command::new(std::env::current_exe().expect("test executable"))
        .args([NAME, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env("SOKSAK_FAULT_STALL_SAMPLE", folder.path().join("missing"))
        .output()
        .expect("the child of the sample");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the child ended with {}: {text}",
        output.status
    );
    assert!(text.contains("sample=Ok(())"), "the child printed {text}");
}
