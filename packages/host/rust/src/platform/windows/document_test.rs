use super::{CORE_ROOT, VIEW_IMPORT_MAP, set_core_root, set_view_import_map};

// contract: platform.windows.core-root.stored-once
#[test]
fn the_core_root_resolver_is_stored_once_and_the_import_map_is_kept() {
    set_core_root(Box::new(|_, _| None)).expect("the first resolver");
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
        Some(r#"{"imports":{"soksak":"soksak://core/soksak.js"}}"#)
    );
}

mod regions {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ::windows::Win32::Foundation::{HWND, POINT, RECT};
    use ::windows::Win32::Graphics::Gdi::MapWindowPoints;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetDpiForWindow, GetParent, GetWindowRect, IsWindow, IsWindowVisible,
    };

    use super::super::{close_document, create_document, load_document, place_document};
    use crate::platform::windows::surface::tests::TestSurface;
    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};
    use crate::platform::{DocumentOptions, Handle, Insets};

    pub(super) fn hwnd(handle: Handle) -> HWND {
        HWND(handle as *mut _)
    }

    pub(super) fn class_of(window: HWND) -> String {
        let mut name = [0u16; 256];
        let length = unsafe { GetClassNameW(window, &mut name) } as usize;
        String::from_utf16_lossy(&name[..length])
    }

    /// The states that a region reported, in their order.
    pub(super) type States = Rc<RefCell<Vec<String>>>;

    /// A document region of surface whose store is a folder of the test, with the states that it reports.
    pub(super) fn region(surface: &TestSurface, name: &str) -> (Handle, States) {
        let directory =
            std::env::temp_dir().join(format!("soksak-document-{name}-{}", std::process::id()));
        let directory = directory.to_string_lossy().into_owned();
        let states: States = Rc::default();
        let reported = states.clone();
        let document = create_document(
            surface.0,
            DocumentOptions {
                directory: &directory,
                folder: "",
                plugin: "test",
                label: "test",
                channel: None,
                shares_process: false,
            },
            Box::new(move |state| reported.borrow_mut().push(state)),
        )
        .expect("the document region was not created");
        (document, states)
    }

    /// The frame of window in pixels of the client area of parent.
    pub(super) fn frame_in(window: HWND, parent: HWND) -> RECT {
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame) }.expect("the region has no frame");
        let mut corners = [
            POINT {
                x: frame.left,
                y: frame.top,
            },
            POINT {
                x: frame.right,
                y: frame.bottom,
            },
        ];
        let _mapped = unsafe { MapWindowPoints(None, Some(parent), &mut corners) };
        RECT {
            left: corners[0].x,
            top: corners[0].y,
            right: corners[1].x,
            bottom: corners[1].y,
        }
    }

    /// A document region is a hidden child window of the class soksak-document in its surface host, named by its handle.
    // contract: platform.windows.document.hidden-child-of-its-surface-host
    #[test]
    fn a_document_region_is_a_hidden_child_window_of_its_surface_host() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "child");
        let view = hwnd(document);
        assert!(
            unsafe { IsWindow(Some(view)) }.as_bool(),
            "the region has no window"
        );
        assert_eq!(class_of(view), "soksak-document");
        assert_eq!(
            unsafe { GetParent(view) }.ok(),
            Some(surface.window()),
            "the region is no child of its surface host"
        );
        assert!(
            !unsafe { IsWindowVisible(view) }.as_bool(),
            "a new region is shown"
        );
        close_document(document).expect("the region was not closed");
    }

    /// A placed region lies at its insets from the edges of the client area of its host, each edge rounded to a pixel; it shows or
    /// hides as placed, and a region without area is hidden.
    // contract: platform.windows.document.placed-at-its-insets
    #[test]
    fn a_placed_document_region_lies_at_its_insets_and_shows_as_placed() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let _shown = unsafe {
            ::windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                window.0,
                ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
            )
        };
        let surface = TestSurface::new(&window);
        crate::platform::windows::surface::place_surface(surface.0, 0.0, 0.0, 200.0, 100.0)
            .expect("the host was not placed");
        crate::platform::windows::surface::set_surface_hidden_handle(surface.0, false)
            .expect("the host was not shown");
        let (document, _) = region(&surface, "placed");
        let view = hwnd(document);
        let insets = Insets {
            left: 10.25,
            top: 20.0,
            right: 30.0,
            bottom: 40.5,
        };
        place_document(document, insets, true).expect("the region was not placed");
        let scale = f64::from(unsafe { GetDpiForWindow(surface.window()) }) / 96.0;
        let host = frame_in(surface.window(), surface.window());
        let want = RECT {
            left: (10.25 * scale).round() as i32,
            top: (20.0 * scale).round() as i32,
            right: host.right - host.left - (30.0 * scale).round() as i32,
            bottom: host.bottom - host.top - (40.5 * scale).round() as i32,
        };
        assert_eq!(
            frame_in(view, surface.window()),
            want,
            "the region does not lie at its insets"
        );
        assert!(
            unsafe { IsWindowVisible(view) }.as_bool(),
            "a shown region is hidden"
        );
        place_document(document, insets, false).expect("the region was not hidden");
        assert!(
            !unsafe { IsWindowVisible(view) }.as_bool(),
            "a hidden region is shown"
        );
        let empty = Insets {
            left: 150.0,
            top: 0.0,
            right: 150.0,
            bottom: 0.0,
        };
        place_document(document, empty, true).expect("the region was not placed");
        assert!(
            !unsafe { IsWindowVisible(view) }.as_bool(),
            "a region without area is shown"
        );
        close_document(document).expect("the region was not closed");
    }

    /// The close of a region and the destruction of its surface host destroy its window, and a later operation is refused.
    // contract: platform.windows.document.close-destroys-its-window
    #[test]
    fn a_closed_document_region_has_no_window_and_refuses_operations() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (closed, _) = region(&surface, "closed");
        close_document(closed).expect("the region was not closed");
        assert!(
            !unsafe { IsWindow(Some(hwnd(closed))) }.as_bool(),
            "the closed region has a window"
        );
        assert!(place_document(closed, Insets::default(), true).is_err());
        assert!(load_document(closed, "https://example.com/").is_err());
        assert!(close_document(closed).is_err());
        let (carried, _) = region(&surface, "carried");
        drop(surface);
        assert!(
            !unsafe { IsWindow(Some(hwnd(carried))) }.as_bool(),
            "the region outlived its host"
        );
        assert!(place_document(carried, Insets::default(), true).is_err());
    }

    /// A region loads http, https, file and soksak addresses and returns false for another scheme.
    // contract: platform.windows.document.loads-web-and-file-addresses
    #[test]
    fn a_document_region_loads_web_file_and_soksak_addresses_only() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "load");
        for address in [
            "https://example.com/",
            "http://127.0.0.1:9/",
            "file:///C:/Windows/win.ini",
        ] {
            assert_eq!(load_document(document, address), Ok(true), "{address}");
        }
        for address in [
            "ftp://example.com/",
            "javascript:alert(1)",
            "not an address",
        ] {
            assert_eq!(load_document(document, address), Ok(false), "{address}");
        }
        assert_eq!(
            load_document(document, "soksak://test/index.html"),
            Ok(true),
            "a soksak address was not loaded"
        );
        close_document(document).expect("the region was not closed");
    }

    /// A box query is refused before any script for a closed region, an empty selector and a region that shows no page.
    // contract: platform.windows.document.boxes-run-in-its-world
    #[test]
    fn a_box_query_is_refused_without_a_page() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "boxes");
        let replies: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
        let ask = |document, selector: &str| {
            let replied = replies.clone();
            super::super::box_document(
                document,
                selector,
                "[]",
                Box::new(move |reply| replied.lock().expect("the replies").push(reply)),
            )
            .expect("the box query was refused");
        };
        ask(document, "");
        ask(document, "a");
        close_document(document).expect("the region was not closed");
        ask(document, "a");
        assert_eq!(
            *replies.lock().expect("the replies"),
            [
                r#"{"error":"selector must not be empty"}"#,
                r#"{"error":"the document region shows no page"}"#,
                r#"{"error":"the document region is closed"}"#,
            ]
        );
    }

    /// A query of a closed region answers an error.
    // contract: platform.windows.document.query-answers-media-capture-and-form
    #[test]
    fn a_query_of_a_closed_region_answers_an_error() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "query");
        close_document(document).expect("the region was not closed");
        let replies: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
        let replied = replies.clone();
        super::super::query_document(
            document,
            Box::new(move |reply| replied.lock().expect("the replies").push(reply)),
        )
        .expect("the query was refused");
        assert_eq!(
            *replies.lock().expect("the replies"),
            [r#"{"error":"the document region is closed"}"#]
        );
    }

    /// A region yields the empty interactionState before its first history entry and none once it is closed.
    // contract: platform.windows.document.interaction-state-is-the-host-history
    #[test]
    fn the_interaction_state_of_a_region_is_empty_before_a_load_and_none_once_closed() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "interaction");
        assert_eq!(
            super::super::document_interaction_state(document),
            Ok(Some(String::new()))
        );
        close_document(document).expect("the region was not closed");
        assert_eq!(super::super::document_interaction_state(document), Ok(None));
    }

    /// A restore is refused for a closed region and for a region that has loaded or waits to load a document, and taken once by a
    /// region that has loaded nothing.
    // contract: platform.windows.document.restore-loads-the-host-history
    #[test]
    fn a_region_restores_once_and_only_before_its_first_load() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let saved = super::state::in_the_middle().interaction_state();
        let (restored, _) = region(&surface, "restored");
        assert_eq!(super::super::restore_document(restored, &saved), Ok(()));
        assert_eq!(
            super::super::restore_document(restored, &saved),
            Err("the document region has already loaded a document".to_string())
        );
        let (loaded, _) = region(&surface, "loaded");
        assert_eq!(load_document(loaded, "https://example.com/"), Ok(true));
        assert_eq!(
            super::super::restore_document(loaded, &saved),
            Err("the document region has already loaded a document".to_string())
        );
        for document in [restored, loaded] {
            close_document(document).expect("the region was not closed");
        }
        assert_eq!(
            super::super::restore_document(restored, &saved),
            Err("the document region is closed".to_string())
        );
    }

    /// The chain of a hit in a region names the window of the region, and the parent windows up to the top-level window.
    // contract: platform.windows.hit.chain-names-the-document
    #[test]
    fn the_chain_of_a_hit_in_a_document_region_names_the_region() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        crate::platform::windows::webview::fill_native_view(window.handle())
            .expect("the native view was not placed");
        let surface = TestSurface::new(&window);
        crate::platform::windows::surface::place_surface(surface.0, 0.0, 0.0, 200.0, 100.0)
            .expect("the host was not placed");
        crate::platform::windows::surface::set_surface_hidden_handle(surface.0, false)
            .expect("the host was not shown");
        let (document, _) = region(&surface, "hit");
        place_document(document, Insets::default(), true).expect("the region was not placed");
        let hit = crate::platform::windows::window::hit(window.handle(), 50.0, 50.0)
            .expect("the point was not tested");
        assert!(
            hit.chain.contains(&document),
            "the chain {:?} misses the region",
            hit.chain
        );
        assert!(
            hit.chain.contains(&surface.0),
            "the chain {:?} misses the host",
            hit.chain
        );
        assert_eq!(
            hit.chain.last(),
            Some(&window.handle()),
            "the chain ends elsewhere"
        );
        assert!(!hit.workbench, "a point in a region is on the workbench");
        close_document(document).expect("the region was not closed");
    }
}

