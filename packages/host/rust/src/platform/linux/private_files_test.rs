use super::private_files::{file_mode, set_file_mode};

// The file mode is the Unix mode of a file, and a set mode changes an existing file and directory.
// contract: platform.files.mode-is-the-unix-mode
#[test]
fn the_file_mode_is_the_unix_mode_that_set_file_mode_gives() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("file");
    std::fs::write(&file, b"").unwrap();
    for mode in [0o640, 0o600, 0o755] {
        set_file_mode(&file, mode).unwrap();
        assert_eq!(
            file_mode(&std::fs::metadata(&file).unwrap()),
            mode,
            "file {mode:o}"
        );
    }
    set_file_mode(directory.path(), 0o700).unwrap();
    assert_eq!(
        file_mode(&std::fs::metadata(directory.path()).unwrap()),
        0o700,
        "directory"
    );
    assert!(
        set_file_mode(&directory.path().join("missing"), 0o600).is_err(),
        "missing"
    );
}
