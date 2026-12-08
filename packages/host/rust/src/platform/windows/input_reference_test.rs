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

// An action or a document with a NUL is refused before any other judgement and answers once: the edit control holds its text as a
// NUL-terminated string, so a document with a NUL is a text that no control can hold.
// contract: diagnostics.input-reference.rejects-nul
#[test]
fn input_reference_rejects_nul() {
    for (action, document) in [("a\0b", None), ("wait", Some("a\0b")), ("read\0", None)] {
        let answers: Rc<RefCell<Vec<Result<Value, String>>>> = Rc::default();
        let kept = answers.clone();
        call(
            0,
            action,
            document,
            Box::new(move |value| kept.borrow_mut().push(value)),
        );
        assert_eq!(
            *answers.borrow(),
            vec![Err(
                "input reference action and document cannot contain NUL".to_string()
            )],
            "{action:?} {document:?}"
        );
    }
}

// The control of the reference stands above the other child windows of its window and below its window buttons.
// contract: platform.windows.titlebar.top-windows-stay-below-the-buttons
#[test]
fn the_reference_stands_below_the_window_buttons() {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GW_CHILD, GW_HWNDNEXT, GetWindow,
    };
    use ::windows::core::w;

    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let content = TestWindow::child_of(&window);
    super::titlebar::set_titlebar_height(window.handle(), 40.0).expect("the title bar was not set");
    // default: FindWindowExW fails when the window has no child window of the class, which the test reports.
    let buttons =
        unsafe { FindWindowExW(Some(window.0), None, super::window_buttons::CLASS, None) }
            .expect("the window has no window of the class of the window buttons");
    let opened: Rc<RefCell<Option<Result<Value, String>>>> = Rc::default();
    let kept = opened.clone();
    call(
        window.handle(),
        "open",
        None,
        Box::new(move |value| *kept.borrow_mut() = Some(value)),
    );
    let answer = opened
        .borrow_mut()
        .take()
        .expect("the open answers at once");
    let edit = unsafe { FindWindowExW(Some(window.0), None, w!("EDIT"), None) };
    let mut order = Vec::new();
    // default: GetWindow answers a null window, which windows reports as an error, after the last child window.
    let mut child = unsafe { GetWindow(window.0, GW_CHILD) }.ok();
    while let Some(current) = child {
        order.push(current);
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    call(window.handle(), "close", None, Box::new(|_| {}));
    assert!(answer.is_ok(), "the reference was not opened: {answer:?}");
    let edit = edit.expect("the window has no control of the reference");
    assert_eq!(
        order,
        [buttons, edit, content.0],
        "the reference is not between the buttons and the content"
    );
}
