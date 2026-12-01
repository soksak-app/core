//! A main page reload writes one host.view.reloaded record for each live view of the window, with the surface, the plugin and the
//! committed URL of the view, before the reload ends the views (docs/spec/host-contract.md, view.reload.records-each-reloaded-view).
//! The test runs the reload of the host, reload_surface_documents, in a real window with the view channel of the application, so a
//! reload that does not write the record fails the test.

use std::sync::Arc;
use std::time::{Duration, Instant};

use soksak_host_test_support::folder;
use soksak_host_test_support::main_thread;
use soksak_host_test_support::platform;
use soksak_host_test_support::records;
use soksak_host_test_support::surface_fixture;
// The test framework of the library names the framework and the menu of the host through these paths.
mod framework {
    pub use soksak_host::framework::*;
}
mod menu {
    pub use soksak_host::menu::*;
}
use soksak_host_test_support::test_framework;

fn main() {
    main_thread::run(TESTS);
}

const TESTS: &[main_thread::MainTest] = &[(
    "a_reload_records_each_live_view_with_its_surface",
    a_reload_records_each_live_view_with_its_surface,
)];

const SURFACE: &str = "reload-surface";

/// The layout of the view surface, shown or hidden, on a window of 500 by 400 points.
fn layout_request(visible: bool) -> Result<soksak_host::surfaces::SyncRequest, String> {
    serde_json::from_value(serde_json::json!({
        "settled": true,
        "titlebar": 40.0,
        "viewport": { "width": 500.0, "height": 400.0 },
        "declarations": [{ "commands": [], "element": [] }],
        "overlays": [],
        "surfaces": [{
            "id": SURFACE, "x": 0.0, "y": 0.0, "w": 500.0, "h": 400.0,
            "visible": visible, "dim": false, "plugin": "probe",
            "composition": { "kind": "view", "page": "ui/page.html", "regions": [{ "name": "view", "kind": "image", "sidecar": surface_fixture::ECHO, "present": "copy", "input": "dom" }] },
            "start": {
                "origin": { "directory": null },
                "diagnostics": null, "section": null, "dialog": null,
                "process": "plugin", "declarations": 0,
            },
            "programs": {},
        }],
    }))
    .map_err(|error| error.to_string())
}

/// The page.theme.applied records that the log of the configuration folder holds, after a flush of the writer, once there are count.
/// The view writes its record when its page has loaded, so the wait shows that the view is live before the reload.
fn wait_for_view_records(
    log: &soksak_host::event_log::EventLog,
    config: &std::path::Path,
    count: usize,
) -> Result<Vec<serde_json::Value>, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        log.flush()?;
        let records: Vec<serde_json::Value> =
            records::read_events(&records::event_log_path(config))
                .into_iter()
                .filter(|event| event["event"] == "page.theme.applied")
                .collect();
        if records.len() >= count {
            return Ok(records);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{} page.theme.applied records, want {count}: the view of the surface did not load",
                records.len()
            ));
        }
        // The view loads through the main run loop, so the wait runs that loop instead of sleeping on the main thread.
        platform::surface_drawing::pump_run_loop();
    }
}

/// The host.view.reloaded records that the log of the configuration folder holds, after a flush of the writer, once there are count.
/// The reload writes them before it ends the views, so a reload without the record call leaves the deadline to end the wait.
fn wait_for_reload_records(
    log: &soksak_host::event_log::EventLog,
    config: &std::path::Path,
    count: usize,
) -> Result<Vec<serde_json::Value>, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        log.flush()?;
        let records: Vec<serde_json::Value> =
            records::read_events(&records::event_log_path(config))
                .into_iter()
                .filter(|event| event["event"] == "host.view.reloaded")
                .collect();
        if records.len() >= count {
            return Ok(records);
        }
        if Instant::now() >= deadline {
            let names: Vec<String> = records::read_events(&records::event_log_path(config))
                .into_iter()
                .map(|event| format!("{}:{}", event["level"], event["event"]))
                .collect();
            return Err(format!(
                "{} host.view.reloaded records, want {count}: the reload wrote no record of the live view; events {names:?}",
                records.len()
            ));
        }
        platform::surface_drawing::pump_run_loop();
    }
}

