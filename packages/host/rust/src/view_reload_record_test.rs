//! Checks the record that a reload of the window writes for each of its live views, which every Rust host shares.

use super::*;

/// The `host.view.reloaded` records of the surfaces whose names start with `reload-record-`, which only this test uses.
fn reloaded_views() -> Vec<serde_json::Value> {
    crate::event_record::buffered_fields("host.view.reloaded")
        .into_iter()
        .filter(|fields| {
            fields["surface"]
                .as_str()
                .is_some_and(|surface| surface.starts_with("reload-record-"))
        })
        .collect()
}

// A reload of the window records each live view with its surface, its plugin and its committed URL, an empty URL for a view that
// committed no document, and no record for a view that ended before the reload.
// contract: view.reload.records-each-reloaded-view
#[test]
fn a_window_reload_records_each_live_view_with_its_surface() {
    let data = WindowData::default();
    let lifecycle = data.documents.lifecycle();
    {
        let mut hosts = data.surface_hosts.lock().unwrap();
        for (number, surface) in [
            "reload-record-live",
            "reload-record-blank",
            "reload-record-ended",
        ]
        .iter()
        .enumerate()
        {
            hosts.insert((*surface).to_string(), number);
            lifecycle.track(
                surface,
                number,
                "probe",
                "ui/page.html",
                true,
                Default::default(),
            );
        }
    }
    lifecycle.note_committed("reload-record-live", "soksak://probe/ui/page.html");
    lifecycle.record_end("reload-record-ended", "surface-removed");
    record_view_reloads(&data);
    let mut records = reloaded_views();
    records.sort_by_key(|fields| fields["surface"].as_str().unwrap_or_default().to_string());
    assert_eq!(
        records,
        vec![
            serde_json::json!({"surface": "reload-record-blank", "plugin": "probe", "url": ""}),
            serde_json::json!({"surface": "reload-record-live", "plugin": "probe", "url": "soksak://probe/ui/page.html"}),
        ]
    );
}
