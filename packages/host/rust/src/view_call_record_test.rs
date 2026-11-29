//! Checks the record of each reloaded view: one host.view.reloaded for each live view, with its surface, plugin and committed URL.

use super::*;

/// The `host.view.reloaded` records of the surface, which only this test uses.
fn reloaded_of(surface: &str) -> Vec<serde_json::Value> {
    crate::event_record::buffered_fields("host.view.reloaded")
        .into_iter()
        .filter(|fields| fields["surface"] == surface)
        .collect()
}

// A reload writes host.view.reloaded for each live view with its surface, plugin and committed URL, and writes none for a surface
// whose view already ended.
// contract: view.reload.records-each-reloaded-view
#[test]
fn a_reload_records_each_live_view_with_its_surface() {
    let data = WindowData::default();
    {
        let mut hosts = data.surface_hosts.lock().unwrap();
        for (number, surface) in ["reload-live", "reload-committed", "reload-ended"]
            .iter()
            .enumerate()
        {
            hosts.insert((*surface).to_string(), number);
        }
    }
    let lifecycle = data.documents.lifecycle();
    lifecycle.track(
        "reload-live",
        1,
        "probe",
        "ui/page.html",
        true,
        Default::default(),
    );
    lifecycle.track(
        "reload-committed",
        2,
        "probe",
        "ui/page.html",
        true,
        Default::default(),
    );
    lifecycle.note_committed("reload-committed", "soksak://probe/ui/page.html");
    lifecycle.track(
        "reload-ended",
        3,
        "probe",
        "ui/page.html",
        true,
        Default::default(),
    );
    lifecycle.record_end("reload-ended", "documents-reloaded");
    record_view_reloads(&data);
    assert_eq!(
        reloaded_of("reload-live"),
        vec![serde_json::json!({"surface": "reload-live", "plugin": "probe", "url": ""})]
    );
    assert_eq!(
        reloaded_of("reload-committed"),
        vec![serde_json::json!({
            "surface": "reload-committed",
            "plugin": "probe",
            "url": "soksak://probe/ui/page.html"
        })]
    );
    assert!(
        reloaded_of("reload-ended").is_empty(),
        "a view that ended writes no host.view.reloaded"
    );
}