mod state {
    use serde_json::json;

    use super::super::{DocumentState, HistoryStep, failed_state, zoom_factor};

    /// The state of a region follows the navigation events of its WebView2, counted by navigation id.
    // contract: platform.windows.document.state-follows-the-navigation-events
    #[test]
    fn the_state_of_a_region_follows_the_navigation_events() {
        let mut state = DocumentState::new();
        let first = state.json();
        assert_eq!(first["navigations"], json!(0));
        assert_eq!(first["loading"], json!(false));
        assert_eq!(first["error"], json!(null));
        assert_eq!(first["scroll"], json!({"x": 0.0, "y": 0.0}));
        assert_eq!(first["link"], json!(""));

        assert!(state.started(7));
        let loading = state.json();
        assert_eq!(loading["navigations"], json!(1));
        assert_eq!(loading["loading"], json!(true));
        assert_eq!(loading["progress"], json!(0.1));
        assert!(!state.started(7), "a redirect started a navigation");
        assert_eq!(state.json()["navigations"], json!(1));
        state.content_loading();
        assert_eq!(state.json()["progress"], json!(0.5));
        state.source("https://example.com/");
        state.titled("Example");
        assert!(state.completed(7, None));
        let done = state.json();
        assert_eq!(done["loading"], json!(false));
        assert_eq!(done["progress"], json!(1.0));
        assert_eq!(done["url"], json!("https://example.com/"));
        assert_eq!(done["title"], json!("Example"));
        assert_eq!(done["error"], json!(null));

        assert!(state.started(8));
        assert!(state.started(9));
        assert!(
            !state.completed(8, Some(14)),
            "the completion of an earlier navigation changed the state"
        );
        assert_eq!(state.json()["loading"], json!(true));
        assert_eq!(state.json()["navigations"], json!(3));
        assert!(state.completed(9, Some(13)));
        let failed = state.json();
        assert_eq!(failed["loading"], json!(false));
        assert_eq!(
            failed["error"],
            json!("navigation failed: web error status 13")
        );
        assert!(state.started(10));
        assert_eq!(state.json()["error"], json!(null), "a start kept the error");
    }

    /// The host keeps the history of a region from its history events, as the back-forward list of a web view moves.
    // contract: platform.windows.document.history-is-kept-by-the-host
    #[test]
    fn the_host_keeps_the_history_of_a_region() {
        let mut state = DocumentState::new();
        assert_eq!(state.json()["history"], json!({"entries": [], "index": -1}));
        let entries = |state: &DocumentState| state.json()["history"].clone();
        state.history("https://a/", "A", false, false);
        state.history("https://b/", "B", true, false);
        state.history("https://c/", "C", true, false);
        assert_eq!(
            entries(&state),
            json!({"entries": [{"url": "https://a/", "title": "A"}, {"url": "https://b/", "title": "B"},
                {"url": "https://c/", "title": "C"}], "index": 2})
        );
        assert_eq!(state.json()["canGoBack"], json!(true));
        state.history("https://b/", "B", true, true);
        assert_eq!(
            entries(&state)["index"],
            json!(1),
            "a step back did not move back"
        );
        assert_eq!(state.json()["canGoForward"], json!(true));
        state.history("https://c/", "C", true, false);
        assert_eq!(
            entries(&state)["index"],
            json!(2),
            "a step forward did not move forward"
        );
        state.history("https://c/", "C", true, false);
        assert_eq!(
            entries(&state)["index"],
            json!(2),
            "the current address moved"
        );
        state.history("https://b/", "B", true, true);
        state.history("https://d/", "D", true, false);
        assert_eq!(
            entries(&state),
            json!({"entries": [{"url": "https://a/", "title": "A"}, {"url": "https://b/", "title": "B"},
                {"url": "https://d/", "title": "D"}], "index": 2}),
            "a new address kept the entries after the current one"
        );
        state.titled("D2");
        assert_eq!(entries(&state)["entries"][2]["title"], json!("D2"));
    }

    /// The state of a failed creation has the shape of a state, an empty history and its error.
    // contract: platform.windows.document.state-follows-the-navigation-events
    #[test]
    fn the_state_of_a_failed_creation_has_an_empty_history_and_its_error() {
        let state: serde_json::Value =
            serde_json::from_str(&failed_state("no runtime")).expect("the state is JSON");
        assert_eq!(state["history"], json!({"entries": [], "index": -1}));
        assert_eq!(state["error"], json!("no runtime"));
        assert_eq!(state["navigations"], json!(0));
    }
    /// A state with the history a, b, c at index 1, which can go back and forward, at the address b.
    pub(super) fn in_the_middle() -> DocumentState {
        let mut state = DocumentState::new();
        state.history("https://a/", "A", false, false);
        state.history("https://b/", "B", true, false);
        state.history("https://c/", "C", true, false);
        state.history("https://b/", "B", true, true);
        state.source("https://b/");
        state
    }

