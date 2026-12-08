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
// the system error, without the operation and the error number, as the Go host words it: on macOS and Linux the open of a path
// under a regular file fails with "not a directory" and the read of a directory with "is a directory", and Windows finds no file
// under a regular file, which reads as gone. A file that is gone reports no contents and no failure. The test takes the reason
// from the same read of the system.
// contract: endpoint.lock.failed-read-of-a-held-lock-names-the-file
#[test]
fn a_failed_read_of_a_held_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, b"").unwrap();
    let directory = folder.path().join("process.lock");
    std::fs::create_dir(&directory).unwrap();
    for path in [file.join("process.lock"), directory] {
        let system = std::fs::read(&path).expect_err("the system read the path");
        if system.kind() == std::io::ErrorKind::NotFound {
            assert_eq!(held_lock_contents(&path), Ok(None), "{}", path.display());
            continue;
        }
        assert_eq!(
            held_lock_contents(&path),
            Err(format!(
                "{}: {}",
                path.display(),
                crate::setup::os_reason(&system)
            ))
        );
    }
    assert_eq!(held_lock_contents(&folder.path().join("gone")), Ok(None));
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation and the
// error number, as the Go host words it: a directory at the path of the lock exists, so the create fails, and the open of a
// directory for writing fails with "is a directory" on macOS and Linux and with the denial of access on Windows. The test takes
// the reason from an open of the system of the directory for writing.
// contract: endpoint.lock.failed-open-names-the-file
#[test]
fn a_failed_open_of_the_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("process.lock");
    std::fs::create_dir(&path).unwrap();
    let system = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .expect_err("the system opened a directory for writing");
    assert_eq!(
        ProcessLock::acquire(folder.path()).err(),
        Some(format!(
            "{}: {}",
            path.display(),
            crate::setup::os_reason(&system)
        ))
    );
}

// A free lock file that was present is read through the locked file to name the earlier run. A read that fails names the file
// and the reason text of the system error, without the operation and the error number, as the Go host words it: the read of
// a file that is open only for writing fails with "bad file descriptor" on macOS and Linux and with the denial of access on
// Windows. The test takes the reason from a read of the system through a second file open only for writing.
// contract: endpoint.lock.failed-read-of-a-stale-lock-names-the-file
#[test]
fn a_failed_read_of_a_stale_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("process.lock");
    let file = std::fs::File::create(&path).unwrap();
    let mut other = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    let system = std::io::Read::read(&mut other, &mut [0u8; 1])
        .expect_err("the system read a file open only for writing");
    drop(other);
    assert_eq!(
        stale_lock_contents(&file, &path),
        Err(format!(
            "{}: {}",
            path.display(),
            crate::setup::os_reason(&system)
        ))
    );
}
