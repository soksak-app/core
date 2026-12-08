//! The host stages the candidate of an application update and no other version
//! (docs/spec/installation.md#application-update).

use soksak_host_test_support::child;
use soksak_host_test_support::folder;

use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use soksak_host_test_support::platform::application;
use soksak_host_test_support::records;

use soksak_host::app_update::{prepare_start, read_state, stage, start_update};
use soksak_sok::fetch::Fetcher;
use soksak_sok::install::CORE_HOSTS;
use soksak_sok::plugins::use_registry;

/// The file that the system starts for the program path: the path itself on macOS and Linux, and the path with `.exe` on
/// Windows.
fn program_file(path: &Path) -> PathBuf {
    soksak_sok::platform::current().unwrap().program_file(path)
}

/// Writes the release of an application of the platform of version 0.0.9, a registry index that lists it for the key and a
/// configuration folder that uses the index; returns the configuration folder.
fn update_registry(work: &Path, key: &str) -> PathBuf {
    let source = work.join("source");
    let bundle = source.join(application::APPLICATION);
    std::fs::create_dir_all(application::executable_folder(&bundle)).unwrap();
    let declaration = application::declaration(&bundle);
    std::fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    std::fs::write(&declaration, application::version_declaration("0.0.9")).unwrap();
    // The executable of the application is the sidecar fixture program, read through a link to it.
    let fixture = folder::Folder::new();
    folder::install_fixture(fixture.path(), "soksak", "exit 0\n");
    let program = std::fs::read(program_file(&fixture.path().join("soksak"))).unwrap();
    std::fs::write(
        program_file(
            &application::executable_folder(&bundle).join(format!("sok-{}", CORE_HOSTS[0])),
        ),
        program,
    )
    .unwrap();
    let zip = application::write_release(&source, &work.join(format!("soksak-0.0.9-{key}")));
    let sum = format!("{:x}", Sha256::digest(std::fs::read(&zip).unwrap()));
    let index = format!(
        r#"{{"format": 4, "plugins": [], "sidecars": [], "core": {{"versions": [{{"version": "0.0.9", "releases": {{"{key}": {{"url": "file://{}", "sha256": "{sum}"}}}}}}]}}, "packs": [], "revoked": {{"plugins": [], "sidecars": []}}}}"#,
        // The path of the file: URL of the release, which on Windows starts with / before its drive letter.
        soksak_sok::platform::current()
            .unwrap()
            .url_path(&zip)
            .unwrap()
    );
    let index_path = work.join("index.json");
    std::fs::write(&index_path, index).unwrap();
    let config = work.join("config");
    std::fs::create_dir_all(&config).unwrap();
    use_registry(&config, index_path.to_str().unwrap(), &Fetcher::default()).unwrap();
    config
}

/// Creates the application folder at the path with the declaration of version 0.0.9 and returns the path.
fn application_fixture(path: &Path) -> PathBuf {
    let declaration = application::declaration(path);
    std::fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    std::fs::create_dir_all(application::executable_folder(path)).unwrap();
    std::fs::write(declaration, application::version_declaration("0.0.9")).unwrap();
    path.to_path_buf()
}

// contract: app-update.host.stages-only-the-candidate
#[test]
fn the_host_stages_the_candidate_and_no_other_version() {
    let key = format!(
        "{}-{}",
        soksak_sok::current_platform().unwrap(),
        CORE_HOSTS[0]
    );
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
    assert_eq!(
        bundle,
        config.join("updates/0.0.9").join(application::APPLICATION)
    );
    // The running version has no candidate, so nothing is staged for it.
    let error = stage(&config, "0.0.9", &key, "0.0.9").unwrap_err();
    assert!(error.contains("0.0.9 is not the candidate"), "{error}");
}

// contract: app-update.apply.starts-sok-from-a-copy-and-checks-the-bundle
#[test]
fn the_update_starts_sok_from_a_copy_beside_the_updates_and_checks_the_staged_bundle() {
    let config = folder::Folder::new();
    let running_parent = folder::Folder::new();
    let running = application_fixture(&running_parent.path().join(application::APPLICATION));
    let executable = application::executable_folder(&running).join("sok-fixture");
    folder::install_fixture(&application::executable_folder(&running), "sok", "exit 0\n");
    let staged = application_fixture(
        &config
            .path()
            .join("updates/0.0.9")
            .join(application::APPLICATION),
    );
    let arguments = vec![
        "--config-dir".to_string(),
        config.path().display().to_string(),
    ];
    let command = prepare_start(config.path(), &executable, &staged, 4321, &arguments).unwrap();
    let copied = program_file(&config.path().join("updates").join("sok"));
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
    // The platform of sok judges whether the system runs the copy as a program: by its execute bits on macOS and Linux, and by
    // its extension on Windows, which keeps no execute bits.
    assert!(
        soksak_sok::platform::current()
            .unwrap()
            .executable(&copied, &std::fs::metadata(&copied).unwrap())
            .unwrap(),
        "the copy of sok is not executable"
    );
    // An application outside the updates folder, a staged folder that is no application and an executable outside an
    // application are refused.
    let other = application_fixture(&running_parent.path().join(application::OTHER_APPLICATION));
    let outside = running_parent.path().join("sok-fixture");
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
        let running = application_fixture(&config.join("running").join(application::APPLICATION));
        let executable = application::executable_folder(&running).join("sok-fixture");
        folder::install_fixture(
            &application::executable_folder(&running),
            "sok",
            "stderr sok: the bundle is not an application bundle\nexit 1\n",
        );
        let staged =
            application_fixture(&config.join("updates/0.0.9").join(application::APPLICATION));
        // The update runs a copy of sok in the updates folder, so the copy of the fixture program reads its control file there.
        std::fs::copy(
            application::executable_folder(&running).join("control"),
            config.join("updates/control"),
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
    let key = format!(
        "{}-{}",
        soksak_sok::current_platform().unwrap(),
        CORE_HOSTS[0]
    );
    let work = folder::Folder::new();
    let config = update_registry(work.path(), &key);
    assert!(stage(&config, "0.0.8", &key, "0.0.9").is_ok());
    // A running application whose location the platform cannot read fails before sok is copied.
    let missing = work.path().join("missing").join(application::APPLICATION);
    let executable = application::executable_folder(&missing).join("sok-fixture");
    let staged = config.join("updates/0.0.9").join(application::APPLICATION);
    let error = prepare_start(&config, &executable, &staged, 4321, &[]).unwrap_err();
    let want = application::unreadable_location_error(&missing, &executable);
    assert!(
        error.starts_with(&want),
        "{error:?} does not begin with {want:?}"
    );
    assert!(
        !program_file(&config.join("updates").join("sok")).exists(),
        "the failed apply copied sok"
    );
}
