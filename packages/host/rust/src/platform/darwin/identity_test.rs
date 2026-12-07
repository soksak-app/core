use std::os::unix::fs::MetadataExt;

use super::identity::{FORM, identity, is_valid};

// A directory is identified by the UUID of its volume and its inode: the identity has the form that is_valid accepts, two
// directories of one volume share the UUID and differ in the inode, and a path that does not exist is an error that names the
// path.
// contract: platform.darwin.directory-identity-is-the-volume-uuid-and-inode
#[test]
fn a_directory_is_identified_by_its_volume_and_inode() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let root = folder.path().to_path_buf();
    let second = root.join("second");
    std::fs::create_dir(&second).expect("create the second directory");
    let mut identities = Vec::new();
    for path in [&root, &second] {
        let metadata = std::fs::metadata(path).expect("read the directory");
        let found = identity(path, &metadata);
        let Ok(found) = found else {
            panic!("the identity of {} is {found:?}", path.display());
        };
        assert!(
            is_valid(&found),
            "the identity of {} is {found:?}, want the form {FORM}",
            path.display()
        );
        let inode = format!(":{}", metadata.ino());
        assert!(
            found.ends_with(&inode),
            "the identity {found:?} of {} does not end with the inode {inode}",
            path.display()
        );
        identities.push(found);
    }
    let volume = |identity: &str| identity.split_once(':').map(|(uuid, _)| uuid.to_string());
    assert!(
        volume(&identities[0]) == volume(&identities[1]) && identities[0] != identities[1],
        "the identities of two directories of one volume are {:?} and {:?}",
        identities[0],
        identities[1]
    );
    for refused in [
        String::new(),
        "0:1".to_string(),
        "0123abcd-0000-0000-0000-000000000000:1".to_string(),
        format!("{}x", identities[0]),
    ] {
        assert!(!is_valid(&refused), "the identity {refused:?} is accepted");
    }
    let metadata = std::fs::metadata(&root).expect("read the root directory");
    let gone = root.join("gone");
    let answer = identity(&gone, &metadata);
    assert!(
        matches!(&answer, Err(error) if error.contains(&gone.display().to_string())),
        "the identity of a path that does not exist answered {answer:?}"
    );
}
