use super::*;

// A directory or a still path that holds a NUL character is refused before the library is called, with the text of every
// recording module.
// contract: recording.capture.refuses-a-nul-before-the-library
#[test]
fn the_recording_refuses_a_nul_character_before_the_library() {
    assert_eq!(
        start("/rec\0ording", 20.0, 0.0, 10, 8),
        Err("capture start failed: the directory holds a NUL character".to_owned())
    );
    assert_eq!(
        still(41, "/still\0.png", 0),
        Err("still capture failed: the path holds a NUL character".to_owned())
    );
}
