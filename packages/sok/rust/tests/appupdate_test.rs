//! The candidate of an application update and the preparation of its release
//! (docs/spec/installation.md#application-update).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};
use soksak_sok::appupdate::{
    AppUpdate, RelaunchOptions, ReplaceOptions, core_update_candidate, relaunch_app, replace_app,
    stage_app_update,
};
use soksak_sok::install::{CoreRelease, Index, RegistryCore, Release, Revoked, RevokedCore};
use soksak_sok::platform::{self, Connection, Platform};

#[path = "support/file_url.rs"]
mod file_url;
use file_url::file_url;
#[path = "support/folder.rs"]
mod folder;

#[path = "support/platform/platform.rs"]
mod platform_support;

use platform_support as application;

use folder::Folder;

/// A checked index that lists the given core versions, each with a release for the key.
fn core_index(key: &str, revoked: &[&str], versions: &[&str]) -> Index {
    let release = || Release {
        url: "file:///releases/x.zip".into(),
        sha256: "a".repeat(64),
    };
    Index {
        format: 1,
        plugins: vec![],
        sidecars: vec![],
        core: Some(RegistryCore {
            versions: versions
                .iter()
                .map(|version| CoreRelease {
                    version: version.to_string(),
                    releases: BTreeMap::from([(key.to_string(), release())]),
                })
                .collect(),
        }),
        packs: vec![],
        revoked: Revoked {
            plugins: vec![],
            sidecars: vec![],
            core: revoked
                .iter()
                .map(|version| RevokedCore {
                    version: version.to_string(),
                    reason: "broken".into(),
                })
                .collect(),
        },
    }
}

/// Whether the platform implements the operations on applications. A test of those operations ends at once with the reason
/// on the standard error when it does not, because a test cannot be skipped at run time.
fn bundles_supported() -> bool {
    let platform = soksak_sok::platform::current().expect("current platform");
    match platform.bundle_version(&std::env::temp_dir()) {
        Err(error) if error.contains("not implemented on ") => {
            eprintln!("skipped: {error}");
            false
        }
        _ => true,
    }
}

/// Whether the platform implements the operations on applications and the wait for the end of a process. A test that waits
/// for the end of a real process ends at once with the reason on the standard error when the platform has no wait. The probe
/// gives pid 0, which no wait blocks on.
fn waits_supported() -> bool {
    if !bundles_supported() {
        return false;
    }
    let platform = soksak_sok::platform::current().expect("current platform");
    match platform.wait_process_end(0) {
        Err(error) if error.contains("not implemented on ") => {
            eprintln!("skipped: {error}");
            false
        }
        _ => true,
    }
}

// contract: app-update.state.selects-the-candidate
#[test]
fn the_candidate_is_the_newest_listed_core_after_the_running_one_with_a_release() {
    const KEY: &str = "darwin-arm64-tauriv2";
    let cases: [(&str, Index, &str, Option<&str>); 6] = [
        (
            "the newest version",
            core_index(KEY, &[], &["0.0.8", "0.0.9", "0.0.10"]),
            "0.0.8",
            Some("0.0.10"),
        ),
        (
            "a revoked version is skipped",
            core_index(KEY, &["0.0.10"], &["0.0.9", "0.0.10"]),
            "0.0.8",
            Some("0.0.9"),
        ),
        (
            "the running version is not an update",
            core_index(KEY, &[], &["0.0.8"]),
            "0.0.8",
            None,
        ),
        (
            "an older version is not an update",
            core_index(KEY, &[], &["0.0.7"]),
            "0.0.8",
            None,
        ),
        (
            "a version without a release for the key is skipped",
            core_index("darwin-arm64-wailsv3", &[], &["0.0.9"]),
            "0.0.8",
            None,
        ),
        (
            "an index without core lists none",
            Index {
                core: None,
                ..core_index(KEY, &[], &[])
            },
            "0.0.8",
            None,
        ),
    ];
    for (name, index, running, want) in cases {
        let got = core_update_candidate(&index, running, KEY);
        assert_eq!(
            got.as_ref().map(|update| update.version.as_str()),
            want,
            "{name}"
        );
    }
    let got = core_update_candidate(&core_index(KEY, &[], &["0.0.9"]), "0.0.8", KEY).unwrap();
    assert_eq!(got.release.url, "file:///releases/x.zip");
}

