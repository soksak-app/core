use std::path::Path;

use super::bundle_location::original_path;

// A folder that macOS does not run from a copy of App Translocation is its own original path.
// contract: platform.darwin.bundle-location-of-an-untranslocated-folder-is-the-folder
#[test]
fn the_original_path_of_an_untranslocated_folder_is_the_folder() {
    let folder = tempfile::tempdir().expect("temporary folder");
    assert_eq!(
        original_path(folder.path()),
        Ok(folder.path().to_path_buf()),
        "the original path of {}",
        folder.path().display()
    );
}

// The translocation of a folder that does not exist cannot be read, so its original path is an error of the Security call.
// contract: platform.darwin.bundle-location-of-a-missing-folder-fails
#[test]
fn the_original_path_of_a_missing_folder_is_an_error() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let answer = original_path(&folder.path().join("missing"));
    assert!(
        matches!(&answer, Err(error) if error.starts_with("SecTranslocateIsTranslocatedURL: ")),
        "the original path of a missing folder is {answer:?}, want an error of SecTranslocateIsTranslocatedURL"
    );
}

// A path with a NUL byte cannot reach the library and is refused.
// contract: platform.darwin.bundle-location-refuses-a-nul
#[test]
fn a_path_with_a_nul_byte_is_refused() {
    let answer = original_path(Path::new("/folder\0name"));
    assert!(
        answer.is_err(),
        "a path with a NUL byte was accepted with {answer:?}"
    );
}
