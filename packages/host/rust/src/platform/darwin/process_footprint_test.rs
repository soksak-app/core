use super::process_footprint::process_footprint;

// The footprint of the test process is the ledgers of its task: the total and the internal part are above zero, the internal part
// is within the total and the resident size is above zero; the footprint of a process that no longer exists fails with the call
// task_name_for_pid and the pid.
// contract: platform.darwin.process-footprint-is-the-task-ledgers
#[test]
fn the_footprint_is_the_ledgers_of_the_task() {
    let footprint =
        process_footprint(std::process::id()).expect("the footprint of the test process");
    assert!(
        footprint.total > 0
            && footprint.internal > 0
            && footprint.internal <= footprint.total
            && footprint.resident > 0,
        "the footprint of the test process is {footprint:?}"
    );
    let mut child = std::process::Command::new("/usr/bin/true")
        .spawn()
        .expect("start /usr/bin/true");
    let pid = child.id();
    child.wait().expect("reap /usr/bin/true");
    let want = format!("task_name_for_pid for pid {pid}: kern_return ");
    let answer = process_footprint(pid);
    assert!(
        matches!(&answer, Err(error) if error.starts_with(&want)),
        "the footprint of a process that no longer exists answered {answer:?}, want {want:?}"
    );
}
