//! The refusals of a failed open of process.lock, of a failed lock call on it and of a failed read of a held or a stale
//! process.lock, which the Go host words the same way.

use super::*;

// A lock call that the system refuses names the lock file and the reason text of the system error, which starts with a
// lowercase letter and omits the error number, as the Go host words it.
// contract: endpoint.lock.failed-lock-call-omits-the-error-number
#[test]
fn a_failed_lock_call_names_the_file_and_the_reason() {
    let error = std::io::Error::from_raw_os_error(9);
    let refusal = lock_failure(Path::new("/config/process.lock"), &error);
    assert_eq!(
        refusal,
        format!("/config/process.lock: {}", crate::setup::os_reason(&error))
    );
    assert!(!refusal.contains("os error"), "{refusal}");
}

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of
// the system error, without the operation and the error number, as the Go host words it: the open of a path under a regular
// file fails with "not a directory", and the read of a directory fails with "is a directory".
// contract: endpoint.lock.failed-read-of-a-held-lock-names-the-file
#[test]
fn a_failed_read_of_a_held_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, b"").unwrap();
    let under_file = file.join("process.lock");
    assert_eq!(
        held_lock_contents(&under_file),
        Err(format!("{}: not a directory", under_file.display()))
    );
    let directory = folder.path().join("process.lock");
    std::fs::create_dir(&directory).unwrap();
    assert_eq!(
        held_lock_contents(&directory),
        Err(format!("{}: is a directory", directory.display()))
    );
    assert_eq!(held_lock_contents(&folder.path().join("gone")), Ok(None));
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation and the
// error number, as the Go host words it: a directory at the path of the lock exists, so the create fails, and the open of a
// directory for writing fails with "is a directory".
// contract: endpoint.lock.failed-open-names-the-file
#[test]
fn a_failed_open_of_the_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("process.lock");
    std::fs::create_dir(&path).unwrap();
    assert_eq!(
        ProcessLock::acquire(folder.path()).err(),
        Some(format!("{}: is a directory", path.display()))
    );
}

// A free lock file that was present is read through the locked file to name the earlier run. A read that fails names the file
// and the reason text of the system error, without the operation and the error number, as the Go host words it: the read of
// a file that is open only for writing fails with "bad file descriptor".
// contract: endpoint.lock.failed-read-of-a-stale-lock-names-the-file
#[test]
fn a_failed_read_of_a_stale_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("process.lock");
    let file = std::fs::File::create(&path).unwrap();
    assert_eq!(
        stale_lock_contents(&file, &path),
        Err(format!("{}: bad file descriptor", path.display()))
    );
}
