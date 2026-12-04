//! Checks that a poisoned state lock of the deep link queue is recovered and the queue still holds and runs the links.

use std::sync::{Arc, Mutex, mpsc};

use super::DeepLinkQueue;

/// Poisons the lock by panicking while its guard is held.
fn poison<T>(lock: &Mutex<T>) {
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = lock.lock().unwrap();
            panic!("the test poisons the lock");
        }))
        .is_err(),
        "the closure must panic"
    );
    assert!(lock.is_poisoned(), "the lock was not poisoned");
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_queue_lock_still_holds_and_runs_the_links_in_order() {
    let queue = Arc::new(DeepLinkQueue::new());
    poison(&queue.state);
    let (sender, received) = mpsc::channel();
    let run = move |value: &str| {
        sender
            .send(value.to_string())
            .expect("the test receives the links");
    };
    queue.keep("soksak://first".to_string(), run.clone());
    assert!(
        received.try_recv().is_err(),
        "a link ran before the queue was ready"
    );
    queue.ready(run.clone());
    queue.keep("soksak://second".to_string(), run);
    let ran = [
        received.recv().expect("the queue runs the first link"),
        received.recv().expect("the queue runs the second link"),
    ];
    assert_eq!(
        ran,
        ["soksak://first", "soksak://second"],
        "the links did not run in arrival order while the queue lock was poisoned"
    );
}
