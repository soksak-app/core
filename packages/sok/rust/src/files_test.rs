use super::*;

use std::path::Path;

/// The reason that the contract states for a system error: the text of the system without the "(os error N)" that the standard
/// library appends, with a lowercase first letter.
fn system_reason(error: &std::io::Error) -> String {
    let code = error
        .raw_os_error()
        .expect("the error of the system has a code");
    let text = error.to_string();
    let mut letters = text
        .trim_end_matches(&format!(" (os error {code})"))
        .chars();
    let first = letters.next().expect("the reason has a first letter");
    first.to_lowercase().chain(letters).collect()
}

// A failed file operation is written as "<path>: <reason>" with the reason of the operating system, which starts with a
// lowercase letter and has no "(os error N)".
// contract: cli.files.error-names-the-path-and-the-reason
#[test]
fn a_file_error_names_the_path_and_the_reason_of_the_system() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let missing = folder.path().join("missing.json");
    let error = std::fs::read(&missing).expect_err("the file is missing");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(
        file_error(missing.display(), &error),
        format!("{}: {}", missing.display(), system_reason(&error))
    );
}

// The reason of a system error omits the number that the standard library appends; another error gives its own text with a
// lowercase first letter.
// contract: cli.files.reason-is-the-text-of-the-system
#[test]
fn the_reason_of_an_error_is_the_text_of_the_system() {
    let denied = crate::test_system::denied_read();
    let reason = os_reason(&denied);
    assert_eq!(reason, system_reason(&denied));
    assert!(!reason.contains("os error"), "{reason}");
    let other = std::io::Error::other("The folder is full");
    assert_eq!(os_reason(&other), "the folder is full");
}

// The cleanup of a failed operation removes the temporary path and keeps the error; a path that is already gone counts as
// removed; a removal that fails is appended to the error with its path.
// contract: cli.files.cleanup-reports-a-failed-removal
#[test]
fn the_cleanup_of_a_failed_operation_reports_only_a_failed_removal() {
    let failure = "write: no space left on device".to_string();
    let folder = tempfile::tempdir().expect("temporary folder");
    let temp = folder.path().join(".state.json.1");
    std::fs::write(&temp, "{}").expect("temporary file");
    assert_eq!(
        with_cleanup(failure.clone(), &temp, |path| std::fs::remove_file(path)),
        failure
    );
    assert!(!temp.exists(), "with_cleanup left {}", temp.display());
    assert_eq!(
        with_cleanup(failure.clone(), &temp, |path| std::fs::remove_file(path)),
        failure
    );
    let refused = |_: &Path| -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    };
    assert_eq!(
        with_cleanup(failure.clone(), &temp, refused),
        format!(
            "write: no space left on device; cleanup {}: permission denied",
            temp.display()
        )
    );
}

// The bytes of a message are written as text when they are printable ASCII, a backslash is doubled, and every other byte is
// written as \x with two lowercase hexadecimal digits.
// contract: cli.files.path-that-is-not-utf8-is-refused
#[test]
fn escaped_bytes_keep_printable_ascii_and_write_other_bytes_as_hexadecimal() {
    assert_eq!(escaped(b"plain text"), "plain text");
    assert_eq!(escaped(b"a\\b"), "a\\\\b");
    assert_eq!(escaped(b"line\n\xff\x7f"), "line\\x0a\\xff\\x7f");
}

// A UTF-8 path is kept as it is, and a path of other bytes is refused with its escaped bytes.
// contract: cli.files.path-that-is-not-utf8-is-refused
#[test]
fn a_path_that_is_not_utf8_is_refused_with_its_escaped_bytes() {
    let plain = std::path::PathBuf::from("/tmp/caf\u{e9}");
    assert_eq!(utf8_path(plain.clone()), Ok(plain));
    let (name, escaped_name) = crate::test_system::not_utf8_name();
    let mut raw = std::ffi::OsString::from("/tmp/");
    raw.push(name);
    assert_eq!(
        utf8_path(std::path::PathBuf::from(raw)),
        Err(format!("/tmp/{escaped_name}"))
    );
}
