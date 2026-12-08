use super::diagnostic_reports::{crash_run_marks, directory};

// The crash report folder of macOS is the absolute folder Library/Logs/DiagnosticReports of the user.
// contract: diagnostics.crash.folder-is-named-by-the-platform
#[test]
fn the_crash_report_folder_is_the_diagnostic_reports_of_the_user() {
    let folder = directory();
    assert!(
        matches!(&folder, Ok(path) if path.is_absolute() && path.ends_with("Library/Logs/DiagnosticReports")),
        "the crash report folder is {folder:?}, want an absolute folder that ends with Library/Logs/DiagnosticReports"
    );
}

// A crash report of macOS names the launch and the capture of its process, which hold the moment of the run, so a run of macOS
// has no marks.
// contract: diagnostics.crash.run-marks-are-read-from-the-system
#[test]
fn a_run_of_macos_has_no_marks() {
    assert_eq!(crash_run_marks(), Ok(Vec::new()));
}
