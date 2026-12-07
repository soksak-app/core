use super::stall_sample::{sample_threads, stall_schedule};

// The sample of the threads of the process is the report of /usr/bin/sample for its pid in the file of the path, and the schedule
// of the process holds the processor time that it used.
// contract: platform.darwin.stall-sample-reads-the-threads-and-the-schedule
#[test]
fn the_stall_sample_reads_the_threads_and_the_schedule() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("sample.txt");
    sample_threads(&path).expect("the sample of the threads");
    let report = std::fs::read_to_string(&path).expect("read the sample report");
    let want = format!("[{}]", std::process::id());
    assert!(
        report.contains(&want),
        "the sample report does not name the process {want}:\n{report}"
    );
    let schedule = stall_schedule();
    assert!(
        matches!(schedule, Ok((_, cpu)) if cpu > 0),
        "the schedule answered {schedule:?}"
    );
}
