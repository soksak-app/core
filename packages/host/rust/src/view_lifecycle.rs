//! The failures and the records of the view surfaces of a window (docs/spec/plugin-processes.md, rule 5).
//!
//! The host closes a view whose process ends or whose message queue overflows, and creates it again from its record. A surface whose
//! failures reach the restart limit creates no view until its surface is removed. The failures carry the instant at which they occur,
//! so the caller reads the clock and a test passes its own instants.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::event_log::Level;
use crate::event_record::emit_host;
use crate::platform::Handle;
use crate::surfaces::ViewStart;

/// The restart limit of a view surface: the fourth failure within VIEW_RESTART_WINDOW stops its restarts (docs/spec/plugin-processes.md,
/// rule 5, pass value (vi)).
pub const VIEW_RESTART_LIMIT: usize = 4;

/// The sliding window of the failures of a view surface. A failure older than the window is not counted.
pub const VIEW_RESTART_WINDOW: Duration = Duration::from_secs(300);

/// The record of a view surface that the host needs to create its view again.
#[derive(Clone, Debug)]
pub struct ViewSpec {
    pub surface_handle: Handle,
    pub plugin: String,
    pub page: String,
    pub visible: bool,
    /// The start values of the view, which the host injects again when it creates the view again.
    pub start: Arc<ViewStart>,
}

#[derive(Default)]
struct LifecycleState {
    specs: HashMap<String, ViewSpec>,
    /// The surfaces whose view is alive: tracked and not yet ended, so an end is recorded once.
    live: HashSet<String>,
    failures: HashMap<String, Vec<Instant>>,
    stopped: HashSet<String>,
    /// The committed URL of the document of each live view, which `host.view.killed` names when the view ends.
    committed: HashMap<String, String>,
}

/// The failures and the records of the view surfaces of a window. Each failure is passed with the instant at which it occurred, so the
/// caller reads the clock and a test passes its own instants.
#[derive(Default)]
pub struct ViewLifecycle(Mutex<LifecycleState>);

impl ViewLifecycle {
    fn lock(&self) -> MutexGuard<'_, LifecycleState> {
        self.0
            .lock()
            // default: the state is changed by one insert or remove at a time, so it is consistent after a thread stopped while it
            // held the lock.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Records the view of surface and returns its record. A view of a surface is recorded when its surface is synced.
    pub fn track(
        &self,
        surface: &str,
        surface_handle: Handle,
        plugin: &str,
        page: &str,
        visible: bool,
        start: Arc<ViewStart>,
    ) -> ViewSpec {
        let spec = ViewSpec {
            surface_handle,
            plugin: plugin.to_string(),
            page: page.to_string(),
            visible,
            start,
        };
        let mut state = self.lock();
        state.specs.insert(surface.to_string(), spec.clone());
        state.live.insert(surface.to_string());
        spec
    }

    /// Whether the view of surface is a dialog surface: its held start value `dialog` is not null (docs/spec/plugins.md#dialogs).
    /// A surface without a record is none.
    pub fn is_dialog(&self, surface: &str) -> bool {
        self.lock()
            .specs
            .get(surface)
            .is_some_and(|spec| spec.start.is_dialog())
    }

    /// Returns the record of surface, or None when it has none.
    pub fn spec(&self, surface: &str) -> Option<ViewSpec> {
        self.lock().specs.get(surface).cloned()
    }

    /// Records a failure of the view of surface at the instant at and reports whether the view may be created again. A failure older
    /// than VIEW_RESTART_WINDOW is not counted, and the failure that makes VIEW_RESTART_LIMIT within the window stops the restarts.
    /// A stopped surface records no failure.
    pub fn fail(&self, surface: &str, at: Instant) -> bool {
        let mut state = self.lock();
        if state.stopped.contains(surface) {
            return false;
        }
        let count = {
            let failures = state.failures.entry(surface.to_string()).or_default();
            failures.retain(|&earlier| at.saturating_duration_since(earlier) < VIEW_RESTART_WINDOW);
            failures.push(at);
            failures.len()
        };
        if count >= VIEW_RESTART_LIMIT {
            state.stopped.insert(surface.to_string());
            return false;
        }
        true
    }

    /// Reports whether the restarts of the view of surface are stopped.
    pub fn is_stopped(&self, surface: &str) -> bool {
        self.lock().stopped.contains(surface)
    }

    /// Records the committed URL of the document of the live view of surface. A surface without a live view records nothing, so a
    /// URL of a view that already ended is not written with a later end.
    pub fn note_committed(&self, surface: &str, url: &str) {
        let mut state = self.lock();
        if state.live.contains(surface) {
            state.committed.insert(surface.to_string(), url.to_string());
        }
    }

    /// Whether the view of surface is alive: tracked and not yet ended.
    pub fn is_live(&self, surface: &str) -> bool {
        self.lock().live.contains(surface)
    }

    /// The committed URL of the live view of surface, or None when that view committed no document.
    pub fn committed_url(&self, surface: &str) -> Option<String> {
        self.lock().committed.get(surface).cloned()
    }

    /// Clears the restart failures and the restart stop of surface, so its view is created again as a new view. The record of the view
    /// stays, because the view is created from it (core.tab.reload).
    pub fn reset(&self, surface: &str) {
        let mut state = self.lock();
        state.failures.remove(surface);
        state.stopped.remove(surface);
    }

