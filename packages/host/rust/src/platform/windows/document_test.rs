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
