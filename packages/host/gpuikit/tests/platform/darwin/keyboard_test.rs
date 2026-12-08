//! The keyboard of a GPUI window beside the views of the host on macOS (src/platform/darwin/darwin.rs). A key equivalent, such as
//! an arrow key, reaches the GPUI view through `performKeyEquivalent:` also while a view beside it holds the keyboard, and GPUI
//! passes such a key to the input context of its view. Under an input method that context hands the key to the input method a
//! second time, which typed the character of the key (U+001C to U+001F for the arrow keys) into the page that held the keyboard.

use gpui_kit as gpui;
use gpui_kit::AppContext as _;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, class, msg_send};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSPoint;

/// The time limit of the test, after which it fails.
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

/// Ends the process with the failure of the test name when the test has not ended within LIMIT. The watch ends when the test
/// drops the sender that this function returns.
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

/// Ends the run loop of the application, so `run` returns to the test; the stop takes effect after the run loop handles an
/// event, so an event of the application follows it.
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

/// AppKit gives key input only to the input context of the first responder of the window. The GPUI view offers an input context
/// while it holds the keyboard, and none while a view beside it, such as the web view of a page, holds it, so GPUI hands no key of
/// that view to the input method.
// contract: gpuikit.platform.keys-beside-the-gpui-view-reach-no-input-context-of-it
pub fn the_gpui_view_offers_an_input_context_only_while_it_holds_the_keyboard() -> Result<(), String>
{
    let _watch =
        end_after_limit("the_gpui_view_offers_an_input_context_only_while_it_holds_the_keyboard");
    let application = soksak_host_gpuikit::platform::darwin::application_for_test()?;
    let answer: std::rc::Rc<std::cell::RefCell<Option<Result<(), String>>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    let shared = std::rc::Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let result = cx
            .open_window(
                // The window takes no focus and stays hidden, so the test activates no application and the views are not shown.
                gpui::WindowOptions { focus: false, show: false, ..Default::default() },
                |_, cx| cx.new(|_| Empty),
            )
            .map_err(|error| format!("open window: {error}"))
            .and_then(|handle| {
                handle
                    .update(cx, |_, window, _| {
                        soksak_host_gpuikit::platform::darwin::input_contexts_beside_a_text_view_for_test(window)
                    })
                    .map_err(|error| format!("update window: {error}"))
                    .and_then(|read| read)
            })
            .and_then(|(beside, holding)| match (beside, holding) {
                (false, true) => Ok(()),
                (beside, holding) => Err(format!(
                    "the GPUI view offers an input context while a text view beside it holds the keyboard: {beside}, and while it holds the keyboard: {holding}"
                )),
            });
        *shared.borrow_mut() = Some(result);
        stop_application();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it answered".to_string()))
}
