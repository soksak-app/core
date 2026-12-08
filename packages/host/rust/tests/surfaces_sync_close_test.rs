//! A sync that removes a surface closes the document regions and the image regions of the surface before its surface host
//! (docs/spec/native-surfaces.md). The test runs on the real platform: a real window with its main web view, a surface host and its
//! regions, which the window functions of the platform (tests/support/platform/<os>/surface_drawing.rs) create. The native layer runs
//! only on the main thread, so this target runs its tests on the main thread of its process (`harness = false`). The same case runs
//! in the Go host.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use soksak_host::platform::DocumentOptions;
use soksak_host::surfaces::{WindowNative, close_removed_surfaces};
use soksak_host::windows::WindowData;

use soksak_host_test_support::folder::Folder;
use soksak_host_test_support::main_thread;
use soksak_host_test_support::platform::surface_drawing;
use soksak_host_test_support::test_framework::{FixtureFrontend, application_with_queue};

fn main() {
    main_thread::run(&[(
        "a_sync_that_removes_a_surface_closes_its_regions_before_the_surface",
        a_sync_that_removes_a_surface_closes_its_regions_before_the_surface,
    )]);
}

/// The id of the surface that the sync removes.
const SURFACE: &str = "removed";

/// A sync that no longer lists a surface closes its document region and its image region and then the surface host, in its main-thread
/// step, through the sequence that the window close runs for each surface. The window, the surface host and the regions are of the
/// real platform, which refuses the close of a document region whose surface host closed. Each native close is recorded before the
/// platform runs it.
// contract: surfaces.sync.removed-surface-closes-regions-then-surface
fn a_sync_that_removes_a_surface_closes_its_regions_before_the_surface() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let store = Folder::new();
    let directory = store
        .path()
        .to_str()
        .ok_or("the data store folder is not UTF-8")?
        .to_string();
    let plugin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/plugin-surface");
    let plugin = plugin
        .to_str()
        .ok_or("the plugin folder is not UTF-8")?
        .to_string();
    let (native, main) = surface_drawing::create_main_window(1200.0, 800.0, "main-page.html")?;
    let (app, framework) = application_with_queue();
    let frontend = Arc::new(FixtureFrontend::with_main_webview(
        native.address(),
        surface_drawing::platform_webview(&native, main),
        Ok(1),
    ));
    framework.add_window(frontend.clone());
    let window = app.webview_of(frontend.clone(), "fixture").window();
    // The states of the start of a host: the registry of the windows and the exposure, whose window status the close of a region
    // asks for. The step takes the records of the window as its argument, as the layout turn passes them, so the registry holds none.
    soksak_host::manage_start_state(&app);
    let records = WindowData::default();
    let documents = (SURFACE.to_string(), "page".to_string());
    let images = (SURFACE.to_string(), "view".to_string());
    // Each native object that the step creates is closed by the sync or, when the test fails before the sync, by the cleanup below,
    // the regions before their surface host.
    let created: Mutex<Vec<WindowNative>> = Mutex::new(Vec::new());
    // The regions and the window are created and closed as one event of the main thread, so the objects that they release are
    // released before the data store ends.
    let (checked, mut ends) = surface_drawing::release_pool(|| {
        let checked = (|| -> Result<(), String> {
            let surface = platform.create_surface(native.address())?;
            created.lock().unwrap().push(WindowNative::Surface(surface));
            records
                .surface_hosts
                .lock()
                .unwrap()
                .insert(SURFACE.to_string(), surface);
            records.documents.reserve(&documents)?;
            let document = platform.create_document(
                surface,
                DocumentOptions {
                    directory: &directory,
                    folder: &plugin,
                    plugin: "probe",
                    label: &soksak_host::documents::process_label("probe", "page"),
                    channel: None,
                    shares_process: false,
                },
                Box::new(|_| {}),
            )?;
            created
                .lock()
                .unwrap()
                .insert(0, WindowNative::Document(document));
            if !records.documents.set(&documents, document) {
                return Err("the document region was not attached".into());
            }
            records.images.reserve(&images, "owner", "sidecar")?;
            let image = platform.create_image(surface, "view", Box::new(|_| {}), None)?;
            created
                .lock()
                .unwrap()
                .insert(1, WindowNative::Image(image));
            if !records.images.set(&images, image) {
                return Err("the image region was not attached".into());
            }
            let mut closed = Vec::new();
            let mut removed = HashSet::new();
            let synced = close_removed_surfaces(
                &window,
                &records,
                &HashSet::new(),
                &mut removed,
                &mut |native| {
                    closed.push(native);
                    created.lock().unwrap().retain(|each| *each != native);
                    match native {
                        WindowNative::Document(handle) => platform.close_document(handle),
                        WindowNative::Image(handle) => platform.close_image(handle),
                        WindowNative::Surface(handle) => platform.close_surface(handle),
                    }
                },
            );
            let want = vec![
                WindowNative::Document(document),
                WindowNative::Image(image),
                WindowNative::Surface(surface),
            ];
            if closed != want {
                return Err(format!(
                    "the sync closed {closed:?}, want {want:?}: {synced:?}"
                ));
            }
            synced?;
            if removed != HashSet::from([SURFACE.to_string()])
                || !records.surface_hosts.lock().unwrap().is_empty()
            {
                return Err(format!(
                    "the sync removed {removed:?} and keeps the surface hosts {:?}",
                    records.surface_hosts.lock().unwrap()
                ));
            }
            if records.documents.names() != HashMap::new() {
                return Err(format!(
                    "the removed surface keeps the documents {:?}",
                    records.documents.names()
                ));
            }
            if !records.images.remove_surface(SURFACE).is_empty() {
                return Err("the removed surface keeps its image region".into());
            }
            Ok(())
        })();
        let mut ends = Vec::new();
        for native in created.into_inner().unwrap() {
            let closed = match native {
                WindowNative::Document(handle) => platform.close_document(handle),
                WindowNative::Image(handle) => platform.close_image(handle),
                WindowNative::Surface(handle) => platform.close_surface(handle),
            };
            if let Err(error) = closed {
                ends.push(format!("close {native:?}: {error}"));
            }
        }
        if let Err(error) = surface_drawing::close_window(native) {
            ends.push(format!("close the window: {error}"));
        }
        frontend.destroyed();
        (checked, ends)
    });
    if let Err(error) = surface_drawing::end_document_store(&directory) {
        ends.push(format!("end the data store: {error}"));
    }
    if let Err(error) = surface_drawing::end_native_test() {
        ends.push(format!("end the native test interface: {error}"));
    }
    checked?;
    if ends.is_empty() {
        Ok(())
    } else {
        Err(ends.join("; "))
    }
}
