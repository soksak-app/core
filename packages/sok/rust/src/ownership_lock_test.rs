//! The refusals of a failed open of process.lock and of a failed read of a held process.lock, which the Go command line words the
//! same way. A lock call that fails is refused by `try_lock_file` of the platform with the same wording, `file_error`.

use super::*;

// The lock file that another process holds is read to name its owner. A read that fails names the file and the reason text of
// the system error, without the operation and the error number, as the Go command line words it: the open of a path under a regular
// file fails, as does the read of a directory, each with the error that the system gives for that read.
#[test]
fn a_failed_read_of_a_held_lock_names_the_file_and_the_reason() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, b"").unwrap();
    let under_file = file.join("process.lock");
    let error = fs::read(&under_file).expect_err("a path under a file is no file");
    assert_eq!(
        held_lock_contents(&under_file),
        Err(crate::files::file_error(under_file.display(), &error))
    );
    let directory = folder.path().join("process.lock");
    std::fs::create_dir(&directory).unwrap();
    let error = fs::read(&directory).expect_err("a directory is no file");
    assert_eq!(
        held_lock_contents(&directory),
        Err(crate::files::file_error(directory.display(), &error))
    );
    assert_eq!(held_lock_contents(&folder.path().join("gone")), Ok(None));
}

// A lock file that cannot be opened names the file and the reason text of the system error, without the operation and the
// error number, as the Go command line words it: the open of a directory at the path of the lock for reading and writing fails
// with the error that the system gives for that open.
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
