use super::*;

use std::path::PathBuf;

use crate::platform::{Connection, Platform};

// The platform key is the operating system and the architecture of the running sok.
// contract: cli.output.platform-key-is-the-system-and-the-architecture
#[test]
fn the_current_platform_is_the_operating_system_and_the_architecture() {
    let key = current_platform().expect("platform key");
    let (system, architecture) = key
        .split_once('-')
        .unwrap_or_else(|| panic!("current_platform() = {key:?}, want <system>-<architecture>"));
    assert!(
        !system.is_empty() && !architecture.is_empty() && !architecture.contains('-'),
        "current_platform() = {key:?}, want <system>-<architecture>"
    );
}

// A replacement writes the whole file and leaves no temporary file in the folder.
// contract: cli.output.replacement-writes-the-whole-file
#[test]
fn a_replacement_writes_the_whole_file_and_leaves_no_temporary_file() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("state.json");
    std::fs::write(&path, r#"{"old":true}"#).expect("old file");
    replace_file(&path, br#"{"new":true}"#).expect("replacement");
    assert_eq!(
        std::fs::read_to_string(&path).expect("replaced file"),
        r#"{"new":true}"#
    );
    // The mode of the replaced file is the mode that a replacement keeps, as for a shell profile.
    let mode = std::fs::metadata(&path)
        .expect("replaced file")
        .permissions();
    replace_file_mode(&path, b"#!/bin/sh\n", mode).expect("replacement with a mode");
    let names: Vec<_> = std::fs::read_dir(folder.path())
        .expect("folder")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("state.json")]);
}

// A replacement in a folder that does not exist fails with the path of the file and leaves nothing. The reason is the text of the
// error of the system for a missing folder, which a creation of the file in that folder gives on the same system.
// contract: cli.output.replacement-in-a-missing-folder-is-refused
#[test]
fn a_replacement_in_a_missing_folder_is_refused() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("missing").join("state.json");
    let missing = std::fs::File::create(&path).expect_err("the folder is missing");
    assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
    let error = replace_file(&path, b"{}").expect_err("the folder is missing");
    assert_eq!(error, crate::files::file_error(path.display(), &missing));
    assert!(!folder.path().join("missing").exists());
}

/// The platform of the operating system whose replacement file of a path under folder is handed back open for reading only, so
/// the write of such a replacement fails with the error that the system gives for a write to a file open for reading. A
/// replacement outside folder, which another test of the process writes while this one runs, is the one of the system.
struct ReadOnlyReplacementPlatform {
    system: std::sync::Arc<dyn Platform + Send + Sync>,
    folder: PathBuf,
}

impl Platform for ReadOnlyReplacementPlatform {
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
        self.system.wait_process_end(pid)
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
        let (created, temporary) = self.system.create_replacement_file(path)?;
        if !path.starts_with(&self.folder) {
            return Ok((created, temporary));
        }
        drop(created);
        let reader = std::fs::File::open(&temporary)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        Ok((reader, temporary))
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

// A write of a replacement that fails names the file and leaves no new file. The registered platform hands back the new file open
// for reading only, which makes the write fail on every system, and the reason is the text of the error that the system gives for
// a write to a file open for reading.
// contract: cli.output.replacement-write-failure-names-the-file
#[test]
fn a_failed_write_of_a_replacement_names_the_file() {
    use std::io::Write;
    let probe = tempfile::tempdir().expect("temporary folder");
    let probed = probe.path().join("probe");
    std::fs::write(&probed, b"").expect("probe file");
    let refused = std::fs::File::open(&probed)
        .expect("open the probe for reading")
        .write_all(b"{}")
        .expect_err("a write to a file open for reading fails");
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("state.json");
    let system = platform::current().expect("platform");
    platform::register(Some(std::sync::Arc::new(ReadOnlyReplacementPlatform {
        system,
        folder: folder.path().to_path_buf(),
    })));
    let replaced = replace_file(&path, b"{}");
    platform::register(None);
    assert_eq!(
        replaced,
        Err(crate::files::file_error(path.display(), &refused))
    );
    let names: Vec<_> = std::fs::read_dir(folder.path())
        .expect("folder")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(names, Vec::<std::ffi::OsString>::new());
}

// Bytes are written as two lowercase hexadecimal digits each.
// contract: cli.output.bytes-as-lowercase-hexadecimal
#[test]
fn bytes_are_written_as_lowercase_hexadecimal() {
    assert_eq!(hex(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
    assert_eq!(hex(&[]), "");
}

// A JSON file that is missing or not JSON is refused with its path.
// contract: cli.output.json-file-is-refused-with-its-path
#[test]
fn a_json_file_is_read_or_refused_with_its_path() {
    let folder = tempfile::tempdir().expect("temporary folder");
    std::fs::write(
        folder.path().join("plugin.json"),
        r#"{"id":"probe","order":[1,2]}"#,
    )
    .expect("plugin.json");
    let value = read_json_file(folder.path(), "plugin.json").expect("plugin.json");
    assert_eq!(value["id"], "probe");
    std::fs::write(folder.path().join("broken.json"), r#"{"id":"#).expect("broken.json");
    let broken = read_json_file(folder.path(), "broken.json").expect_err("broken JSON");
    assert!(
        broken.starts_with(&format!(
            "{} is not valid JSON: ",
            folder.path().join("broken.json").display()
        )),
        "read_json_file error {broken:?}"
    );
    let missing = read_json_file(folder.path(), "missing.json").expect_err("missing file");
    // The refusal is the file error of the read, with the reason that the system gives for the missing file.
    let path = folder.path().join("missing.json");
    let error = std::fs::read(&path).expect_err("the file is missing");
    assert_eq!(missing, crate::files::file_error(path.display(), &error));
}

// A result is written with two-space indentation and a final line feed, and &, < and > of a path are written unchanged.
// contract: cli.output.result-keeps-html-characters
#[test]
fn a_result_is_written_indented_without_html_escapes() {
    let mut out = Vec::new();
    print_json(
        &mut out,
        &serde_json::json!({"ended": true, "path": "/a&b/<c>"}),
    )
    .expect("print_json");
    assert_eq!(
        String::from_utf8(out).expect("UTF-8"),
        "{\n  \"ended\": true,\n  \"path\": \"/a&b/<c>\"\n}\n"
    );
}