/// Writes the release of an application of the platform that declares the version; returns its path and sha256.
fn bundle_zip(parent: &Path, version: &str) -> (PathBuf, String) {
    let source = parent.join(format!("source-{version}"));
    let bundle = source.join(application::APPLICATION);
    std::fs::create_dir_all(application::executable_folder(&bundle)).unwrap();
    let declaration = application::declaration(&bundle);
    std::fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    std::fs::write(&declaration, application::version_declaration(version)).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bundle/soksak"),
        application::executable_folder(&bundle).join("sok-tauriv2"),
    )
    .unwrap();
    let zip = parent.join(format!(
        "soksak-{version}-tauriv2.{}",
        application::RELEASE_EXTENSION
    ));
    application::write_release(&source, &zip);
    let sum = format!("{:x}", Sha256::digest(std::fs::read(&zip).unwrap()));
    (zip, sum)
}

fn update(zip: &Path, version: &str, sha256: &str) -> AppUpdate {
    AppUpdate {
        version: version.into(),
        release: Release {
            url: file_url(zip),
            sha256: sha256.into(),
        },
    }
}

// contract: app-update.stage.verifies-and-extracts
#[test]
fn staging_checks_the_hash_extracts_the_bundle_and_checks_its_version() {
    if !bundles_supported() {
        return;
    }
    let _serial = serial();
    let (config, work) = (Folder::new("appupdate"), Folder::new("appupdate"));
    let (zip, sum) = bundle_zip(work.path(), "0.0.9");
    let bundle = stage_app_update(config.path(), &update(&zip, "0.0.9", &sum)).unwrap();
    assert_eq!(
        bundle,
        config
            .path()
            .join("updates/0.0.9")
            .join(application::APPLICATION)
    );
    assert!(
        application::executable_folder(&bundle)
            .join("sok-tauriv2")
            .exists()
    );
    // A staged folder that exists is replaced, so staging twice leaves one bundle.
    std::fs::write(config.path().join("updates/0.0.9/stale"), "x").unwrap();
    stage_app_update(config.path(), &update(&zip, "0.0.9", &sum)).unwrap();
    assert!(!config.path().join("updates/0.0.9/stale").exists());
}

// contract: app-update.stage.rejects-a-wrong-release
#[test]
fn staging_rejects_a_wrong_hash_and_a_wrong_bundle_version() {
    if !bundles_supported() {
        return;
    }
    let _serial = serial();
    let (config, work) = (Folder::new("appupdate"), Folder::new("appupdate"));
    let (zip, sum) = bundle_zip(work.path(), "0.0.9");
    let error =
        stage_app_update(config.path(), &update(&zip, "0.0.9", &"0".repeat(64))).unwrap_err();
    assert!(error.contains(&format!("has sha256 {sum}")), "{error}");
    let (other, other_sum) = bundle_zip(work.path(), "0.0.8");
    let error = stage_app_update(config.path(), &update(&other, "0.0.9", &other_sum)).unwrap_err();
    assert!(error.contains("version is 0.0.8, not 0.0.9"), "{error}");
    assert!(
        !config.path().join("updates/0.0.9").exists(),
        "a rejected release left a staged folder"
    );
    let missing = update(&work.path().join("none.zip"), "0.0.9", &sum);
    assert!(stage_app_update(config.path(), &missing).is_err());
}

/// A folder that is an application of the platform and whose declaration file holds text. The name has no extension; the
/// application form of the platform adds the one it needs.
fn bundle_fixture(parent: &Path, name: &str, text: &str) -> PathBuf {
    let bundle = parent.join(application_name(name));
    let declaration = application::declaration(&bundle);
    std::fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    std::fs::write(declaration, text).unwrap();
    bundle
}

/// The name of an application of the platform: `<name>.app` on macOS and `<name>` on Linux.
fn application_name(name: &str) -> String {
    let suffix = application::APPLICATION
        .strip_prefix("soksak")
        .expect("the application name begins with soksak");
    format!("{name}{suffix}")
}

fn plist_text(bundle: &Path) -> String {
    std::fs::read_to_string(application::declaration(bundle)).unwrap()
}

/// A process that ends when its standard input closes. It has no end of its own in time, so its end is the event of the
/// test; a test that fails before it ends the process closes that input when it drops the child.
fn ending() -> std::process::Child {
    Command::new("cat")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("run cat")
}

