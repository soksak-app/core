//! The registration of the activity observers at the start of a host (docs/spec/logging.md#policy). The observers belong to the
//! process and are installed once, so this file holds one test: its process installs them only through the start below. The
//! native library of Linux installs them on the thread that runs the default GLib main context, so the main thread of the process
//! runs the main loop of the system as a host runs it, and the start runs on another thread (`harness = false` in Cargo.toml).

use soksak_host_test_support::folder;
use soksak_host_test_support::main_thread;
use soksak_host_test_support::platform::host_start;

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::Value;
use soksak_host::event_log;

fn main() {
    main_thread::run(&[(
        "the_activity_observers_register_under_the_policy_of_the_host_start",
        || host_start::run(the_activity_observers_register_under_the_policy_of_the_host_start),
    )]);
}

// contract: log.native.activity-observers-register-under-the-policy
// The start of a host installs the activity observers after it applied the policy file, so a policy that stores the class
// lifecycle at the level info stores the registration of each activity observer that the platform declares.
fn the_activity_observers_register_under_the_policy_of_the_host_start() -> Result<(), String> {
    let directory = folder::Folder::new();
    std::fs::write(
        directory.path().join("log-policy.json"),
        r#"{"schema":1,"classes":{"lifecycle":"info","input":"error","call":"error","io":"error","frame":"error"}}"#,
    )
    .map_err(|error| format!("write the policy file: {error}"))?;
    let log = Arc::new(event_log::start_host(directory.path())?);
    // The start attaches the writer to the records of the host before the policy, so the records that the platform code of a system
    // without a native library (Windows) stores are written to the log, as the records of the native ring are on the other systems.
    soksak_host::event_record::use_host_event_log(Some(Arc::clone(&log)));
    let _watch = event_log::start_host_log_policy(&log, None)?;
    log.flush()?;
    let text = std::fs::read_to_string(log.path())
        .map_err(|error| format!("read {}: {error}", log.path().display()))?;
    let mut registered = BTreeSet::new();
    let mut failed = Vec::new();
    for line in text.lines() {
        let event: Value = serde_json::from_str(line)
            .map_err(|error| format!("{}: line {line}: {error}", log.path().display()))?;
        if event["event"] == "native.observe.registered"
            && let Some(source) = event["fields"]["source"].as_str()
        {
            registered.insert(source.to_string());
        }
        if event["event"] == "native.observe.failed" {
            failed.push(event["fields"].to_string());
        }
    }
    let missing: Vec<&str> = host_start::ACTIVITY_SOURCES
        .iter()
        .copied()
        .filter(|source| !registered.contains(*source))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "the log holds no native.observe.registered of {missing:?} under a policy that stores it; registered {registered:?}; failed {failed:?}"
        ));
    }
    // A registration that the system refused stores native.observe.failed, so a start that the log shows without one installed
    // every observer.
    if !failed.is_empty() {
        return Err(format!(
            "the start stored native.observe.failed: {failed:?}"
        ));
    }
    Ok(())
}
