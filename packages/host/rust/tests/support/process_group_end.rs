//! The end of a process group whose processes have all ended on macOS and Linux: the group holds a zombie member, which
//! Windows has not, because a process of Windows leaves no zombie and its group is a job object, which the test of the
//! Windows module of the platform checks (src/platform/windows/child_process_test.rs).
//! The targets of macOS and Linux under tests/platform/<os>/ call each check; the checks move to tests/platform/unix/ when the
//! tests of that folder run on both systems.

/// A process group whose processes have all ended (zombies, or processes that are exiting) exists until its last process is
/// reaped, and the system answers a signal to it by its own rule: Darwin delivers the signal to no zombie and answers EPERM, and
/// Linux delivers it to the zombies and answers success. The end of such a group is no error on each system, also when its
/// leader was already reaped: the host judges a refusal by the states of the processes of the group, not by its leader
/// (docs/spec/sidecars.md#declaration-and-startup).
pub fn the_end_of_a_group_whose_processes_have_ended_is_no_error() {
    let platform = soksak_host::platform::current().expect("platform");
    // The leader reads its input, whose write end the test holds, so it runs until the test closes it.
    let leader = platform
        .start_process_group(soksak_host::platform::ProgramStart {
            path: std::path::Path::new("/bin/cat"),
            name: std::ffi::OsStr::new("cat"),
            args: &[],
            directory: None,
            environment: &[],
            input: soksak_host::platform::ProgramInput::Pipe,
        })
        .expect("the leader starts a process group");
    let soksak_host::platform::StartedProgram {
        process: mut leader,
        stdin: leader_input,
        ..
    } = leader;
    let group = leader.id();
    // The member joins the group of the leader and ends at once; the test reaps it last, so it stays in the group as a zombie.
    let mut member = std::process::Command::new("true");
    crate::test_system::join_process_group(&mut member, i32::try_from(group).expect("group id"));
    let mut member = member.spawn().expect("spawn the member");
    platform
        .wait_process_exit(member.id())
        .expect("wait for the exit of the member");
    drop(leader_input);
    leader.wait().expect("reap the leader");
    // The premise: the group holds only the zombie member, and the system answers a signal to it as it answers a group of
    // ended processes.
    let answer = crate::test_system::kill_process_group(i32::try_from(group).expect("group id"));
    assert_eq!(
        answer.as_ref().map(|_| ()).map_err(std::io::Error::kind),
        crate::test_system::ended_group_signal_answer(),
        "the signal to a group of a zombie: {answer:?}"
    );
    assert_eq!(platform.end_process_group(group), Ok(()), "end");
    assert_eq!(platform.terminate_process_group(group), Ok(()), "terminate");
    member.wait().expect("reap the member");
}
