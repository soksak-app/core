use super::{SURFACE_COMMANDS, served_to_surface};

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

// contract: sidecars.window-send.mounted-view-surface-is-refused
#[test]
fn a_window_sidecar_send_from_a_view_webview_is_refused_with_the_spec_text() {
    assert_eq!(
        soksak_host::documents::refuse_view_sidecar_send("soksak://plugin/agents"),
        Err("view sidecar sends require their original source generation".to_string()),
    );
}

// contract: sidecars.window-send.main-and-surface-callers-are-admitted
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
