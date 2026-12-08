use super::bundle_location::original_path;

// Windows has no App Translocation, so the original path of an application folder is the folder itself.
// contract: platform.windows.bundle-location-of-a-folder-is-the-folder
#[test]
fn the_original_path_of_an_application_folder_is_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(original_path(folder.path()).unwrap(), folder.path());
}

// A folder that does not exist is the error of its status read, which names the path.
// contract: platform.windows.bundle-location-of-a-missing-folder-names-it
#[test]
fn the_original_path_of_a_missing_folder_is_an_error_that_names_it() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing");
    let error = original_path(&missing).unwrap_err();
    assert!(
        error.starts_with(&format!("stat {}: ", missing.display())),
        "the original path of a missing folder gave the error {error}, want one that begins with stat {}",
        missing.display()
    );
}
