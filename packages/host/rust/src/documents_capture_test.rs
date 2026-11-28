//! The capture options of a document region request (docs/spec/native-surfaces.md#region-capture). Native serves the still and scroll
//! modes, so every other mode and a request without options are refused before the region is read.

use super::{CaptureOptions, Request, capture_options_json};

fn request(options: Option<&str>) -> Request {
    Request {
        surface: "surface".into(),
        document: "document".into(),
        url: String::new(),
        action: String::new(),
        zoom: None,
        offset: None,
        message: None,
        stream: String::new(),
        handle: None,
        interaction_state: None,
        options: options.map(|mode| CaptureOptions {
            mode: mode.into(),
            every: Some(100),
            count: Some(2),
            for_: None,
        }),
    }
}

// contract: documents.capture.options-validate
#[test]
fn the_still_mode_passes_as_the_json_object_of_its_options() {
    assert_eq!(
        capture_options_json(&request(Some("still"))),
        Ok("{\"mode\":\"still\"}".to_string())
    );
}

#[test]
fn a_sequence_mode_is_refused_with_the_mode_name() {
    assert_eq!(
        capture_options_json(&request(Some("sequence"))),
        Err("document capture mode sequence is not implemented by the host".to_string())
    );
}

// contract: documents.capture.options-validate
#[test]
fn the_scroll_mode_passes_as_the_json_object_of_its_options() {
    assert_eq!(
        capture_options_json(&request(Some("scroll"))),
        Ok("{\"mode\":\"scroll\"}".to_string())
    );
}

// contract: documents.capture.options-required
#[test]
fn a_request_without_options_is_refused() {
    assert_eq!(
        capture_options_json(&request(None)),
        Err("document capture needs options with a mode".to_string())
    );
}

// contract: documents.capture.options-required
#[test]
fn a_request_whose_options_have_no_mode_is_refused_like_one_without_options() {
    assert_eq!(
        capture_options_json(&request(Some(""))),
        Err("document capture needs options with a mode".to_string())
    );
}