// contract: view.reload.records-each-reloaded-view
fn a_reload_records_each_live_view_with_its_surface() -> Result<(), String> {
    use soksak_host::framework::{Manager, Window};
    use soksak_host::{installed, surfaces, theme, windows};
    let config = folder::Folder::new();
    surface_fixture::install_probe_plugin(config.path());
    // The layout of a view surface reads the configuration directory of the host, which the application arguments name.
    soksak_host::set_arguments_for_tests(config.path());
    // The view configuration runs the view channel script of the application before its page, so the page reads window.sokView.
    soksak_host::documents::set_view_channel(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/frontend/modules/@soksak/plugin-api/view-start.js"
    )))?;
    let log = records::start_writer(config.path());
    // The application serves the pages of installed plugins through the core root resolver of its configuration folder.
    soksak_host::installed::register_core_root(
        soksak_host::platform::current()?,
        config.path().to_path_buf(),
        Arc::new(|_: &str| None),
    )?;
    // The view pages import through the view import map of the staged frontend, which the application sets before any view loads.
    soksak_host::installed::register_view_import_map(
        soksak_host::platform::current()?,
        Arc::new(|name: &str| {
            (name == "view-imports.json").then(|| {
                br#"{"imports":{"soksak":"soksak://core/modules/soksak/dist/index.js"}}"#.to_vec()
            })
        }),
    )?;
    let (native, main) = platform::surface_drawing::create_main_window()?;
    let (app, framework) = test_framework::application_with_queue();
    let frontend = Arc::new(test_framework::FixtureFrontend::with_main_webview(
        native as usize,
        main as usize,
        Ok(1),
    ));
    framework.add_window(frontend.clone());
    let webview = app.webview_of(frontend.clone(), "fixture");
    let records = Arc::new(windows::WindowData::default());
    soksak_host::manage_start_state(&app);
    // The dialog holds of the application, which the closing of the window reads, as the start of the host sets them.
    soksak_host::exposure::hold_dialogs_for_test(&app);
    // The view messages of the window write their records through the event log of the application.
    app.manage(log.clone());
    windows::register_records(&app.state::<windows::Windows>(), "fixture", records.clone());
    let sidecars = installed::new_installed_sidecars::<Window>(config.path().to_path_buf());
    // The views of the window are created and closed in one autorelease pool, as NSApplication runs each event: the objects that the
    // creation and the close autorelease are released when the pool ends, so the store end does not wait for them.
    let (outcome, closed) = objc2::rc::autoreleasepool(|_| {
        let outcome = sidecars.and_then(|sidecars| {
        app.manage(sidecars);
        let window = webview.window();
        windows::register_for_test(window.clone())?;
        (|| -> Result<(), String> {
            // The theme of the window is set before the view is created, so the page writes its record when it has loaded.
            theme::set(
                &window,
                serde_json::from_value(serde_json::json!({
                    "scheme": "dark",
                    "tokens": { "surface": "#101010" },
                }))
                .map_err(|error| error.to_string())?,
            )?;
            // The page declares its surface when it starts.
            surfaces::declare(
                &webview,
                serde_json::from_value(serde_json::json!({
                    "surface": SURFACE,
                    "plugin": "probe",
                    "composition": { "kind": "view", "page": "ui/page.html", "regions": [{ "name": "view", "kind": "image", "sidecar": surface_fixture::ECHO, "present": "copy", "input": "dom" }] },
                }))
                .map_err(|error| error.to_string())?,
            )?;
            windows::register_view_source_event_stream(
                &webview,
                soksak_host::framework::Channel::new(|_| Ok(())),
            )?;
            // The first layout creates the view and its page; the page writes its record once it has loaded, so the view is live.
            surfaces::sync(&window, layout_request(false)?)?;
            surfaces::sync(&window, layout_request(true)?)?;
            wait_for_view_records(&log, config.path(), 1)?;
            // The reload of the host runs the reload path that writes the record before it ends the views.
            windows::reload_surface_documents_for_test(&window)?;
            let reloaded = wait_for_reload_records(&log, config.path(), 1)?;
            let fields = &reloaded[0]["fields"];
            let want = serde_json::json!({
                "surface": SURFACE,
                "plugin": "probe",
                "url": "soksak://probe/ui/page.html",
            });
            if fields["surface"] != want["surface"] || fields["plugin"] != want["plugin"] || fields["url"] != want["url"] {
                return Err(format!("the reload recorded {fields}, want {want}"));
            }
            Ok(())
        })()
    });
        // SAFETY: native is the window of create_main_window, which this test closes once.
        let closed = unsafe { platform::surface_drawing::close_window(native) };
        frontend.destroyed();
        // The window close queues the close of its surfaces and documents on the UI thread; the store ends after that work ran.
        platform::surface_drawing::drain_ui_queue();
        (outcome, closed)
    });
    let store = platform::surface_drawing::end_document_store(
        &config.path().join("document-data").to_string_lossy(),
    );
    outcome.and(closed).and(store)
}
