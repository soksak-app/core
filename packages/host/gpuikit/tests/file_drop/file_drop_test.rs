//! The text of a drop of files on a window without a main page, which the root of the window gives the workbench as files-dropped
//! (docs/spec/native-surfaces.md#input-over-native-views).

use super::file_drop_text;

/// The text holds the file URL of each path in the order of the drop, the URL of a folder with a final slash and a space encoded,
/// and the drop point.
// contract: gpuikit.platform.linux-file-drop-reaches-the-workbench
#[test]
fn the_text_of_a_drop_holds_the_file_urls_and_the_point() {
    let folder = tempfile::tempdir().expect("a test folder");
    let folder = folder
        .path()
        .canonicalize()
        .expect("the test folder resolves");
    let file = folder.join("a b.txt");
    std::fs::write(&file, b"").expect("the test file");
    let inner = folder.join("inner");
    std::fs::create_dir(&inner).expect("the test folder inside");
    let text = file_drop_text(&[file, inner], 40.0, 30.5).expect("the drop has a text");
    let drop: serde_json::Value = serde_json::from_str(&text).expect("the text is JSON");
    let expected = serde_json::json!({
        "urls": [
            format!("file://{}/a%20b.txt", folder.display()),
            format!("file://{}/inner/", folder.display()),
        ],
        "x": 40.0,
        "y": 30.5,
    });
    assert_eq!(drop, expected, "the text of the drop is {text}");
}

/// A drop of a path that no longer resolves is refused with an error that names the path, as the file drop view refuses it.
// contract: gpuikit.platform.linux-file-drop-reaches-the-workbench
#[test]
fn a_drop_of_a_path_that_no_longer_resolves_is_refused() {
    let folder = tempfile::tempdir().expect("a test folder");
    let missing = folder.path().join("missing");
    match file_drop_text(std::slice::from_ref(&missing), 0.0, 0.0) {
        Err(error) if error.contains(&missing.display().to_string()) => {}
        answer => panic!("the drop of a missing path answered {answer:?}"),
    }
}
