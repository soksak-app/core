//! The wait of an activation for the foreground: it watches the changes of the foreground and ends at the change that gives the window
//! the foreground, or at its bound. The parts that read, watch and time are given, so the wait is the same on every platform of a test.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Ends something that runs: a watch or a bound.
pub(crate) type Stop = Box<dyn FnOnce()>;
/// Starts a watch of the foreground with its listener.
pub(crate) type Watch = Box<dyn FnOnce(Box<dyn Fn()>) -> Result<Stop, String>>;
/// Starts a bound: its task runs once after the wait unless its stop ran.
pub(crate) type After = Box<dyn FnOnce(Duration, Box<dyn FnOnce()>) -> Stop>;
/// The answer of a wait.
pub(crate) type Done = Box<dyn FnOnce(Result<(), String>)>;

/// What a wait for the foreground reads and watches. `read` returns the foreground window; `watch` calls its listener at each change
/// of the foreground until its stop, and its calls arrive as later steps of the UI thread; `after` runs its task once after the wait
/// unless its stop ran.
pub(crate) struct ForegroundSource<W> {
    pub read: Box<dyn Fn() -> W>,
    pub watch: Watch,
    pub after: After,
}

struct Waiting {
    done: Option<Done>,
    stop: Option<Stop>,
    cancel: Option<Stop>,
}

fn end(state: &Rc<RefCell<Waiting>>, result: Result<(), String>) {
    let (done, stop, cancel) = {
        let mut waiting = state.borrow_mut();
        (
            waiting.done.take(),
            waiting.stop.take(),
            waiting.cancel.take(),
        )
    };
    let Some(done) = done else {
        return;
    };
    if let Some(stop) = stop {
        stop();
    }
    if let Some(cancel) = cancel {
        cancel();
    }
    done(result);
}

/// Calls done once: with `Ok` when window holds the foreground, or with an error when the watch is refused or when no change gave
/// window the foreground within bound. The watch starts before the first read, so a change between the read and the watch is not
/// lost. The end stops the watch and the bound. Call it on the UI thread.
pub(crate) fn wait_foreground<W: PartialEq + 'static>(
    window: W,
    source: ForegroundSource<W>,
    bound: Duration,
    done: Done,
) {
    let state = Rc::new(RefCell::new(Waiting {
        done: Some(done),
        stop: None,
        cancel: None,
    }));
    let read = Rc::new(source.read);
    let check: Rc<dyn Fn()> = {
        let state = state.clone();
        Rc::new(move || {
            if state.borrow().done.is_some() && read() == window {
                end(&state, Ok(()));
            }
        })
    };
    let listener = check.clone();
    let stop = match (source.watch)(Box::new(move || listener())) {
        Ok(stop) => stop,
        Err(error) => {
            end(&state, Err(format!("foreground watch: {error}")));
            return;
        }
    };
    state.borrow_mut().stop = Some(stop);
    check();
    if state.borrow().done.is_none() {
        return;
    }
    let late = state.clone();
    // timer bound foreground change: the system may refuse the foreground to a process that is not in front, and a refusal gives no
    // change of the foreground, so the wait ends with that answer after bound.
    let cancel = (source.after)(
        bound,
        Box::new(move || {
            end(
                &late,
                Err(format!(
                    "the system did not give the window the foreground within {bound:?}"
                )),
            )
        }),
    );
    state.borrow_mut().cancel = Some(cancel);
}

#[cfg(test)]
#[path = "foreground_wait_test.rs"]
mod tests;
