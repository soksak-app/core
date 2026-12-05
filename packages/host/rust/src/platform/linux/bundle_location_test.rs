use std::path::Path;

use super::bundle_location::original_path;

// Linux has no App Translocation, so the original path of an application folder is the folder itself.
// contract: platform.linux.bundle-location-of-a-folder-is-the-folder
#[test]
fn the_original_path_of_an_application_folder_is_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(original_path(folder.path()).unwrap(), folder.path());
}

// A folder that does not exist is an error of the library that names the path.
// contract: platform.linux.bundle-location-of-a-missing-folder-names-it
#[test]
fn the_original_path_of_a_missing_folder_is_an_error_that_names_it() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing");
    let error = original_path(&missing).unwrap_err();
    assert!(
        error.contains(&format!("stat {}", missing.display())),
        "the original path of a missing folder gave the error {error}"
    );
}

// A path with a NUL byte cannot reach the library and is refused.
// contract: platform.linux.bundle-location-refuses-a-nul
#[test]
fn a_path_with_a_nul_byte_is_refused() {
    assert!(original_path(Path::new("/folder\0name")).is_err());
}
