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

    fn hwnd(handle: Handle) -> HWND {
        HWND(handle as *mut _)
    }

    fn class_of(window: HWND) -> String {
        let mut name = [0u16; 256];
        let length = unsafe { GetClassNameW(window, &mut name) } as usize;
        String::from_utf16_lossy(&name[..length])
    }

    /// The states that a region reported, in their order.
    type States = Rc<RefCell<Vec<String>>>;

    /// A document region of surface whose store is a folder of the test, with the states that it reports.
    fn region(surface: &TestSurface, name: &str) -> (Handle, States) {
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
    fn frame_in(window: HWND, parent: HWND) -> RECT {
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

    /// A region loads http, https and file addresses, returns false for another scheme and refuses a soksak address.
    // contract: platform.windows.document.loads-web-and-file-addresses
    #[test]
    fn a_document_region_loads_web_and_file_addresses_only() {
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
        assert!(load_document(document, "soksak://test/index.html").is_err());
        close_document(document).expect("the region was not closed");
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
        assert_eq!(first["scroll"], json!({"x": 0, "y": 0}));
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
    #[test]
    fn the_state_of_a_failed_creation_has_an_empty_history_and_its_error() {
        let state: serde_json::Value =
            serde_json::from_str(&failed_state("no runtime")).expect("the state is JSON");
        assert_eq!(state["history"], json!({"entries": [], "index": -1}));
        assert_eq!(state["error"], json!("no runtime"));
        assert_eq!(state["navigations"], json!(0));
    }
    /// A state with the history a, b, c at index 1, which can go back and forward, at the address b.
    fn in_the_middle() -> DocumentState {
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
