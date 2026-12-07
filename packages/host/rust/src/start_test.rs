use std::sync::{Mutex, mpsc};

use serde_json::json;

use super::{after_page_started, start_document, start_parts};

// contract: images.reload.start-sends-detach-without-waiting
#[test]
fn the_page_start_sends_the_image_detach_and_lists_its_surface_without_waiting() {
    // The supplier of this test never acknowledges, so a start that waited for the acknowledgement would not return.
    let (detach_sender, detach_receiver) = mpsc::channel();
    let order = Mutex::new(Vec::new());
    let (result_sender, result_receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let document = after_page_started(
                "main",
                || {
                    order.lock().unwrap().push("page started");
                    detach_sender
                        .send(json!({"image": {"detach": {"request": "request-1", "name": "region", "generation": 1}}}))
                        .map_err(|error| error.to_string())
                },
                || {
                    order.lock().unwrap().push("parts");
                    Ok((Ok(json!({"workspace": true})), json!({"controls": true})))
                },
                || {
                    order.lock().unwrap().push("pending");
                    Ok(vec!["surface-a".to_string()])
                },
            );
            result_sender.send(document).unwrap();
        });
        // The start returns while the supplier never acknowledges: the detach and the document are the events, and a
        // start that waits for the acknowledgement never answers, which the runner limit names.
        let request = detach_receiver
            .recv()
            .expect("the page start sent no image detach");
        assert_eq!(request["image"]["detach"]["name"], "region");
        let document = result_receiver
            .recv()
            .expect("the page start waited for the acknowledgement of the detach")
            .unwrap();
        let document: serde_json::Value = serde_json::from_slice(&document).unwrap();
        assert_eq!(
            document,
            json!({"workspace": {"workspace": true}, "controls": {"controls": true}, "pendingSurfaces": ["surface-a"], "window": "main"})
        );
    });
    assert_eq!(*order.lock().unwrap(), ["page started", "parts", "pending"]);
}

// contract: page.start.requires-window
#[test]
fn a_page_start_failure_builds_no_start_document() {
    let mut built = false;
    let result = after_page_started(
        "main",
        || Err("page start failed".to_string()),
        || {
            built = true;
            Ok((Ok(json!({})), json!({})))
        },
        || Ok(Vec::new()),
    );
    assert_eq!(result.unwrap_err(), "page start failed");
    assert!(
        !built,
        "a start document was built after the page start failed"
    );
}

/// A start document request fails with the reason when the open layout of the window cannot be ended, so the start of a workbench
/// without a page fails with the same reason: the fixture window has no native window whose layout the start could cancel.
// contract: application.window.no-main-page-start-fails-with-its-reason
#[test]
fn a_workbench_start_fails_when_its_window_cannot_end_its_layout() {
    use crate::framework::Manager;

    let app = crate::test_framework::application_without_main_page();
    app.manage(crate::exposure::Exposure::default());
    let window = app.window_of(std::sync::Arc::new(
        crate::test_framework::FixtureFrontend::named("start-probe"),
    ));
    let windows = crate::windows::Windows::default();
    crate::windows::register_records(
        &windows,
        "start-probe",
        std::sync::Arc::new(crate::windows::WindowData::default()),
    );
    app.manage(windows);
    assert_eq!(
        super::start_workbench(&window, false),
        Err("page reload: the test window has no native window".to_string())
    );
}

// contract: page.start.snapshot-error-carries-controls
#[test]
fn a_failed_workspace_snapshot_still_reads_the_controls_and_carries_the_error() {
    let mut commons = Vec::new();
    let mut read = false;
    let parts = start_parts(
        Err("/config/projects.json: projects format 1 is required".to_string()),
        |common| {
            commons.push(common.clone());
            Ok(())
        },
        || {
            read = true;
            Ok(json!({"controls": {"x": 7, "y": 8, "w": 52, "h": 14}, "row": 40}))
        },
    );
    assert!(read, "the controls were not read after the snapshot failed");
    assert_eq!(
        commons,
        [json!({})],
        "the title bar was not set for absent settings"
    );
    let (workspace, controls) = parts.expect("a failed snapshot answered no start document");
    let data = start_document(&workspace, &controls, &[], "main").unwrap();
    assert!(
        String::from_utf8(data.clone())
            .unwrap()
            .starts_with(r#"{"error":"#)
    );
    let document: serde_json::Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        document,
        json!({
            "error": "/config/projects.json: projects format 1 is required",
            "controls": {"controls": {"x": 7, "y": 8, "w": 52, "h": 14}, "row": 40},
            "pendingSurfaces": [],
            "window": "main",
        })
    );
}

// contract: exposure.relay.page-reload-ends-surface-requests
#[test]
fn a_page_start_ends_the_waits_the_layout_and_the_key_wait_of_the_earlier_page() {
    let steps = Mutex::new(Vec::new());
    let result = crate::windows::end_page_layout(
        || {
            steps.lock().unwrap().push("abandon");
            Err("abandon failed".to_string())
        },
        || {
            steps.lock().unwrap().push("cancel");
            Ok(())
        },
        || {
            steps.lock().unwrap().push("page ended");
            Err("no window".to_string())
        },
    );
    assert_eq!(*steps.lock().unwrap(), ["abandon", "cancel", "page ended"]);
    assert_eq!(
        result,
        Err("abandon failed; ending the key wait: no window".to_string())
    );
}

// WebKit asks for the start document on the main thread, and its title bar may wait for a later turn of that thread, so the
// document is built on a thread of its own and answered when it is built (docs/spec/native-host.md#page-start).
// contract: page.start.document-is-built-off-the-asking-thread
#[test]
fn the_start_document_is_built_off_the_thread_that_asks_for_it() {
    let (answered, answer) = mpsc::channel();
    let (later_turn, turn) = mpsc::channel::<()>();
    let asking = std::thread::current().id();
    super::serve_async(
        "soksak://page",
        super::CORE.to_string(),
        super::START_DOCUMENT_PATH.to_string(),
        "main".to_string(),
        move |_| {
            // The document waits for a turn that the asking thread runs only after the request returned.
            turn.recv().map_err(|error| error.to_string())?;
            Ok(b"{}".to_vec())
        },
        move |response| {
            answered
                .send((
                    std::thread::current().id(),
                    response.status().as_u16(),
                    response.into_body(),
                ))
                .unwrap();
        },
    );
    later_turn.send(()).unwrap();
    let (thread, status, body) = answer.recv().expect("the start document was not answered");
    assert_ne!(
        thread, asking,
        "the start document was built on the thread that asked for it"
    );
    assert_eq!((status, body), (200, b"{}".to_vec()));
}
