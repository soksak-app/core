use super::{SURFACE_COMMANDS, served_to_surface};

/// The runtime file that gives a surface page its commands (apps/tauriv2/runtime/index.js).
const RUNTIME: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../apps/tauriv2/runtime/index.js"
);

// contract: host-calls.surface.allowlist
#[test]
fn a_surface_webview_is_refused_a_settings_command() {
    assert_eq!(
        served_to_surface("surface-main-probe", "set_theme"),
        Err("host call set_theme is not served to plugins".to_string()),
    );
}

// contract: host-calls.surface.allowlist
#[test]
fn a_surface_webview_is_served_the_document_capture_command() {
    assert_eq!(
        served_to_surface("surface-main-probe", "document_capture"),
        Ok(()),
    );
}

// contract: host-calls.surface.allowlist
#[test]
fn a_surface_webview_is_served_each_command_of_its_page_wire() {
    for command in SURFACE_COMMANDS {
        assert_eq!(
            served_to_surface("surface-main-probe", command),
            Ok(()),
            "{command}"
        );
    }
}

// contract: host-calls.surface.allowlist
#[test]
fn the_main_and_project_webviews_keep_every_command() {
    assert_eq!(served_to_surface("main", "set_theme"), Ok(()));
    assert_eq!(served_to_surface("project-a", "set_theme"), Ok(()));
}

// contract: host-calls.surface.allowlist
#[test]
fn the_allowlist_equals_the_command_set_of_the_surface_wire() {
    let source = std::fs::read_to_string(RUNTIME).expect("runtime file is readable");
    let start = source
        .find("function surfaceWire(")
        .expect("surfaceWire is declared");
    let end = source.find("export const page").expect("page is exported");
    let wire = &source[start..end];
    let mut from_runtime: Vec<String> = Vec::new();
    for part in wire.split("command: \"").skip(1) {
        from_runtime.push(part.split('"').next().unwrap().to_string());
    }
    // request("name", "command") entries: the command is the text that follows the name.
    for part in wire.split("\", \"").skip(1) {
        let name = part.split('"').next().unwrap();
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            from_runtime.push(name.to_string());
        }
    }
    from_runtime.sort();
    from_runtime.dedup();
    let mut allowed: Vec<String> = SURFACE_COMMANDS.iter().map(|c| c.to_string()).collect();
    allowed.sort();
    assert_eq!(allowed, from_runtime);
}

#[test]
fn a_window_sidecar_send_from_a_view_webview_is_refused_with_the_spec_text() {
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("soksak://plugin/agents"),
        Err("view sidecar sends require their original source generation".to_string()),
    );
}

#[test]
fn a_window_sidecar_send_from_the_main_or_a_surface_webview_is_admitted_by_the_refusal() {
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("main"),
        Ok(())
    );
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("surface-main-probe"),
        Ok(())
    );
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("soksak://plugin/agents/page"),
        Ok(())
    );
}
