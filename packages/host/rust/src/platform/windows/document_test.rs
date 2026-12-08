use super::*;

use std::cell::Cell;

use ::windows::Win32::Foundation::{CloseHandle, HANDLE};
use ::windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
use soksak_host_test_support::platform::messages::{
    run_messages_until, run_messages_until_signaled,
};

use crate::event_record::buffered_events;
use crate::installed::CoreRootFile;
use crate::platform::windows::surface::tests::{TestSurface, main_window, whole};
use crate::platform::windows::surface::{place_surface, scale_of};
use crate::platform::windows::window::tests::hold_desktop;

/// VIEW_IMPORT_MAP is one value of the process, so the tests that set it run one at a time.
static MAP_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The paths that the core root resolver of the tests was asked for, with their plugin.
static RESOLVED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Sets the core root resolver of the tests, once for the process: it serves /module.js and refuses every other path, and records
/// each path that it is asked for.
fn test_core_root() -> &'static CoreRootResolver {
    CORE_ROOT.get_or_init(|| {
        Box::new(|plugin: &str, path: &str| {
            RESOLVED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("{plugin} {path}"));
            (path == "/module.js").then(|| CoreRootFile {
                data: b"export default 1;".to_vec(),
                content_type: "text/javascript",
            })
        })
    })
}

