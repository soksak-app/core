//! The capture options of a document region request (docs/spec/native-surfaces.md#region-capture). Native serves the still and scroll
//! modes, so every other mode and a request without options are refused before the region is read.

use serde_json::json;

use super::{
    CaptureOptions, CaptureReply, CaptureResult, Request, capture_id, capture_options_json,
    capture_payload, capture_result,
};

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

// contract: documents.capture.mode-refusal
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

// contract: documents.capture.call-replies-id-then-event
#[test]
fn the_capture_event_carries_the_surface_document_and_the_id_of_its_call() {
    let id = "0123456789abcdef0123456789abcdef";
    assert_eq!(
        capture_payload(
            "surface",
            "document",
            id,
            r#"{"path":"/captures/still.png"}"#
        ),
        json!({"surface": "surface", "document": "document", "id": id, "path": "/captures/still.png"})
    );
    assert_eq!(
        capture_payload(
            "surface",
            "document",
            id,
            r#"{"error":"document region is not shown"}"#
        ),
        json!({"surface": "surface", "document": "document", "id": id, "error": "document region is not shown"})
    );
}

// contract: documents.capture.id
#[test]
fn each_capture_gets_a_distinct_32_character_lowercase_hexadecimal_id() {
    let first = capture_id();
    let second = capture_id();
    for id in [&first, &second] {
        assert_eq!(id.len(), 32, "{id}");
        assert!(
            id.bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "{id}"
        );
    }
    assert_ne!(first, second);
}

// contract: documents.capture.mode-refusal
#[test]
fn a_mode_outside_the_served_modes_is_refused_before_the_region_is_read() {
    assert_eq!(
        capture_options_json(&request(Some("rotate"))),
        Err("document capture mode rotate is not implemented by the host".to_string())
    );
}

// contract: documents.capture.reply
#[test]
fn a_path_reply_is_the_path_of_the_png() {
    assert_eq!(
        capture_result(r#"{"path":"/work/captures/shot.png"}"#),
        Ok(CaptureResult::Path("/work/captures/shot.png".to_string()))
    );
}

// contract: documents.capture.reply
#[test]
fn an_error_reply_is_the_refusal_with_its_text() {
    assert_eq!(
        capture_result(r#"{"error":"the region is hidden"}"#),
        Err("the region is hidden".to_string())
    );
}

// contract: documents.capture.reply
#[test]
fn an_empty_path_and_a_reply_that_is_not_json_are_invalid_replies() {
    assert_eq!(
        capture_result(r#"{"path":""}"#),
        Err("document capture answered an invalid reply: {\"path\":\"\"}".to_string())
    );
    assert_eq!(
        capture_result("not json"),
        Err("document capture answered an invalid reply: not json".to_string())
    );
}

// contract: documents.capture.frames-reply
#[test]
fn a_frames_reply_with_a_count_is_the_result_of_a_sequence() {
    assert_eq!(
        capture_result(r#"{"frames":["a.png","b.png"],"count":2}"#),
        Ok(CaptureResult::Frames {
            frames: vec!["a.png".to_string(), "b.png".to_string()],
            count: 2,
        })
    );
}

// contract: documents.capture.frames-reply
#[test]
fn a_frames_reply_without_a_count_and_a_count_without_frames_are_invalid_replies() {
    assert_eq!(
        capture_result(r#"{"frames":["a.png"]}"#),
        Err("document capture answered an invalid reply: {\"frames\":[\"a.png\"]}".to_string())
    );
    assert_eq!(
        capture_result(r#"{"count":1}"#),
        Err("document capture answered an invalid reply: {\"count\":1}".to_string())
    );
}

// contract: documents.capture.call-replies-id-then-event
#[test]
fn the_reply_of_a_capture_call_is_an_object_with_its_id() {
    let id = "0123456789abcdef0123456789abcdef".to_string();
    assert_eq!(
        serde_json::to_value(CaptureReply { id: id.clone() }).expect("a capture reply serializes"),
        json!({"id": id})
    );
}
