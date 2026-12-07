//! The failed state of a view surface: the host sends the event `view-stopped {surface, plugin, reason}` when a view stopped its
//! restarts or when its page failed before its first call, and the surface of its tab then shows that reason through the error
//! display path, as Surface error · `<reason>` at the place `surface <surface>`, and its card draws the Reload control, whose
//! command `core.tab.reload` restarts the view through the host. The reload, and a placement that leaves the surface out, whose view
//! the host then closes, end the failed state and withdraw its error
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), [tab memory](../../../docs/spec/exposure.md#tab-memory)).

use std::collections::HashSet;

use serde_json::Value;

use crate::shell::Model;

/// place returns the place at which the error display shows the reason of the failed surface surface.
fn place(surface: &str) -> String {
    format!("surface {surface}")
}

impl Model {
    /// view_stopped applies payload, the event `view-stopped {surface, plugin, reason}`: the surface takes the failed state with the
    /// reason, which the error display shows once. An event that names no surface, plugin or reason, or an empty reason, changes
    /// no surface and shows its error at the place `view stopped`.
    pub fn view_stopped(&mut self, payload: &Value) {
        let (Some(surface), Some(_), Some(reason)) = (
            payload["surface"].as_str(),
            payload["plugin"].as_str(),
            payload["reason"]
                .as_str()
                .filter(|reason| !reason.is_empty()),
        ) else {
            self.fail(
                "view stopped",
                format!("the event view-stopped {payload} names no surface, plugin and reason"),
            );
            return;
        };
        let text = format!("표면 오류 · {reason}");
        let place = place(surface);
        self.stopped_views
            .insert(surface.to_string(), reason.to_string());
        if self
            .failures
            .iter()
            .any(|failure| failure.place == place && failure.text == text)
        {
            return;
        }
        self.failures.retain(|failure| failure.place != place);
        self.fail(&place, text);
    }

    /// stopped_view returns the reason of the failed state of the surface surface, or None for a surface that did not stop.
    pub fn stopped_view(&self, surface: &str) -> Option<&str> {
        self.stopped_views.get(surface).map(String::as_str)
    }

    /// view_reloaded ends the failed state of the surface surface, whose view the host restarted, and withdraws its error.
    pub(crate) fn view_reloaded(&mut self, surface: &str) {
        self.end_stopped(surface);
    }

    /// forget_left_stopped ends the failed state of each surface that the last placement left out, whose view the host closed and
    /// creates again when the surface is placed again.
    pub(crate) fn forget_left_stopped(&mut self, placed: &HashSet<&str>) {
        let left: Vec<String> = self
            .stopped_views
            .keys()
            .filter(|surface| !placed.contains(surface.as_str()))
            .cloned()
            .collect();
        for surface in left {
            self.end_stopped(&surface);
        }
    }

    /// end_stopped ends the failed state of the surface surface and withdraws its error.
    fn end_stopped(&mut self, surface: &str) {
        if self.stopped_views.remove(surface).is_some() {
            let place = place(surface);
            self.failures.retain(|failure| failure.place != place);
        }
    }
}
