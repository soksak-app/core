use std::sync::Arc;

use super::*;
use crate::endpoint::Service;
use crate::test_framework::{FixtureFrontend, application, application_without_main_page};

/// The answer of the diagnostic method name with params for the window of app that params names. The modal holds of the
/// diagnostics are kept by window name for the whole process, so each test names a window of its own.
fn answer_of(
    app: &crate::framework::AppHandle,
    name: &str,
    params: Value,
) -> Result<Value, Failure> {
    let label = params["window"].as_str().expect("the params name a window");
    let window = app.window_of(Arc::new(FixtureFrontend::named(label)));
    let Value::Object(params) = params else {
        panic!("the params of {name} are no object");
    };
    call(&Host(app.clone()), &window, name, params, None)
}

// contract: diagnostics.main-page-methods.answer-no-main-page
#[test]
fn a_framework_without_a_main_page_answers_the_main_page_methods() {
    let app = application_without_main_page();
    for (name, params) in [
        (
            "diagnostics.page.request",
            json!({"window": "window-a", "path": "/index.html"}),
        ),
        (
            "diagnostics.page.calls",
            json!({"window": "window-a", "count": 1}),
        ),
        (
            "diagnostics.host.events",
            json!({"window": "window-a", "count": 1}),
        ),
        ("diagnostics.page.collect", json!({"window": "window-a"})),
    ] {
        let failure = answer_of(&app, name, params).unwrap_err();
        assert_eq!(
            failure.message, "the fixture host has no main page",
            "{name} answered {failure:?}"
        );
    }
}

// contract: diagnostics.modal-methods.answer-no-modal-web-views
#[test]
fn a_framework_without_a_main_page_answers_the_modal_methods() {
    let app = application_without_main_page();
    for (name, params) in [
        (
            "diagnostics.modal.hold",
            json!({"window": "window-modal", "on": true}),
        ),
        ("diagnostics.modal.held", json!({"window": "window-modal"})),
    ] {
        let failure = answer_of(&app, name, params).unwrap_err();
        assert_eq!(
            failure.message, "the fixture host has no modal web views",
            "{name} answered {failure:?}"
        );
    }
}

// contract: diagnostics.main-page-methods.answer-no-main-page, diagnostics.modal-methods.answer-no-modal-web-views
#[test]
fn a_missing_window_is_answered_before_the_main_page() {
    let app = application_without_main_page();
    app.manage(crate::windows::Windows::default());
    for name in ["diagnostics.page.collect", "diagnostics.modal.held"] {
        let failure = Host(app.clone())
            .call("window-b", name, Map::new(), None)
            .unwrap_err();
        assert_eq!(
            failure,
            crate::endpoint::missing_window("window-b"),
            "{name} answered a missing window"
        );
    }
}

// contract: diagnostics.modal-methods.answer-no-modal-web-views
#[test]
fn a_framework_with_a_main_page_reaches_the_modal_method() {
    let failure = answer_of(
        &application(),
        "diagnostics.modal.held",
        json!({"window": "window-main-page"}),
    )
    .unwrap_err();
    assert_eq!(
        failure.message,
        "modal content answers are not held in this window"
    );
}