    /// `go` runs what the state of the region allows and nothing else.
    // contract: platform.windows.document.go-runs-what-the-history-allows
    #[test]
    fn go_runs_what_the_history_allows() {
        let fresh = DocumentState::new();
        assert_eq!(fresh.step(0, 0), None, "back ran without a history");
        assert_eq!(fresh.step(1, 0), None, "forward ran without a history");
        assert_eq!(fresh.step(2, 0), None, "reload ran without an address");
        assert_eq!(fresh.step(3, 0), Some(HistoryStep::Stop));
        assert_eq!(fresh.step(4, -1), None, "an entry ran without a history");
        let state = in_the_middle();
        assert_eq!(state.step(0, 0), Some(HistoryStep::Back));
        assert_eq!(state.step(1, 0), Some(HistoryStep::Forward));
        assert_eq!(state.step(2, 0), Some(HistoryStep::Reload));
        assert_eq!(state.step(4, -1), Some(HistoryStep::Entry(-1)));
        assert_eq!(state.step(4, 1), Some(HistoryStep::Entry(1)));
        assert_eq!(state.step(4, 2), None, "an entry after the history ran");
        assert_eq!(state.step(4, -2), None, "an entry before the history ran");
        assert_eq!(state.step(4, 0), None, "the current entry ran");
        assert_eq!(state.step(5, 0), None, "an unknown action ran");
        assert_eq!(HistoryStep::Entry(-2).script(), "history.go(-2)");
    }

    /// The interactionState is the base64 of the JSON of the kept history, and empty before its first entry.
    // contract: platform.windows.document.interaction-state-is-the-host-history
    #[test]
    fn the_interaction_state_is_the_kept_history() {
        use base64::Engine;
        assert_eq!(DocumentState::new().interaction_state(), "");
        let state = in_the_middle();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(state.interaction_state())
            .expect("the interactionState is not base64");
        let value: serde_json::Value =
            serde_json::from_slice(&decoded).expect("the interactionState is not JSON");
        assert_eq!(
            value,
            json!({"entries": [{"url": "https://a/", "title": "A"}, {"url": "https://b/", "title": "B"},
                {"url": "https://c/", "title": "C"}], "index": 1})
        );
    }

    /// A restore takes the kept history of an interactionState and returns the address of its current entry; from then on the history
    /// moves by host visits, whose history event makes the visited entry current.
    // contract: platform.windows.document.restore-loads-the-host-history
    #[test]
    fn a_restore_takes_the_kept_history_and_moves_by_host_visits() {
        let saved = in_the_middle().interaction_state();
        let mut state = DocumentState::new();
        assert_eq!(state.restore(&saved), Ok("https://b/".to_string()));
        let restored = state.json();
        assert_eq!(restored["history"], in_the_middle().json()["history"]);
        assert_eq!(restored["canGoBack"], json!(true));
        assert_eq!(restored["canGoForward"], json!(true));
        assert_eq!(
            state.restore(&saved),
            Err("the document region has already loaded a document")
        );
        state.history("https://b/", "B", false, false);
        assert_eq!(
            state.json()["history"]["index"],
            json!(1),
            "the load of the restored entry moved the history"
        );
        assert_eq!(state.json()["canGoBack"], json!(true));
        assert_eq!(state.json()["canGoForward"], json!(true));
        state.source("https://b/");
        assert_eq!(state.step(0, 0), Some(HistoryStep::Visit(0)));
        assert_eq!(state.step(1, 0), Some(HistoryStep::Visit(2)));
        assert_eq!(state.step(4, 1), Some(HistoryStep::Visit(2)));
        assert_eq!(state.step(4, -1), Some(HistoryStep::Visit(0)));
        assert_eq!(state.step(4, 2), None, "an entry after the history ran");
        assert_eq!(state.step(2, 0), Some(HistoryStep::Reload));
        assert_eq!(state.visit(0), Some("https://a/".to_string()));
        assert_eq!(state.visit(3), None, "a visit outside the history");
        state.history("https://a/", "A", true, false);
        let visited = state.json();
        assert_eq!(
            visited["history"]["index"],
            json!(0),
            "the visit did not move back"
        );
        assert_eq!(
            visited["history"]["entries"].as_array().map(Vec::len),
            Some(3)
        );
        assert_eq!(visited["canGoBack"], json!(false));
        assert_eq!(visited["canGoForward"], json!(true));
        state.history("https://d/", "D", true, false);
        assert_eq!(
            state.json()["history"],
            json!({"entries": [{"url": "https://a/", "title": "A"}, {"url": "https://d/", "title": "D"}], "index": 1}),
            "a new address kept the entries after the current one"
        );
        assert_eq!(state.json()["canGoForward"], json!(false));
    }

    /// A restore refuses a state that has loaded, a value that is not base64 and a value whose history it cannot load, and keeps the
    /// state as it was.
    // contract: platform.windows.document.restore-loads-the-host-history
    #[test]
    fn a_restore_refuses_a_loaded_state_and_a_history_it_cannot_load() {
        use base64::Engine;
        let mut loaded = DocumentState::new();
        loaded.started(1);
        assert_eq!(
            loaded.restore(&in_the_middle().interaction_state()),
            Err("the document region has already loaded a document")
        );
        for text in ["", "not base64!", "YQ", "YWJj\n", "YW Jj"] {
            let mut state = DocumentState::new();
            assert_eq!(
                state.restore(text),
                Err("the interactionState is not base64"),
                "{text:?}"
            );
        }
        let entry = json!({"url": "https://a/", "title": "A"});
        for value in [
            json!("not a history"),
            json!({"entries": [], "index": 0}),
            json!({"entries": [entry], "index": 1}),
            json!({"entries": [entry], "index": -1}),
            json!({"entries": [entry]}),
            json!({"entries": [{"url": "javascript:alert(1)", "title": ""}], "index": 0}),
            json!({"entries": [{"title": "A"}], "index": 0}),
        ] {
            let mut state = DocumentState::new();
            let text = base64::engine::general_purpose::STANDARD.encode(value.to_string());
            assert_eq!(
                state.restore(&text),
                Err("the web view refused the interactionState"),
                "{value}"
            );
            assert_eq!(state.json()["history"], json!({"entries": [], "index": -1}));
        }
        let text = base64::engine::general_purpose::STANDARD.encode("{");
        assert_eq!(
            DocumentState::new().restore(&text),
            Err("the web view refused the interactionState")
        );
    }

    /// `zoom` takes a finite positive factor only.
    // contract: platform.windows.document.zoom-is-a-finite-positive-factor
    #[test]
    fn zoom_is_a_finite_positive_factor() {
        assert_eq!(zoom_factor(1.5), Some(1.5));
        for refused in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(zoom_factor(refused), None, "the factor {refused} was taken");
        }
    }
}

