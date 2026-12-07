use super::diagnostic_reports::directory;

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
