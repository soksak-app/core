//! The installed probe plugin of the surface tests reads back through the installation readers, with its page in its folder.

use std::sync::Arc;

use soksak_host_test_support::folder;
use soksak_host_test_support::main_thread;
use soksak_host_test_support::platform::surface_drawing;
use soksak_host_test_support::surface_fixture;
use soksak_host_test_support::test_framework;

fn main() {
    main_thread::run(TESTS);
}

const TESTS: &[main_thread::MainTest] = &[
    (
        "a_shown_surface_sends_the_drawing_state_of_its_region",
        a_shown_surface_sends_the_drawing_state_of_its_region,
    ),
    (
        "a_mounted_page_of_a_shown_surface_sends_the_drawing_state_after_apply",
        a_mounted_page_of_a_shown_surface_sends_the_drawing_state_after_apply,
    ),
    (
        "a_hidden_tab_selected_after_a_restart_sends_its_drawing_state",
        a_hidden_tab_selected_after_a_restart_sends_its_drawing_state,
    ),
    (
        "a_failed_registration_of_the_main_web_view_names_its_cause",
        a_failed_registration_of_the_main_web_view_names_its_cause,
    ),
];

const SURFACE: &str = "probe-surface";
const REGION: &str = "view";

/// The composition of the probe surface: a view with the image region `view` of the echo sidecar.
fn probe_composition() -> serde_json::Value {
    serde_json::json!({
        "kind": "view",
        "page": "ui/page.html",
        "regions": [{ "name": REGION, "kind": "image", "sidecar": surface_fixture::ECHO, "present": "copy", "input": "dom" }],
    })
}

/// A layout request with the probe surface, shown or hidden, on a window of 500 by 400 points.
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
            "composition": probe_composition(),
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

/// The drawing flags of the region of the probe surface in the lines that the echo sidecar recorded, in order.
fn region_drawing_states(requests: &str) -> Vec<bool> {
    requests
        .lines()
        .filter_map(|line| {
            let message = serde_json::from_str::<serde_json::Value>(line).ok()?;
            let drawing = &message["body"]["image"]["drawing"];
            (drawing["name"] == REGION).then(|| drawing["drawing"] == true)
        })
        .collect()
}

/// A shown surface sends the drawing state of its image region to the supplier, which is the flush after the layout of the
/// visibility change (surfaces.rs apply_surfaces). The test window and its main webview are real; the echo sidecar is the one
/// that the installed probe plugin declares, and its requests file is the observation.
///
/// Waits for a drawing state of the region beyond the first `after` of them, which the flush after the layout sends on a routine
/// thread. The region draws only when the platform reports the window on screen, so the state that ends the wait is the one that
/// judges the real occlusion state: its flag must equal window_on_screen. The wait ends at that state and has no time bound of its own.
fn wait_for_drawing_state(
    config: &std::path::Path,
    native: usize,
    after: usize,
    what: &str,
) -> Result<(), String> {
    // The watch opens before the first read, so a line that the sidecar appends after a read ends the next wait.
    let watch = surface_drawing::watch_folder(&surface_fixture::installed_echo_folder(config))?;
    let mut logged = None;
    loop {
        let requests = surface_fixture::installed_echo_requests_so_far(config)?;
        let states = region_drawing_states(&requests);
        let on_screen = soksak_host::platform::current()?.window_on_screen(native)?;
        if states.len() > after && states.last() == Some(&on_screen) {
            return Ok(());
        }
        // Each observation that does not end the wait is logged once, so the runner, which bounds the test, shows the last states
        // of a stall.
        let observed = (states, on_screen);
        if logged.as_ref() != Some(&observed) {
            eprintln!(
                "{what}: the region states {:?} do not end with the window on screen ({}) yet",
                observed.0, observed.1
            );
            logged = Some(observed);
        }
        // The presentation and occlusion events of the window are delivered by the run loop of the main thread, and a line of the
        // sidecar changes the watched folder.
        watch.pump_run_loop();
    }
}

