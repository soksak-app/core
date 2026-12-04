//! Checks that the private files and folders of sok on Windows are created for the user of the process only.

#![cfg(windows)]

#[path = "../../support/folder.rs"]
mod folder;

#[path = "access_list.rs"]
mod access_list;

use std::io::Write;

use access_list::{access_list, require_private};
use folder::Folder;
use soksak_sok::platform;

// contract: log.writer.files-are-private
#[test]
fn prepare_log_directory_creates_and_restricts_the_directory() {
    let folder = Folder::new("private-log-directory");
    let before = access_list(folder.path());
    let leaf = folder.path().join("nested").join("logs");
    let platform = platform::current().expect("select platform");
    platform.prepare_log_directory(&leaf).expect("prepare");
    require_private(&leaf, true);
    require_private(leaf.parent().expect("parent"), true);
    assert_eq!(access_list(folder.path()), before, "the parent changed");
    let shared = folder.path().join("shared");
    std::fs::create_dir(&shared).expect("create shared");
    platform
        .prepare_log_directory(&shared)
        .expect("prepare existing");
    require_private(&shared, true);
}

// contract: platform.private.creates-new-owner-only-file, platform.private.answers-by-its-implementation
#[test]
fn create_log_file_is_new_and_owner_only() {
    let folder = Folder::new("private-log-file");
    let path = folder.path().join("sok.jsonl");
    let platform = platform::current().expect("select platform");
    drop(platform.create_log_file(&path).expect("create"));
    require_private(&path, false);
    let error = platform.create_log_file(&path).unwrap_err();
    // ERROR_FILE_EXISTS (80) in the language of the system, without the code that the reason of an error leaves out.
    let exists = std::io::Error::from_raw_os_error(80).to_string();
    let exists = exists.trim_end_matches(" (os error 80)");
    assert_eq!(error, format!("{}: {exists}", path.display()));
}

// contract: platform.private.appends-owner-only-file
#[test]
fn append_log_file_creates_owner_only_and_preserves_existing_access() {
    let folder = Folder::new("private-append");
    let path = folder.path().join("sok.stderr");
    let platform = platform::current().expect("select platform");
    for text in ["first\n", "second\n"] {
        let mut file = platform.append_log_file(&path).expect("append");
        file.write_all(text.as_bytes()).expect("write");
    }
    assert_eq!(std::fs::read(&path).expect("read"), b"first\nsecond\n");
    require_private(&path, false);
    let shared = folder.path().join("shared.log");
    std::fs::write(&shared, "").expect("create shared");
    let before = access_list(&shared);
    drop(platform.append_log_file(&shared).expect("append shared"));
    assert_eq!(access_list(&shared), before, "the existing file changed");
}

// contract: endpoint.process.lock-mode-0600
#[test]
fn open_process_lock_file_creates_owner_only_and_preserves_existing_access() {
    let folder = Folder::new("private-lock");
    let path = folder.path().join("process.lock");
    let platform = platform::current().expect("select platform");
    let file = platform.open_process_lock_file(&path).expect("open");
    // The owner removes the lock file while it holds it open (docs/spec/endpoint.md#discovery).
    std::fs::remove_file(&path).expect("remove the open lock file");
    drop(file);
    drop(platform.open_process_lock_file(&path).expect("open again"));
    require_private(&path, false);
    let shared = folder.path().join("existing.lock");
    std::fs::write(&shared, "").expect("create shared");
    let before = access_list(&shared);
    drop(
        platform
            .open_process_lock_file(&shared)
            .expect("open shared"),
    );
    assert_eq!(access_list(&shared), before, "the existing file changed");
}

// contract: platform.private.answers-by-its-implementation
#[test]
fn open_index_creates_owner_only_and_reads_what_it_wrote() {
    let folder = Folder::new("private-index");
    let path = folder.path().join("sok.jsonl.idx");
    let platform = platform::current().expect("select platform");
    let mut file = platform.open_index(&path).expect("open");
    file.write_all(b"index").expect("write");
    platform.close_file(file, &path).expect("close");
    require_private(&path, false);
    let file = platform.open_index(&path).expect("open again");
    platform.close_file(file, &path).expect("close again");
    assert_eq!(std::fs::read(&path).expect("read"), b"index");
}

