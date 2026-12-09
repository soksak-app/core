//! The notices of the views of a window and its system notifications ([tab reports](../../../docs/spec/plugins.md#tab-reports),
//! [plugin notices](../../../docs/spec/notifications.md#plugin-notices)): `tab.notify` gives the card of the tab of a view a notice
//! with the tab as its source, `page.notify` gives the plugin of a view a notice, and `tab.progress`, `tab.done`, `page.progress` and
//! `page.done` run the progress and the end of a progress notice. A notice with `system: true` is kept under its tab, or under its
//! plugin for a plugin notice, while it is not visible; the window posts each new or changed kept notice through the host call `notify`
//! and removes each one that left through `notificationRemove`, as the mygo workbench and the page do. `core.notifications` reports
//! the state of the notification center.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::shell::Model;

/// Kept is a system notice that the window keeps for the notification center: its title, the label of its tab or the name of its
/// plugin, and its body, the text of the notice, or its title when it has no text.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub title: String,
    pub body: String,
}

/// SystemNotices is the state of the notification center for a window: the kept system notice of each tab or plugin that is not
/// visible, the notice that the window posted for each, the tabs whose notification the center accepted in the order of their
/// acceptance, the authorization that the host reported and the last failure.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemNotices {
    pub kept: BTreeMap<String, Kept>,
    pub posted: BTreeMap<String, Kept>,
    pub accepted: Vec<String>,
    pub authorization: String,
    pub error: Option<String>,
}

impl Default for SystemNotices {
    fn default() -> Self {
        Self {
            kept: BTreeMap::new(),
            posted: BTreeMap::new(),
            accepted: Vec::new(),
            authorization: "notDetermined".to_string(),
            error: None,
        }
    }
}

impl Model {
    /// tab_notify runs the view call `tab.notify` of the view of tab of plugin: it gives the card of the tab a notice with the fields
    /// of `tab.notify` and the tab as its source, keeps a system notice under the tab, and answers the id of the notice.
    pub fn tab_notify(
        &mut self,
        tab: &str,
        plugin: &str,
        params: &Value,
    ) -> Result<String, String> {
        let _ = (tab, plugin, params);
        Ok(String::new())
    }

    /// page_notify runs the view call `page.notify` of a view of plugin: it gives the plugin a notice with the fields of `tab.notify`,
    /// keeps a system notice under the plugin, and answers the id of the notice.
    pub fn page_notify(&mut self, plugin: &str, params: &Value) -> Result<String, String> {
        let _ = (plugin, params);
        Ok(String::new())
    }

    /// system_calls drops each kept notice whose tab or plugin is visible or gone, and returns the host calls that bring the
    /// notification center to the kept notices: `notify` for each new or changed one and `notificationRemove` for each one that left.
    pub fn system_calls(&mut self) -> Vec<(&'static str, Value)> {
        Vec::new()
    }

    /// notification_state takes the state `{authorization, error}` that the host reported.
    pub fn notification_state(&mut self, state: &Value) -> Result<(), String> {
        let _ = state;
        Ok(())
    }

    /// notification_failed records the failure error of the operation operation of the notification center.
    pub fn notification_failed(&mut self, operation: &str, error: &str) {
        let _ = (operation, error);
    }

    /// notification_posted takes the event `notification-posted` of the notification of surface, which the center accepted.
    pub fn notification_posted(&mut self, surface: &str) {
        let _ = surface;
    }

    /// notifications_status returns `core.notifications`: `{authorization, error, posted}`.
    pub fn notifications_status(&self) -> Value {
        json!({})
    }
}
