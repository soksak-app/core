use super::private_files::{file_index, file_mode, path_variable, set_file_mode};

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

// The names of the environment of Unix are case sensitive, so only PATH names the PATH
// (docs/spec/sidecars.md#processes-of-a-surface).
// contract: sidecars.environment.sok-folder-first-on-path
#[test]
fn the_path_variable_is_named_exactly() {
    for (name, want) in [
        ("PATH", true),
        ("Path", false),
        ("path", false),
        ("PATHEXT", false),
    ] {
        assert_eq!(path_variable(name), want, "path_variable({name:?})");
    }
}

// The index of a file is its inode number, which the stat call reads from the path again, and a new file at the path has another.
// contract: diagnostics.crash.file-index-is-the-number-of-the-file
#[test]
fn the_index_of_a_file_is_its_inode() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("report");
    std::fs::write(&path, b"one").unwrap();
    // A second file keeps the inode of the first in use, so the file written after the removal gets another number.
    let kept = tempfile::tempdir().unwrap();
    std::fs::hard_link(&path, kept.path().join("kept")).unwrap();
    let index = || {
        let metadata = std::fs::metadata(&path).unwrap();
        let index = file_index(&path, &metadata).unwrap();
        let name = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        // SAFETY: name is a live NUL-terminated path and stat a record that the call fills.
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        assert_eq!(unsafe { libc::stat(name.as_ptr(), &mut stat) }, 0);
        assert_eq!(index, stat.st_ino, "the index of {}", path.display());
        index
    };
    let first = index();
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, b"two").unwrap();
    assert_ne!(
        index(),
        first,
        "a new file at {} has the index of the removed one",
        path.display()
    );
}
