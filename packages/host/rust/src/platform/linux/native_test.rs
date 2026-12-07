use std::ffi::c_char;

use super::{installed, is_main_thread, mainThreadInstalled, start};

// The start of the native library runs once: each later call answers the result of the first, and the started library holds
// the worker function and the main function.
// contract: platform.native.start-runs-once
#[test]
fn the_native_start_runs_once() {
    let first = start();
    assert_eq!(first, Ok(()));
    assert_eq!(start(), first, "a second start answered another result");
    let (mut worker, mut main) = (false, false);
    // SAFETY: the function writes the two flags.
    unsafe { mainThreadInstalled(&mut worker, &mut main) };
    assert!(
        worker && main,
        "the started library holds the worker function {worker} and the main function {main}"
    );
}

// A thread that the process started is not the main thread, whose thread identifier is the process identifier.
// contract: platform.native.started-thread-is-not-the-main-thread
#[test]
fn a_started_thread_is_not_the_main_thread() {
    assert!(!std::thread::spawn(is_main_thread).join().unwrap());
}

// The answer of a table installation is success without a failure text and an error that names the table with one.
// contract: platform.native.table-installation-answers-its-failure-text
#[test]
fn a_table_installation_answers_its_failure_text() {
    assert_eq!(installed("native callbacks", std::ptr::null()), Ok(()));
    let refused = c"refused";
    assert_eq!(
        installed("native callbacks", refused.as_ptr() as *const c_char),
        Err("native callbacks: refused".to_string())
    );
}
