//! The host calls of the workbench go through the one table HOST_CALLS, which routes each name to its handler of the Rust language
//! host library with the argument of the call ([workbench](../../../docs/spec/hosts.md#workbench)).

use std::{collections::HashSet, sync::Arc};

use serde_json::{Value, json};
use soksak_host::framework::{Manager, Window};
use soksak_host::windows::{WindowData, Windows, register_records};
use soksak_host_test_support::test_framework::{FixtureFrontend, application};
use soksak_workbench_gpuikit::host_calls::{HOST_CALLS, call, window_calls};

/// window returns the window main of an application of the test framework, registered with the records of a new window.
fn window() -> Window {
    let app = application();
    app.manage(Windows::default());
    register_records(
        &app.state::<Windows>(),
        "main",
        Arc::new(WindowData::default()),
    );
    app.window_of(Arc::new(FixtureFrontend::named("main")))
}

#[test]
fn each_name_of_the_table_has_one_handler() {
    let mut names = HashSet::new();
    for (name, _) in HOST_CALLS {
        assert!(names.insert(*name), "{name} has two handlers");
    }
    assert!(names.contains("motion") && names.contains("appearance"));
}

#[test]
fn motion_answers_the_platform_value_of_a_window_without_an_override() {
    assert_eq!(
        call(&window(), "motion", Value::Null),
        Ok(json!({ "reduce": null }))
    );
}

#[test]
fn a_call_decodes_its_argument_and_refuses_an_argument_of_another_type() {
    let refused = call(&window(), "projectRelease", json!(5));
    assert!(
        refused.as_ref().is_err_and(|error| error.contains("id")),
        "{refused:?}"
    );
}

#[test]
fn the_calls_of_a_window_run_the_handlers_of_the_table_for_it() {
    let calls = window_calls(window());
    assert_eq!(calls("motion", Value::Null), Ok(json!({ "reduce": null })));
    assert_eq!(
        calls("overlayShow", Value::Null),
        Err("unknown host call: overlayShow".into())
    );
}

#[test]
fn a_name_outside_the_table_has_no_handler() {
    assert_eq!(
        call(&window(), "overlayShow", Value::Null),
        Err("unknown host call: overlayShow".into())
    );
}

/// The calls of the page runtime with an argument that their handler decodes, whose handlers of the host library take the window or
/// the application, or take the window as the main caller of the calls that the host serves to the main page only (the `workbench_*`
/// handlers of the documents, the images, the compositions, the views and the exposure): the table runs the handler, which refuses the
/// number 5 with the decoder of the host library instead of the refusal of an unknown name
/// ([workbench](../../../docs/spec/hosts.md#workbench)).
#[test]
fn the_window_calls_of_the_page_runtime_reach_their_handlers() {
    for name in [
        "accountRun",
        "programRun",
        "appUpdateStage",
        "appUpdateApply",
        "clipboardRead",
        "clipboardWriteText",
        "clipboardReadViewPNG",
        "clipboardPersistViewPNG",
        "clipboardPersistPNG",
        "debugRead",
        "debugRecord",
        "debugSave",
        "debugSaveText",
        "debugFollow",
        "logQuery",
        "log",
        "filePlace",
        "linkOpen",
        "notify",
        "notificationRemove",
        "pluginsRun",
        "pluginsUseRegistry",
        "pluginsStarter",
        "setupInstall",
        "setupChange",
        "presentSurfaces",
        "secretSet",
        "secretGet",
        "secretDelete",
        "accountKeySet",
        "accountKeyGet",
        "accountKeyDelete",
        "sidecarSend",
        "exposureForward",
        "exposureRegister",
        "compositionDeclare",
        "compositionPlace",
        "documentAttach",
        "documentLoad",
        "documentZoom",
        "documentGo",
        "documentQuery",
        "documentBoxes",
        "filesWatch",
        "filesUnwatch",
        "documentInteractionState",
        "documentPost",
        "documentCapture",
        "documentDetach",
        "documentSubscribe",
        "documentUnsubscribe",
        "imageAttach",
        "imageFocus",
        "imageCaret",
        "imageText",
        "imageDetach",
        "viewRequest",
        "viewReply",
        "viewEvent",
        "viewSidecarRoute",
        "viewSidecarSend",
        "sidecarListen",
    ] {
        let refused = call(&window(), name, json!(5));
        assert!(
            refused
                .as_ref()
                .is_err_and(|error| error.starts_with("argument ")),
            "{name}: {refused:?}"
        );
    }
}

