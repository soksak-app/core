//! A view that a main page reload creates applies the theme of the window: its start script reads the theme current at its
//! creation, and its page writes that theme as the record page.theme.applied (docs/spec/native-surfaces.md#view-surfaces).
//! The test runs in a real window with the view channel of the application.

use std::sync::Arc;
use std::time::{Duration, Instant};

use soksak_host_test_support::folder;
use soksak_host_test_support::main_thread;
use soksak_host_test_support::records;
// The sidecar key is the only item of this file that these tests use.
#[allow(dead_code, unused_imports)]
use soksak_host_test_support::platform;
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

const TESTS: &[main_thread::MainTest] = &[
    (
        "a_view_created_after_a_main_page_reload_applies_the_current_theme",
        a_view_created_after_a_main_page_reload_applies_the_current_theme,
    ),
    (
        "a_theme_set_off_the_main_thread_changes_the_views_on_it",
        a_theme_set_off_the_main_thread_changes_the_views_on_it,
    ),
];

const SURFACE: &str = "theme-surface";

/// The layout of the theme surface, shown or hidden, on a window of 500 by 400 points.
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
fn wait_for_theme_records(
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
            let names: Vec<String> = records::read_events(&records::event_log_path(config))
                .into_iter()
                .map(|event| format!("{}:{}", event["level"], event["event"]))
                .collect();
            let errors: Vec<serde_json::Value> =
                records::read_events(&records::event_log_path(config))
                    .into_iter()
                    .filter(|event| event["event"] == "native.record.error")
                    .collect();
            return Err(format!(
                "{} page.theme.applied records, want {count}: the view wrote no record of the theme; events {names:?}; errors {errors:?}",
                records.len()
            ));
        }
        // The view loads through the main run loop, so the wait runs that loop instead of sleeping on the main thread.
        platform::surface_drawing::pump_run_loop();
    }
}

/// The work of a test in a real window whose view channel, records and sidecars are set as the host sets them.
type Check = fn(
    &soksak_host::event_log::EventLog,
    &std::path::Path,
    &soksak_host::framework::Window,
    &soksak_host::framework::Webview,
    &test_framework::Fixture,
) -> Result<(), String>;

/// Declares the theme surface of the probe plugin, as a page declares its surfaces when it starts.
fn declare_surface(webview: &soksak_host::framework::Webview) -> Result<(), String> {
    soksak_host::surfaces::declare(
        webview,
        serde_json::from_value(serde_json::json!({
            "surface": SURFACE,
            "plugin": "probe",
            "composition": { "kind": "view", "page": "ui/page.html", "regions": [{ "name": "view", "kind": "image", "sidecar": surface_fixture::ECHO, "present": "copy", "input": "dom" }] },
        }))
        .map_err(|error| error.to_string())?,
    )
}

/// Creates the view of the theme surface and waits until its page wrote the theme of the window once.
fn open_view(
    log: &soksak_host::event_log::EventLog,
    config: &std::path::Path,
    window: &soksak_host::framework::Window,
    webview: &soksak_host::framework::Webview,
) -> Result<(), String> {
    declare_surface(webview)?;
    soksak_host::windows::register_view_source_event_stream(
        webview,
        soksak_host::framework::Channel::new(|_| Ok(())),
    )?;
    // The first layout creates the view and its page, which writes the theme of the window.
    soksak_host::surfaces::sync(window, layout_request(false)?)?;
    soksak_host::surfaces::sync(window, layout_request(true)?)?;
    wait_for_theme_records(log, config, 1).map(|_| ())
}

// contract: view.theme.first-script
fn a_view_created_after_a_main_page_reload_applies_the_current_theme() -> Result<(), String> {
    in_view_window(after_a_reload)
}

