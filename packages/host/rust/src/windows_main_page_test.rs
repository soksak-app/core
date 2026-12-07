use std::cell::RefCell;
use std::sync::Arc;

use crate::test_framework::{FixtureFrontend, application_without_main_page};
use crate::windows::{NewWindowShow, main_webview, show_new_window};

/// Records the steps that put a new window on the screen, in place of the platform and the native window.
#[derive(Default)]
struct ShowSteps {
    calls: RefCell<Vec<&'static str>>,
}

impl NewWindowShow for ShowSteps {
    fn place(&self) -> Result<(), String> {
        self.calls.borrow_mut().push("place");
        Ok(())
    }

    fn reveal(&self) -> Result<(), String> {
        self.calls.borrow_mut().push("reveal");
        Ok(())
    }

    fn show(&self) -> Result<(), String> {
        self.calls.borrow_mut().push("show");
        Ok(())
    }
}

/// A window of a framework without a main page has no main web view: the registration asks the framework for none, so it
/// registers no main web view and receives no dropped file through one, and the window shows without the reveal after a load,
/// because no page loads in it.
// contract: application.window.no-main-page-calls-no-main-web-view
#[test]
fn a_window_without_a_main_page_calls_no_main_web_view_operation() {
    let app = application_without_main_page();
    let window = app.window_of(Arc::new(FixtureFrontend::named("main")));
    let platform = crate::platform::current().unwrap();
    assert_eq!(main_webview(&window, platform), Ok(None));
    let steps = ShowSteps::default();
    show_new_window(&steps, false).unwrap();
    assert_eq!(
        *steps.calls.borrow(),
        ["place", "show"],
        "a window without a main page must be placed and shown without the reveal after a load"
    );
}
