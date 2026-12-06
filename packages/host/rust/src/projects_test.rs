use super::folder;

// A root of ~ is the home directory and a root that starts with ~/ is a path under it, and an empty or blank root is refused.
// contract: workspace.folder.tilde-names-the-home-directory
#[test]
fn a_tilde_root_names_the_home_directory() {
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().canonicalize().unwrap();
    std::fs::create_dir(home.join("work")).unwrap();
    for (root, want) in [("~", home.clone()), ("~/work", home.join("work"))] {
        let resolved = folder(root, &home).unwrap();
        assert_eq!(
            resolved.root,
            want.to_str().unwrap(),
            "the root {root:?}"
        );
        assert!(!resolved.identity.is_empty(), "the root {root:?} has no identity");
    }
    for root in ["", "  "] {
        assert_eq!(
            folder(root, &home).map(|resolved| resolved.root),
            Err("project directory is empty".to_string()),
            "the root {root:?}"
        );
    }
}
