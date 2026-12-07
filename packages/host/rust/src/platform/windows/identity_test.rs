use super::*;

// Two paths of one directory, the directory and a path through its parent, give one identity of the form FORM, and another
// directory gives another identity.
// contract: platform.windows.identity.names-the-directory
#[test]
fn two_paths_of_one_directory_give_one_identity_of_the_form() {
    let folder = tempfile::tempdir().unwrap();
    let directory = folder.path().join("directory");
    let other = folder.path().join("other");
    std::fs::create_dir(&directory).unwrap();
    std::fs::create_dir(&other).unwrap();
    let first = identity(&directory).unwrap();
    assert!(is_valid(&first), "identity {first} has the form {FORM}");
    let through_parent = directory.join("..").join("directory");
    assert_eq!(
        identity(&through_parent).unwrap(),
        first,
        "path through the parent"
    );
    assert_ne!(identity(&other).unwrap(), first, "other directory");
}

// The identity names the directory and not its path: a renamed directory keeps its identity.
// contract: platform.windows.identity.names-the-directory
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

// A path that names no directory is an error.
// contract: platform.windows.identity.missing-directory-is-an-error
#[test]
fn a_missing_directory_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing");
    assert!(
        identity(&missing).is_err(),
        "{} has an identity",
        missing.display()
    );
}

// is_valid accepts the form FORM only: a decimal volume serial number, a colon and a decimal file index.
// contract: platform.windows.identity.form-is-the-volume-and-the-file-index
#[test]
fn is_valid_accepts_only_the_form() {
    assert!(is_valid("2864434397:1125899906842669"));
    for identity in [
        "",
        "2864434397",
        "2864434397:",
        ":1125899906842669",
        "2864434397:-1",
        "AABBCCDD:1125899906842669",
        "2864434397:1:2",
        " 2864434397:1",
    ] {
        assert!(!is_valid(identity), "{identity:?}");
    }
}