mod background {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GW_CHILD, GetWindow, IsWindow, IsWindowVisible, SW_SHOWNOACTIVATE, ShowWindow,
    };

    use super::super::background::{
        Still, blur_box_width, blur_deviation, blur_pixels, blur_window, show_still, still_of_png,
    };
    use super::super::{close_document, place_document, set_document_background, web_view_shown};
    use super::regions::{class_of, frame_in, hwnd, region};
    use crate::platform::Insets;
    use crate::platform::windows::surface::tests::TestSurface;
    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

    /// The blur of a region has the box of Linux: W3C Filter Effects for 3 CSS pixels times the zoom times the DPI scale.
    // contract: platform.windows.document.background-is-a-blurred-still
    #[test]
    fn the_blur_of_a_region_has_the_box_of_linux() {
        for (zoom, dpi, deviation, boxed) in [
            (None, 96, 3.0, 6),
            (Some(1.0), 96, 3.0, 6),
            (Some(1.5), 96, 4.5, 8),
            (Some(1.5), 144, 6.75, 13),
            (Some(0.25), 96, 0.75, 1),
        ] {
            assert_eq!(
                blur_deviation(zoom, dpi),
                deviation,
                "zoom {zoom:?} at {dpi} DPI"
            );
            assert_eq!(blur_box_width(deviation), boxed, "deviation {deviation}");
        }
        assert_eq!(blur_box_width(0.2), 0);
    }

    /// A blur spreads a point symmetrically within three boxes and keeps a flat image.
    // contract: platform.windows.document.background-is-a-blurred-still
    #[test]
    fn a_blur_spreads_a_point_and_keeps_a_flat_image() {
        const SIDE: usize = 9;
        let mut flat = [200u8, 100, 50, 255].repeat(SIDE * SIDE);
        blur_pixels(&mut flat, SIDE, SIDE, 1.5);
        assert_eq!(
            flat,
            [200u8, 100, 50, 255].repeat(SIDE * SIDE),
            "a flat image changed"
        );
        let mut point = [0u8, 0, 0, 255].repeat(SIDE * SIDE);
        let center = (4 * SIDE + 4) * 4;
        point[center..center + 3].copy_from_slice(&[255, 255, 255]);
        // deviation 1.5 gives a box of 3 pixels, so the point reaches 3 pixels each way.
        blur_pixels(&mut point, SIDE, SIDE, 1.5);
        let at = |x: usize, y: usize| point[(y * SIDE + x) * 4];
        assert!(at(4, 4) > 0 && at(4, 4) < 255, "the center is {}", at(4, 4));
        assert!(at(4, 3) > 0);
        assert_eq!([at(3, 4), at(5, 4), at(4, 5)], [at(4, 3); 3]);
        assert!(at(4, 1) > 0, "the point does not reach 3 pixels");
        assert_eq!((at(0, 0), at(4, 0)), (0, 0), "the point reaches 4 pixels");
        assert!(
            point.chunks(4).all(|pixel| pixel[3] == 255),
            "an alpha changed"
        );
    }

    /// A still decodes a PNG of WebView2 into premultiplied BGRA rows, top row first.
    // contract: platform.windows.document.background-is-a-blurred-still
    #[test]
    fn a_still_is_the_premultiplied_bgra_of_its_png() {
        let mut encoded = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut encoded, 2, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("the header");
            writer
                .write_image_data(&[10, 20, 30, 255, 200, 100, 0, 128])
                .expect("the pixels");
        }
        let still = still_of_png(&encoded).expect("the still");
        assert_eq!((still.width, still.height), (2, 1));
        assert_eq!(still.pixels, vec![30, 20, 10, 255, 0, 50, 100, 128]);
        assert!(
            still_of_png(b"no png").is_err(),
            "a text decoded as a still"
        );
    }

    /// The background shows its still in an opaque child window of the class soksak-document-blur above every other child of the
    /// region, covering it, and disabling destroys that window; a region without its controller shows nothing until its still
    /// arrives.
    // contract: platform.windows.document.background-is-a-blurred-still
    #[test]
    fn the_background_of_a_region_is_a_window_above_its_web_view() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let _shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        let surface = TestSurface::new(&window);
        crate::platform::windows::surface::place_surface(surface.0, 0.0, 0.0, 200.0, 100.0)
            .expect("the host was not placed");
        crate::platform::windows::surface::set_surface_hidden_handle(surface.0, false)
            .expect("the host was not shown");
        let (document, _) = region(&surface, "background");
        let view = hwnd(document);
        let insets = Insets {
            left: 10.0,
            top: 10.0,
            right: 10.0,
            bottom: 10.0,
        };
        place_document(document, insets, true).expect("the region was not placed");
        set_document_background(document, true).expect("the background was not enabled");
        assert_eq!(
            blur_window(view),
            None,
            "a region without a still shows a blur window"
        );
        let red = Still {
            width: 2,
            height: 2,
            pixels: [0u8, 0, 255, 255].repeat(4),
        };
        show_still(document, red).expect("the still was not shown");
        let blur = blur_window(view).expect("the still has no window");
        assert_eq!(class_of(blur), "soksak-document-blur");
        assert!(
            unsafe { IsWindowVisible(blur) }.as_bool(),
            "the blur window is hidden"
        );
        assert_eq!(
            unsafe { GetWindow(view, GW_CHILD) }.ok(),
            Some(blur),
            "the blur window is not the top child of the region"
        );
        assert_eq!(frame_in(blur, view), frame_in(view, view));
        set_document_background(document, false).expect("the background was not disabled");
        assert!(
            !unsafe { IsWindow(Some(blur)) }.as_bool(),
            "disabling kept the blur window"
        );
        let black = Still {
            width: 1,
            height: 1,
            pixels: vec![0, 0, 0, 255],
        };
        show_still(document, black).expect("the still was refused");
        assert_eq!(
            blur_window(view),
            None,
            "a still after the disabling was shown"
        );
        close_document(document).expect("the region was not closed");
    }

    /// While a still covers a region its web view is hidden: the browser window of a windowed WebView2 is a child that this host does
    /// not create, so a sibling above it covers it only when that child clips its siblings, which WebView2 does not promise; a hidden
    /// web view is not rendered, which leaves the still the only painter of the region. Disabling shows the web view again with its
    /// window.
    // contract: platform.windows.document.background-is-a-blurred-still
    #[test]
    fn a_still_hides_the_web_view_of_its_region() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let _shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        let surface = TestSurface::new(&window);
        crate::platform::windows::surface::place_surface(surface.0, 0.0, 0.0, 200.0, 100.0)
            .expect("the host was not placed");
        crate::platform::windows::surface::set_surface_hidden_handle(surface.0, false)
            .expect("the host was not shown");
        let (document, _) = region(&surface, "background-hides");
        let insets = Insets {
            left: 10.0,
            top: 10.0,
            right: 10.0,
            bottom: 10.0,
        };
        place_document(document, insets, true).expect("the region was not placed");
        assert!(
            web_view_shown(document),
            "a shown region without a still hides its web view"
        );
        set_document_background(document, true).expect("the background was not enabled");
        assert!(
            web_view_shown(document),
            "the web view was hidden before its still arrived"
        );
        let black = Still {
            width: 1,
            height: 1,
            pixels: vec![0, 0, 0, 255],
        };
        show_still(document, black).expect("the still was not shown");
        assert!(
            !web_view_shown(document),
            "the web view shows under its still"
        );
        place_document(document, insets, true).expect("the region was not placed");
        assert!(
            !web_view_shown(document),
            "placing the region showed the web view under its still"
        );
        set_document_background(document, false).expect("the background was not disabled");
        assert!(
            web_view_shown(document),
            "disabling kept the web view hidden"
        );
        place_document(document, insets, false).expect("the region was not hidden");
        assert!(
            !web_view_shown(document),
            "a hidden region shows its web view"
        );
        close_document(document).expect("the region was not closed");
    }
}

#[cfg(feature = "diagnostics")]
mod marker {
    use ::windows::Win32::Foundation::RECT;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GW_CHILD, GWL_EXSTYLE, GetClientRect, GetWindow, GetWindowLongPtrW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
    };
    use ::windows::core::{PCWSTR, w};

    use super::super::{close_document, document_viewport_marker, place_document};
    use super::regions::{frame_in, hwnd, region};
    use crate::platform::windows::surface::tests::TestSurface;
    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};
    use crate::platform::{DocumentViewportMarker, Insets};

    /// The marker windows of the document window of document.
    fn markers(document: crate::platform::Handle) -> Vec<::windows::Win32::Foundation::HWND> {
        let mut found = Vec::new();
        let mut after = None;
        while let Ok(marker) = unsafe {
            FindWindowExW(
                Some(hwnd(document)),
                after,
                w!("soksak-document-marker"),
                PCWSTR::null(),
            )
        } {
            found.push(marker);
            after = Some(marker);
        }
        found
    }

    /// The client area of the document window of document.
    fn client(document: crate::platform::Handle) -> RECT {
        let mut area = RECT::default();
        unsafe { GetClientRect(hwnd(document), &mut area) }.expect("the region has no area");
        area
    }

    /// The marker of a region is one layered, click-through child above its web view over its client area, which follows its size,
    /// and a stop destroys it.
    // contract: platform.windows.document.viewport-marker-is-a-click-through-border
    #[test]
    fn the_viewport_marker_is_a_click_through_border_above_the_web_view() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        crate::platform::windows::surface::place_surface(surface.0, 0.0, 0.0, 200.0, 100.0)
            .expect("the host was not placed");
        let (document, _) = region(&surface, "marker");
        place_document(document, Insets::default(), true).expect("the region was not placed");
        let started = DocumentViewportMarker {
            enabled: true,
            color: [0, 255, 255],
            border_width_pt: 2.0,
        };
        assert_eq!(document_viewport_marker(Some(document), true), Ok(started));
        assert_eq!(document_viewport_marker(Some(document), true), Ok(started));
        let found = markers(document);
        assert_eq!(found.len(), 1, "a second start made another marker");
        let marker = found[0];
        let style = unsafe { GetWindowLongPtrW(marker, GWL_EXSTYLE) } as u32;
        for (flag, name) in [
            (WS_EX_LAYERED.0, "WS_EX_LAYERED"),
            (WS_EX_TRANSPARENT.0, "WS_EX_TRANSPARENT"),
            (WS_EX_NOACTIVATE.0, "WS_EX_NOACTIVATE"),
        ] {
            assert_ne!(style & flag, 0, "the marker lacks {name}");
        }
        assert_eq!(
            unsafe { GetWindow(hwnd(document), GW_CHILD) }.ok(),
            Some(marker),
            "the marker is not the top child of its region"
        );
        assert_eq!(frame_in(marker, hwnd(document)), client(document));
        place_document(
            document,
            Insets {
                left: 10.0,
                top: 10.0,
                right: 20.0,
                bottom: 20.0,
            },
            true,
        )
        .expect("the region was not placed again");
        assert_eq!(
            frame_in(marker, hwnd(document)),
            client(document),
            "the marker did not follow the size of its region"
        );
        let stopped = DocumentViewportMarker {
            enabled: false,
            ..started
        };
        assert_eq!(document_viewport_marker(Some(document), false), Ok(stopped));
        assert!(markers(document).is_empty(), "a stop kept the marker");
        assert_eq!(document_viewport_marker(Some(document), false), Ok(stopped));
        close_document(document).expect("the region was not closed");
    }

    /// A stop without a region is answered, and a start without a region and a closed region are refused with the texts of Linux.
    // contract: platform.windows.document.viewport-marker-is-a-click-through-border
    #[test]
    fn the_viewport_marker_refuses_a_start_without_a_region_and_a_closed_region() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "marker-closed");
        close_document(document).expect("the region was not closed");
        assert_eq!(
            document_viewport_marker(None, false).map(|marker| marker.enabled),
            Ok(false)
        );
        assert_eq!(
            document_viewport_marker(None, true),
            Err("document viewport marker failed: the document view is required to enable the viewport marker".to_string())
        );
        assert_eq!(
            document_viewport_marker(Some(document), true),
            Err("document viewport marker failed: the document view is closed".to_string())
        );
    }
}