/// The part of the surface scenario that runs after the region is placed while the surface is hidden.
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// The layout shows the surface, which sends the drawing state of the region.
    Shown,
    /// The layout shows the surface, then its page mounts again after a failed mount: the document begins a new generation of the
    /// surface, and the layout that follows keeps the surface shown, so it changes no visibility. The region of the new supplier must
    /// still receive the drawing state without a window change or a click.
    Mounted,
    /// The tab is hidden, its view restarts while it is hidden, and the layout that selects the tab shows the surface.
    Hidden,
}

/// The main web view of one window registered for another window fails, and the error names that cause instead of a failure
/// that any step of the registration could have given.
// contract: application.window.main-web-view-failure-names-its-cause
fn a_failed_registration_of_the_main_web_view_names_its_cause() -> Result<(), String> {
    let (first, _) = surface_drawing::create_main_window(500.0, 400.0, "main-page.html")?;
    let second = surface_drawing::create_main_window(500.0, 400.0, "main-page.html");
    let answer = second.and_then(|(second, main)| {
        let answer =
            soksak_host::platform::current()?.set_main_webview(first.address(), main as usize);
        let cause = surface_drawing::another_window_cause(main, &second, &first);
        surface_drawing::close_window(second)?;
        Ok((answer, cause))
    });
    surface_drawing::close_window(first)?;
    surface_drawing::end_native_test()?;
    let (answer, cause) = answer?;
    let want = format!("the main web view was not registered: {cause}");
    match answer {
        Err(error) if error == want => Ok(()),
        other => Err(format!(
            "the registration of the main web view of another window answered {other:?}, want Err({want:?})"
        )),
    }
}

// contract: images.drawing.shown-surface
fn a_shown_surface_sends_the_drawing_state_of_its_region() -> Result<(), String> {
    shown_surface_sends_drawing_state(Phase::Shown)
}

// contract: images.drawing.shown-surface
fn a_mounted_page_of_a_shown_surface_sends_the_drawing_state_after_apply() -> Result<(), String> {
    shown_surface_sends_drawing_state(Phase::Mounted)
}

// contract: images.drawing.shown-surface
fn a_hidden_tab_selected_after_a_restart_sends_its_drawing_state() -> Result<(), String> {
    shown_surface_sends_drawing_state(Phase::Hidden)
}

