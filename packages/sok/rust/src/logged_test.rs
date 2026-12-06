//! Checks that the end of the event file of a run reports a failure of the writer once: the entrance that ends the file gets
//! the failed flush, and every later entrance gets nothing to report.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::{Record, start_tool_event_log};
use crate::event_log::lock_test::folder::Folder;

// contract: cli.log.an-interrupt-and-the-end-of-the-command-close-the-record-once
#[test]
fn a_writer_that_ended_before_the_run_is_reported_once() {
    let config = Folder::new("log");
    let log = Arc::new(start_tool_event_log(config.path()).unwrap());
    // The writer ends before the run ends, which is a failure of the writer.
    log.close();
    let record = Record {
        log,
        args: vec!["status".into()],
        started: Instant::now(),
        recorded: Mutex::new(false),
        ended: Mutex::new(false),
    };
    match record.end(|| {}) {
        Some(Err(error)) => assert!(
            error.starts_with("the event writer did not take the flush request"),
            "the end failed with {error:?}"
        ),
        other => panic!("the first end returned {other:?}, want the failed flush"),
    }
    assert_eq!(
        record.end(|| {}),
        None,
        "a second end reported the flush again"
    );
}
