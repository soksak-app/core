//! The main-thread service of the GPUI application: the language host library and the framework adapter reach
//! the application context of GPUI from any thread through it (docs/spec/hosts.md).

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit as gpui;
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;

use gpui::{App, AsyncApp};

/// One request of the main-thread service.
enum Request {
    /// A task that runs with the application context on the main thread.
    Task(Box<dyn FnOnce(&mut App) + Send>),
    /// Host work that runs on the main thread outside an update of the application, so the work can update the application
    /// itself through `update`, as a command that opens a window does.
    Step(Box<dyn FnOnce() + Send>),
}

/// The queue of the service of the running application, which `start` replaces for a later application of the process.
static REQUESTS: Mutex<Option<mpsc::UnboundedSender<Request>>> = Mutex::new(None);

/// The thread of the GPUI application, which runs its event loop.
static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

// The application context that `update` uses on the main thread, which `start` holds there.
thread_local! {
    static CONTEXT: std::cell::RefCell<Option<AsyncApp>> = const { std::cell::RefCell::new(None) };
}

/// Starts the service of the application. The task that receives the requests runs until the application ends. A later
/// application of the process, as each test of a main-thread test target runs one, replaces the queue and the context of the
/// earlier application, whose task ended with it, as a later start of the GLib main context replaces its ready call
/// (`main_context.h` of the native library).
pub fn start(cx: &mut App) {
    let (sender, mut receiver) = mpsc::unbounded::<Request>();
    *crate::frontend::locked(&REQUESTS, "service requests") = Some(sender);
    MAIN_THREAD.get_or_init(|| std::thread::current().id());
    CONTEXT.with(|context| *context.borrow_mut() = Some(cx.to_async()));
    cx.spawn(async move |cx| {
        while let Some(request) = receiver.next().await {
            match request {
                Request::Task(task) => cx.update(|cx| task(cx)),
                Request::Step(step) => step(),
            }
            crate::platform::current().wake_main_context();
        }
    })
    .detach();
}

/// Whether the calling thread is the thread of the GPUI application.
pub(crate) fn is_main_thread() -> bool {
    MAIN_THREAD
        .get()
        .is_some_and(|main| std::thread::current().id() == *main)
}

/// Runs task with the application context on the main thread and returns without waiting for it.
pub(crate) fn post(task: Box<dyn FnOnce(&mut App) + Send>) -> Result<(), String> {
    send(Request::Task(task))
}

/// Sends request to the queue of the service of the running application.
fn send(request: Request) -> Result<(), String> {
    crate::frontend::locked(&REQUESTS, "service requests")
        .as_ref()
        .ok_or("the GPUI application is not running")?
        .unbounded_send(request)
        .map_err(|_| "the GPUI application is not running".to_string())
}

/// Runs task, which holds values of the main thread, with the application context in a later turn of the main thread. Call it on
/// the main thread, also inside an update of the application.
pub(crate) fn post_here(task: Box<dyn FnOnce(&mut App)>) -> Result<(), String> {
    if !is_main_thread() {
        return Err("a task of the main thread was posted from another thread".to_string());
    }
    let cx = CONTEXT
        .with(|context| context.borrow().clone())
        .ok_or("the GPUI application is not running")?;
    cx.spawn(async move |cx| cx.update(task)).detach();
    Ok(())
}

/// Runs step on the main thread outside an update of the application and returns without waiting for it.
pub(crate) fn post_step(step: Box<dyn FnOnce() + Send>) -> Result<(), String> {
    send(Request::Step(step))
}

/// Runs show on the main thread outside an update of the application and waits on the calling thread for the answer that show
/// gives its receiver later, after the main thread returned to the event loop of GPUI, as a panel answers when the person closes
/// it. The main thread runs that loop and cannot wait there for the answer, so a call on the main thread is refused with an error
/// that names the work what.
pub fn answer_later<T: Send + 'static>(
    what: &str,
    show: impl FnOnce(Box<dyn FnOnce(T)>) + Send + 'static,
) -> Result<T, String> {
    if is_main_thread() {
        return Err(format!(
            "{what} answers after the main thread returned to its event loop, so the main thread cannot wait for it"
        ));
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    post_step(Box::new(move || {
        show(Box::new(move |answer| {
            // default: the calling thread waits for the answer, so its receiver ended only when that thread ended.
            let _ = sender.send(answer);
        }));
    }))?;
    receiver
        .recv()
        .map_err(|_| format!("{what} ended without an answer"))
}

/// Runs work on the main thread and returns its value. Work that the main thread itself starts runs there
/// directly, and a caller of another thread waits for the main thread, which runs the work outside an update of the
/// application.
pub(crate) fn on_main<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    MAIN_THREAD
        .get()
        .ok_or("the GPUI application is not running")?;
    if is_main_thread() {
        return Ok(work());
    }
    let (sender, receiver) = std::sync::mpsc::channel::<T>();
    post_step(Box::new(move || {
        // default: a dropped receiver ends the wait of the caller with its error.
        let _ = sender.send(work());
    }))?;
    receiver
        .recv()
        .map_err(|_| "the main thread ended before it ran a task of the framework".to_string())
}

