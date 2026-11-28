// contract: native-surfaces.region-capture.call-replies-at-once
#[test]
fn the_document_capture_command_is_registered() {
    assert!(super::command_names().contains(&"document_capture"));
}
