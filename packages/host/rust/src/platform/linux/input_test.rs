//! The answers of the input callbacks of the native library: the result, the held state and the web view that a delivery reached.

use super::super::Delivery;
use super::input::{Delivered, SpInputHeld, delivered, delivery, key_delivery, text_delivery};
use std::ffi::CString;
use std::sync::mpsc;

// contract: input.pointer.attributes-the-press-to-the-view-it-reached
#[test]
fn a_delivered_press_answers_the_view_that_it_reached() {
    // sp_input_pointer_then answers SP_INPUT_DELIVERED (0) with the web view that the press reached, and SP_INPUT_UNRECEIVED (3)
    // and a delivery without a web view with none.
    for (result, view, want) in [
        (0, 0x77usize, (Delivery::Delivered, Some(0x77))),
        (3, 0x77, (Delivery::Unreceived, None)),
        (0, 0, (Delivery::Delivered, None)),
    ] {
        let (tx, rx) = mpsc::channel();
        let done: Delivered = Box::new(move |delivery, view| tx.send((delivery, view)).unwrap());
        let context = Box::into_raw(Box::new(done)) as usize;
        delivered(context, result, std::ptr::null_mut(), view);
        assert_eq!(
            rx.recv().unwrap(),
            want,
            "the answer of result {result} with view {view:#x}"
        );
    }
}

// contract: endpoint.input.resize-edge-refusal
#[test]
fn a_resize_edge_refusal_carries_the_message_of_the_library() {
    let message = "the point (200, 299) lies on the bottom resize edge of the window; the synthetic press was not delivered";
    let reason = CString::new(message).expect("the message holds no NUL");
    let held = SpInputHeld {
        mask: 0,
        pid: -1,
        bundle_identifier: std::ptr::null(),
        pointer: std::ptr::null(),
        reason: reason.as_ptr(),
    };
    assert_eq!(
        delivery(7, Some(&held)),
        Delivery::ResizeEdge(message.to_string())
    );
}

// contract: endpoint.input.interruption
#[test]
fn an_interruption_carries_the_message_of_the_library() {
    let message = "a person's down of the left button at (100, 80) in the window of the gesture ended the synthetic gesture of pointer a, whose press was released at (60, 50)";
    let reason = CString::new(message).expect("the message holds no NUL");
    let held = SpInputHeld {
        mask: 0,
        pid: -1,
        bundle_identifier: std::ptr::null(),
        pointer: std::ptr::null(),
        reason: reason.as_ptr(),
    };
    assert_eq!(
        delivery(8, Some(&held)),
        Delivery::Interrupted(message.to_string())
    );
}

// contract: endpoint.input.rejection-reason
#[test]
fn a_refusal_carries_the_reason_of_the_library() {
    let message = "no open press of the pointer and button in the window";
    let reason = CString::new(message).expect("the message holds no NUL");
    let held = SpInputHeld {
        mask: 0,
        pid: -1,
        bundle_identifier: std::ptr::null(),
        pointer: std::ptr::null(),
        reason: reason.as_ptr(),
    };
    assert_eq!(
        delivery(1, Some(&held)),
        Delivery::Rejected(message.to_string())
    );
}

// contract: endpoint.input.rejection-reason
#[test]
fn a_refused_key_carries_the_reason_of_the_library() {
    assert_eq!(
        key_delivery(1, c"unknown key name".as_ptr()),
        Delivery::Rejected("unknown key name".to_string())
    );
    assert_eq!(key_delivery(0, c"".as_ptr()), Delivery::Delivered);
}

// contract: endpoint.input.rejection-reason
#[test]
fn a_refused_composition_step_names_the_log_of_its_reason() {
    assert_eq!(text_delivery(0), Delivery::Delivered);
    assert_eq!(text_delivery(2), Delivery::Inactive);
    assert_eq!(
        text_delivery(1),
        Delivery::Rejected(
            "the step of the composition was refused; the application log states the reason".into()
        )
    );
}