/// Runs work with the application context on the main thread and returns its value. On the main thread the work
/// updates the application at once, because the host work of the main thread runs outside an update of the application
/// and a step that posted the work and waited for it would wait for itself; a caller of another thread waits for the main
/// thread.
pub fn update<T: Send + 'static>(
    work: impl FnOnce(&mut App) -> T + Send + 'static,
) -> Result<T, String> {
    if is_main_thread() {
        let cx = CONTEXT
            .with(|context| context.borrow().clone())
            .ok_or("the GPUI application is not running")?;
        return Ok(cx.update(work));
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    post(Box::new(move |cx| {
        // default: a dropped receiver ends the wait of the caller with its error.
        let _ = sender.send(work(cx));
    }))?;
    receiver
        .recv()
        .map_err(|_| "the main thread ended before it updated the application".to_string())
}

/// The queue of the service for a test that runs the queued steps itself, in the order that it chooses. The queue is one for
/// the process, so a test that replaces it holds it for its whole run.
#[cfg(test)]
pub(crate) struct TestQueue {
    _serial: std::sync::MutexGuard<'static, ()>,
    receiver: mpsc::UnboundedReceiver<Request>,
}

/// The sender of the work that the main thread of the tests runs.
#[cfg(test)]
type TestMainSender = std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>;

/// The main thread of the service in the tests: one thread for the process, because the main thread of the service is set
/// once, which runs the work that `on_test_main` sends it.
#[cfg(test)]
fn test_main_thread() -> &'static Mutex<TestMainSender> {
    static THREAD: OnceLock<Mutex<TestMainSender>> = OnceLock::new();
    THREAD.get_or_init(|| {
        let (sender, receiver) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let (named, ready) = std::sync::mpsc::channel();
        soksak_host::routine::spawn_named("test main thread", move || {
            named
                .send(MAIN_THREAD.set(std::thread::current().id()).is_ok())
                .expect("the start of the main thread of the tests waits for its name");
            for work in receiver {
                work();
            }
        });
        assert!(
            ready.recv().expect("the main thread of the tests started"),
            "the main thread of the service was set before the main thread of the tests"
        );
        Mutex::new(sender)
    })
}

/// Runs work on the main thread of the service in the tests and returns its result.
#[cfg(test)]
pub(crate) fn on_test_main<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = std::sync::mpsc::channel();
    crate::frontend::locked(test_main_thread(), "test main thread")
        .send(Box::new(move || {
            sender
                .send(work())
                .expect("the caller of on_test_main waits for the result");
        }))
        .expect("the main thread of the tests runs");
    receiver
        .recv()
        .expect("the main thread of the tests ran the work")
}

#[cfg(test)]
static TEST_SERIAL: Mutex<()> = Mutex::new(());

#[cfg(test)]
impl TestQueue {
    /// Replaces the queue of the service with one that the test drains. The main thread of the service is the main thread of
    /// the tests (`on_test_main`), so the posts of the threads of a test go to the queue.
    pub(crate) fn take() -> Self {
        let serial = TEST_SERIAL
            .lock()
            // default: a test that failed while it held the queue leaves no state that a later test reads; the queue is replaced.
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        test_main_thread();
        let (sender, receiver) = mpsc::unbounded();
        *crate::frontend::locked(&REQUESTS, "service requests") = Some(sender);
        Self {
            _serial: serial,
            receiver,
        }
    }

    /// Waits for the next posted step and returns it without running it.
    pub(crate) fn next_step(&mut self) -> Box<dyn FnOnce() + Send> {
        match futures::executor::block_on(self.receiver.next()) {
            Some(Request::Step(step)) => step,
            Some(Request::Task(_)) => panic!("a task was posted where a step was expected"),
            None => panic!("the queue of the service ended"),
        }
    }
}

#[cfg(test)]
#[path = "../tests/service/service_test.rs"]
mod service_test;
