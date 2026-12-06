//! The host stages the candidate of an application update and no other version
//! (docs/spec/installation.md#application-update).

use soksak_host_test_support::child;
use soksak_host_test_support::folder;

use std::path::{Path, PathBuf};
use std::process::Command;

use soksak_host_test_support::records;

use soksak_host::app_update::{prepare_start, read_state, stage, start_update};
use soksak_sok::fetch::Fetcher;
use soksak_sok::install::CORE_HOSTS;
use soksak_sok::plugins::use_registry;

/// Writes the zip of a bundle of version 0.0.9, a registry index that lists it for the key and a configuration folder
/// that uses the index; returns the configuration folder.
fn update_registry(work: &Path, key: &str) -> PathBuf {
    let contents = work.join("soksak.app/Contents");
    std::fs::create_dir_all(contents.join("MacOS")).unwrap();
    std::fs::write(
        contents.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>0.0.9</string></dict></plist>"#,
    )
    .unwrap();
    // The executable of the bundle is the sidecar fixture program, read through a link to it.
    let fixture = folder::Folder::new();
    folder::install_fixture(fixture.path(), "soksak", "exit 0\n");
    let program = std::fs::read(fixture.path().join("soksak")).unwrap();
    std::fs::write(contents.join("MacOS/soksak"), program).unwrap();
    let zip = work.join(format!("soksak-0.0.9-{key}.zip"));
    let status = Command::new("ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(work.join("soksak.app"))
        .arg(&zip)
        .status()
        .expect("run ditto");
    assert!(status.success());
    let output = Command::new("shasum")
        .args(["-a", "256"])
        .arg(&zip)
        .output()
        .expect("run shasum");
    let sum = String::from_utf8(output.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let index = format!(
        r#"{{"format": 4, "plugins": [], "sidecars": [], "core": {{"versions": [{{"version": "0.0.9", "releases": {{"{key}": {{"url": "file://{}", "sha256": "{sum}"}}}}}}]}}, "packs": [], "revoked": {{"plugins": [], "sidecars": []}}}}"#,
        zip.display()
    );
    let index_path = work.join("index.json");
    std::fs::write(&index_path, index).unwrap();
    let config = work.join("config");
    std::fs::create_dir_all(&config).unwrap();
    use_registry(&config, index_path.to_str().unwrap(), &Fetcher::default()).unwrap();
    config
}

// contract: app-update.host.stages-only-the-candidate
#[test]
fn the_host_stages_the_candidate_and_no_other_version() {
    let key = format!("darwin-arm64-{}", CORE_HOSTS[0]);
    let work = folder::Folder::new();
    let config = update_registry(work.path(), &key);
    let state = read_state(&config, "0.0.8", &key).unwrap();
    assert_eq!(state.version, "0.0.8");
    assert_eq!(
        state
            .available
            .as_ref()
            .map(|update| update.version.as_str()),
        Some("0.0.9")
    );
    let error = stage(&config, "0.0.8", &key, "0.0.10").unwrap_err();
    assert!(error.contains("0.0.10 is not the candidate"), "{error}");
    let bundle = stage(&config, "0.0.8", &key, "0.0.9").unwrap();
    assert_eq!(bundle, config.join("updates/0.0.9/soksak.app"));
    // The running version has no candidate, so nothing is staged for it.
    let error = stage(&config, "0.0.9", &key, "0.0.9").unwrap_err();
    assert!(error.contains("0.0.9 is not the candidate"), "{error}");
}

// contract: app-update.apply.starts-sok-from-a-copy-and-checks-the-bundle
#[test]
fn the_update_starts_sok_from_a_copy_beside_the_updates_and_checks_the_staged_bundle() {
    let config = folder::Folder::new();
    let running_parent = folder::Folder::new();
    let running = running_parent.path().join("soksak.app");
    std::fs::create_dir_all(running.join("Contents/MacOS")).unwrap();
    let executable = running.join("Contents/MacOS/soksak-fixture");
    folder::install_fixture(&running.join("Contents/MacOS"), "sok", "exit 0\n");
    let staged = config.path().join("updates/0.0.9/soksak.app");
    std::fs::create_dir_all(staged.join("Contents")).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update/Info.plist"),
        staged.join("Contents/Info.plist"),
    )
    .unwrap();
    let arguments = vec![
        "--config-dir".to_string(),
        config.path().display().to_string(),
    ];
    let command = prepare_start(config.path(), &executable, &staged, 4321, &arguments).unwrap();
    let copied = config.path().join("updates/sok");
    assert_eq!(command.get_program(), copied.as_os_str());
    let got: Vec<String> = command
        .get_args()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let want: Vec<String> = [
        "app",
        "update",
        "--wait",
        "4321",
        "--bundle",
        &staged.display().to_string(),
        "--target",
        &running.display().to_string(),
        "--",
        "--config-dir",
        &config.path().display().to_string(),
    ]
    .iter()
    .map(|argument| argument.to_string())
    .collect();
    assert_eq!(got, want);
    use std::os::unix::fs::PermissionsExt;
    assert_ne!(
        std::fs::metadata(&copied).unwrap().permissions().mode() & 0o111,
        0,
        "the copy of sok is not executable"
    );
    // A bundle outside the updates folder, a bundle without Info.plist and an application outside a bundle are refused.
    let other = running_parent.path().join("other.app");
    let outside = running_parent.path().join("soksak-fixture");
    let cases: [(&str, &Path, &Path); 3] = [
        ("a bundle outside updates", &executable, &other),
        (
            "a staged folder that is not a bundle",
            &executable,
            &config.path().join("updates/0.0.9"),
        ),
        ("an application outside a bundle", &outside, &staged),
    ];
    for (name, executable, bundle) in cases {
        assert!(
            prepare_start(config.path(), executable, bundle, 4321, &[]).is_err(),
            "{name} was accepted"
        );
    }
}

// contract: app-update.state.no-registry-offers-no-candidate
#[test]
fn a_directory_without_a_registry_offers_no_candidate_and_an_info_record() {
    // The writer of the records belongs to the process, so the read runs in a child process.
    if let Some(config) = std::env::var_os("SOKSAK_UPDATE_STATE_CHILD") {
        let config = PathBuf::from(config);
        soksak_host::application_log::start_standard_error(&config, "check").unwrap();
        let writer = records::start_writer(&config);
        let key = format!("darwin-arm64-{}", CORE_HOSTS[0]);
        let state = read_state(&config, "0.0.8", &key).expect("a directory without a registry");
        assert_eq!(state.version, "0.0.8");
        assert!(state.available.is_none(), "a candidate without a registry");
        writer.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_directory_without_a_registry_offers_no_candidate_and_an_info_record",
            "--nocapture",
        ])
        .env("SOKSAK_UPDATE_STATE_CHILD", config.path())
        .output()
        .unwrap();
    child::require_success(&output, config.path());
    let records: Vec<serde_json::Value> =
        records::read_events(&records::event_log_path(config.path()))
            .into_iter()
            .filter(|event| event["fields"]["where"] == "application update")
            .collect();
    assert_eq!(
        records.len(),
        1,
        "the records of the application update {records:?}"
    );
    assert_eq!(records[0]["event"], "host.record.info");
    assert_eq!(records[0]["level"], "info");
    assert_eq!(records[0]["fields"]["text"], "no registry is configured");
}