/// Places the probe surface with its region in a real window, and runs the part of the scenario that `phase` names. Each test is its
/// own process (`--exact`), because the application arguments of the test process are set once.
fn shown_surface_sends_drawing_state(phase: Phase) -> Result<(), String> {
    use soksak_host::framework::{Manager, Window};
    use soksak_host::sidecars::WindowSidecars;
    use soksak_host::{composition, images, installed, surfaces, windows};
    let config = folder::Folder::new();
    surface_fixture::install_probe_plugin(config.path());
    // The layout of a view surface reads the configuration directory of the host, which the application arguments name.
    soksak_host::set_arguments_for_tests(config.path());
    // The view configuration runs the view channel script before its page. The test supplies an empty script, as the Go host test
    // does for the bundled frontend of its start, so the test reads no file of another package.
    soksak_host::documents::set_view_channel("")?;
    let (native, main) = surface_drawing::create_main_window(500.0, 400.0, "main-page.html")?;
    let (app, framework) = test_framework::application_with_queue();
    let frontend = Arc::new(test_framework::FixtureFrontend::with_main_webview(
        native.address(),
        surface_drawing::platform_webview(&native, main),
        Ok(1),
    ));
    framework.add_window(frontend.clone());
    let webview = app.webview_of(frontend.clone(), "fixture");
    let records = Arc::new(windows::WindowData::default());
    // The states of the start of a host: the registry of the windows, the exposure and the background of the surfaces.
    soksak_host::manage_start_state(&app);
    // The dialog holds of the application, which the closing of the window reads, as the start of the host sets them.
    soksak_host::exposure::hold_dialogs_for_test(&app);
    windows::register_records(&app.state::<windows::Windows>(), "fixture", records.clone());
    let sidecars = installed::new_installed_sidecars::<Window>(config.path().to_path_buf());
    // The views of the window are created and closed as one event of the main thread: the objects that the creation and the close
    // release are released when it ends, so the store end does not wait for them.
    let (outcome, closed) = surface_drawing::release_pool(|| {
        let outcome = sidecars.and_then(|sidecars| {
        app.manage(sidecars);
        let window = webview.window();
        windows::register_for_test(window.clone())?;
        let checked = (|| -> Result<(), String> {
            surfaces::declare(
                &webview,
                serde_json::from_value(serde_json::json!({
                    "surface": SURFACE,
                    "plugin": "probe",
                    "composition": probe_composition(),
                }))
                .map_err(|error| error.to_string())?,
            )?;
            // The first layout creates the surface and its view and hides the surface, so the region attaches to a hidden surface.
            // The main page registers the channel of the view source events at its start; the layout of a view surface needs it.
            windows::register_view_source_event_stream(&webview, soksak_host::framework::Channel::new(|_| Ok(())))?;

            surfaces::sync(&window, layout_request(false)?)?;
            images::attach(
                &webview,
                serde_json::from_value(serde_json::json!({
                    "surface": SURFACE,
                    "name": REGION,
                    "sidecar": surface_fixture::ECHO,
                }))
                .map_err(|error| error.to_string())?,
            )?;
            // The page places its region while the surface is hidden, which marks the region visible (composition.rs place).
            composition::place(
                &webview,
                serde_json::from_value(serde_json::json!({
                    "surface": SURFACE,
                    "revision": 1,
                    "regions": [{ "name": REGION, "left": 0.0, "top": 0.0, "right": 0.0, "bottom": 0.0, "visible": true }],
                    "overlays": [],
                }))
                .map_err(|error| error.to_string())?,
            )?;
            if phase == Phase::Hidden {
                // The view restarts while the tab is hidden, which begins a new generation (documents.rs), and the layout selects the tab.
                records.images.begin_generation(SURFACE);
                surfaces::sync(&window, layout_request(true)?)?;
                wait_for_drawing_state(config.path(), native.address(), 0, "selecting the hidden tab after its restart")?;
                return Ok(());
            }
            // The layout that shows the surface sends the drawing state of its region. The sends run on a routine thread that
            // reports no event to the test, so the test waits for their lines in the requests of the echo sidecar.
            surfaces::sync(&window, layout_request(true)?)?;
            wait_for_drawing_state(config.path(), native.address(), 0, "showing the surface")?;
            if phase == Phase::Mounted {
                // The mounted page opens its document, which begins a new generation of the surface (documents.rs). A region that
                // does not draw keeps its drawing flag, so the generation sends no new state while the window is occluded: the
                // last state must still judge the platform occlusion state, and no event is waited for.
                records.images.begin_generation(SURFACE);
                surfaces::sync(&window, layout_request(true)?)?;
                wait_for_drawing_state(config.path(), native.address(), 0, "the mounted page and the layout after it")?;
            }
            Ok(())
        })();
        // The echo sidecar ends with its record, so its requests file is complete when the test reads it.
        window.state::<WindowSidecars>().stop();
        checked
    });
        let closed = surface_drawing::close_window(native);
        frontend.destroyed();
        // The window close queues the close of its surfaces and documents on the UI thread; the store ends after that work ran.
        surface_drawing::drain_ui_queue();
        (outcome, closed)
    });
    // The document data of the configuration folder is written by the web process until its store ends.
    let store =
        surface_drawing::end_document_store(&config.path().join("document-data").to_string_lossy());
    let ended = surface_drawing::end_native_test();
    outcome.and(closed).and(store).and(ended)
}
