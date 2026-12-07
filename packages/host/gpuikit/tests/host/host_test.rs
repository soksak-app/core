//! Tests of the run of the GPUI framework adapter: the staged page files and the setup results that the host receives after
//! exit_on_failure returned them.

use soksak_host::assets::Assets as _;

/// A folder with the staged index document of a page.
fn staged_folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a temporary folder is created");
    std::fs::write(folder.path().join("index.html"), b"<!doctype html>")
        .expect("the index document is written");
    folder
}

// contract: gpuikit.page-files.reads-the-staged-frontend
#[test]
fn the_staged_frontend_reads_a_file_by_its_page_path() {
    let folder = staged_folder();
    let frontend = super::StagedFrontend::new(folder.path().to_path_buf());
    assert_eq!(
        frontend.get("/index.html").as_deref(),
        Some(&b"<!doctype html>"[..]),
        "the page path /index.html names index.html of the staged folder"
    );
}

/// The library reads the core files of the bundled frontend by their name without the leading separator
/// (`modules/@soksak/plugin-api/view-start.js`, `core-root.json`), as the asset key of Tauri accepts it.
// contract: gpuikit.page-files.reads-the-staged-frontend
#[test]
fn the_staged_frontend_reads_a_file_named_without_the_leading_separator() {
    let folder = staged_folder();
    let frontend = super::StagedFrontend::new(folder.path().to_path_buf());
    assert_eq!(
        frontend.get("index.html").as_deref(),
        Some(&b"<!doctype html>"[..]),
        "the name index.html names index.html of the staged folder"
    );
}

// contract: gpuikit.startup.setup-failure-is-a-startup-error
#[test]
fn a_setup_failure_returned_after_its_exit_is_recorded_as_a_startup_error() {
    let text = "startup test: the endpoint cannot start";
    super::report_setup(Err(Box::<dyn std::error::Error>::from(text)));
    let recorded = soksak_host::event_record::buffered_host_error_texts("startup");
    assert!(
        recorded.iter().any(|record| record == text),
        "the recorded startup errors are {recorded:?}"
    );
}

// contract: gpuikit.page-files.reads-the-staged-frontend
#[test]
fn a_missing_file_is_a_miss_and_an_unreadable_path_is_a_logged_miss() {
    let folder = std::env::temp_dir().join(format!("gpuikit-locking-test-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("directory")).expect("the test folder can be created");
    let staged = super::StagedFrontend::new(folder.clone());
    assert!(
        staged.get("missing.js").is_none(),
        "a missing file is a miss"
    );
    assert!(
        staged.get("directory").is_none(),
        "a directory is read as an error, which is logged and answered as a miss"
    );
    std::fs::remove_dir_all(&folder).expect("the test folder can be removed");
}