// contract: platform.windows.core-root.stored-once
#[test]
fn the_core_root_resolver_is_stored_once_and_the_import_map_is_kept() {
    let _turn = MAP_TESTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    test_core_root();
    assert_eq!(
        set_core_root(Box::new(|_, _| None)),
        Err("the core root resolver is already set".to_string())
    );
    assert!(
        CORE_ROOT
            .get()
            .is_some_and(|resolve| resolve("plugin", "/a.js").is_none())
    );
    set_view_import_map(r#"{"imports":{}}"#).expect("the map");
    set_view_import_map(r#"{"imports":{"soksak":"soksak://core/soksak.js"}}"#).expect("the map");
    assert_eq!(
        VIEW_IMPORT_MAP.lock().expect("the map lock").as_deref(),
        Some(r#"{"imports":{"soksak":"http://soksak.core.localhost/soksak.js"}}"#)
    );
}

// contract: platform.windows.document-address.at-its-local-host
#[test]
fn a_soksak_address_is_given_at_the_local_host_of_its_owner() {
    for (named, given) in [
        (
            "soksak://probe/ui/page.html",
            "http://soksak.probe.localhost/ui/page.html",
        ),
        (
            "soksak://core/modules/a%20b.js?v=1#top",
            "http://soksak.core.localhost/modules/a%20b.js?v=1#top",
        ),
        (
            "soksak://probe/.binary/0123",
            "http://soksak.probe.localhost/.binary/0123",
        ),
        ("soksak://probe", "http://soksak.probe.localhost/"),
        ("https://example.test/a", "https://example.test/a"),
        ("file:///C:/pages/a.html", "file:///C:/pages/a.html"),
    ] {
        assert_eq!(web_address(named), given, "the address of {named}");
    }
}

// contract: platform.windows.document-address.owner-of-a-request
#[test]
fn the_owner_of_a_request_is_the_name_under_its_local_host() {
    for (address, owner, path) in [
        (
            "http://soksak.core.localhost/start.json",
            "core",
            "/start.json",
        ),
        (
            "http://soksak.probe.localhost/ui/page.html?v=1",
            "probe",
            "/ui/page.html",
        ),
        ("http://soksak.probe.localhost", "probe", "/"),
        ("http://soksak.localhost/core/start.json", "", ""),
        ("http://probe.localhost/ui/page.html", "", ""),
        ("https://soksak.probe.localhost/ui/page.html", "", ""),
        ("soksak://probe/ui/page.html", "", ""),
    ] {
        assert_eq!(
            owner_of_request(address),
            (owner.to_string(), path.to_string()),
            "the owner of {address}"
        );
    }
}

// contract: platform.windows.view-import-map.at-the-local-hosts
#[test]
fn the_view_import_map_is_kept_at_the_local_hosts() {
    let _turn = MAP_TESTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    set_view_import_map(
        r#"{"imports":{"soksak":"soksak://core/soksak.js","@soksak/shared/":"soksak://core/shared/"}}"#,
    )
    .expect("the map");
    assert_eq!(
        VIEW_IMPORT_MAP.lock().expect("the map lock").as_deref(),
        Some(
            r#"{"imports":{"@soksak/shared/":"http://soksak.core.localhost/shared/","soksak":"http://soksak.core.localhost/soksak.js"}}"#
        )
    );
    for refused in [
        "[]",
        r#"{"imports":{"soksak":1}}"#,
        r#"{"imports":null}"#,
        "{}",
    ] {
        assert_eq!(
            set_view_import_map(refused),
            Err("the view import map is not a JSON object of string imports".to_string()),
            "the refusal of {refused}"
        );
    }
}

/// The states that a region sent, in order.
type States = Rc<RefCell<Vec<RegionState>>>;

/// The receiver of the states of a region, which keeps each in states.
fn state_receiver(states: &States) -> Box<dyn Fn(String)> {
    let states = states.clone();
    Box::new(move |text| {
        let state: RegionState = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("the state of the region is not JSON: {e}: {text}"));
        states.borrow_mut().push(state);
    })
}

/// Runs the messages of the thread until the last state that the region sent holds. It writes what it waits for first, so a test
/// that the limit of its run ends names the state that did not come.
fn wait_state(states: &States, what: &str, holds: impl Fn(&RegionState) -> bool) -> RegionState {
    eprintln!("waiting for {what}");
    run_messages_until(|| states.borrow().last().is_some_and(&holds));
    states.borrow().last().cloned().expect("a state came")
}

/// The data store directory of the regions of a test and the browser process of its environment: the identifier and a handle that
/// the test opened while a region ran in it, so the handle names that process and no later one. The drop closes each region of the
/// directory that the test left open, releases the environment of the directory and waits for the end of its browser process, so
/// no process of WebView2 outlives the test, while the thread runs the messages that the close of its controllers sends.
struct TestRegions {
    directory: tempfile::TempDir,
    browser: Cell<Option<(u32, HANDLE)>>,
}

impl TestRegions {
    fn new() -> Self {
        Self {
            directory: tempfile::tempdir().expect("the data store directory of the test"),
            browser: Cell::new(None),
        }
    }

    fn directory(&self) -> &str {
        self.directory
            .path()
            .to_str()
            .expect("the data store directory is UTF-8")
    }

    /// Opens the browser process of the web view of document once.
    fn hold(&self, document: Handle) {
        if self.browser.get().is_some() {
            return;
        }
        let core = region_of(document)
            .and_then(|region| region.core())
            .expect("the region has a web view");
        let mut id = 0u32;
        unsafe { core.BrowserProcessId(&mut id) }
            .expect("the web view of the region names no browser process");
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) }
            .unwrap_or_else(|e| panic!("the browser process {id} of WebView2: {e}"));
        self.browser.set(Some((id, handle)));
    }
}

impl Drop for TestRegions {
    fn drop(&mut self) {
        let directory = self.directory().to_string();
        // The regions of a test thread are the regions of its test, because the regions belong to the thread that created them.
        let open: Vec<Handle> = REGIONS.with(|regions| regions.borrow().keys().copied().collect());
        for document in open {
            close_document(document).expect("the region closes");
        }
        ENVIRONMENTS.with(|environments| environments.borrow_mut().remove(&directory));
        let Some((id, handle)) = self.browser.take() else {
            return;
        };
        // The end of the browser process signals its handle; WebView2 ends it some seconds after its last controller closed.
        eprintln!("waiting for the end of the browser process {id} of WebView2");
        run_messages_until_signaled(handle);
        if let Err(e) = unsafe { CloseHandle(handle) } {
            eprintln!("the handle of the browser process {id}: {e}");
        }
    }
}

/// A shown test window with a surface host of 400 by 300 in it.
fn test_region_host() -> (
    crate::platform::windows::window::tests::TestWindow,
    crate::platform::windows::webview::tests::TestWebview,
    TestSurface,
) {
    let (window, main) = main_window(whole());
    let surface = TestSurface::new(&window);
    place_surface(surface.0, 0.0, 0.0, 400.0, 300.0).expect("the surface host was placed");
    (window, main, surface)
}

