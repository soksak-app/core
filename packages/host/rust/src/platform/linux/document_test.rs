use super::*;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CallbackDrop(Arc<AtomicUsize>);

impl Drop for CallbackDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

// A callback that closes its region releases the receivers of the region, and the closure that runs stays alive until it returns.
fn callback_retirement(kind: &str) {
    const DOCUMENT: Handle = 1;
    let dropped = Arc::new(AtomicUsize::new(0));
    let observed = Arc::new(AtomicUsize::new(usize::MAX));
    let witness = CallbackDrop(dropped.clone());
    let count = dropped.clone();
    let observed_during = observed.clone();
    let run = move || {
        std::hint::black_box(&witness);
        release_receivers(DOCUMENT);
        observed_during.store(count.load(Ordering::SeqCst), Ordering::SeqCst);
    };
    let text = CString::new("value").unwrap();
    match kind {
        "changed" => {
            let callback: Box<dyn Fn(String)> = Box::new(move |_| run());
            let receiver = Box::into_raw(Box::new(Receiver(callback.into())));
            RECEIVERS.with(|all| all.borrow_mut().insert(DOCUMENT, receiver));
            changed(receiver as usize, text.as_ptr().cast_mut());
        }
        "event" => {
            let callback: Box<dyn Fn(String) + Send> = Box::new(move |_| run());
            let receiver = Box::into_raw(Box::new(EventReceiver(callback.into())));
            EVENTS.with(|all| all.borrow_mut().insert(DOCUMENT, receiver));
            event(receiver as usize, text.as_ptr().cast_mut());
        }
        "ended" => {
            let callback: Box<dyn Fn() + Send> = Box::new(run);
            let receiver = Box::into_raw(Box::new(EndedReceiver(callback.into())));
            VIEW_ENDS.with(|all| all.borrow_mut().insert(DOCUMENT, receiver));
            ended(receiver as usize);
        }
        "responsiveness" => {
            let callback: Box<dyn Fn(bool) + Send> = Box::new(move |_| run());
            let receiver = Box::into_raw(Box::new(ResponsivenessReceiver(callback.into())));
            VIEW_RESPONSIVENESS.with(|all| all.borrow_mut().insert(DOCUMENT, receiver));
            responsiveness(receiver as usize, false);
        }
        _ => panic!("unknown callback kind {kind}"),
    }
    assert_eq!(
        observed.load(Ordering::SeqCst),
        0,
        "{kind} callback was dropped while it was executing"
    );
    assert_eq!(
        dropped.load(Ordering::SeqCst),
        1,
        "{kind} callback was not released after it returned"
    );
}

// contract: document-callback.retirement-keeps-active-callback-alive
#[test]
fn callback_lifetime_changed_survives_document_retirement() {
    callback_retirement("changed");
}

// contract: document-callback.retirement-keeps-active-callback-alive
#[test]
fn callback_lifetime_event_survives_document_retirement() {
    callback_retirement("event");
}

// contract: document-callback.retirement-keeps-active-callback-alive
#[test]
fn callback_lifetime_ended_survives_document_retirement() {
    callback_retirement("ended");
}

// contract: document-callback.retirement-keeps-active-callback-alive
#[test]
fn callback_lifetime_responsiveness_survives_document_retirement() {
    callback_retirement("responsiveness");
}

// The one reply of a query reaches its receiver, which the callback releases.
// contract: platform.linux.document-reply-is-delivered-to-its-receiver-once
#[test]
fn a_reply_reaches_its_receiver_once() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let reply = Box::into_raw(Box::new(ReplyReceiver(Box::new(move |value| {
        sender.send(value).unwrap();
    }))));
    let text = CString::new("{\"media\":false}").unwrap();
    replied(reply as usize, text.as_ptr().cast_mut());
    assert_eq!(receiver.recv().unwrap(), "{\"media\":false}");
    assert!(
        receiver.try_recv().is_err(),
        "the reply arrived more than once"
    );
}

// A capture path that a C text cannot carry is refused with its error, and the native layer receives no call.
// contract: platform.linux.document-capture-refuses-a-nul
#[test]
fn a_capture_refuses_a_nul_in_the_path() {
    let result = capture(
        1,
        "{\"mode\":\"still\"}",
        "/probe/a\0b.png",
        Box::new(|value| panic!("the capture replied {value}")),
    );
    assert_eq!(
        result,
        Err("path must not contain a NUL character".to_string())
    );
}
