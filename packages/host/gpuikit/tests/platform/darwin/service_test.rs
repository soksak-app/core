//! The main-thread service of the GPUI application on macOS (src/service.rs): a step that a thread posts through the framework runs
//! on the main thread outside an update of the application, so the step updates the application itself.

use gpui_kit as gpui;
use gpui_kit::AppContext as _;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, class, msg_send};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSPoint;

/// The time limit of a test, after which it fails.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

struct Empty;

impl gpui::Render for Empty {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        gpui::Empty
    }
}

/// Ends the process with the failure of the test name when the test has not ended within LIMIT: a main thread that waits for
/// itself never returns to the runner. The watch ends when the test drops the sender that this function returns.
fn end_after_limit(name: &'static str) -> std::sync::mpsc::Sender<()> {
    let (watch, ended) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = ended.recv_timeout(LIMIT) {
            println!("failed {name}: the test did not end within {LIMIT:?}");
            std::process::exit(1);
        }
    });
    watch
}

/// Ends the run loop of the application, so `run` returns to the test: the quit of GPUI on macOS terminates the process, which
/// would end the runner before it reports the test. The stop takes effect after the run loop handles an event, so an event of
/// the application follows it.
fn stop_application() {
    let Some(main) = MainThreadMarker::new() else {
        println!("failed: the stop of the application ran outside the main thread");
        std::process::exit(1);
    };
    let application = NSApplication::sharedApplication(main);
    application.stop(None);
    // SAFETY: the class method takes these values and a null graphics context, and returns an autoreleased event or nil.
    let event: Option<Retained<NSEvent>> = unsafe {
        msg_send![
            class!(NSEvent),
            otherEventWithType: NSEventType::ApplicationDefined,
            location: NSPoint::new(0.0, 0.0),
            modifierFlags: NSEventModifierFlags::empty(),
            timestamp: 0.0f64,
            windowNumber: 0isize,
            context: std::ptr::null_mut::<AnyObject>(),
            subtype: 0i16,
            data1: 0isize,
            data2: 0isize
        ]
    };
    match event {
        Some(event) => application.postEvent_atStart(&event, true),
        None => {
            println!("failed: AppKit made no event that ends the run loop");
            std::process::exit(1);
        }
    }
}

// The library runs a command of a page or of the endpoint on the main thread in a step that a thread of its own posts through
// the framework, and the command that opens a project in a new window or opens a new window opens the window inside that step.
// contract: gpuikit.service.main-thread-step-opens-a-window
pub fn a_step_of_the_main_thread_opens_a_window_at_once() -> Result<(), String> {
    use soksak_host::framework::Framework as _;
    use soksak_host_gpuikit::service;
    use std::cell::RefCell;
    use std::rc::Rc;

    let _watch = end_after_limit("a_step_of_the_main_thread_opens_a_window_at_once");
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let shared = Rc::clone(&answer);
    gpui::application().run(move |cx: &mut gpui::App| {
        service::start(cx);
        let (opened, mut openings) = futures::channel::mpsc::unbounded::<Result<(), String>>();
        std::thread::spawn(move || {
            let (stepped, steps) = std::sync::mpsc::channel();
            let posted = soksak_host_gpuikit::Framework.post(Box::new(move || {
                let window = service::update(|cx| {
                    cx.open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                        .map(drop)
                        .map_err(|error| format!("open window: {error}"))
                });
                // default: the thread of the test waits for this answer until it ends.
                let _ = stepped.send(window);
            }));
            let window = match posted {
                Ok(()) => steps
                    .recv()
                    .map_err(|_| "the step ended without an answer".to_string())
                    .and_then(|window| window.and_then(|window| window)),
                Err(error) => Err(format!("post: {error}")),
            };
            // default: the application ended before the answer, which leaves the test without an answer and fails it.
            let _ = opened.unbounded_send(window);
        });
        cx.spawn(async move |_| {
            let window = futures::StreamExt::next(&mut openings)
                .await
                .unwrap_or_else(|| {
                    Err("the thread of the test ended without an answer".to_string())
                });
            *shared.borrow_mut() = Some(window);
            stop_application();
        })
        .detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it answered".to_string()))
}
