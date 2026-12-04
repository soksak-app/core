//! Tests of the platform operations for files and directories of the current user only
//! (docs/spec/hosts.md#platform-interface).

use soksak_host_test_support::folder;

use std::io::Write;
use std::path::Path;

use soksak_host::platform;

fn mode(path: &Path) -> u32 {
    platform::current()
        .unwrap()
        .file_mode(&std::fs::metadata(path).unwrap())
        .unwrap()
        & 0o777
}

// contract: platform.private.creates-owner-only-directories
#[test]
fn create_private_directories_makes_missing_directories_owner_only() {
    let root = folder::Folder::new();
    platform::current()
        .unwrap()
        .set_file_mode(root.path(), 0o755)
        .unwrap();
    let middle = root.path().join("middle");
    let leaf = middle.join("leaf");
    let current = platform::current().unwrap();
    current.create_private_directories(&leaf).unwrap();
    for path in [&middle, &leaf] {
        assert_eq!(mode(path), 0o700, "{}", path.display());
    }
    // The permissions of an existing directory are not changed.
    current.create_private_directories(root.path()).unwrap();
    assert_eq!(mode(root.path()), 0o755);
}

// contract: platform.private.appends-owner-only-file
#[test]
fn append_private_file_creates_an_owner_only_file_and_appends() {
    let directory = folder::Folder::new();
    let path = directory.path().join("private.log");
    let current = platform::current().unwrap();
    for line in ["first\n", "second\n"] {
        current
            .append_private_file(&path)
            .unwrap()
            .write_all(line.as_bytes())
            .unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "first\nsecond\n");
    assert_eq!(mode(&path), 0o600);
    // The permissions of an existing file are not changed.
    let shared = directory.path().join("shared.log");
    std::fs::File::create(&shared).unwrap();
    platform::current()
        .unwrap()
        .set_file_mode(&shared, 0o644)
        .unwrap();
    current.append_private_file(&shared).unwrap();
    assert_eq!(mode(&shared), 0o644);
}

// contract: platform.private.creates-new-owner-only-file
#[test]
fn create_private_file_creates_a_new_owner_only_file_only() {
    let directory = folder::Folder::new();
    let path = directory.path().join("private.lock");
    let current = platform::current().unwrap();
    drop(current.create_private_file(&path).unwrap());
    assert_eq!(mode(&path), 0o600);
    let error = current.create_private_file(&path).err().unwrap();
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::AlreadyExists,
        "creating an existing file returned {error}"
    );
}

// contract: platform.private.writes-owner-only-file
#[test]
fn write_private_file_creates_an_owner_only_file_and_replaces_its_contents() {
    let directory = folder::Folder::new();
    let path = directory.path().join("private.json");
    let current = platform::current().unwrap();
    for contents in ["first contents\n", "second\n"] {
        current
            .write_private_file(&path, contents.as_bytes())
            .unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "second\n");
    assert_eq!(mode(&path), 0o600);
    // The permissions of an existing file are not changed.
    let shared = directory.path().join("shared.json");
    std::fs::File::create(&shared).unwrap();
    platform::current()
        .unwrap()
        .set_file_mode(&shared, 0o644)
        .unwrap();
    current.write_private_file(&shared, b"x").unwrap();
    assert_eq!(mode(&shared), 0o644);
}