/// The file address of a page of the testdata folder.
fn fixture_address(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/platform/windows/testdata")
        .join(name);
    format!("file:///{}", path.display().to_string().replace('\\', "/"))
}

/// The options of a region of the plugin probe in directory.
fn probe_options<'a>(
    directory: &'a str,
    folder: &'a str,
    channel: Option<&'a str>,
) -> DocumentOptions<'a> {
    DocumentOptions {
        directory,
        folder,
        plugin: "probe",
        label: "probe",
        channel,
        shares_process: false,
    }
}

// contract: host.document.creation-error-states-the-cause
#[test]
fn a_refused_creation_of_a_document_region_states_its_cause() {
    let _desktop = hold_desktop();
    let (_window, _main, surface) = test_region_host();
    let regions = TestRegions::new();
    let directory = regions.directory().to_string();
    for (host, options, cause) in [
        (
            0,
            probe_options(&directory, "", None),
            "the document region: 0x0 is no surface host",
        ),
        (
            surface.0,
            probe_options("relative", "", None),
            r#"the data store directory "relative" is not absolute"#,
        ),
        (
            surface.0,
            DocumentOptions {
                plugin: "pro\0be",
                ..probe_options(&directory, "", None)
            },
            "the plugin id contains NUL",
        ),
    ] {
        assert_eq!(
            create_document(host, options, Box::new(|_| {})),
            Err(format!(
                "cannot create a document view in this surface: {cause}"
            )),
            "the creation in {host:#x}"
        );
    }
}

// contract: platform.windows.document-region.webview2-in-its-surface-host
#[test]
fn a_document_region_is_a_webview2_in_its_surface_host_that_loads_and_moves_in_its_history() {
    let _desktop = hold_desktop();
    let (_window, _main, surface) = test_region_host();
    let regions = TestRegions::new();
    let states = States::default();
    let document = create_document(
        surface.0,
        probe_options(regions.directory(), "", None),
        state_receiver(&states),
    )
    .expect("the region was created");
    // The host places, styles and loads the region before WebView2 created its controller, which takes each of them when it comes.
    let insets = Insets {
        left: 10.0,
        top: 20.0,
        right: 30.0,
        bottom: 40.0,
    };
    place_document(document, insets, true).expect("the placement");
    set_document_appearance(document, false).expect("the appearance");
    assert_eq!(
        load_document(document, &fixture_address("region-first.html")),
        Ok(true)
    );
    let first = wait_state(&states, "the load of the first page", |s| {
        s.title == "first light" && s.scroll.y == 100.0 && !s.loading
    });
    regions.hold(document);
    assert!(
        first.url.ends_with("/region-first.html")
            && first.progress == 1.0
            && first.error.is_none()
            && first.navigations == 1,
        "the state after the first load is {first:?}"
    );
    wait_state(&states, "the history of the first page", |s| {
        s.history.entries.len() == 1 && s.history.index == 0
    });
    let controller = region_of(document)
        .and_then(|region| region.inner.borrow().controller.clone())
        .expect("the region has a controller");
    let mut bounds = RECT::default();
    unsafe { controller.Bounds(&mut bounds) }.expect("get_Bounds");
    let scale = scale_of(surface.window()).expect("the scale of the host");
    let mut client = RECT::default();
    unsafe { GetClientRect(surface.window(), &mut client) }.expect("the client area of the host");
    let pixels = |inset: f64| (inset * scale).round() as i32;
    let want = RECT {
        left: pixels(10.0),
        top: pixels(20.0),
        right: client.right - pixels(30.0),
        bottom: client.bottom - pixels(40.0),
    };
    assert_eq!(
        bounds, want,
        "the bounds of the region in the host of {client:?} at the scale {scale}"
    );
    assert_eq!(
        load_document(document, &fixture_address("region-second.html")),
        Ok(true)
    );
    let second = wait_state(&states, "the load of the second page", |s| {
        s.title == "second" && !s.loading && s.history.entries.len() == 2 && s.history.index == 1
    });
    assert!(
        second.can_go_back && !second.can_go_forward && second.navigations == 2,
        "the state after the second load is {second:?}"
    );
    assert_eq!(
        go_document(document, GO_BACK, 0),
        Ok(true),
        "the region went back"
    );
    wait_state(&states, "the first page again", |s| {
        s.url.ends_with("/region-first.html")
            && !s.loading
            && s.history.index == 0
            && s.can_go_forward
    });
    assert_eq!(
        go_document(document, GO_ENTRY, 5),
        Ok(false),
        "an entry outside the history"
    );
    assert_eq!(
        go_document(document, GO_ENTRY, 1),
        Ok(true),
        "the next entry"
    );
    wait_state(&states, "the second page again", |s| {
        s.history.index == 1 && s.title == "second" && !s.loading
    });
    assert_eq!(
        go_document(document, GO_BACK, 0),
        Ok(true),
        "the region went back again"
    );
    wait_state(&states, "the first page once more", |s| {
        s.history.index == 0 && !s.loading
    });
    set_document_appearance(document, true).expect("the appearance");
    assert_eq!(
        go_document(document, GO_RELOAD, 0),
        Ok(true),
        "the region reloaded"
    );
    wait_state(&states, "the dark scheme of the first page", |s| {
        s.title == "first dark" && !s.loading
    });
    for (zoom, taken) in [
        (1.5, true),
        (0.0, false),
        (-1.0, false),
        (f64::NAN, false),
        (f64::INFINITY, false),
    ] {
        assert_eq!(zoom_document(document, zoom), Ok(taken), "the zoom {zoom}");
    }
    for address in ["javascript:void(0)", "about:blank", "no address"] {
        assert_eq!(
            load_document(document, address),
            Ok(false),
            "the load of {address:?}"
        );
    }
    close_document(document).expect("the close");
    assert_eq!(
        load_document(document, &fixture_address("region-first.html")),
        Ok(false),
        "a closed region loaded an address"
    );
}

