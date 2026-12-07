use super::*;

/// The native window facts of a window with the page process pid and the members that every reading holds.
fn window_facts(pid: u64) -> Value {
    json!({"pageProcess": pid, "nativeSurfaces": [], "webviews": [], "activationObservation": {"registered": false, "count": "0"}})
}

/// A window without a main page has no page process: host.window reports null, and the sampler reads no page process.
// contract: window.page-process.null-without-a-main-page
#[test]
fn a_window_without_a_main_page_reports_no_page_process() {
    assert_eq!(window_page_process(&window_facts(0), false), Ok(None));
}

/// A window with a main page reports the process of that page, and 0 until it starts; host.window and the sampler read the
/// same value.
// contract: window.page-process.null-without-a-main-page
#[test]
fn a_window_with_a_main_page_reports_its_page_process() {
    for pid in [0, 4321] {
        assert_eq!(
            window_page_process(&window_facts(pid), true),
            Ok(Some(pid as u32))
        );
    }
}

// contract: window.page-process.null-without-a-main-page
#[test]
fn host_window_declares_a_page_process_that_can_be_null() {
    let declarations = host_declarations();
    let window = declarations["status"]
        .as_array()
        .unwrap()
        .iter()
        .find(|status| status["name"] == "host.window")
        .expect("the host.window declaration");
    assert_eq!(
        window["schema"]["properties"]["pageProcess"]["type"],
        json!(["integer", "null"])
    );
}
