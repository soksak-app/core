//! The failure of a setup step of the host (docs/spec/hosts.md#process-lifecycle). A failure that setup returns to tao reaches
//! the launch callback of the event loop, which cannot unwind: it panics there and aborts the process, so the system shows its
//! crash dialog and the message of the failure is lost. A failure ends the process with its message and the status 1, as the
//! failures before the first window do.

use crate::event_record::{QuitSource, startup_failure_source};

type Failure = Box<dyn std::error::Error>;

/// Passes a successful result on. For a failure it writes the error text through `write`, stores the cause `startup-failure` through
/// `record` with the source of the failure (the step and the error text), and ends the process through `exit` with the status 1; the exit function of a test
/// returns, so the failure is returned then.
pub fn exit_on_failure_with(
    step: &str,
    result: Result<(), Failure>,
    mut write: impl FnMut(&str),
    mut record: impl FnMut(QuitSource),
    exit: impl FnOnce(i32),
) -> Result<(), Failure> {
    if let Err(error) = &result {
        let error = error.to_string();
        write(&error);
        record(startup_failure_source(step, &error));
        exit(1);
    }
    result
}

/// The setup result of the host: a failure writes `startup: <error>` to the standard error, stores it in the application log
/// and the cause `startup-failure` in the event log, then ends the process with the status 1.
pub fn exit_on_failure(step: &str, result: Result<(), Failure>) -> Result<(), Failure> {
    exit_on_failure_with(
        step,
        result,
        |text| {
            eprintln!("startup: {text}");
            crate::application_log::log_error("startup", text);
        },
        |fields| crate::event_record::emit_closed("startup-failure", fields),
        |status| {
            // The record of the failure is stored before the process ends.
            if let Err(error) = crate::event_record::flush_records() {
                eprintln!(
                    "event writer: the record of the startup failure was not stored: {error}"
                );
            }
            std::process::exit(status)
        },
    )
}
