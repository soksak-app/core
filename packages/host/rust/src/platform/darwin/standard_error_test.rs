use std::io::Write;

// contract: platform.darwin.replaced-standard-error-writes-to-the-file
#[test]
fn the_replaced_standard_error_writes_to_the_file() {
    // SAFETY: dup returns a new descriptor of the standard error or -1.
    let saved = unsafe { libc::dup(libc::STDERR_FILENO) };
    assert!(
        saved >= 0,
        "keep the standard error: {}",
        std::io::Error::last_os_error()
    );
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("standard-error");
    let file = std::fs::File::create(&path).expect("create the file");
    let replaced = super::replace(&file);
    let written = std::io::stderr().write_all(b"written to the standard error\n");
    // SAFETY: saved is the descriptor that dup returned above.
    let restored = unsafe { libc::dup2(saved, libc::STDERR_FILENO) };
    // SAFETY: saved is open and no other part holds it.
    unsafe { libc::close(saved) };
    assert!(
        restored >= 0,
        "restore the standard error: {}",
        std::io::Error::last_os_error()
    );
    replaced.expect("replace the standard error");
    written.expect("write the standard error");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read the file"),
        "written to the standard error\n"
    );
}