// contract: app-update.apply.records-the-detached-command
#[test]
fn the_detached_update_command_keeps_its_errors_and_is_recorded_when_it_starts() {
    // The standard error and the writer of the records belong to the process, so the scenario runs in a child process.
    if let Some(config) = std::env::var_os("SOKSAK_UPDATE_CHILD") {
        let config = PathBuf::from(config);
        let running = config.join("running/soksak.app");
        std::fs::create_dir_all(running.join("Contents/MacOS")).unwrap();
        let executable = running.join("Contents/MacOS/soksak-fixture");
        folder::install_fixture(
            &running.join("Contents/MacOS"),
            "sok",
            "stderr sok: the bundle is not an application bundle\nexit 1\n",
        );
        let staged = config.join("updates/0.0.9/soksak.app");
        std::fs::create_dir_all(staged.join("Contents")).unwrap();
        // The update runs a copy of sok in the updates folder, so the copy of the fixture program reads its control file there.
        std::fs::copy(
            running.join("Contents/MacOS/control"),
            config.join("updates/control"),
        )
        .unwrap();
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update/Info.plist"),
            staged.join("Contents/Info.plist"),
        )
        .unwrap();
        soksak_host::application_log::start_standard_error(&config, "check").unwrap();
        let writer = records::start_writer(&config);
        let mut command = prepare_start(&config, &executable, &staged, 4321, &[]).unwrap();
        let mut child = start_update(&mut command).unwrap();
        child.wait().unwrap();
        let mut missing = Command::new(config.join("missing-sok"));
        let error = start_update(&mut missing).unwrap_err();
        assert!(error.contains("missing-sok"), "{error}");
        writer.flush().unwrap();
        std::fs::write(config.join("child-pid"), child.id().to_string()).unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "the_detached_update_command_keeps_its_errors_and_is_recorded_when_it_starts",
            "--nocapture",
        ])
        .env("SOKSAK_UPDATE_CHILD", config.path())
        .output()
        .unwrap();
    child::require_success(&output, config.path());
    // The boot of the child names the file, so the folder is searched for the only standard error file.
    let files: Vec<PathBuf> = std::fs::read_dir(config.path().join("logs"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "stderr")
        })
        .collect();
    assert_eq!(files.len(), 1, "standard error files {files:?}");
    let standard_error = std::fs::read_to_string(&files[0]).unwrap();
    assert!(
        standard_error.contains("sok: the bundle is not an application bundle"),
        "the standard error file of the host holds {standard_error:?}"
    );
    let pid: u64 = std::fs::read_to_string(config.path().join("child-pid"))
        .unwrap()
        .parse()
        .unwrap();
    let started: Vec<serde_json::Value> =
        records::read_events(&records::event_log_path(config.path()))
            .into_iter()
            .filter(|event| event["event"] == "host.update.start")
            .collect();
    assert_eq!(started.len(), 1, "host.update.start events {started:?}");
    assert_eq!(started[0]["fields"]["pid"].as_u64(), Some(pid));
    let line = started[0]["fields"]["command"].as_str().unwrap();
    assert!(
        line.contains("app update --wait 4321 --bundle"),
        "the command line is {line:?}"
    );
}

// contract: app-update.apply.targets-the-original-bundle
#[test]
fn the_update_fails_without_the_original_bundle_before_it_copies_sok() {
    let key = format!("darwin-arm64-{}", CORE_HOSTS[0]);
    let work = folder::Folder::new();
    let config = update_registry(work.path(), &key);
    assert!(stage(&config, "0.0.8", &key, "0.0.9").is_ok());
    // A running bundle whose location the platform cannot read fails before sok is copied.
    let missing = work.path().join("missing/soksak.app");
    let staged = config.join("updates/0.0.9/soksak.app");
    let error = prepare_start(
        &config,
        &missing.join("Contents/MacOS/soksak"),
        &staged,
        4321,
        &[],
    )
    .unwrap_err();
    let want = format!(
        "application update: {}: cannot read the original location of the bundle: SecTranslocateIsTranslocatedURL: ",
        missing.display()
    );
    assert!(
        error.starts_with(&want),
        "{error:?} does not begin with {want:?}"
    );
    assert!(
        !config.join("updates/sok").exists(),
        "the failed apply copied sok"
    );
}