    /// Removes the record of surface, which clears its failures and its stop. It runs when the surface is removed, so the next surface
    /// of the same name is a new view.
    pub fn forget(&self, surface: &str) {
        let mut state = self.lock();
        state.live.remove(surface);
        state.committed.remove(surface);
        state.specs.remove(surface);
        state.failures.remove(surface);
        state.stopped.remove(surface);
    }

    /// Stores `host.view.killed` for the view of surface, which the host observes to end: its process ended or its queue
    /// overflowed, its surface closed, or its window closed (docs/spec/logging.md#principles). An end is stored once: a surface
    /// without a live view, or a view that already ended, stores nothing.
    pub fn record_end(&self, surface: &str, caller: &str) {
        let spec = {
            let mut state = self.lock();
            if !state.live.remove(surface) {
                return;
            }
            let url = state.committed.remove(surface);
            state.specs.get(surface).cloned().map(|spec| (spec, url))
        };
        if let Some((spec, url)) = spec {
            emit_host(
                view_end_level(caller),
                "host.view.killed",
                view_killed_event(surface, &spec.plugin, caller, url.as_deref()),
            );
        }
    }
}

/// The level of `host.view.killed` for the caller that ended the view: warn for a failure of the view, the end of its process or the
/// overflow of its queue, and info for an end without a failure, a close of the surface or the window, a reload of the documents or of
/// the view, or a committed document, after which the host creates the view again when its surface is shown.
pub fn view_end_level(caller: &str) -> Level {
    match caller {
        "process-ended" | "queue-overflow" => Level::Warn,
        _ => Level::Info,
    }
}

/// The fields of `host.view.killed`: the plugin and the surface of the view, the caller that ended it, and `unsent` true, because the
/// records of the view that the writer did not receive may be lost and the event states that loss (docs/spec/logging.md#principles).
/// The field `url` carries the committed URL of the document of the view when the view committed one.
pub fn view_killed_event(
    surface: &str,
    plugin: &str,
    caller: &str,
    url: Option<&str>,
) -> serde_json::Value {
    let mut fields =
        json!({"plugin": plugin, "surface": surface, "caller": caller, "unsent": true});
    if let Some(url) = url {
        fields["url"] = json!(url);
    }
    fields
}

/// The fields of `host.view.reloaded`: the surface and the plugin of the view, and the committed URL of its document, an empty text when
/// the view committed none (docs/spec/host-contract.md, view.reload.records-each-reloaded-view).
pub fn view_reloaded_event(surface: &str, plugin: &str, url: Option<&str>) -> serde_json::Value {
    // default: a view that committed no document has an empty url, which the record of the Go host writes as well.
    json!({"surface": surface, "plugin": plugin, "url": url.unwrap_or("")})
}

/// The reason of the view of surface that stopped its restarts. The log line and the view-stopped event carry it. The view of a dialog
/// surface, dialog true for a view whose held start value `dialog` is not null, is created again when its dialog is opened again, and
/// any other view when its tab or its section is shown again (docs/spec/plugins.md#dialogs).
pub fn view_stop_reason(surface: &str, dialog: bool) -> String {
    // A service has no tab to reopen; core.service.reload restarts it (docs/spec/plugins.md#services).
    let again = if dialog {
        "its dialog is opened again"
    } else if surface.starts_with("service/") {
        "core.service.reload runs"
    } else {
        "its tab is reopened"
    };
    format!(
        "the view failed {VIEW_RESTART_LIMIT} times within {} seconds and is created again when {again}",
        VIEW_RESTART_WINDOW.as_secs()
    )
}

/// The payload of the view-stopped event of the view of surface, which has the plugin id and the reason. The main page answers it by
/// showing the reason on the card of the surface (docs/spec/native-surfaces.md#view-surfaces).
pub fn view_stopped_event(surface: &str, plugin: &str, dialog: bool) -> serde_json::Value {
    serde_json::json!({"surface": surface, "plugin": plugin, "reason": view_stop_reason(surface, dialog)})
}

/// The payload of the view-stopped event of the view of surface when its page failed with reason (a view.error message). The main page
/// shows the reason on the card of the surface (docs/spec/native-surfaces.md#view-surfaces).
pub fn view_failed_event(surface: &str, plugin: &str, reason: &str) -> serde_json::Value {
    serde_json::json!({"surface": surface, "plugin": plugin, "reason": reason})
}

/// The payload of the view-process-ended event of the view of surface, which the page answers by forgetting the regions of the surface
/// that the host closed with the ended view (docs/spec/native-surfaces.md#view-surfaces).
pub fn view_process_ended_event(surface: &str) -> serde_json::Value {
    serde_json::json!({"surface": surface})
}

/// The prefix of the reason of a view.error message whose message queue is full (docs/spec/native-surfaces.md#view-surfaces).
const QUEUE_FULL_PREFIX: &str = "queue full for ";

/// Reports whether a view.error reason says that the message queue of the view is full, so the view is closed and created again.
pub fn is_queue_full(reason: &str) -> bool {
    reason.starts_with(QUEUE_FULL_PREFIX)
}

#[cfg(test)]
#[path = "view_lifecycle_test.rs"]
mod tests;