// contract: platform.windows.view-page.import-map-insertion
#[test]
fn the_view_import_map_goes_into_a_view_page_as_the_shared_cases_state() {
    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        input: Option<String>,
        map: Option<String>,
        output: Option<String>,
        error: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct Cases {
        map: String,
        cases: Vec<Case>,
    }
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin-api/contract/view-page.json");
    let text = std::fs::read_to_string(&path).expect("the shared cases of the view page");
    let cases: Cases = serde_json::from_str(&text).expect("the shared cases are JSON");
    assert!(
        !cases.cases.is_empty(),
        "the shared cases of the view page hold no case"
    );
    for case in cases.cases {
        let map = case.map.as_deref().unwrap_or(&cases.map);
        let page = insert_view_import_map(case.input.as_deref(), Some(map));
        if let Some(output) = case.output {
            assert_eq!(page, Ok(output), "{}", case.name);
        }
        if let Some(error) = case.error {
            assert_eq!(page, Err(error), "{}", case.name);
        }
    }
}

/// The answer of a request that a page of the plugin fixture reports in its title.
#[derive(Debug, serde::Deserialize)]
struct RequestAnswer {
    #[serde(default)]
    status: u16,
    #[serde(rename = "type")]
    kind: Option<String>,
    length: Option<String>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    failed: String,
}