/// Closes the input of the process and receives its end.
fn end(process: &mut std::process::Child) {
    drop(process.stdin.take());
    let status = process.wait().expect("the end of the process");
    assert!(status.success(), "the process ended with {status}");
}

// contract: app-update.replace.replaces-the-bundle-after-the-process-ended
#[test]
fn the_bundle_is_replaced_after_the_process_ended_and_the_application_starts() {
    if !waits_supported() {
        return;
    }
    let _serial = serial();
    let parent = Folder::new("appupdate");
    let target = bundle_fixture(parent.path(), "soksak", "old");
    let staged = bundle_fixture(&parent.path().join("updates/0.0.9"), "soksak", "new");
    let mut process = ending();
    let pid = process.id();
    let started = std::sync::Mutex::new(vec![]);
    let (bundle, to) = (staged.clone(), target.clone());
    let replacing = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            replace_app(
                &ReplaceOptions {
                    pid: pid as i32,
                    bundle: bundle.clone(),
                    target: to.clone(),
                    arguments: vec!["--config-dir".into(), "/config".into()],
                },
                &|opened: &Path, arguments: &[String]| {
                    // The application starts after the process ended and the bundle was replaced.
                    assert_eq!(plist_text(opened), "new", "the started bundle");
                    started.lock().unwrap().push(format!(
                        "{} {}",
                        opened.display(),
                        arguments.join(" ")
                    ));
                    Ok(())
                },
            )
        });
        end(&mut process);
        handle.join().unwrap()
    });
    replacing.unwrap();
    assert_eq!(
        *started.lock().unwrap(),
        [format!("{} --config-dir /config", target.display())]
    );
    for gone in [
        PathBuf::from(format!("{}.previous", target.display())),
        PathBuf::from(format!("{}.new", target.display())),
        staged,
    ] {
        assert!(!gone.exists(), "{} is left", gone.display());
    }
}

// contract: app-update.replace.restores-the-bundle-when-the-start-fails
#[test]
fn the_earlier_bundle_starts_again_when_the_new_one_fails_to_start() {
    if !bundles_supported() {
        return;
    }
    let _serial = serial();
    let parent = Folder::new("appupdate");
    let target = bundle_fixture(parent.path(), "soksak", "old");
    let staged = bundle_fixture(parent.path(), "staged", "new");
    // The wait is not the subject of this test, so the platform wait returns at once and the sequence of moves runs on every
    // platform that implements the applications.
    let (_entered, _returned, _registered) = waited_platform();
    let pid = 1234;
    let texts = std::sync::Mutex::new(vec![]);
    let error = replace_app(
        &ReplaceOptions {
            pid,
            bundle: staged,
            target: target.clone(),
            arguments: vec![],
        },
        &|opened: &Path, _: &[String]| {
            let mut texts = texts.lock().unwrap();
            texts.push(plist_text(opened));
            if texts.len() == 1 {
                return Err("the application cannot start".into());
            }
            Ok(())
        },
    )
    .unwrap_err();
    assert!(error.contains("the application cannot start"), "{error}");
    assert_eq!(*texts.lock().unwrap(), ["new", "old"]);
    assert_eq!(plist_text(&target), "old");
}

// contract: app-update.replace.refuses-before-it-changes-anything
#[test]
fn the_replacement_refuses_what_is_not_a_bundle() {
    if !bundles_supported() {
        return;
    }
    let _serial = serial();
    let parent = Folder::new("appupdate");
    let staged = bundle_fixture(parent.path(), "staged", "new");
    let mut process = ending();
    let pid = process.id() as i32;
    let open = |_: &Path, _: &[String]| -> Result<(), String> { panic!("the application started") };
    let plain = parent.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let other = bundle_fixture(parent.path(), "a", "old");
    // The refusal comes before the wait for the running process, so it answers while that process runs.
    for (name, bundle, target) in [
        ("a target that is not a bundle", staged.clone(), plain),
        (
            "a missing bundle",
            parent.path().join(application_name("none")),
            other.clone(),
        ),
        ("the same bundle", staged.clone(), staged.clone()),
    ] {
        let options = ReplaceOptions {
            pid,
            bundle,
            target,
            arguments: vec![],
        };
        assert!(replace_app(&options, &open).is_err(), "{name} was accepted");
    }
    assert_eq!(plist_text(&other), "old");
    end(&mut process);
}

