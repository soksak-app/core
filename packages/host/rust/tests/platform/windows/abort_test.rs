//! A panic of the host in a function that cannot unwind, such as a callback of Windows, aborts the process after its standard error
//! file is open: the panic message goes to that file, and the process ends by the fail-fast exception of the abort of the Rust
//! standard library, which the test answers as the debugger of the child, so Windows Error Reporting records nothing
//! (docs/spec/host-contract.md, test-support.handled-crash.answers-the-crash-exception). The abort is the system crash of the Rust
//! host on Windows, which has no fatal signal (tests/platform/unix/fatal_signal_test.rs).
#![cfg(windows)]

use soksak_host_test_support::crash_child;
use soksak_host_test_support::folder;
use soksak_host_test_support::records;

use soksak_host::application_log::start_standard_error;

const CHILD: &str = "SOKSAK_ABORT_CHILD";

/// The panic message of the child.
const MESSAGE: &str = "the callback of the window has no content view";

/// A callback of Windows: a panic cannot unwind out of it, so the standard library aborts the process.
extern "C" fn callback() {
    panic!("{MESSAGE}");
}

// contract: test-support.handled-crash.answers-the-crash-exception
#[test]
fn a_panic_that_cannot_unwind_writes_its_message_and_ends_the_process_by_the_abort() {
    if let Some(config) = std::env::var_os(CHILD) {
        if let Err(error) = start_standard_error(std::path::Path::new(&config), "com.soksak.test") {
            println!("{error}");
            std::process::exit(2);
        }
        callback();
        std::process::exit(3);
    }
    let config = folder::Folder::new();
    let copies = folder::Folder::new();
    let output = std::fs::File::create(copies.path().join("output")).unwrap();
    let child = crash_child::spawn(
        &std::env::current_exe().unwrap(),
        &[
            "--exact",
            "a_panic_that_cannot_unwind_writes_its_message_and_ends_the_process_by_the_abort",
            "--nocapture",
            "--test-threads=1",
        ],
        &format!("{CHILD}={}", config.path().display()),
        &output,
    );
    let outcome = crash_child::wait(child);
    // The test answered the fail-fast exception of the abort, so the child ended with its code.
    assert_eq!(
        (outcome.handled, outcome.status),
        (1, crash_child::ABORT_CODE.0),
        "the child ended with the code {:#x}, output {:?}",
        outcome.status,
        std::fs::read_to_string(copies.path().join("output")).unwrap_or_default()
    );
    let log = records::standard_error_text(config.path());
    assert!(
        log.contains("panicked at ") && log.contains(MESSAGE),
        "standard error file {log:?}"
    );
}