/// The texts of the records of the plugin files not found since the record from.
fn not_found_records(from: usize) -> Vec<String> {
    buffered_events()[from..]
        .iter()
        .filter(|(event, fields)| {
            event == "native.record.error" && fields["where"] == "document view"
        })
        .map(|(_, fields)| fields["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

// contract: platform.windows.document-region.answers-its-local-host
#[test]
fn a_region_and_a_view_answer_the_requests_of_their_local_hosts() {
    let _desktop = hold_desktop();
    let _turn = MAP_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
    test_core_root();
    let import_map = r#"{"imports":{"soksak":"http://soksak.core.localhost/soksak.js"}}"#;
    set_view_import_map(import_map).expect("the map");
    let resolved_from = RESOLVED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .len();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/platform/windows/testdata/plugin");
    let folder = folder.to_str().expect("the plugin folder is UTF-8");
    let (_window, _main, surface) = test_region_host();
    let regions = TestRegions::new();
    let open = |channel: Option<&str>, page: &str| {
        let states = States::default();
        let document = create_document(
            surface.0,
            probe_options(regions.directory(), folder, channel),
            state_receiver(&states),
        )
        .expect("the region was created");
        assert_eq!(
            load_document(document, &format!("soksak://probe/{page}")),
            Ok(true)
        );
        (states, document)
    };
    let from = buffered_events().len();
    let (region_states, region) = open(None, "region.html");
    let reported = wait_state(&region_states, "the answers of the region page", |s| {
        s.title.starts_with('[')
    });
    regions.hold(region);
    let answers: Vec<RequestAnswer> =
        serde_json::from_str(&reported.title).expect("the region page reported its answers");
    assert_eq!(answers.len(), 5, "the answers {answers:?}");
    let file = &answers[0];
    assert!(
        file.status == 200
            && file.kind.as_deref() == Some("text/css")
            && file.body == "body{}"
            && file.length.as_deref() == Some("6"),
        "the plugin file answered {file:?}, want 200 text/css of 6 bytes"
    );
    for (answer, what) in answers[1..3]
        .iter()
        .zip(["the missing file", "the path with an empty segment"])
    {
        assert_eq!(answer.status, 404, "{what} answered {answer:?}");
    }
    for (answer, what) in answers[3..5]
        .iter()
        .zip(["the file of another owner", "the core root of a region"])
    {
        assert_eq!(answer.failed, "TypeError", "{what} answered {answer:?}");
    }
    let resolved =
        || RESOLVED.lock().unwrap_or_else(PoisonError::into_inner)[resolved_from..].to_vec();
    assert!(
        resolved().is_empty(),
        "a region called the core root resolver with {:?}",
        resolved()
    );
    let (view_states, _) = open(Some("channel"), "view.html");
    let reported = wait_state(&view_states, "the answers of the view page", |s| {
        s.title.starts_with('[')
    });
    let view: Vec<serde_json::Value> =
        serde_json::from_str(&reported.title).expect("the view page reported its answers");
    assert_eq!(view.len(), 3, "the view page reported {view:?}");
    assert_eq!(
        view[0],
        serde_json::json!(import_map),
        "the import map of the view page"
    );
    let module: RequestAnswer = serde_json::from_value(view[1].clone()).expect("the module answer");
    assert!(
        module.status == 200
            && module.body == "export default 1;"
            && module.kind.as_deref() == Some("text/javascript"),
        "the core root answered {module:?}, want 200 text/javascript"
    );
    let refused: RequestAnswer =
        serde_json::from_value(view[2].clone()).expect("the refused answer");
    assert_eq!(
        refused.failed, "TypeError",
        "the refused core root path answered {refused:?}"
    );
    assert_eq!(
        resolved(),
        ["probe /module.js", "probe /refused.js"],
        "the calls of the core root resolver"
    );
    // WebView2 requests /favicon.ico of each page, which declares no icon, on its own; the regions record no refusal of it.
    let local = "http://soksak.probe.localhost";
    assert_eq!(
        not_found_records(from),
        [
            format!("plugin file not found: {local}/missing.js"),
            format!("plugin file not found: {local}/a//file.css"),
            "plugin file not found: http://soksak.other.localhost/file.css".to_string(),
            "plugin file not found: http://soksak.core.localhost/module.js".to_string(),
        ],
        "the records of the refused requests"
    );
}

/// The query reply of a region.
#[derive(Debug, serde::Deserialize)]
struct RegionReport {
    #[serde(default)]
    media: bool,
    #[serde(default)]
    capture: bool,
    #[serde(default)]
    form: bool,
    error: Option<String>,
}

/// A reply that a region gives on the UI thread, which the test reads after the messages that deliver it.
type Reply = std::sync::Arc<std::sync::Mutex<Option<String>>>;

/// The receiver of a reply, which keeps it in reply.
fn reply_receiver(reply: &Reply) -> Box<dyn FnOnce(String) + Send> {
    let reply = reply.clone();
    Box::new(move |value| *reply.lock().unwrap_or_else(PoisonError::into_inner) = Some(value))
}

/// Runs the messages of the thread until reply came, and answers it.
fn wait_reply(reply: &Reply) -> String {
    let taken = || reply.lock().unwrap_or_else(PoisonError::into_inner).clone();
    run_messages_until(|| taken().is_some());
    taken().expect("the reply came")
}

/// Asks the region of document for its report and runs the messages of the thread until it answers.
fn query_region(document: Handle) -> (RegionReport, String) {
    let reply = Reply::default();
    query_document(document, reply_receiver(&reply)).expect("the query");
    let text = wait_reply(&reply);
    let report = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("the query reply {text} is not JSON: {e}"));
    (report, text)
}

/// Measures the elements of the region of document that match selector and runs the messages of the thread until it answers.
fn box_region(document: Handle, selector: &str, properties: &str) -> String {
    let reply = Reply::default();
    box_document(document, selector, properties, reply_receiver(&reply)).expect("the box query");
    eprintln!("waiting for the boxes of {selector:?}");
    wait_reply(&reply)
}

/// Calls method of the DevTools Protocol of the region of document and runs the messages of the thread until it answers.
fn call_region(document: Handle, method: &str, params: &str) -> String {
    let answer: Rc<RefCell<Option<String>>> = Rc::default();
    let given = answer.clone();
    region_of(document)
        .expect("the region is open")
        .devtools_in(
            "",
            method,
            params,
            Some(Box::new(move |text| *given.borrow_mut() = Some(text))),
        )
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    eprintln!("waiting for the answer of {method}");
    run_messages_until(|| answer.borrow().is_some());
    answer.take().expect("the answer came")
}

/// Presses the left button at x and y of the region of document in CSS pixels, which focuses the field there, and types a letter
/// into it, so the field receives a trusted input event.
fn type_in_region(document: Handle, x: f64, y: f64) {
    for kind in ["mousePressed", "mouseReleased"] {
        call_region(
            document,
            "Input.dispatchMouseEvent",
            &format!(
                r#"{{"type":"{kind}","x":{x},"y":{y},"button":"left","buttons":1,"clickCount":1}}"#
            ),
        );
    }
    call_region(document, "Input.insertText", r#"{"text":"a"}"#);
}

/// The JSON reply of a refusal.
fn refusal_text(text: &str) -> String {
    serde_json::json!({ "error": text }).to_string()
}

// contract: platform.windows.document-region.answers-its-query-and-boxes
#[test]
fn a_region_answers_its_query_its_boxes_and_its_interaction_state() {
    #[derive(Debug, serde::Deserialize)]
    struct Measured {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        style: BTreeMap<String, String>,
    }
    #[derive(Debug, serde::Deserialize)]
    struct Boxes {
        total: usize,
        truncated: bool,
        boxes: Vec<Measured>,
    }
    let _desktop = hold_desktop();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/platform/windows/testdata/plugin");
    let folder = folder.to_str().expect("the plugin folder is UTF-8");
    let (_window, _main, surface) = test_region_host();
    let regions = TestRegions::new();
    let states = States::default();
    let document = create_document(
        surface.0,
        probe_options(regions.directory(), folder, None),
        state_receiver(&states),
    )
    .expect("the region was created");
    let none = Insets {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };
    place_document(document, none, true).expect("the placement");
    assert_eq!(
        box_region(document, "#field", "[]"),
        refusal_text("the document region shows no page"),
        "the boxes of a region that shows no page"
    );
    let (report, reply) = query_region(document);
    assert!(
        report.error.is_none() && !report.media && !report.capture && !report.form,
        "the query of a region that shows no page is {reply}"
    );
    assert_eq!(
        document_interaction_state(document),
        Ok(Some(String::new())),
        "the interaction state of a region that shows no page"
    );
    assert_eq!(
        load_document(document, &fixture_address("region-form.html")),
        Ok(true)
    );
    wait_state(&states, "the form page and its frame", |s| {
        s.title == "form ready" && !s.loading
    });
    regions.hold(document);
    call_region(
        document,
        "Emulation.setFocusEmulationEnabled",
        r#"{"enabled":true}"#,
    );

    let reply = box_region(document, "#field", r#"["width","display"]"#);
    let boxes: Boxes = serde_json::from_str(&reply)
        .unwrap_or_else(|e| panic!("the boxes of #field are {reply}: {e}"));
    assert!(
        boxes.total == 1 && !boxes.truncated && boxes.boxes.len() == 1,
        "the boxes of #field are {reply}"
    );
    let field = &boxes.boxes[0];
    assert!(
        field.x == 10.0
            && field.y == 20.0
            && field.width == 100.0
            && field.height == 30.0
            && field.style.len() == 2
            && field.style["width"] == "100px"
            && field.style["display"] == "block",
        "the box of #field is {field:?}"
    );
    let reply = box_region(document, ".item", "[]");
    let boxes: Boxes = serde_json::from_str(&reply)
        .unwrap_or_else(|e| panic!("the boxes of .item are {reply}: {e}"));
    assert!(
        boxes.total == 501 && boxes.truncated && boxes.boxes.len() == 500,
        "the boxes of .item hold {} of {}, truncated {}",
        boxes.boxes.len(),
        boxes.total,
        boxes.truncated
    );
    for (selector, properties, error) in [
        ("", "[]", "selector must not be empty"),
        (
            "#field",
            r#"["no-such-property"]"#,
            "unknown style property no-such-property",
        ),
        ("#field", "[1]", "property must be a string"),
    ] {
        assert_eq!(
            box_region(document, selector, properties),
            refusal_text(error),
            "the boxes of {selector:?} with {properties}"
        );
    }
    #[derive(serde::Deserialize)]
    struct Refusal {
        error: String,
    }
    let reply = box_region(document, "[", "[]");
    assert!(
        serde_json::from_str::<Refusal>(&reply)
            .is_ok_and(|refusal| refusal.error.starts_with("invalid selector [: ")),
        "the boxes of an invalid selector are {reply}"
    );

    let (report, reply) = query_region(document);
    assert!(
        report.error.is_none() && !report.media && !report.capture && !report.form,
        "the query of the loaded form page is {reply}"
    );
    // The field of the frame of another site, which Chromium runs in a process of its own.
    type_in_region(document, 60.0, 115.0);
    eprintln!("waiting for the form flag of the frame of another site");
    run_messages_until(|| query_region(document).0.form);
    let navigations = states.borrow().last().expect("a state came").navigations;
    assert_eq!(
        go_document(document, GO_RELOAD, 0),
        Ok(true),
        "the region reloaded"
    );
    wait_state(&states, "the reloaded form page", |s| {
        s.navigations > navigations && s.title == "form ready" && !s.loading
    });
    let (report, reply) = query_region(document);
    assert!(!report.form, "the reload kept the form flag: {reply}");
    type_in_region(document, 60.0, 35.0);
    eprintln!("waiting for the form flag of the main frame");
    run_messages_until(|| query_region(document).0.form);

    // An oscillator that a user gesture starts plays audible audio until its context closes.
    call_region(
        document,
        "Runtime.evaluate",
        r#"{"expression":"window.tone = new AudioContext(); const o = tone.createOscillator(); o.connect(tone.destination); o.start(); tone.resume()","userGesture":true,"awaitPromise":true}"#,
    );
    eprintln!("waiting for the audible audio of the page");
    run_messages_until(|| query_region(document).0.media);
    call_region(
        document,
        "Runtime.evaluate",
        r#"{"expression":"tone.close()","awaitPromise":true}"#,
    );
    eprintln!("waiting for the end of the audio of the page");
    run_messages_until(|| !query_region(document).0.media);
    let (report, reply) = query_region(document);
    assert!(
        !report.capture && report.error.is_none(),
        "the query of the page is {reply}"
    );
    assert_eq!(
        document_interaction_state(document),
        Ok(Some(String::new())),
        "the interaction state of the loaded region"
    );

    close_document(document).expect("the close");
    let closed = r#"{"error":"the document region is closed"}"#;
    assert_eq!(
        query_region(document).1,
        closed,
        "the query of a closed region"
    );
    assert_eq!(
        box_region(document, "#field", "[]"),
        closed,
        "the boxes of a closed region"
    );
    assert_eq!(
        document_interaction_state(document),
        Ok(None),
        "a closed region answered an interaction state"
    );
}
