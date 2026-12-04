//! The input reference of Windows: its document with the composition at the caret, its place, and the requests that it judges
//! before it reads a window.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use super::input_reference::{
    ReferenceFrame, ReferenceRange, call, reference_document, reference_place,
};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

// contract: platform.windows.input-reference.document-holds-the-composition-at-the-caret
#[test]
fn the_document_of_the_reference_holds_the_composition_at_the_caret() {
    let text = units("a😀b");
    assert_eq!(
        reference_document(&text, 1, 3, &[], 0),
        (
            "a😀b".to_string(),
            ReferenceRange {
                location: 1,
                length: 2
            },
            None
        )
    );
    assert_eq!(
        reference_document(&text, 3, 3, &units("한"), 1),
        (
            "a😀한b".to_string(),
            ReferenceRange {
                location: 4,
                length: 0
            },
            Some(ReferenceRange {
                location: 3,
                length: 1
            })
        )
    );
}

// contract: platform.windows.input-reference.place-is-inset-and-bounded
#[test]
fn the_place_of_the_reference_is_inset_and_bounded() {
    let frame = |x, y, w, h| ReferenceFrame { x, y, w, h };
    assert_eq!(
        reference_place(800.0, 600.0),
        Ok(frame(20.0, 20.0, 360.0, 160.0))
    );
    assert_eq!(
        reference_place(100.0, 90.0),
        Ok(frame(20.0, 20.0, 60.0, 50.0))
    );
    assert_eq!(
        reference_place(79.0, 600.0),
        Err("input reference requires a content area of at least 80 by 80 points".to_string())
    );
}

// contract: platform.windows.input-reference.requests-are-judged-before-the-window
#[test]
fn a_request_of_the_reference_is_judged_before_the_window() {
    let answer = |action: &str, document: Option<&str>| {
        let reply: Rc<RefCell<Option<Result<Value, String>>>> = Rc::default();
        let kept = reply.clone();
        call(
            0,
            action,
            document,
            Box::new(move |value| *kept.borrow_mut() = Some(value)),
        );
        reply
            .borrow_mut()
            .take()
            .expect("the request answers at once")
    };
    let closed = Ok(json!({"open": false}));
    let document = "input reference document is required only for wait-document and wait and must be valid UTF-8";
    assert_eq!(
        answer("type", None),
        Err(
            "input reference action must be open, read, focus, wait-document, wait or close".into()
        )
    );
    assert_eq!(answer("read", Some("a")), Err(document.into()));
    assert_eq!(answer("wait", None), Err(document.into()));
    assert_eq!(answer("read", None), closed);
    assert_eq!(answer("close", None), closed);
    assert_eq!(
        answer("focus", None),
        Err("input reference is closed".into())
    );
    assert_eq!(
        answer("wait-document", Some("a")),
        Err("input reference is closed".into())
    );
}