// contract: platform.private.answers-by-its-implementation
#[test]
fn open_agent_setup_lock_file_is_owner_only_and_refuses_a_symbolic_link() {
    let folder = Folder::new("private-setup-lock");
    let path = folder.path().join("agent-setup.lock");
    let platform = platform::current().expect("select platform");
    drop(platform.open_agent_setup_lock_file(&path).expect("open"));
    require_private(&path, false);
    let link = folder.path().join("link.lock");
    std::os::windows::fs::symlink_file(&path, &link).expect(
        "create the symbolic link (the test needs the developer mode of Windows or the right to create one)",
    );
    let error = platform.open_agent_setup_lock_file(&link).unwrap_err();
    assert_eq!(
        error,
        format!("{}: the path is a symbolic link", link.display())
    );
}

// contract: platform.private.creates-owner-only-directories
#[test]
fn create_private_folders_creates_owner_only_and_keeps_existing_folders() {
    let folder = Folder::new("private-folders");
    let existing = folder.path().join("existing");
    std::fs::create_dir(&existing).expect("create existing");
    let before = access_list(&existing);
    let leaf = existing.join("nested").join("leaf");
    let platform = platform::current().expect("select platform");
    platform.create_private_folders(&leaf).expect("create");
    require_private(&leaf, true);
    require_private(leaf.parent().expect("parent"), true);
    assert_eq!(
        access_list(&existing),
        before,
        "the existing folder changed"
    );
}

// A replacement file gives the user of the process alone full access, stands beside its destination with a name of its own, and
// moves over an existing destination, which then keeps that access list; a failure names the destination.
// contract: cli.output.replacement-file-is-private, platform.private.answers-by-its-implementation
#[test]
fn a_replacement_file_is_private_and_beside_its_destination() {
    let folder = Folder::new("private-replacement-file");
    let path = folder.path().join("state.json");
    std::fs::write(&path, "old").expect("write the destination");
    let platform = platform::current().expect("select platform");
    let (mut file, temp) = platform
        .create_replacement_file(&path)
        .expect("create replacement file");
    file.write_all(b"new").expect("write the replacement file");
    drop(file);
    assert_eq!(
        temp.parent(),
        Some(folder.path()),
        "the file is beside its destination"
    );
    assert!(
        temp.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(".state.json.")),
        "the replacement file {} is not named .state.json.*",
        temp.display()
    );
    require_private(&temp, false);
    let (other, other_temp) = platform
        .create_replacement_file(&path)
        .expect("create a second replacement file");
    drop(other);
    assert_ne!(other_temp, temp, "two replacement files have one name");
    std::fs::remove_file(&other_temp).expect("remove the second replacement file");
    std::fs::rename(&temp, &path).expect("move the replacement file over the existing destination");
    assert_eq!(std::fs::read(&path).expect("read the destination"), b"new");
    require_private(&path, false);
    assert_eq!(
        std::fs::read_dir(folder.path())
            .expect("read the test folder")
            .count(),
        1,
        "the folder holds a file other than state.json"
    );
    let missing = folder.path().join("missing").join("state.json");
    // ERROR_PATH_NOT_FOUND (3) in the language of the system, without the code, starting with a lowercase letter as the reason of an
    // error does.
    let reason = std::io::Error::from_raw_os_error(3).to_string();
    let reason = reason.trim_end_matches(" (os error 3)");
    let mut letters = reason.chars();
    let first = letters.next().expect("the reason has a first letter");
    let reason: String = first.to_lowercase().chain(letters).collect();
    assert_eq!(
        platform
            .create_replacement_file(&missing)
            .expect_err("the folder is missing"),
        format!("{}: {reason}", missing.display())
    );
}