/// The view created after a main page reload reads the theme current at its creation.
fn after_a_reload(
    log: &soksak_host::event_log::EventLog,
    config: &std::path::Path,
    window: &soksak_host::framework::Window,
    webview: &soksak_host::framework::Webview,
    _framework: &test_framework::Fixture,
) -> Result<(), String> {
    use soksak_host::{surfaces, theme, windows};
    // The theme of the window is the theme that the page selected before the reload; the view created after the reload
    // reads it in its start script.
    theme::set(
        window,
        serde_json::from_value(serde_json::json!({
            "scheme": "dark",
            "tokens": { "surface": "#101010" },
        }))
        .map_err(|error| error.to_string())?,
    )?;
    // The page declares its surfaces when it starts, and a reload of the page ends the declarations of the old page.
    declare_surface(webview)?;
    windows::register_view_source_event_stream(
        webview,
        soksak_host::framework::Channel::new(|_| Ok(())),
    )?;
    // The first layout creates the view and its page, which writes the theme of the window.
    surfaces::sync(window, layout_request(false)?)?;
    surfaces::sync(window, layout_request(true)?)?;
    let before = wait_for_theme_records(log, config, 1)?;
    // The main page reload ends the view documents; the layout that follows creates the view of the reloaded page.
    windows::reload_surface_documents_for_test(window)?;
    declare_surface(webview)?;
    surfaces::sync(window, layout_request(false)?)?;
    surfaces::sync(window, layout_request(true)?)?;
    let after = wait_for_theme_records(log, config, 2)?;
    let want = serde_json::json!({ "scheme": "dark", "source": "start", "surface": SURFACE });
    let first = &before[0]["fields"];
    if first["scheme"] != "dark" || first["source"] != "start" || first["surface"] != SURFACE {
        return Err(format!(
            "the view before the reload recorded {first}, want {want}"
        ));
    }
    let reloaded = &after[1]["fields"];
    if reloaded["scheme"] != "dark"
        || reloaded["source"] != "start"
        || reloaded["surface"] != SURFACE
    {
        return Err(format!(
            "the view after the reload recorded {reloaded}, want {want}"
        ));
    }
    Ok(())
}

// A page call runs off the main thread in the GPUI host, and the theme that it sets changes the appearance of every view document;
// the documents belong to the main thread, so the change of their appearance runs there, and the call returns after it ran.
// Run on the calling thread, the native document ends the process with its main-thread assertion.
// contract: view.theme.set-off-main
fn a_theme_set_off_the_main_thread_changes_the_views_on_it() -> Result<(), String> {
    in_view_window(off_the_main_thread)
}

/// Sets the theme from a thread of its own while the main thread runs the posts of the host, as the GPUI host runs a page call.
fn off_the_main_thread(
    log: &soksak_host::event_log::EventLog,
    config: &std::path::Path,
    window: &soksak_host::framework::Window,
    webview: &soksak_host::framework::Webview,
    framework: &test_framework::Fixture,
) -> Result<(), String> {
    let theme = |scheme: &str| {
        serde_json::from_value::<soksak_host::theme::Theme>(
            serde_json::json!({ "scheme": scheme, "tokens": { "surface": "#101010" } }),
        )
        .map_err(|error| error.to_string())
    };
    // The page of the view writes the theme of the window once the window has one.
    soksak_host::theme::set(window, theme("dark")?)?;
    open_view(log, config, window, webview)?;
    // From here a post of another thread is a step of this thread, as it is a step of the main thread of the application.
    let (main, posts) = std::sync::mpsc::channel::<test_framework::Task>();
    framework.post_to(main.clone());
    let target = window.clone();
    let light = theme("light")?;
    let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let last = finished.clone();
    let call = std::thread::spawn(move || {
        let result = soksak_host::theme::set(&target, light);
        // The last task ends the loop of the main thread after the posts of the call.
        let _ = main.send(Box::new(move || {
            last.store(true, std::sync::atomic::Ordering::SeqCst)
        }));
        result
    });
    // The call waits for the work that it posts, so this thread runs the posts until the last task of the call.
    while !finished.load(std::sync::atomic::Ordering::SeqCst) {
        let task = posts
            .recv()
            .map_err(|_| "the theme call ended without its last task".to_string())?;
        task();
    }
    call.join()
        .map_err(|_| "the theme call panicked".to_string())??;
    let held = serde_json::to_value(soksak_host::theme::get(window)?)
        .map_err(|error| error.to_string())?;
    if held["scheme"] != "light" {
        return Err(format!(
            "the window holds the theme {held} after the change, want the scheme light"
        ));
    }
    Ok(())
}

/// Runs check in a real window with the view channel of the application and closes the window and its document store after it.
fn in_view_window(check: Check) -> Result<(), String> {
    use soksak_host::framework::{Manager, Window};
    use soksak_host::{installed, windows};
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
    let (native, main) =
        platform::surface_drawing::create_main_window(500.0, 400.0, "main-page.html")?;
    let (app, framework) = test_framework::application_with_queue();
    let frontend = Arc::new(test_framework::FixtureFrontend::with_main_webview(
        native.address(),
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
    let (outcome, closed) = platform::surface_drawing::release_pool(|| {
        let outcome = sidecars.and_then(|sidecars| {
            app.manage(sidecars);
            let window = webview.window();
            windows::register_for_test(window.clone())?;
            check(&log, config.path(), &window, &webview, &framework)
        });
        let closed = platform::surface_drawing::close_window(native);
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