// The update waits for the exit event of the process and has no limit of its own.
// contract: app-update.replace.refuses-before-it-changes-anything
#[test]
fn the_replacement_waits_for_the_exit_without_a_limit() {
    if !waits_supported() {
        return;
    }
    let _serial = serial();
    let parent = Folder::new("appupdate");
    let target = bundle_fixture(parent.path(), "soksak", "old");
    let staged = bundle_fixture(&parent.path().join("updates/0.0.9"), "soksak", "new");
    let mut process = ending();
    let pid = process.id() as i32;
    let starts = std::sync::atomic::AtomicUsize::new(0);
    let replacing = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            replace_app(
                &ReplaceOptions {
                    pid,
                    bundle: staged.clone(),
                    target: target.clone(),
                    arguments: vec![],
                },
                &|_: &Path, _: &[String]| {
                    starts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    Ok(())
                },
            )
        });
        end(&mut process);
        handle.join().unwrap()
    });
    replacing.unwrap();
    assert_eq!(starts.into_inner(), 1, "the application starts once");
}

// contract: app-relaunch.starts-the-same-bundle-in-the-background-after-the-process-ended
#[test]
fn the_relaunch_starts_the_same_bundle_in_the_background_after_the_process_ended() {
    if !waits_supported() {
        return;
    }
    let _serial = serial();
    let parent = Folder::new("appupdate");
    let target = bundle_fixture(parent.path(), "soksak", "same");
    let mut process = ending();
    let pid = process.id();
    let started = std::sync::Mutex::new(vec![]);
    let to = target.clone();
    let relaunching = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            relaunch_app(
                &RelaunchOptions {
                    pid: pid as i32,
                    target: to.clone(),
                    arguments: vec!["--config-dir".into(), "/config".into()],
                },
                &|opened: &Path, arguments: &[String], activate: bool| {
                    started.lock().unwrap().push(format!(
                        "{} {} activate={activate}",
                        opened.display(),
                        arguments.join(" ")
                    ));
                    Ok(())
                },
            )
        });
        end(&mut process);
        handle.join().unwrap()
    });
    relaunching.unwrap();
    assert_eq!(
        *started.lock().unwrap(),
        [format!(
            "{} --config-dir /config activate=false",
            target.display()
        )]
    );
    assert_eq!(plist_text(&target), "same");
}

// contract: app-relaunch.refuses-a-folder-that-is-not-a-bundle-and-waits-for-the-exit
#[test]
fn the_relaunch_refuses_a_folder_that_is_not_a_bundle_and_waits_for_the_exit() {
    if !waits_supported() {
        return;
    }
    let _serial = serial();
    let parent = Folder::new("appupdate");
    let mut process = ending();
    let pid = process.id() as i32;
    let refuse = |_: &Path, _: &[String], _: bool| -> Result<(), String> {
        panic!("the application started")
    };
    let plain = parent.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let options = RelaunchOptions {
        pid,
        target: plain.clone(),
        arguments: vec![],
    };
    assert_eq!(
        relaunch_app(&options, &refuse).unwrap_err(),
        format!(
            "application relaunch: the target {} is not an application bundle",
            plain.display()
        )
    );
    let target = bundle_fixture(parent.path(), "soksak", "same");
    let starts = std::sync::atomic::AtomicUsize::new(0);
    let relaunching = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            relaunch_app(
                &RelaunchOptions {
                    pid,
                    target: target.clone(),
                    arguments: vec![],
                },
                &|_: &Path, _: &[String], _: bool| {
                    starts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    Ok(())
                },
            )
        });
        end(&mut process);
        handle.join().unwrap()
    });
    relaunching.unwrap();
    assert_eq!(starts.into_inner(), 1, "the application starts once");
}

/// The platform of the operating system with a wait for the end of a process that records that it was entered and returned.
struct WaitedPlatform {
    system: Arc<dyn Platform + Send + Sync>,
    wait: fn(i32) -> Result<(), String>,
    entered: Arc<AtomicBool>,
    returned: Arc<AtomicBool>,
}

