use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;

use crate::windows::use_owner_facts;

/// host.window reads the AppKit facts of the window in a main-thread step and the order of the window from the window
/// server after that step: the read of the window list holds the main thread for milliseconds, and an answer of a
/// preparation that waits for the main thread waits behind it (docs/spec/hosts.md).
// contract: exposure.window.order-read-after-the-main-thread-step
#[test]
fn the_window_facts_ask_the_window_server_after_the_main_thread_step() {
    let inside = Arc::new(AtomicBool::new(false));
    let began = Arc::new(Mutex::new(Vec::new()));
    let finished = Arc::new(Mutex::new(Vec::new()));
    let step_inside = inside.clone();
    let (work_inside, work_began) = (inside.clone(), began.clone());
    let (finish_inside, finish_finished) = (inside.clone(), finished.clone());
    let (facts, value) = use_owner_facts(
        (),
        move |step| {
            step_inside.store(true, Ordering::SeqCst);
            step();
            step_inside.store(false, Ordering::SeqCst);
            Ok(())
        },
        |_| Ok(Some(1)),
        move |_| {
            work_began
                .lock()
                .unwrap()
                .push(work_inside.load(Ordering::SeqCst));
            Ok(("read", 7))
        },
        move |read| {
            assert_eq!(
                read, "read",
                "the finish takes the read that the work began"
            );
            finish_finished
                .lock()
                .unwrap()
                .push(finish_inside.load(Ordering::SeqCst));
            Ok(json!({"order": null}))
        },
    )
    .unwrap();
    assert_eq!((facts, value), (json!({"order": null}), 7));
    assert_eq!(
        (
            began.lock().unwrap().clone(),
            finished.lock().unwrap().clone()
        ),
        (vec![true], vec![false]),
        "the facts began once inside the step and finished once after it"
    );
}
