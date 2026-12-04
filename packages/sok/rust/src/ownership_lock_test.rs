//! The refusal of a failed lock call on process.lock, which the Go command line words the same way.

use super::*;

// A lock call that the system refuses names the lock file and the reason text of the system error, which starts with a
// lowercase letter and omits the error number, as the Go command line words it.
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
