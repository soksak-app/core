//! Tests of the calls of the page that the GPUI adapter answers: the dispatch of a registered method and the reply of a call.

use std::sync::Arc;

use serde_json::{Value, json};
use soksak_host::framework::{AppHandle, InvokeBody};

use super::{Reply, dispatch, stream_script};
use crate::frontend::{Frontend, Record};

/// Runs dispatch for method with the arguments args from the webview of label in a window of a record that no AppKit window
/// holds. A method whose arguments do not decode answers the decoding error before the call reaches the application or the window.
fn call_from(label: &str, method: &str, args: Value) -> Result<Value, String> {
    let app = AppHandle::new(Arc::new(crate::Framework));
    let frontend: Arc<dyn soksak_host::framework::Frontend> =
        Arc::new(Frontend::new(Arc::new(Record::new("main".to_string()))));
    assert_eq!(frontend.name(), "main");
    let window = app.window_of(Arc::clone(&frontend));
    let webview = app.webview_of(frontend, label);
    dispatch(&app, &window, &webview, method, &InvokeBody::Json(&args))
}

/// Runs dispatch for method with the arguments args from the main webview of the window.
fn call(method: &str, args: Value) -> Result<Value, String> {
    call_from("main", method, args)
}

// contract: sidecars.window-send.mounted-view-surface-is-refused
#[test]
fn a_window_sidecar_send_from_a_view_webview_is_refused_through_the_dispatch() {
    assert_eq!(
        call_from(
            "soksak://plugin/agents",
            "sidecar_send",
            json!({"sidecar": "fixture-sidecar", "surface": "probe-surface", "body": {}, "cids": []}),
        )
        .unwrap_err(),
        "view sidecar sends require their original source generation"
    );
}

// contract: sidecars.window-send.main-and-surface-callers-are-admitted
#[test]
fn a_window_sidecar_send_from_the_main_or_a_surface_webview_is_admitted_by_the_refusal() {
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("main"),
        Ok(())
    );
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("surface-main-probe"),
        Ok(())
    );
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("soksak://plugin/agents/page"),
        Ok(())
    );
}

// contract: plugins.starter.rejects-invalid-request
#[test]
fn plugins_starter_rejects_an_invalid_request_through_the_dispatch() {
    assert_eq!(
        call("plugins_starter", json!({"request": {"state": 3}})).unwrap_err(),
        "argument request.state must be a string, not a number"
    );
}

// contract: projects.shown-command-is-registered
#[test]
fn the_dispatch_answers_the_project_shown_method() {
    // A registered method decodes its request; an unknown method names itself.
    let error = call("project_shown", json!({"request": 3})).unwrap_err();
    assert!(error.starts_with("argument request "), "{error}");
    assert_eq!(
        call("project_unknown", json!({})).unwrap_err(),
        "the page called no known method \"project_unknown\""
    );
}

// contract: binding.reply.absent-value-is-null
#[test]
fn a_reply_without_a_value_carries_null() {
    let reply = Reply {
        epoch: "e".to_string(),
        id: 7,
    };
    let message = reply.message(&Ok(Value::Null));
    assert_eq!(message, json!({"epoch": "e", "id": 7, "result": null}));
    assert!(message.as_object().unwrap().contains_key("result"));
}

// contract: gpuikit.bindings.view-source-event-is-json-text
#[test]
fn a_view_source_event_reaches_the_page_as_the_json_text_that_the_call_channel_parses() {
    // The call channel of the page parses the argument of stream with JSON.parse, so the argument is a string literal of the
    // JSON text of the event, not the JSON text itself, which JavaScript reads as an object.
    let text = r#"{"name":"view-call","value":{"surface":"tab-a","params":"a \"b\""}}"#;
    let script = stream_script(text).unwrap();
    let argument = script
        .strip_prefix("window.__soksak && window.__soksak.stream(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| {
            panic!("{script} does not call window.__soksak.stream with one argument")
        });
    let delivered: String = serde_json::from_str(argument)
        .unwrap_or_else(|error| panic!("the argument {argument} is no string literal: {error}"));
    assert_eq!(delivered, text);
}

// contract: settings.secret.host-calls
#[test]
fn secret_set_is_dispatched_and_decodes_its_arguments() {
    let error = call(
        "secret_set",
        json!({"plugin": 3, "key": "assets.path", "value": "v"}),
    )
    .unwrap_err();
    assert!(error.starts_with("argument plugin "), "{error}");
}

// contract: settings.secret.host-calls
#[test]
fn secret_delete_is_dispatched_and_decodes_its_arguments() {
    let error = call("secret_delete", json!({"plugin": "tty", "key": 3})).unwrap_err();
    assert!(error.starts_with("argument key "), "{error}");
}

// contract: settings.secret.host-calls
#[test]
fn secret_set_is_refused_to_a_view_webview_with_the_text_of_the_exposure_check() {
    // The plugin id is not an identifier, so a call that reached the keychain would fail for that reason, not write an item.
    assert_eq!(
        call_from(
            "soksak://plugin/agents",
            "secret_set",
            json!({"plugin": "Not An Id", "key": "assets.path", "value": "v"})
        )
        .unwrap_err(),
        soksak_host::exposure::authorize_main_caller("soksak://plugin/agents", "main", "secretSet")
            .unwrap_err(),
    );
}

// contract: settings.secret.host-calls
#[test]
fn secret_delete_is_refused_to_a_view_webview_with_the_text_of_the_exposure_check() {
    assert_eq!(
        call_from(
            "soksak://plugin/agents",
            "secret_delete",
            json!({"plugin": "Not An Id", "key": "assets.path"})
        )
        .unwrap_err(),
        soksak_host::exposure::authorize_main_caller(
            "soksak://plugin/agents",
            "main",
            "secretDelete"
        )
        .unwrap_err(),
    );
}

// contract: settings.secret.host-calls
#[test]
fn secret_get_is_refused_to_a_view_webview_with_the_text_of_the_exposure_check() {
    assert_eq!(
        call_from(
            "soksak://plugin/agents",
            "secret_get",
            json!({"plugin": "tty", "key": "assets.path"})
        )
        .unwrap_err(),
        soksak_host::exposure::authorize_main_caller("soksak://plugin/agents", "main", "secretGet")
            .unwrap_err(),
    );
}
