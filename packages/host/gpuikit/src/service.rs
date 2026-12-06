//! The main-thread service of the GPUI application: the language host library and the framework adapter reach
//! the application context of GPUI from any thread through it (docs/spec/hosts.md).

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit as gpui;
use std::sync::OnceLock;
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

static REQUESTS: OnceLock<mpsc::UnboundedSender<Request>> = OnceLock::new();

/// The thread of the GPUI application, which runs its event loop.
static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

// The application context that `update` uses on the main thread, which `start` holds there.
thread_local! {
    static CONTEXT: std::cell::OnceCell<AsyncApp> = const { std::cell::OnceCell::new() };
}

/// Starts the service of the application. The task that receives the requests runs until the application ends.
pub fn start(cx: &mut App) {
    let (sender, mut receiver) = mpsc::unbounded::<Request>();
    REQUESTS.get_or_init(|| sender);
    MAIN_THREAD.get_or_init(|| std::thread::current().id());
    CONTEXT.with(|context| {
        context.get_or_init(|| cx.to_async());
    });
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
    let requests = REQUESTS
        .get()
        .ok_or("the GPUI application is not running")?;
    requests
        .unbounded_send(Request::Task(task))
        .map_err(|_| "the GPUI application is not running".to_string())
}

/// Runs task, which holds values of the main thread, with the application context in a later turn of the main thread. Call it on
/// the main thread, also inside an update of the application.
pub(crate) fn post_here(task: Box<dyn FnOnce(&mut App)>) -> Result<(), String> {
    if !is_main_thread() {
        return Err("a task of the main thread was posted from another thread".to_string());
    }
    let cx = CONTEXT
        .with(|context| context.get().cloned())
        .ok_or("the GPUI application is not running")?;
    cx.spawn(async move |cx| cx.update(task)).detach();
    Ok(())
}

/// Runs step on the main thread outside an update of the application and returns without waiting for it.
pub(crate) fn post_step(step: Box<dyn FnOnce() + Send>) -> Result<(), String> {
    let requests = REQUESTS
        .get()
        .ok_or("the GPUI application is not running")?;
    requests
        .unbounded_send(Request::Step(step))
        .map_err(|_| "the GPUI application is not running".to_string())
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
            .with(|context| context.get().cloned())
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

#[cfg(test)]
#[path = "../tests/service/service_test.rs"]
mod service_test;
