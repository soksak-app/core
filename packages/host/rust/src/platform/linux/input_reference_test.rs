//! The requests of the input reference and the answers of the diagnostic callback input_reference_reply.

use super::input_reference::{Completion, call, reason_text, replied};
use std::ffi::CString;
use std::sync::mpsc;
use std::{cell::Cell, rc::Rc};

// contract: diagnostics.input-reference.rejects-nul
#[test]
fn input_reference_rejects_nul() {
    for (action, document) in [("a\0b", None), ("wait", Some("a\0b"))] {
        let count = Rc::new(Cell::new(0));
        let completed = count.clone();
        call(
            0,
            action,
            document,
            Box::new(move |result| {
                completed.set(completed.get() + 1);
                assert!(result.unwrap_err().contains("NUL"));
            }),
        );
        assert_eq!(count.get(), 1);
    }
}

// contract: platform.linux.input-reference-answers-through-its-handle
#[test]
fn an_input_reference_request_answers_through_the_callback_of_its_handle() {
    let (tx, rx) = mpsc::channel();
    let answer = |tx: mpsc::Sender<Result<serde_json::Value, String>>| -> usize {
        let done: Completion = Box::new(move |result| tx.send(result).unwrap());
        Box::into_raw(Box::new(done)) as usize
    };
    let value = CString::new(r#"{"open":true,"document":"done"}"#).unwrap();
    replied(
        answer(tx.clone()),
        value.as_ptr() as *mut _,
        std::ptr::null_mut(),
    );
    let failure = CString::new("input reference is closed").unwrap();
    replied(
        answer(tx.clone()),
        std::ptr::null_mut(),
        failure.as_ptr() as *mut _,
    );
    let invalid = CString::new(r#"{"open":"#).unwrap();
    replied(answer(tx), invalid.as_ptr() as *mut _, std::ptr::null_mut());
    assert_eq!(
        rx.recv().unwrap(),
        Ok(serde_json::json!({"open": true, "document": "done"}))
    );
    assert_eq!(
        rx.recv().unwrap(),
        Err("input reference is closed".to_string())
    );
    assert!(
        rx.recv()
            .unwrap()
            .unwrap_err()
            .starts_with("input reference returned invalid JSON")
    );
}

// contract: platform.linux.input-reference-wait-end-reason-stops-at-a-nul
#[test]
fn the_end_of_an_input_reference_wait_names_its_reason_up_to_its_first_nul() {
    assert_eq!(
        reason_text("the end of the page").to_str(),
        Ok("the end of the page")
    );
    assert_eq!(
        reason_text("the close\0 of the connection").to_str(),
        Ok("the close")
    );
}
