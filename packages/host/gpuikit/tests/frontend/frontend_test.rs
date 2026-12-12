//! Tests of the frontend of the GPUI framework adapter: the poisoned-lock helpers of the window records and the background of
//! the web view of a window.

use std::sync::{Arc, Mutex, RwLock};

use soksak_host::framework::Frontend as _;

use super::{Frontend, Record, event_script, locked, port, read_locked, write_locked};

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_mutex_yields_the_value_it_stored_to_locked() {
    let mutex = Arc::new(Mutex::new(vec![1, 2, 3]));
    let clone = Arc::clone(&mutex);
    let panicked = std::thread::spawn(move || {
        let _guard = clone.lock().unwrap();
        panic!("poison the mutex for the test");
    })
    .join();
    assert!(
        panicked.is_err(),
        "the thread must panic while it holds the lock"
    );
    assert!(
        mutex.is_poisoned(),
        "the mutex must be poisoned before locked runs"
    );
    assert_eq!(*locked(&mutex, "test"), vec![1, 2, 3]);
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_table_yields_its_value_to_read_locked_and_write_locked() {
    let table = Arc::new(RwLock::new(String::from("kept")));
    let clone = Arc::clone(&table);
    let panicked = std::thread::spawn(move || {
        let _guard = clone.write().unwrap();
        panic!("poison the table for the test");
    })
    .join();
    assert!(
        panicked.is_err(),
        "the thread must panic while it holds the write lock"
    );
    assert!(
        table.is_poisoned(),
        "the table must be poisoned before the helpers run"
    );
    assert_eq!(*read_locked(&table, "test"), "kept");
    write_locked(&table, "test").push('!');
    assert_eq!(*read_locked(&table, "test"), "kept!");
}

// contract: page.start.window-background-from-stored-theme
#[test]
fn a_missing_background_leaves_the_webview_as_it_is() {
    let frontend = Frontend::new(Arc::new(Record::new("main".into())));
    assert!(frontend.set_background(None).is_ok());
}

// A window of a main page colours its main web view, so the background needs that web view open; a platform without a main page
// has no such web view, which the next test checks (docs/spec/hosts.md#gpui-framework).
// contract: page.start.window-background-from-stored-theme
#[test]
fn a_background_without_an_open_webview_names_the_missing_webview() {
    if crate::platform::current().main_page().is_none() {
        return;
    }
    let frontend = Frontend::new(Arc::new(Record::new("main".into())));
    let error = frontend
        .set_background(Some(port::Color(0x10, 0x11, 0x17, 0xff)))
        .expect_err("a window without an open webview has no background to set");
    assert_eq!(format!("{error}"), "webview main is not open");
}

// A window without a main page has no web view to colour: the root of its GPUI window draws the background, so the root holds the colour of
// the window before it is shown and draws its first frame (docs/spec/hosts.md#gpui-framework). A platform with a main page colours
// the main web view instead, which the test above checks.
// contract: page.start.window-background-from-stored-theme
#[test]
fn a_window_without_a_main_page_takes_the_background_for_its_root() {
    if crate::platform::current().main_page().is_some() {
        return;
    }
    let record = Arc::new(Record::new("main".into()));
    let frontend = Frontend::new(Arc::clone(&record));
    let colour = port::Color(0x12, 0x14, 0x1c, 0xff);
    frontend
        .set_background(Some(colour))
        .expect("a window without a main page takes the background without a web view");
    assert_eq!(*locked(&record.background(), "background"), Some(colour));
}

// The event script passes the name as a JavaScript string, with its quotes escaped, and the payload as its JSON text to the entry
// of the page runtime.
// contract: gpuikit.frontend.event-script-delivers-the-event
#[test]
fn the_event_script_passes_the_name_and_the_payload_to_the_page_runtime() {
    let script = event_script(
        "core.\"theme\"",
        &serde_json::json!({ "mode": ["dark", 2] }),
    )
    .expect("the name is serialized");
    assert_eq!(
        script,
        r#"window.__soksak && window.__soksak.event("core.\"theme\"", {"mode":["dark",2]})"#
    );
}
