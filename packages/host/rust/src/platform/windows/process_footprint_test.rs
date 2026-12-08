use super::process_footprint::process_footprint;
use crate::platform::ProcessFootprint;

// The footprint of this test process is its private commit with its working set, and the footprint of a process id that no
// process has fails at the open of the process (docs/spec/performance-trace.md).
// contract: platform.windows.process-footprint-is-the-private-commit
#[test]
fn the_footprint_is_the_private_commit_and_the_working_set() {
    let got = process_footprint(std::process::id()).expect("the footprint of this process");
    assert!(
        got.total > 0 && got.internal == got.total && got.resident > 0,
        "the footprint is {got:?}, want a private commit above zero as the total and the internal part, and a working set"
    );
    let others = ProcessFootprint {
        total: 0,
        internal: 0,
        resident: 0,
        ..got
    };
    assert_eq!(
        others,
        ProcessFootprint::default(),
        "the footprint holds parts that Windows does not report: {got:?}"
    );
    // Process ids are multiples of 4 below 2^32, so an odd id names no process.
    let missing = (1 << 30) + 1;
    let error = process_footprint(missing).unwrap_err();
    let want = format!("OpenProcess {missing}: ");
    assert!(
        error.starts_with(&want),
        "the footprint of a missing process failed with {error}, want an error that starts with {want:?}"
    );
}
