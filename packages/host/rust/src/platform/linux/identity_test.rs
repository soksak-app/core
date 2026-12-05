use super::identity::{FORM, identity, is_valid};

// Two paths of one directory, the directory and a symbolic link to it, give one identity of the form FORM, and another directory
// gives another identity.
// contract: platform.linux.folder-identity-of-the-form
#[test]
fn two_paths_of_one_directory_give_one_identity_of_the_form() {
    let folder = tempfile::tempdir().unwrap();
    let directory = folder.path().join("directory");
    let link = folder.path().join("link");
    let other = folder.path().join("other");
    std::fs::create_dir(&directory).unwrap();
    std::fs::create_dir(&other).unwrap();
    std::os::unix::fs::symlink(&directory, &link).unwrap();
    let first = identity(&directory).unwrap();
    assert!(is_valid(&first), "identity {first} has the form {FORM}");
    assert_eq!(identity(&link).unwrap(), first, "link");
    assert_ne!(identity(&other).unwrap(), first, "other directory");
}

// The identity names the directory and not its path: a renamed directory keeps its identity.
// contract: platform.linux.folder-identity-survives-a-rename
#[test]
fn a_renamed_directory_keeps_its_identity() {
    let folder = tempfile::tempdir().unwrap();
    let before = folder.path().join("before");
    let after = folder.path().join("after");
    std::fs::create_dir(&before).unwrap();
    let first = identity(&before).unwrap();
    std::fs::rename(&before, &after).unwrap();
    assert_eq!(identity(&after).unwrap(), first);
}

// A path that names no directory is an error that names the path.
// contract: platform.linux.folder-identity-of-a-missing-directory-names-it
#[test]
fn a_missing_directory_is_an_error_that_names_the_path() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing");
    let error = identity(&missing).unwrap_err();
    assert!(
        error.contains(&missing.display().to_string()),
        "error {error} names {}",
        missing.display()
    );
}

// is_valid accepts the form FORM only: the uppercase hyphenated UUID, the decimal handle type and the uppercase hexadecimal
// handle bytes.
// contract: platform.linux.folder-identity-form-is-validated
#[test]
fn is_valid_accepts_only_the_form() {
    assert!(is_valid(
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1:21E00800E45DB835"
    ));
    for identity in [
        "",
        "2049:1234",
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1234",
        "023155b9-0d03-44e5-8b1b-c8083752d10d:1:21E00800E45DB835",
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1:21e00800e45db835",
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1:21E00800E45DB83",
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1:",
        "023155B9-0D03-44E5-8B1B-C8083752D10D::21E00800E45DB835",
        "023155B9-0D03-44E5-8B1B-C8083752D10D:-1:21E00800E45DB835",
        "023155B90D0344E58B1BC8083752D10D:1:21E00800E45DB835",
    ] {
        assert!(!is_valid(identity), "{identity}");
    }
    let longest = format!(
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1:{}",
        "AB".repeat(128)
    );
    assert!(is_valid(&longest), "a handle of 128 bytes");
    let longer = format!(
        "023155B9-0D03-44E5-8B1B-C8083752D10D:1:{}",
        "AB".repeat(129)
    );
    assert!(!is_valid(&longer), "a handle of 129 bytes");
}