impl Platform for WaitedPlatform {
    fn process_running(&self, pid: i32) -> Result<(), String> {
        self.system.process_running(pid)
    }
    fn service_process_exists(
        &self,
        pid: u32,
        published: std::time::SystemTime,
    ) -> Result<bool, String> {
        self.system.service_process_exists(pid, published)
    }
    fn endpoint_transport(&self) -> (&'static str, &'static str) {
        self.system.endpoint_transport()
    }
    fn connect(&self, address: &str) -> Result<Box<dyn Connection>, String> {
        self.system.connect(address)
    }
    fn on_interrupt(
        &self,
        interrupted: Box<dyn FnOnce(&'static str) + Send>,
    ) -> Result<(), String> {
        self.system.on_interrupt(interrupted)
    }
    fn config_dir(&self) -> Result<PathBuf, String> {
        self.system.config_dir()
    }
    fn program_file_names(&self, name: &str) -> Result<Vec<String>, String> {
        self.system.program_file_names(name)
    }
    fn program_file(&self, declared: &std::path::Path) -> std::path::PathBuf {
        self.system.program_file(declared)
    }
    fn url_path(&self, path: &std::path::Path) -> Result<String, String> {
        self.system.url_path(path)
    }
    fn local_path(&self, url_path: &str) -> Result<String, String> {
        self.system.local_path(url_path)
    }
    fn program_name(&self, path: &std::path::Path) -> Result<Option<String>, String> {
        self.system.program_name(path)
    }
    fn executable(
        &self,
        path: &std::path::Path,
        metadata: &std::fs::Metadata,
    ) -> Result<bool, String> {
        self.system.executable(path, metadata)
    }
    fn key(&self) -> Result<String, String> {
        self.system.key()
    }
    fn user_path(&self) -> Result<(), String> {
        self.system.user_path()
    }
    fn home_variable(&self) -> &'static str {
        self.system.home_variable()
    }
    fn user_path_variable(&self) -> Option<Box<dyn soksak_sok::platform::UserPathVariable>> {
        self.system.user_path_variable()
    }
    fn user_config_folder(
        &self,
        home: &std::path::Path,
        variables: &std::collections::BTreeMap<String, String>,
    ) -> Result<PathBuf, String> {
        self.system.user_config_folder(home, variables)
    }
    fn open_agent_setup_lock_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        self.system.open_agent_setup_lock_file(path)
    }
    fn create_private_folders(&self, path: &std::path::Path) -> Result<(), String> {
        self.system.create_private_folders(path)
    }
    fn create_symlink(
        &self,
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> std::io::Result<()> {
        self.system.create_symlink(target, link)
    }
    fn owns_folder(&self, path: &std::path::Path) -> Result<bool, String> {
        self.system.owns_folder(path)
    }
    fn set_executable(&self, path: &std::path::Path, executable: bool) -> Result<(), String> {
        self.system.set_executable(path, executable)
    }
    fn close_file(&self, file: std::fs::File, path: &std::path::Path) -> Result<(), String> {
        self.system.close_file(file, path)
    }
    fn extract_bundle(
        &self,
        zip: &std::path::Path,
        folder: &std::path::Path,
    ) -> Result<(), String> {
        self.system.extract_bundle(zip, folder)
    }
    fn bundle_version(&self, bundle: &std::path::Path) -> Result<String, String> {
        self.system.bundle_version(bundle)
    }
    fn is_bundle(&self, path: &std::path::Path) -> Result<bool, String> {
        self.system.is_bundle(path)
    }
    fn executable_bundle(&self, executable: &std::path::Path) -> Result<Option<PathBuf>, String> {
        self.system.executable_bundle(executable)
    }
    fn wait_process_end(&self, pid: i32) -> Result<(), String> {
        self.entered.store(true, Ordering::SeqCst);
        let result = (self.wait)(pid);
        self.returned.store(true, Ordering::SeqCst);
        result
    }
    fn copy_bundle(
        &self,
        source: &std::path::Path,
        destination: &std::path::Path,
    ) -> Result<(), String> {
        self.system.copy_bundle(source, destination)
    }
    fn monotonic_nanos(&self) -> Result<u64, String> {
        self.system.monotonic_nanos()
    }
    fn open_index(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        self.system.open_index(path)
    }
    fn lock_file(&self, file: &std::fs::File) -> Result<(), String> {
        self.system.lock_file(file)
    }
    fn try_lock_file(&self, file: &std::fs::File, path: &std::path::Path) -> Result<bool, String> {
        self.system.try_lock_file(file, path)
    }
    fn same_file(&self, file: &std::fs::File, path: &std::path::Path) -> Result<bool, String> {
        self.system.same_file(file, path)
    }
    fn prepare_log_directory(&self, path: &std::path::Path) -> Result<(), String> {
        self.system.prepare_log_directory(path)
    }
    fn create_log_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        self.system.create_log_file(path)
    }
    fn append_log_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        self.system.append_log_file(path)
    }
    fn create_replacement_file(
        &self,
        path: &std::path::Path,
    ) -> Result<(std::fs::File, std::path::PathBuf), String> {
        self.system.create_replacement_file(path)
    }
    fn replace_file(&self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        self.system.replace_file(from, to)
    }
    fn open_shared_file(&self, path: &std::path::Path) -> std::io::Result<std::fs::File> {
        self.system.open_shared_file(path)
    }
    fn open_process_lock_file(&self, path: &std::path::Path) -> Result<std::fs::File, String> {
        self.system.open_process_lock_file(path)
    }
    fn open_application(
        &self,
        bundle: &std::path::Path,
        arguments: &[String],
        activate: bool,
    ) -> Result<(), String> {
        self.system.open_application(bundle, arguments, activate)
    }
    fn read_only_volume(&self, path: &std::path::Path) -> Result<bool, String> {
        self.system.read_only_volume(path)
    }
    fn registrable_sok(&self, sok: &std::path::Path) -> Result<bool, String> {
        self.system.registrable_sok(sok)
    }
    fn exec(&self, program: &std::path::Path, arguments: &[String]) -> String {
        self.system.exec(program, arguments)
    }
    fn hook_entry(
        &self,
        agent: soksak_sok::platform::HookAgent,
        line: &str,
    ) -> Vec<(&'static str, String)> {
        self.system.hook_entry(agent, line)
    }
}

