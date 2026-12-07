//! The checks of a logged run: the configuration directory and the standard error that the run records, and the end of the event
//! file of a run, which reports a failure of the writer once: the entrance that ends the file gets the failed flush, and every
//! later entrance gets nothing to report.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::*;
use crate::event_log::lock_test::folder::Folder;

fn arguments(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

fn options(config_dir_variable: Option<&str>) -> Options<'_> {
    Options {
        identifier: "com.soksak.test",
        core_version: crate::version::CORE_VERSION,
        config_dir_variable,
    }
}

// The configuration directory of a run is the value of --config-dir before an argument --, and otherwise the directory that
// SOKSAK_CONFIG_DIR names.
// contract: cli.run.targets-the-configuration-directory-of-its-arguments
#[test]
fn the_run_targets_the_configuration_directory_of_its_arguments() {
    let cases: [(&[&str], &str); 4] = [
        (&["plugin", "list", "--config-dir", "/a"], "/a"),
        (&["--config-dir=/b", "plugin", "list"], "/b"),
        (&["plugin", "--", "--config-dir", "/c"], "/env/config"),
        (&["plugin", "list", "--config-dir"], "/env/config"),
    ];
    for (args, want) in cases {
        assert_eq!(
            target_config_dir(&arguments(args), &options(Some("/env/config")))
                .expect("configuration directory"),
            std::path::PathBuf::from(want),
            "{args:?}"
        );
    }
}

// The standard error of a command passes to its stream whole, and the record keeps its first line.
// contract: cli.run.keeps-the-first-line-of-the-standard-error
#[test]
fn the_first_line_of_the_standard_error_is_kept() {
    let mut stream = Vec::new();
    let mut captured = FirstLine {
        stream: &mut stream,
        text: Vec::new(),
        ended: false,
    };
    for part in ["sok: the window ", "is gone\nusage: sok", " <command>\n"] {
        captured.write_all(part.as_bytes()).expect("write");
    }
    assert_eq!(captured.text, b"sok: the window is gone");
    assert_eq!(stream, b"sok: the window is gone\nusage: sok <command>\n");
}

// The sok of the application of SOKSAK_CONFIG_DIR is the sok beside the executable of its endpoint.json: none without
// endpoint.json or without a sok in that folder, and an error for an endpoint.json without an executable.
// contract: cli.run.application-sok-is-beside-the-endpoint-executable
#[test]
fn the_application_sok_is_the_sok_beside_the_executable_of_the_endpoint() {
    let config_folder = tempfile::tempdir().expect("temporary folder");
    let config = config_folder.path().display().to_string();
    let args = arguments(&["plugin", "list"]);
    assert!(
        application_sok(&args, &options(Some(&config)))
            .expect("no endpoint.json")
            .is_none()
    );
    let file = config_folder.path().join("endpoint.json");
    std::fs::write(&file, r#"{"transport":"unix"}"#).expect("endpoint.json");
    assert_eq!(
        application_sok(&args, &options(Some(&config))).expect_err("no executable"),
        format!("{} has no executable", file.display())
    );
    let bin_folder = tempfile::tempdir().expect("temporary folder");
    let bin = std::fs::canonicalize(bin_folder.path()).expect("canonical folder");
    std::fs::write(
        &file,
        serde_json::json!({"executable": bin.join("soksak")}).to_string(),
    )
    .expect("endpoint.json");
    assert!(
        application_sok(&args, &options(Some(&config)))
            .expect("no sok")
            .is_none()
    );
    std::fs::write(bin.join("sok"), "#!/bin/sh\n").expect("sok");
    let (from, to, target) = application_sok(&args, &options(Some(&config)))
        .expect("application sok")
        .expect("another sok");
    assert_eq!(to, bin.join("sok"));
    assert_eq!(target, std::path::PathBuf::from(&config));
    assert_ne!(from, to);
    let given = arguments(&["plugin", "list", "--config-dir", &config]);
    assert!(
        application_sok(&given, &options(Some(&config)))
            .expect("--config-dir")
            .is_none(),
        "a directory of --config-dir hands nothing to another sok"
    );
}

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
