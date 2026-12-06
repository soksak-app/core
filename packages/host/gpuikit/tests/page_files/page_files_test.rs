//! Tests of the staged page files of the GPUI framework adapter.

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