mod channel {
    use serde_json::json;

    use super::super::DocumentState;
    use super::super::channel::{
        BINDING, BOXES_SCRIPT, CAPTURE_SCRIPT, Call, Channel, Effect, SCRIPT, WORLD, WorldContext,
        boxes_evaluation, evaluated_text, evaluation, plugin_document, post_script, query_reply,
        world_calls,
    };

    /// The world of a session is made before its documents load: the binding exists only in the world, the script runs in it, and the
    /// frames of other processes wait until their own session made it.
    // contract: platform.windows.document.script-runs-in-its-world
    #[test]
    fn the_script_of_a_region_runs_in_its_world() {
        let calls = world_calls(false);
        let methods: Vec<_> = calls.iter().map(|(method, _)| *method).collect();
        assert_eq!(
            methods,
            [
                "Runtime.enable",
                "Runtime.addBinding",
                "Page.addScriptToEvaluateOnNewDocument",
                "Page.addScriptToEvaluateOnNewDocument",
                "Target.setAutoAttach"
            ]
        );
        let parameters = |index: usize| -> serde_json::Value {
            serde_json::from_str(&calls[index].1).expect("parameters are JSON")
        };
        assert_eq!(
            parameters(1),
            json!({"name": BINDING, "executionContextName": WORLD})
        );
        assert_eq!(parameters(2), json!({"source": SCRIPT, "worldName": WORLD}));
        assert_eq!(parameters(3), json!({"source": CAPTURE_SCRIPT}));
        assert_eq!(parameters(4)["waitForDebuggerOnStart"], json!(true));
        assert_eq!(parameters(4)["flatten"], json!(true));
        assert_eq!(
            parameters(4)["filter"],
            json!([{"type": "iframe", "exclude": false}])
        );
        let frame = world_calls(true);
        assert_eq!(
            frame.last().map(|(method, _)| *method),
            Some("Runtime.runIfWaitingForDebugger"),
            "a frame session did not run after its world"
        );
        assert!(SCRIPT.contains("globalThis.soksakDocument"));
        assert!(
            !SCRIPT.contains("chrome.webview"),
            "the script posts in the world of the page"
        );
    }

