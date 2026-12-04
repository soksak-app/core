use super::*;

// The platform key is the operating system and the architecture of the running sok.
// contract: cli.output.platform-key-is-the-system-and-the-architecture
#[test]
fn the_current_platform_is_the_operating_system_and_the_architecture() {
    let key = current_platform().expect("platform key");
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let arch = key
        .strip_prefix(&format!("{os}-"))
        .unwrap_or_else(|| panic!("current_platform() = {key:?}, want {os}-<arch>"));
    assert!(
        !arch.is_empty(),
        "current_platform() = {key:?} has no architecture"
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

// A replacement in a folder that does not exist fails with the path of the file and leaves nothing.
// contract: cli.output.replacement-in-a-missing-folder-is-refused
#[test]
fn a_replacement_in_a_missing_folder_is_refused() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("missing").join("state.json");
    let error = replace_file(&path, b"{}").expect_err("the folder is missing");
    assert_eq!(
        error,
        format!("{}: no such file or directory", path.display())
    );
    assert!(!folder.path().join("missing").exists());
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
    assert_eq!(
        missing,
        format!(
            "{}: no such file or directory",
            folder.path().join("missing.json").display()
        )
    );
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
