//! The checks of the end of a process group whose processes have ended on Linux (tests/support/process_group_end.rs).
#![cfg(target_os = "linux")]

use soksak_host_test_support::platform::process_group_end;

// contract: sidecars.end.a-group-of-ended-processes-has-ended
#[test]
fn the_end_of_a_group_whose_processes_have_ended_is_no_error() {
    process_group_end::the_end_of_a_group_whose_processes_have_ended_is_no_error();
}
