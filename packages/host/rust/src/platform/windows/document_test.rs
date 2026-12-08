use super::{
    CORE_ROOT, VIEW_IMPORT_MAP, owner_of_request, set_core_root, set_view_import_map, web_address,
};

/// VIEW_IMPORT_MAP is one value of the process, so the tests that set it run one at a time.
static MAP_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

// contract: platform.windows.core-root.stored-once
#[test]
fn the_core_root_resolver_is_stored_once_and_the_import_map_is_kept() {
    let _turn = MAP_TESTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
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
