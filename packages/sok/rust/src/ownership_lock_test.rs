//! The refusals of a failed open of process.lock, of a failed lock call on it and of a failed read of a held process.lock, which
//! the Go command line words the same way.

use super::*;

// A lock call that the system refuses names the lock file and the reason text of the system error, which starts with a
// lowercase letter and omits the error number, as the Go command line words it.
// contract: endpoint.lock.failed-lock-call-omits-the-error-number
#[test]
fn a_failed_lock_call_names_the_file_and_the_reason() {
    let error = std::io::Error::from_raw_os_error(9);
    let refusal = lock_failure(Path::new("/config/process.lock"), &error);
    assert_eq!(
        refusal,
        format!("/config/process.lock: {}", crate::files::os_reason(&error))
    );
    assert!(!refusal.contains("os error"), "{refusal}");
}

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of
// the system error, without the operation and the error number, as the Go command line words it: the read of a path under a regular
// file and the read of a directory each fail with the error that the system gives for that read. A file that is gone reports no
// contents, and so does a path under a regular file on a system that answers that it does not exist.
// contract: endpoint.lock.failed-read-of-a-held-lock-names-the-file
#[test]
fn a_failed_read_of_a_held_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, b"").unwrap();
    let directory = folder.path().join("process.lock");
    std::fs::create_dir(&directory).unwrap();
    for path in [file.join("process.lock"), directory] {
        let error = fs::read(&path).expect_err("the path is no readable file");
        let want = if error.kind() == std::io::ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(crate::files::file_error(path.display(), &error))
        };
        assert_eq!(held_lock_contents(&path), want, "{}", path.display());
    }
    assert_eq!(held_lock_contents(&folder.path().join("gone")), Ok(None));
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation and the
// error number, as the Go command line words it: the open of a directory at the path of the lock for reading and writing fails
// with the error that the system gives for that open.
// contract: endpoint.lock.failed-open-names-the-file
#[test]
fn a_failed_open_of_the_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("process.lock");
    std::fs::create_dir(&path).unwrap();
    let error = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .expect_err("a directory is not opened for writing");
    assert_eq!(
        own_configuration(folder.path()).err(),
        Some(crate::files::file_error(path.display(), &error))
    );
}
