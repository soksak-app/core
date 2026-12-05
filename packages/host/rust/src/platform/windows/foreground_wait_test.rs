use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use super::*;

/// A source of a wait for the foreground that a test drives: the test sets the foreground, sends the changes and fires the bound,
/// and the stage records each watch, stop, bound and cancel.
#[derive(Default)]
struct Stage {
    foreground: u32,
    refuse: Option<String>,
    changed: Option<Rc<dyn Fn()>>,
    bound: Option<Box<dyn FnOnce()>>,
    log: Vec<String>,
    answers: Vec<Result<(), String>>,
}

type Shared = Rc<RefCell<Stage>>;

fn source(stage: &Shared) -> ForegroundSource<u32> {
    let (read, watch, after) = (stage.clone(), stage.clone(), stage.clone());
    ForegroundSource {
        read: Box::new(move || {
            let mut stage = read.borrow_mut();
            stage.log.push("read".into());
            stage.foreground
        }),
        watch: Box::new(move |changed| {
            let mut stage = watch.borrow_mut();
            if let Some(refused) = stage.refuse.clone() {
                return Err(refused);
            }
            stage.log.push("watch".into());
            stage.changed = Some(Rc::from(changed));
            let stopped = watch.clone();
            Ok(Box::new(move || {
                stopped.borrow_mut().log.push("stop".into())
            }))
        }),
        after: Box::new(move |wait, fire| {
            let mut stage = after.borrow_mut();
            stage.log.push(format!("bound {wait:?}"));
            stage.bound = Some(fire);
            let cancelled = after.clone();
            Box::new(move || cancelled.borrow_mut().log.push("cancel".into()))
        }),
    }
}

fn wait(stage: &Shared, window: u32) {
    let answered = stage.clone();
    wait_foreground(
        window,
        source(stage),
        Duration::from_secs(5),
        Box::new(move |result| {
            let mut stage = answered.borrow_mut();
            stage.log.push("done".into());
            stage.answers.push(result);
        }),
    );
}

fn change(stage: &Shared, foreground: u32) {
    stage.borrow_mut().foreground = foreground;
    let changed = stage
        .borrow()
        .changed
        .clone()
        .expect("the wait watches the foreground");
    changed();
}

// contract: platform.windows.foreground.change-ends-the-wait
#[test]
fn a_foreground_change_to_the_window_ends_the_wait() {
    let stage: Shared = Rc::new(RefCell::new(Stage {
        foreground: 1,
        ..Stage::default()
    }));
    wait(&stage, 7);
    change(&stage, 3);
    change(&stage, 7);
    change(&stage, 7);
    let stage = stage.borrow();
    assert_eq!(
        stage.log,
        [
            "watch", "read", "bound 5s", "read", "read", "stop", "cancel", "done"
        ]
    );
    assert_eq!(stage.answers, [Ok(())]);
}

// contract: platform.windows.foreground.window-in-front-ends-at-once
#[test]
fn a_window_that_holds_the_foreground_ends_the_wait_at_once() {
    let stage: Shared = Rc::new(RefCell::new(Stage {
        foreground: 7,
        ..Stage::default()
    }));
    wait(&stage, 7);
    let stage = stage.borrow();
    assert_eq!(stage.log, ["watch", "read", "stop", "done"]);
    assert_eq!(stage.answers, [Ok(())]);
    assert!(stage.bound.is_none());
}

// contract: platform.windows.foreground.bound-ends-the-wait
#[test]
fn the_bound_ends_a_wait_that_no_change_ends() {
    let stage: Shared = Rc::new(RefCell::new(Stage {
        foreground: 1,
        ..Stage::default()
    }));
    wait(&stage, 7);
    let fire = stage
        .borrow_mut()
        .bound
        .take()
        .expect("the wait starts its bound");
    fire();
    change(&stage, 7);
    let stage = stage.borrow();
    assert_eq!(
        stage.log,
        ["watch", "read", "bound 5s", "stop", "cancel", "done"]
    );
    assert_eq!(
        stage.answers,
        [Err(
            "the system did not give the window the foreground within 5s".to_string()
        )]
    );
}

// contract: platform.windows.foreground.refused-watch-fails-the-wait
#[test]
fn a_refused_watch_fails_the_wait_without_a_bound() {
    let stage: Shared = Rc::new(RefCell::new(Stage {
        foreground: 1,
        refuse: Some("SetWinEventHook: refused".into()),
        ..Stage::default()
    }));
    wait(&stage, 7);
    let stage = stage.borrow();
    assert_eq!(stage.log, ["done"]);
    assert_eq!(
        stage.answers,
        [Err("foreground watch: SetWinEventHook: refused".to_string())]
    );
}