    /// The host runs its calls in the context of the world in the main frame, which the runtime events name and end.
    // contract: platform.windows.document.script-runs-in-its-world
    #[test]
    fn the_calls_of_the_host_run_in_the_world_of_the_main_frame() {
        let mut world = WorldContext::default();
        world
            .frame_tree(r#"{"frameTree":{"frame":{"id":"MAIN"}}}"#)
            .expect("the frame tree");
        let created = |id: i64, name: &str, frame: &str| {
            json!({"context": {"id": id, "name": name, "auxData": {"frameId": frame, "isDefault": name.is_empty()}}})
                .to_string()
        };
        let event = |world: &mut WorldContext, name: &str, parameters: &str| {
            world.event(name, parameters).expect("an event")
        };
        event(
            &mut world,
            "Runtime.executionContextCreated",
            &created(1, "", "MAIN"),
        );
        assert_eq!(world.context(), None, "the page world was taken");
        event(
            &mut world,
            "Runtime.executionContextCreated",
            &created(2, WORLD, "CHILD"),
        );
        assert_eq!(world.context(), None, "a child frame was taken");
        event(
            &mut world,
            "Runtime.executionContextCreated",
            &created(3, WORLD, "MAIN"),
        );
        assert_eq!(world.context(), Some(3));
        event(
            &mut world,
            "Runtime.executionContextDestroyed",
            r#"{"executionContextId":2}"#,
        );
        assert_eq!(world.context(), Some(3));
        event(
            &mut world,
            "Runtime.executionContextDestroyed",
            r#"{"executionContextId":3}"#,
        );
        assert_eq!(world.context(), None);
        event(
            &mut world,
            "Runtime.executionContextCreated",
            &created(4, WORLD, "MAIN"),
        );
        event(&mut world, "Runtime.executionContextsCleared", "{}");
        assert_eq!(world.context(), None);

        let parameters: serde_json::Value =
            serde_json::from_str(&evaluation(Call::Snapshot(5), 4)).expect("parameters");
        assert_eq!(
            parameters,
            json!({"expression": "soksakSnapshot(5)", "contextId": 4, "returnByValue": true})
        );
        assert_eq!(
            Call::Stream("elements", true).expression(),
            r#"soksakStream("elements", true)"#
        );
        assert_eq!(
            evaluated_text(r#"{"result":{"type":"string","value":"{\"a\":1}"}}"#),
            Ok(r#"{"a":1}"#.to_string())
        );
        assert_eq!(
            evaluated_text(
                r#"{"result":{},"exceptionDetails":{"text":"Uncaught","exception":{"description":"Error: x"}}}"#
            ),
            Err("Error: x".to_string())
        );
        assert!(evaluated_text(r#"{"result":{"type":"undefined"}}"#).is_err());
    }

    /// The script reports the scroll position, the link under the pointer, the form flag of each frame and the click of the region.
    // contract: platform.windows.document.script-runs-in-its-world
    #[test]
    fn the_script_reports_scroll_link_form_and_click() {
        let mut channel = Channel::default();
        assert_eq!(
            channel.received(r#"{"kind":"scroll","x":0,"y":120.5}"#),
            Ok(vec![Effect::Scroll(0.0, 120.5)])
        );
        assert_eq!(
            channel.received(r#"{"kind":"page","link":"https://example.com/a"}"#),
            Ok(vec![Effect::Link("https://example.com/a".into())])
        );
        assert_eq!(
            channel.received(r#"{"kind":"click"}"#),
            Ok(vec![Effect::Event(r#"{"type":"click"}"#.into())])
        );
        assert!(!channel.edited());
        channel
            .received(r#"{"kind":"form","frame":"a","edited":true}"#)
            .expect("a form flag");
        channel
            .received(r#"{"kind":"form","frame":"b","edited":true}"#)
            .expect("a form flag");
        channel
            .received(r#"{"kind":"form","frame":"a","edited":false}"#)
            .expect("a form flag");
        assert!(channel.edited(), "the flag of frame b was cleared");
        channel.committed();
        assert!(!channel.edited(), "a new document kept a form flag");
        assert!(channel.received(r#"{"kind":"form","frame":"a"}"#).is_err());
        assert!(channel.received(r#"{"kind":"other"}"#).is_err());
        assert!(channel.received("not json").is_err());

        let mut state = DocumentState::new();
        assert!(state.scrolled(0.0, 120.5));
        assert!(!state.scrolled(0.0, 120.5), "an equal position reported");
        assert!(state.pointed("https://example.com/a"));
        assert!(!state.pointed("https://example.com/a"));
        let json = state.json();
        assert_eq!(json["scroll"], json!({"x": 0.0, "y": 120.5}));
        assert_eq!(json["link"], json!("https://example.com/a"));
    }

    /// A region answers the query of the memory saver with whether its web view plays audible sound, whether a frame captures the
    /// camera or the microphone, which the capture script of the page world reports to the script of the world, and whether a frame
    /// holds a form flag; a new document clears the capture and the form flags.
    // contract: platform.windows.document.query-answers-media-capture-and-form
    #[test]
    fn a_region_answers_its_media_capture_and_form() {
        let mut channel = Channel::default();
        assert_eq!(
            query_reply(false, &channel),
            r#"{"media":false,"capture":false,"form":false}"#
        );
        assert_eq!(
            channel.received(r#"{"kind":"capture","frame":"a","capture":true}"#),
            Ok(Vec::new())
        );
        channel
            .received(r#"{"kind":"capture","frame":"b","capture":true}"#)
            .expect("a capture flag");
        channel
            .received(r#"{"kind":"capture","frame":"a","capture":false}"#)
            .expect("a capture flag");
        channel
            .received(r#"{"kind":"form","frame":"c","edited":true}"#)
            .expect("a form flag");
        assert_eq!(
            query_reply(true, &channel),
            r#"{"media":true,"capture":true,"form":true}"#
        );
        channel.committed();
        assert_eq!(
            query_reply(false, &channel),
            r#"{"media":false,"capture":false,"form":false}"#
        );
        assert!(
            channel
                .received(r#"{"kind":"capture","frame":"a"}"#)
                .is_err()
        );
        assert!(CAPTURE_SCRIPT.contains("getUserMedia"));
        assert!(CAPTURE_SCRIPT.contains("soksak-capture-on"));
        assert!(SCRIPT.contains("soksak-capture-on"));
        assert!(SCRIPT.contains("kind: 'capture'"));
    }

    /// The box query runs the box script of Linux in the world of the main frame with the selector and the properties as JSON literals,
    /// and a region shows a page only after its main frame committed a document.
    // contract: platform.windows.document.boxes-run-in-its-world
    #[test]
    fn the_box_query_runs_in_the_world_of_the_main_frame() {
        let parameters: serde_json::Value =
            serde_json::from_str(&boxes_evaluation("a[href=\"x\"]", r#"["color"]"#, 7))
                .expect("the parameters are JSON");
        assert_eq!(parameters["contextId"], json!(7));
        assert_eq!(parameters["returnByValue"], json!(true));
        let expression = parameters["expression"].as_str().expect("the expression");
        assert!(
            expression.contains(r#"const selector = "a[href=\"x\"]";"#),
            "{expression}"
        );
        assert!(
            expression.contains(r#"const properties = "[\"color\"]";"#),
            "{expression}"
        );
        assert!(expression.contains(BOXES_SCRIPT));
        assert!(BOXES_SCRIPT.contains("querySelectorAll(selector)"));
        assert!(BOXES_SCRIPT.contains("unknown style property"));
        let mut channel = Channel::default();
        assert!(!channel.shown(), "a new region shows a page");
        channel.committed();
        assert!(channel.shown(), "a committed document shows no page");
    }

    /// A plugin document posts its plain JSON messages and the reasons of the others; the host posts only to a plugin document of the
    /// plugin of its region.
    // contract: platform.windows.document.script-runs-in-its-world
    #[test]
    fn the_messages_of_a_plugin_document_pass_through_the_world() {
        let mut channel = Channel::default();
        assert_eq!(
            channel.received(r#"{"kind":"message","message":"{\"b\":1,\"a\":[true]}"}"#),
            Ok(vec![Effect::Message(
                r#"{"message":{"b":1,"a":[true]}}"#.into()
            )])
        );
        assert_eq!(
            channel.received(
                r#"{"kind":"message","error":"the message holds a cycle, which is not JSON"}"#
            ),
            Ok(vec![Effect::Message(
                r#"{"error":"the message holds a cycle, which is not JSON"}"#.into()
            )])
        );
        assert!(plugin_document("soksak://notes/index.html", "notes"));
        assert!(plugin_document("SOKSAK://notes", "notes"));
        assert!(!plugin_document("soksak://other/index.html", "notes"));
        assert!(!plugin_document("https://notes/index.html", "notes"));
        assert!(!plugin_document("soksak://notes/", ""));
        assert_eq!(
            post_script(r#"{"a":"</script>"}"#),
            Ok(
                r#"window.postMessage(JSON.parse("{\"a\":\"</script>\"}"), location.origin);"#
                    .into()
            )
        );
        assert!(post_script("{").is_err());
    }

    /// The streams follow the page channel of Linux: the switch, one snapshot per acknowledgement, and the reset of a new document.
    // contract: platform.windows.document.streams-follow-the-page-channel
    #[test]
    fn the_streams_follow_the_page_channel_of_linux() {
        let mut channel = Channel::default();
        assert_eq!(channel.switch("other", true), None);
        assert_eq!(
            channel.switch("elements", true),
            Some(Vec::new()),
            "a switch before the script was ready called it"
        );
        assert_eq!(
            channel.received(r#"{"kind":"page","ready":true}"#),
            Ok(vec![
                Effect::Evaluate(Call::Stream("elements", true)),
                Effect::Evaluate(Call::Stream("requests", false)),
            ])
        );
        assert_eq!(
            channel.received(r#"{"kind":"page","changed":true}"#),
            Ok(vec![Effect::Evaluate(Call::Snapshot(1))])
        );
        assert_eq!(
            channel.received(r#"{"kind":"page","changed":true}"#),
            Ok(Vec::new()),
            "a second snapshot ran while one is taken"
        );
        assert_eq!(
            channel.snapshot_taken(1, Ok(r#"{"type":"snapshot","seq":1}"#.into())),
            Ok(vec![Effect::Stream(
                "elements",
                r#"{"type":"snapshot","seq":1}"#.into()
            )])
        );
        assert!(channel.acknowledge(2).is_err(), "an unsent seq was taken");
        assert!(channel.acknowledge(0).is_err());
        assert_eq!(
            channel.acknowledge(1),
            Ok(vec![Effect::Evaluate(Call::Snapshot(2))]),
            "the change during the snapshot took no snapshot after the acknowledgement"
        );
        assert_eq!(
            channel.received(r#"{"kind":"page","requests":"{}"}"#),
            Ok(Vec::new()),
            "the request stream sent while off"
        );
        assert_eq!(
            channel.switch("requests", true),
            Some(vec![Effect::Evaluate(Call::Stream("requests", true))])
        );
        assert_eq!(channel.switch("requests", true), Some(Vec::new()));
        assert_eq!(
            channel.received(r#"{"kind":"page","requests":"{\"type\":\"entries\"}"}"#),
            Ok(vec![Effect::Stream(
                "requests",
                r#"{"type":"entries"}"#.into()
            )])
        );
        assert_eq!(
            channel.committed(),
            vec![
                Effect::Stream("elements", r#"{"type":"reset"}"#.into()),
                Effect::Stream("requests", r#"{"type":"reset"}"#.into()),
            ]
        );
        assert_eq!(
            channel.snapshot_taken(2, Ok("{}".into())),
            Ok(Vec::new()),
            "a snapshot of the replaced document was sent"
        );
        assert_eq!(channel.switch("elements", false), Some(Vec::new()));
        assert!(
            channel.snapshot_taken(3, Err("boom".into())).is_ok(),
            "a dropped snapshot reported its failure"
        );
    }
}

mod scheme {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use ::windows::Win32::System::Com::CoTaskMemFree;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
        TranslateMessage,
    };
    use ::windows::core::{BOOL, PWSTR};
    use webview2_com::take_pwstr;

    use super::super::scheme::{
        SCHEME, content_type, core_headers, core_path, environment_options, plugin_file,
        response_headers,
    };
    use super::super::{close_document, create_document, load_document};
    use super::regions::States;
    use crate::platform::DocumentOptions;
    use crate::platform::windows::surface::tests::TestSurface;
    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

    /// Runs the messages of the test thread until ended holds or the test waited ten seconds, and tells whether ended holds.
    pub(super) fn run_until(ended: impl Fn() -> bool) -> bool {
        let wait = Duration::from_secs(10);
        let start = Instant::now();
        while !ended() && start.elapsed() < wait {
            // The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without
            // one.
            let rest = wait.saturating_sub(start.elapsed()).as_millis() as u32;
            unsafe { MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT) };
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                let _translated = unsafe { TranslateMessage(&message) };
                unsafe { DispatchMessageW(&message) };
            }
        }
        ended()
    }

    /// The environment of every region registers the scheme soksak as secure, with an authority (the plugin) and no other origin
    /// that may request it.
    // contract: platform.windows.document.serves-the-soksak-scheme
    #[test]
    fn the_soksak_scheme_is_registered_secure_with_its_authority() {
        let options = environment_options();
        let registrations = unsafe { options.scheme_registrations() };
        assert_eq!(registrations.len(), 1);
        let registration = registrations[0].clone().expect("the registration is empty");
        let mut name = PWSTR::null();
        unsafe { registration.SchemeName(&mut name) }.expect("the scheme name");
        assert_eq!(take_pwstr(name), SCHEME);
        assert_eq!(SCHEME, "soksak");
        let mut secure = BOOL::default();
        unsafe { registration.TreatAsSecure(&mut secure) }.expect("the secure flag");
        assert!(secure.as_bool(), "the scheme is not secure");
        let mut authority = BOOL::default();
        unsafe { registration.HasAuthorityComponent(&mut authority) }.expect("the authority");
        assert!(authority.as_bool(), "the scheme has no authority");
        let mut count = 0u32;
        let mut origins = std::ptr::null_mut();
        unsafe { registration.GetAllowedOrigins(&mut count, &mut origins) }.expect("the origins");
        assert_eq!(count, 1, "the scheme allows {count} origins");
        assert!(!origins.is_null(), "the origins are empty");
        let origin = take_pwstr(unsafe { *origins });
        unsafe { CoTaskMemFree(Some(origins as *const std::ffi::c_void)) };
        assert_eq!(origin, "soksak://*");
    }

    /// A view, and only a view, is served the core root: `/<path>` of `soksak://core/<path>` without its query and fragment goes to
    /// the resolver for the plugin of the view, and the answer allows the origin of that plugin.
    // contract: platform.windows.document.serves-the-core-root-to-a-view
    #[test]
    fn a_view_is_served_the_core_root_with_the_origin_of_its_plugin() {
        assert_eq!(
            core_path(Some("notes"), "soksak://core/modules/plugin-api/view.js"),
            Some("/modules/plugin-api/view.js".to_string())
        );
        assert_eq!(
            core_path(Some("notes"), "SOKSAK://core/modules/a.js?x=1#top"),
            Some("/modules/a.js".to_string())
        );
        for refused in [
            "soksak://notes/modules/a.js",
            "soksak://core",
            "soksak://core/",
            "soksak://corex/modules/a.js",
            "https://core/modules/a.js",
        ] {
            assert_eq!(core_path(Some("notes"), refused), None, "{refused}");
        }
        assert_eq!(core_path(None, "soksak://core/modules/a.js"), None);
        assert_eq!(core_path(Some(""), "soksak://core/modules/a.js"), None);
        assert_eq!(
            core_headers("text/javascript", 7, "notes"),
            "Content-Type: text/javascript\r\nContent-Length: 7\r\nAccess-Control-Allow-Origin: soksak://notes"
        );
    }

    /// A region serves only the files of its own plugin below its folder: another plugin, an empty, . or .. segment, a segment that
    /// names a drive or a backslash, and a bad escape are refused; the query and the fragment are not part of the file.
    // contract: platform.windows.document.serves-the-soksak-scheme
    #[test]
    fn a_region_serves_the_files_of_its_plugin_only() {
        let folder = r"C:\plugins\notes";
        assert_eq!(
            plugin_file(folder, "notes", "soksak://notes/index.html"),
            Some(PathBuf::from(folder).join("index.html"))
        );
        assert_eq!(
            plugin_file(folder, "notes", "soksak://notes/a%20b/c.js?x=1#top"),
            Some(PathBuf::from(folder).join("a b").join("c.js"))
        );
        assert_eq!(
            plugin_file(folder, "notes", "SOKSAK://notes/index.html"),
            Some(PathBuf::from(folder).join("index.html"))
        );
        for refused in [
            "soksak://other/index.html",
            "soksak://notes",
            "soksak://notes/",
            "soksak://notes/a//b",
            "soksak://notes/./a",
            "soksak://notes/../a",
            "soksak://notes/%2e%2e/a",
            "soksak://notes/a%2F..%2F..%2Fb",
            "soksak://notes/..%5Cb",
            "soksak://notes/C:/b",
            "soksak://notes/a%00",
            "soksak://notes/a%zz",
            "https://notes/index.html",
        ] {
            assert_eq!(plugin_file(folder, "notes", refused), None, "{refused}");
        }
        assert_eq!(plugin_file("", "notes", "soksak://notes/index.html"), None);
        assert_eq!(plugin_file(folder, "", "soksak:///index.html"), None);
    }

    /// The content type follows the table of Linux and the headers name it with the length of the file.
    // contract: platform.windows.document.serves-the-soksak-scheme
    #[test]
    fn a_served_file_carries_its_content_type_and_length() {
        assert_eq!(content_type("a/index.HTML"), "text/html");
        assert_eq!(content_type("a.mjs"), "text/javascript");
        assert_eq!(content_type("a.wasm"), "application/wasm");
        assert_eq!(content_type("a.d/file"), "application/octet-stream");
        assert_eq!(content_type("file"), "application/octet-stream");
        assert_eq!(
            response_headers("text/html", 12),
            "Content-Type: text/html\r\nContent-Length: 12"
        );
    }

    /// A region loads the page of its plugin from its folder through the scheme.
    // contract: platform.windows.document.serves-the-soksak-scheme
    #[test]
    fn a_region_loads_the_page_of_its_plugin() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let root =
            std::env::temp_dir().join(format!("soksak-document-scheme-{}", std::process::id()));
        let folder = root.join("plugin");
        std::fs::create_dir_all(&folder).expect("the plugin folder");
        std::fs::write(
            folder.join("index.html"),
            "<!doctype html><title>served</title>",
        )
        .expect("the page");
        let directory = root.join("store").to_string_lossy().into_owned();
        let folder_text = folder.to_string_lossy().into_owned();
        let states: States = Default::default();
        let reported = states.clone();
        let document = create_document(
            surface.0,
            DocumentOptions {
                directory: &directory,
                folder: &folder_text,
                plugin: "test",
                label: "test",
                channel: None,
                shares_process: false,
            },
            Box::new(move |state| reported.borrow_mut().push(state)),
        )
        .expect("the document region was not created");
        assert_eq!(
            load_document(document, "soksak://test/index.html"),
            Ok(true)
        );
        let served = || {
            states.borrow().iter().any(|state| {
                let state: serde_json::Value = serde_json::from_str(state).expect("the state");
                state["title"] == "served" && state["url"] == "soksak://test/index.html"
            })
        };
        assert!(
            run_until(served),
            "the page was not served: {:?}",
            states.borrow()
        );
        close_document(document).expect("the region was not closed");
    }
}

mod binary {
    use super::super::binary::{
        PUT_LIMIT, Request, STORE_LIMIT, Store, error_body, refusal, request, sender_origin,
    };
    use super::super::{
        close_document, create_document, load_document, put_document_binary, take_document_binary,
    };
    use super::regions::{States, region};
    use super::scheme::run_until;
    use crate::platform::DocumentOptions;
    use crate::platform::windows::surface::tests::TestSurface;
    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

    /// The store mints a 32-character lowercase hexadecimal id for each bytes, keeps their type, and releases an id at its take.
    // contract: platform.windows.document.keeps-the-binary-store
    #[test]
    fn the_store_mints_an_id_and_releases_it_at_its_take() {
        let mut store = Store::default();
        let first = store.add(vec![1, 2, 3], "image/png");
        let second = store.add(vec![4], "application/octet-stream");
        for id in [&first, &second] {
            assert_eq!(id.len(), 32, "{id}");
            assert!(
                id.bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
                "{id}"
            );
        }
        assert_ne!(first, second);
        assert_eq!(store.total(), 4);
        assert_eq!(
            store.take(&first),
            Some((vec![1, 2, 3], "image/png".to_string()))
        );
        assert_eq!(store.take(&first), None);
        assert_eq!(store.total(), 1);
    }

    /// The bounds of Linux: no bytes, over 16 MiB, and a store that would hold over 64 MiB are refused with the texts and statuses
    /// of Linux, named by the operation.
    // contract: platform.windows.document.keeps-the-binary-store
    #[test]
    fn the_store_refuses_empty_oversized_and_overfull_bytes() {
        assert_eq!(PUT_LIMIT, 16_777_216);
        assert_eq!(STORE_LIMIT, 67_108_864);
        assert_eq!(
            refusal(0, 0, "upload"),
            Some((400, "the upload holds no bytes".to_string()))
        );
        assert_eq!(
            refusal(0, PUT_LIMIT + 1, "put"),
            Some((
                413,
                "the put is over the limit of 16777216 bytes".to_string()
            ))
        );
        assert_eq!(
            refusal(STORE_LIMIT - 1, 2, "upload"),
            Some((
                413,
                "the binary store of the page would hold 67108865 bytes, over the limit of 67108864 bytes"
                    .to_string()
            ))
        );
        assert_eq!(refusal(STORE_LIMIT - PUT_LIMIT, PUT_LIMIT, "put"), None);
        assert_eq!(error_body("a \"b\""), r#"{"error":"a \"b\""}"#);
    }

    /// The sender is the Origin header, else the origin of the main document; a navigation has no sender.
    // contract: platform.windows.document.keeps-the-binary-store
    #[test]
    fn the_sender_is_the_origin_header_or_else_the_main_document() {
        assert_eq!(
            sender_origin(
                Some("https://example.com"),
                "soksak://notes/index.html",
                false
            ),
            Some("https://example.com".to_string())
        );
        assert_eq!(
            sender_origin(None, "soksak://notes/index.html?a#b", false),
            Some("soksak://notes".to_string())
        );
        assert_eq!(
            sender_origin(None, "http://localhost:8080/a", false),
            Some("http://localhost:8080".to_string())
        );
        assert_eq!(
            sender_origin(None, "about:blank", false),
            Some("null".to_string())
        );
        assert_eq!(
            sender_origin(Some("soksak://notes"), "soksak://notes/index.html", true),
            None
        );
    }

    /// The binary path answers only a document of the plugin of the region: another host, a navigation and another sender are
    /// refused with 403 before the method, a wrong method with 405; other paths are no binary path.
    // contract: platform.windows.document.keeps-the-binary-store
    #[test]
    fn a_binary_request_is_answered_only_for_a_document_of_its_plugin() {
        let owner = Some("soksak://notes");
        assert_eq!(
            request("notes", "soksak://notes/.binary", "POST", owner),
            Some(Ok(Request::Upload))
        );
        assert_eq!(
            request("notes", "soksak://notes/.binary/abc?x", "GET", owner),
            Some(Ok(Request::Download("abc".to_string())))
        );
        assert_eq!(
            request("notes", "soksak://notes/index.html", "GET", owner),
            None
        );
        assert_eq!(
            request("notes", "soksak://notes/.binaryx", "GET", owner),
            None
        );
        assert_eq!(
            request("notes", "soksak://other/.binary", "POST", owner),
            Some(Err((
                403,
                "soksak://other/.binary is not a binary path of plugin notes".to_string()
            )))
        );
        assert_eq!(
            request("notes", "soksak://notes/.binary/abc", "GET", None),
            Some(Err((
                403,
                "soksak://notes/.binary/abc is a navigation, not a request of a document of plugin notes"
                    .to_string()
            )))
        );
        assert_eq!(
            request(
                "notes",
                "soksak://notes/.binary",
                "PUT",
                Some("https://example.com")
            ),
            Some(Err((
                403,
                "soksak://notes/.binary is sent by https://example.com, not by a document of plugin notes"
                    .to_string()
            )))
        );
        assert_eq!(
            request("notes", "soksak://notes/.binary", "GET", owner),
            Some(Err((
                405,
                "soksak://notes/.binary does not take GET".to_string()
            )))
        );
        assert_eq!(
            request("notes", "soksak://notes/.binary/abc", "POST", owner),
            Some(Err((
                405,
                "soksak://notes/.binary/abc does not take POST".to_string()
            )))
        );
    }

    /// The native put and take of a region keep the bytes under a minted id once; a closed region refuses both with the texts of
    /// Linux.
    // contract: platform.windows.document.keeps-the-binary-store
    #[test]
    fn a_region_puts_and_takes_its_binaries() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let (document, _) = region(&surface, "binary");
        assert_eq!(
            put_document_binary(document, &[], "text/plain"),
            Err("the put holds no bytes".to_string())
        );
        let id = put_document_binary(document, b"abc", "text/plain").expect("the put");
        assert_eq!(take_document_binary(document, &id), Ok(b"abc".to_vec()));
        assert_eq!(
            take_document_binary(document, &id),
            Err("the binary id is not stored".to_string())
        );
        let kept = put_document_binary(document, b"d", "text/plain").expect("the put");
        close_document(document).expect("the region was not closed");
        assert_eq!(
            take_document_binary(document, &kept),
            Err("the document region is closed".to_string())
        );
        assert_eq!(
            put_document_binary(document, b"d", "text/plain"),
            Err("the document region is closed".to_string())
        );
    }

    /// A page of the plugin uploads bytes with their type and downloads them once through the scheme.
    // contract: platform.windows.document.keeps-the-binary-store
    #[test]
    fn a_page_of_the_plugin_uploads_and_downloads_its_bytes() {
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        let surface = TestSurface::new(&window);
        let root =
            std::env::temp_dir().join(format!("soksak-document-binary-{}", std::process::id()));
        let folder = root.join("plugin");
        std::fs::create_dir_all(&folder).expect("the plugin folder");
        std::fs::write(
            folder.join("index.html"),
            "<!doctype html><script>(async () => {\
             const up = await fetch('/.binary', {method: 'POST', body: new Uint8Array([1, 2, 3]), \
             headers: {'Content-Type': 'application/x-test'}}).then((r) => r.json());\
             const down = await fetch('/.binary/' + up.id);\
             const bytes = new Uint8Array(await down.arrayBuffer());\
             const again = await fetch('/.binary/' + up.id);\
             document.title = [up.length, down.headers.get('content-type'), bytes.join(','), again.status].join(' ');\
             })()</script>",
        )
        .expect("the page");
        let directory = root.join("store").to_string_lossy().into_owned();
        let folder_text = folder.to_string_lossy().into_owned();
        let states: States = Default::default();
        let reported = states.clone();
        let document = create_document(
            surface.0,
            DocumentOptions {
                directory: &directory,
                folder: &folder_text,
                plugin: "test",
                label: "test",
                channel: None,
                shares_process: false,
            },
            Box::new(move |state| reported.borrow_mut().push(state)),
        )
        .expect("the document region was not created");
        assert_eq!(
            load_document(document, "soksak://test/index.html"),
            Ok(true)
        );
        let answered = || {
            states.borrow().iter().any(|state| {
                let state: serde_json::Value = serde_json::from_str(state).expect("the state");
                state["title"] == "3 application/x-test 1,2,3 404"
            })
        };
        assert!(
            run_until(answered),
            "the bytes did not pass: {:?}",
            states.borrow()
        );
        close_document(document).expect("the region was not closed");
    }
}

mod covered {
    use super::super::scheme::environment_options;
    #[cfg(feature = "diagnostics")]
    use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

    /// The browser arguments of the region environments: a diagnostic build turns off the native window occlusion of Chromium, a
    /// build without diagnostics passes none.
    // contract: platform.windows.document.covered-drawing-turns-off-the-occlusion
    #[test]
    fn the_region_environments_turn_off_the_occlusion_only_in_a_diagnostic_build() {
        let options = environment_options();
        let arguments = unsafe { options.additional_browser_arguments() }.to_string();
        if cfg!(feature = "diagnostics") {
            assert_eq!(arguments, "--disable-features=CalculateNativeWinOcclusion");
        } else {
            assert_eq!(arguments, "");
        }
    }

    /// The covered drawing answers a window in both states and refuses a handle that names no window.
    // contract: platform.windows.document.covered-drawing-turns-off-the-occlusion
    #[cfg(feature = "diagnostics")]
    #[test]
    fn the_covered_drawing_answers_a_window_and_refuses_no_window() {
        use super::super::draw_documents_covered;
        let _desktop = hold_desktop();
        let window = TestWindow::new();
        assert_eq!(draw_documents_covered(window.handle(), true), Ok(()));
        assert_eq!(draw_documents_covered(window.handle(), false), Ok(()));
        let handle = window.handle();
        drop(window);
        assert_eq!(
            draw_documents_covered(handle, true),
            Err("the covered drawing names no window".to_string())
        );
    }
}