/// The calls of the page runtime without an argument are rows of the table.
#[test]
fn the_calls_without_an_argument_are_rows_of_the_table() {
    let names: HashSet<_> = HOST_CALLS.iter().map(|(name, _)| *name).collect();
    for name in [
        "appUpdateState",
        "debugFiles",
        "debugSaveAll",
        "notificationState",
        "pluginsState",
        "setupState",
        "waitPresented",
        "windowReady",
        "viewSourceOrigins",
    ] {
        assert!(names.contains(name), "{name} is no row of HOST_CALLS");
    }
}

/// debugFollow records whether the view of the window follows the event files, and refuses a request without a boolean
/// `following` ([files](../../../docs/spec/debug.md#files)).
#[test]
fn debug_follow_records_whether_the_view_follows() {
    let window = window();
    let data = soksak_host::windows::window_data(&window).unwrap();
    assert_eq!(
        call(&window, "debugFollow", json!({"following": true})),
        Ok(Value::Null)
    );
    assert!(data.follows_log.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(
        call(&window, "debugFollow", json!({"following": false})),
        Ok(Value::Null)
    );
    assert!(!data.follows_log.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(
        call(&window, "debugFollow", json!({})),
        Err("argument request.following is missing".into())
    );
}

/// folderSave runs the folder save of the host with the suggested name of its request, so that the project home names a new
/// project folder through the save panel of the window ([native host](../../../docs/spec/native-host.md)).
#[test]
fn folder_save_runs_the_folder_save_of_the_host_with_its_request() {
    assert_eq!(
        call(&window(), "folderSave", json!({"suggestedName": "a/b"})),
        Err("folder save: name a/b is not a file name".into())
    );
}

/// exposureReply and exposureChanged run the window handlers of the exposure of the host, through which a workbench without a main
/// page answers the requests of its window: each refuses what the host refuses of a main page, a reply of a surface that is no
/// text and a change of a host status ([relay](../../../docs/spec/exposure.md#relay)).
#[test]
fn the_exposure_calls_run_the_window_handlers_of_the_host() {
    assert_eq!(
        call(
            &window(),
            "exposureReply",
            json!(json!({"id": 1, "surface": "", "result": null}).to_string())
        ),
        Err("exposure reply surface must be a nonempty string".into())
    );
    assert_eq!(
        call(
            &window(),
            "exposureChanged",
            json!({"name": "host.window", "value": "{}"})
        ),
        Err("the page cannot change host status host.window".into())
    );
}

/// The workbench of a window without a main page commits its selected project through the registered call projectShown, whose
/// handler decodes the request and runs the commit of the host library. The commit sets the title of the window first, which the
/// window of the test framework refuses, so the call answers that refusal and keeps the committed project; the commit itself is the
/// case `project.shown-commits-after-page-ready` of the host library.
// contract: projects.shown-command-is-registered
#[test]
fn the_workbench_commits_its_selected_project_through_project_shown() {
    let window = window();
    let data = soksak_host::windows::window_data(&window).unwrap();
    *data.shown.lock().unwrap() = "prj-one".into();
    assert_eq!(
        call(&window, "projectShown", json!({"project": null})),
        Err("the test window has no such state".into())
    );
    assert_eq!(*data.shown.lock().unwrap(), "prj-one");
    assert_eq!(
        call(&window, "projectShown", json!({})),
        Err("argument request.project is missing".into())
    );
}

/// A host call whose handler returns no value answers the JSON value null to the workbench, which calls the host without a page.
// contract: binding.reply.absent-value-is-null
#[test]
fn a_host_call_without_a_value_answers_null() {
    assert_eq!(
        call(&window(), "debugFollow", json!({"following": false})),
        Ok(Value::Null)
    );
}

/// The registered call pluginsStarter refuses a request whose state is not a string with the argument error of the decoder of the
/// host library, before it reaches the plugins of the application.
// contract: plugins.starter.rejects-invalid-request
#[test]
fn plugins_starter_refuses_a_state_of_another_type() {
    assert_eq!(
        call(&window(), "pluginsStarter", json!({"state": 3})),
        Err("argument request.state must be a string, not a number".into())
    );
}
