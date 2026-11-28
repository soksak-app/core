//! A failure of a setup step ends the process with its message and the status 1 instead of aborting it
//! (docs/spec/hosts.md#process-lifecycle). A failure that setup returns to the launch callback of the event loop makes that
//! callback panic, which aborts the process and shows the crash dialog of the system instead of the message.

use serde_json::json;
use soksak_host::startup::exit_on_failure_with;

// contract: startup.failure.exits-with-its-message
#[test]
fn a_failed_setup_step_writes_its_message_and_exits_with_status_one() {
    let mut written = vec![];
    let mut statuses = vec![];
    let mut records = vec![];
    let result = exit_on_failure_with(
        "setup",
        Err("installed plugins: plugins/installed.json browser: unknown field package".into()),
        |text| written.push(text.to_string()),
        |fields| records.push(fields),
        |status| statuses.push(status),
    );
    assert_eq!(
        written,
        ["installed plugins: plugins/installed.json browser: unknown field package"]
    );
    assert_eq!(statuses, [1]);
    // The exit function of a test returns, so the failure is still the result.
    assert!(result.is_err());
}

// contract: startup.failure.exits-with-its-message
#[test]
fn a_setup_step_that_succeeds_writes_nothing_and_does_not_exit() {
    let mut written = vec![];
    let mut statuses = vec![];
    let mut records = vec![];
    let result = exit_on_failure_with(
        "system notifications",
        Ok(()),
        |text| written.push(text.to_string()),
        |fields| records.push(fields),
        |status| statuses.push(status),
    );
    assert!(written.is_empty() && statuses.is_empty());
    assert!(result.is_ok());
}

// The record fields below are the fields of the cause startup-failure in log.closed. The cause itself is set by the emit call of
// exit_on_failure, which this exit function does not replace, so the test does not check the cause name.
// contract: startup.failure.names-step-and-error, log.closed.startup-failure-source
#[test]
fn a_failed_setup_step_records_its_step_and_error_as_the_cause_of_its_exit() {
    let mut written = vec![];
    let mut records = vec![];
    let mut statuses = vec![];
    let _ = exit_on_failure_with(
        "system notifications",
        Err("system notifications: system notifications require the process to run from an application bundle".into()),
        |text| written.push(text.to_string()),
        |fields| records.push(fields),
        |status| statuses.push(status),
    );
    assert_eq!(
        written,
        [
            "system notifications: system notifications require the process to run from an application bundle"
        ]
    );
    assert_eq!(
        records,
        [json!({
            "source": "host",
            "request": "startup-failure",
            "step": "system notifications",
            "error": "system notifications: system notifications require the process to run from an application bundle",
        })
        .as_object()
        .unwrap()
        .clone()]
    );
    assert_eq!(statuses, [1]);
}