/// Registers a WaitedPlatform whose wait returns at once, and returns whether the wait was entered and returned. The
/// registration ends with the returned guard.
fn waited_platform() -> (Arc<AtomicBool>, Arc<AtomicBool>, Registered) {
    let (entered, returned) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let system = platform::current().unwrap();
    platform::register(Some(Arc::new(WaitedPlatform {
        system,
        wait: |_| Ok(()),
        entered: Arc::clone(&entered),
        returned: Arc::clone(&returned),
    })));
    (entered, returned, Registered)
}

/// The tests of this file run one at a time, because the registration of waited_platform holds for the whole process.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let serial = SERIAL.lock();
    // default: a poisoned lock is a test that failed and holds no state.
    serial.unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Ends the registration of waited_platform.
struct Registered;

impl Drop for Registered {
    fn drop(&mut self) {
        platform::register(None);
    }
}

// The update and the relaunch give the platform wait only the PID, so they take no time limit. The start of the application
// checks that the wait of the platform was entered and returned, so an operation that does not wait fails at its start.
// contract: app-update.replace.refuses-before-it-changes-anything
// contract: app-relaunch.refuses-a-folder-that-is-not-a-bundle-and-waits-for-the-exit
#[test]
fn the_update_and_the_relaunch_wait_for_the_end_of_the_wait_of_the_platform() {
    if !bundles_supported() {
        return;
    }
    let _serial = serial();
    for operation in ["update", "relaunch"] {
        let parent = Folder::new("appupdate");
        let target = bundle_fixture(parent.path(), "soksak", "old");
        let staged = bundle_fixture(&parent.path().join("updates/0.0.9"), "soksak", "new");
        let (entered, returned, _registered) = waited_platform();
        let starts = std::sync::atomic::AtomicUsize::new(0);
        let check = || {
            starts.fetch_add(1, Ordering::SeqCst);
            assert!(
                entered.load(Ordering::SeqCst) && returned.load(Ordering::SeqCst),
                "{operation}: the application started before the wait of the platform (entered {}, returned {})",
                entered.load(Ordering::SeqCst),
                returned.load(Ordering::SeqCst)
            );
        };
        if operation == "update" {
            replace_app(
                &ReplaceOptions {
                    pid: 1234,
                    bundle: staged,
                    target,
                    arguments: vec![],
                },
                &|_: &Path, _: &[String]| {
                    check();
                    Ok(())
                },
            )
            .unwrap();
        } else {
            relaunch_app(
                &RelaunchOptions {
                    pid: 1234,
                    target,
                    arguments: vec![],
                },
                &|_: &Path, _: &[String], _: bool| {
                    check();
                    Ok(())
                },
            )
            .unwrap();
        }
        assert_eq!(
            starts.into_inner(),
            1,
            "{operation}: the application starts once"
        );
    }
}
