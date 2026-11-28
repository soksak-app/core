// contract: documents.capture.call-replies-id-then-event
#[test]
fn the_document_capture_command_is_registered() {
    assert!(super::command_names().contains(&"document_capture"));
}

use serde_json::json;
use soksak_host::documents::{self, CaptureResult, Request};

fn capture_request(options: serde_json::Value) -> Request {
    serde_json::from_value(
        json!({"surface": "surface", "document": "document", "options": options}),
    )
    .expect("a capture request with a surface, a document and options")
}

fn is_capture_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

// contract: documents.capture.mode-refusal
#[test]
fn a_capture_mode_outside_the_contract_is_refused_before_the_region_is_read() {
    assert_eq!(
        documents::capture_options_json(&capture_request(json!({"mode": "video"}))),
        Err("document capture mode video is not implemented by the host".to_string())
    );
}

// contract: documents.capture.options-validate
#[test]
fn a_still_or_scroll_capture_needs_no_field() {
    assert_eq!(
        documents::capture_options_json(&capture_request(json!({"mode": "still"}))),
        Ok("{\"mode\":\"still\"}".to_string())
    );
    assert_eq!(
        documents::capture_options_json(&capture_request(json!({"mode": "scroll"}))),
        Ok("{\"mode\":\"scroll\"}".to_string())
    );
}

// contract: documents.capture.options-validate
#[test]
fn a_sequence_without_an_interval_is_refused_with_the_interval_error() {
    assert_eq!(
        documents::capture_options_json(&capture_request(json!({"mode": "sequence", "count": 2}))),
        Err("sequence capture needs every above zero".to_string())
    );
}

// contract: documents.capture.options-validate
#[test]
fn a_sequence_without_a_bound_is_refused_with_the_bound_error() {
    assert_eq!(
        documents::capture_options_json(&capture_request(
            json!({"mode": "sequence", "every": 100})
        )),
        Err("sequence capture needs count or for above zero".to_string())
    );
}

// contract: documents.capture.options-validate
#[test]
fn a_valid_sequence_is_refused_by_the_rust_host_with_the_mode_name() {
    assert_eq!(
        documents::capture_options_json(&capture_request(
            json!({"mode": "sequence", "every": 100, "count": 2})
        )),
        Err("document capture mode sequence is not implemented by the host".to_string())
    );
}

// contract: documents.capture.frames-reply
#[test]
fn a_frames_reply_with_a_count_is_the_result_of_a_sequence() {
    assert_eq!(
        documents::capture_result(r#"{"frames":["/c/1.png","/c/2.png"],"count":2}"#),
        Ok(CaptureResult::Frames {
            frames: vec!["/c/1.png".into(), "/c/2.png".into()],
            count: 2
        })
    );
}

// contract: documents.capture.frames-reply
#[test]
fn a_frames_reply_without_a_count_or_a_count_without_frames_is_an_invalid_reply() {
    assert!(documents::capture_result(r#"{"frames":["/c/1.png"]}"#).is_err());
    assert!(documents::capture_result(r#"{"count":2}"#).is_err());
}

// contract: documents.capture.reply
#[test]
fn a_path_reply_is_the_path_of_the_png() {
    assert_eq!(
        documents::capture_result(r#"{"path":"/cfg/logs/captures/a/still.png"}"#),
        Ok(CaptureResult::Path("/cfg/logs/captures/a/still.png".into()))
    );
}

// contract: documents.capture.reply
#[test]
fn an_error_reply_is_the_refusal_with_its_text() {
    assert_eq!(
        documents::capture_result(r#"{"error":"document region is not shown"}"#),
        Err("document region is not shown".to_string())
    );
}

// contract: documents.capture.reply
#[test]
fn an_empty_path_an_empty_object_and_a_reply_that_is_not_json_are_invalid_replies() {
    for reply in [r#"{"path":""}"#, "{}", "not json"] {
        assert!(
            documents::capture_result(reply).is_err(),
            "the reply {reply} was accepted"
        );
    }
}

// contract: documents.capture.id
#[test]
fn each_capture_gets_a_32_character_lowercase_hexadecimal_id() {
    let first = documents::capture_id();
    let second = documents::capture_id();
    assert!(
        is_capture_id(&first) && is_capture_id(&second),
        "the capture ids are {first} and {second}"
    );
    assert_ne!(first, second);
}
