use super::*;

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

// A write of a replacement that fails names the file and leaves no new file. The file size limit 0 of a process makes each write
// of a file fail with EFBIG, so the test runs itself again in a shell that sets that limit and ignores SIGXFSZ, and that run
// replaces the file that SOK_LIMITED_REPLACEMENT names.
// contract: cli.output.replacement-write-failure-names-the-file
#[test]
fn a_failed_write_of_a_replacement_names_the_file() {
    if let Err(reason) = crate::test_system::file_size_limit() {
        eprintln!("skipped: {reason}");
        return;
    }
    if let Some(path) = std::env::var_os("SOK_LIMITED_REPLACEMENT") {
        let path = Path::new(&path);
        let error = replace_file(path, b"{}").expect_err("the size limit stops the write");
        assert_eq!(error, format!("{}: file too large", path.display()));
        return;
    }
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("state.json");
    let output = std::process::Command::new("sh")
        .arg("-c")
        .arg(r#"trap "" XFSZ; ulimit -f 0; exec "$0" "$@""#)
        .arg(std::env::current_exe().expect("the test executable"))
        .args([
            "--exact",
            "output::tests::a_failed_write_of_a_replacement_names_the_file",
        ])
        .env("SOK_LIMITED_REPLACEMENT", &path)
        .output()
        .expect("run the test with the size limit");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "the run with the size limit ended with {}: {stdout} {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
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
