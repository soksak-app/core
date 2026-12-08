use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

type Log = Arc<Mutex<Vec<String>>>;

fn started() -> Arc<UiQueue> {
    let queue = Arc::new(UiQueue::new());
    queue.start(Box::new(|| Ok(())));
    queue
}

/// A wake that refuses while the returned flag is set.
fn refusing(queue: &UiQueue) -> Arc<AtomicBool> {
    let refusing = Arc::new(AtomicBool::new(true));
    let answer = refusing.clone();
    queue.start(Box::new(move || {
        if answer.load(Ordering::SeqCst) {
            Err("the message queue is full".to_string())
        } else {
            Ok(())
        }
    }));
    refusing
}

fn note(log: &Log, name: &str) -> Task {
    let log = log.clone();
    let name = name.to_string();
    Box::new(move || log.lock().unwrap().push(name))
}

fn noted(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}

// contract: platform.windows.ui-queue.tasks-run-in-order-once
#[test]
fn ui_tasks_run_in_their_order_once() {
    let queue = started();
    let log = Log::default();
    queue.add(note(&log, "first")).unwrap();
    queue.add(note(&log, "second")).unwrap();
    assert!(noted(&log).is_empty());
    queue.run();
    queue.run();
    assert_eq!(noted(&log), ["first", "second"]);
}

// contract: platform.windows.ui-queue.task-queued-by-task-waits-for-later-step
#[test]
fn a_ui_task_that_a_task_queues_waits_for_a_later_step() {
    let queue = started();
    let log = Log::default();
    let again = queue.clone();
    let second = note(&log, "second");
    let first = note(&log, "first");
    queue
        .add(Box::new(move || {
            first();
            again.add(second).unwrap();
        }))
        .unwrap();
    queue.run();
    assert_eq!(noted(&log), ["first"]);
    queue.run();
    assert_eq!(noted(&log), ["first", "second"]);
}

// contract: platform.windows.ui-queue.refused-task-never-runs
#[test]
fn a_ui_task_that_the_queue_refuses_never_runs() {
    let queue = UiQueue::new();
    let refusing = refusing(&queue);
    let log = Log::default();
    assert!(queue.add(note(&log, "refused")).is_err());
    refusing.store(false, Ordering::SeqCst);
    queue.add(note(&log, "accepted")).unwrap();
    queue.run();
    assert_eq!(noted(&log), ["accepted"]);
}

// contract: platform.windows.ui-queue.refuses-before-its-thread
#[test]
fn a_ui_queue_before_its_thread_refuses_a_task() {
    let queue = UiQueue::new();
    let log = Log::default();
    let refused = queue.add(note(&log, "early")).unwrap_err();
    assert_eq!(refused, "the UI thread has not started");
    queue.run();
    assert!(noted(&log).is_empty());
}
