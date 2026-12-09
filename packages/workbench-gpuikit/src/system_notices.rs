//! The system notifications of a window ([tab reports](../../../docs/spec/plugins.md#tab-reports)), as
//! `packages/workbench/system-notifications.js` and the mygo workbench hold them: a notice with `system: true` of a tab that is not
//! visible, or of a page, is kept under its tab or its plugin and posted through the notification center of the operating system
//! with the host call `notify`; a later notice of the same tab or page replaces it, and showing the tab or a later notice without
//! `system` removes it with `notificationRemove`. The status `core.notifications` reports the authorization of the center, its last
//! failure and the tabs whose notification it accepted.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{layout::card_data, shell::Model};

/// AUTHORIZATIONS are the authorizations of the notification center that the host reports, `off` for a diagnostic build that posts
/// nothing ([application arguments](../../../docs/spec/hosts.md#application-arguments)).
const AUTHORIZATIONS: [&str; 5] = ["notDetermined", "denied", "authorized", "provisional", "off"];

/// SystemNotices is the state of the notification center for a window: the title and the body of the system notice kept under
/// each tab or plugin, those posted to the center, the tabs whose notification the center accepted in order, the authorization of
/// the center and its last failure.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemNotices {
    pub kept: BTreeMap<String, (String, String)>,
    pub posted: BTreeMap<String, (String, String)>,
    pub accepted: Vec<String>,
    pub authorization: String,
    pub error: Option<String>,
}

impl Default for SystemNotices {
    /// default is the state before the host reported the center: nothing kept, nothing posted and no permission asked yet.
    fn default() -> Self {
        SystemNotices {
            kept: BTreeMap::new(),
            posted: BTreeMap::new(),
            accepted: Vec::new(),
            authorization: "notDetermined".to_string(),
            error: None,
        }
    }
}

impl SystemNotices {
    /// status returns the value of `core.notifications`: `{authorization, error, posted}`.
    pub fn status(&self) -> Value {
        json!({"authorization": self.authorization, "error": self.error, "posted": self.accepted})
    }

    /// body returns the body of the notification of the notice fields fields: the title, and the text on the next line.
    pub fn body(fields: &Value) -> String {
        // default: the notice checks gave the notice a title; a text is optional.
        let title = fields["title"].as_str().unwrap_or_default();
        match fields["text"].as_str().filter(|text| !text.is_empty()) {
            Some(text) => format!("{title}\n{text}"),
            None => title.to_string(),
        }
    }

    /// keep keeps the system notice with title and body under key, a tab or a plugin, in place of the notice that it kept before.
    pub fn keep(&mut self, key: &str, title: &str, body: &str) {
        self.kept
            .insert(key.to_string(), (title.to_string(), body.to_string()));
    }

    /// forget removes the system notice kept under key.
    pub fn forget(&mut self, key: &str) {
        self.kept.remove(key);
    }

    /// clear_visible removes the system notice of each tab that visible tells is visible.
    pub fn clear_visible(&mut self, visible: impl Fn(&str) -> bool) {
        self.kept.retain(|key, _| !visible(key));
    }

    /// sync returns the host calls that bring the center to the kept notices: `notify {surface, title, body}` for each new or
    /// changed one, and `notificationRemove {surface}` for each posted one that left, which also leaves the accepted tabs.
    pub fn sync(&mut self) -> Vec<(&'static str, Value)> {
        let mut calls = Vec::new();
        for (key, notice) in &self.kept {
            if self.posted.get(key) == Some(notice) {
                continue;
            }
            self.posted.insert(key.clone(), notice.clone());
            calls.push((
                "notify",
                json!({"surface": key, "title": notice.0, "body": notice.1}),
            ));
        }
        let left: Vec<String> = self
            .posted
            .keys()
            .filter(|key| !self.kept.contains_key(*key))
            .cloned()
            .collect();
        for key in left {
            self.posted.remove(&key);
            self.accepted.retain(|accepted| *accepted != key);
            calls.push(("notificationRemove", json!({ "surface": key })));
        }
        calls
    }

    /// posted takes the event `notification-posted` of surface: the center accepted the notification of a notice that the window
    /// posted, and the notification of another surface changes nothing.
    pub fn posted(&mut self, surface: &str) {
        if self.posted.contains_key(surface) && !self.accepted.iter().any(|tab| tab == surface) {
            self.accepted.push(surface.to_string());
        }
    }

    /// take_state takes state, the state `{authorization, error}` of the center that `notificationState` answers or the event
    /// `notification-state` carries, and refuses an authorization that the center does not report.
    pub fn take_state(&mut self, state: &Value) -> Result<(), String> {
        let authorization = state["authorization"]
            .as_str()
            .filter(|authorization| AUTHORIZATIONS.contains(authorization))
            .ok_or_else(|| {
                format!(
                    "notification state {state} names no authorization of notDetermined, denied, authorized, provisional or off"
                )
            })?;
        self.authorization = authorization.to_string();
        self.error = state["error"].as_str().map(str::to_string);
        Ok(())
    }

    /// failed records the failure error of the operation operation of the center, `state`, `post`, `remove` or `activate`.
    pub fn failed(&mut self, operation: &str, error: &str) {
        self.error = Some(format!("{operation}: {error}"));
    }
}

impl Model {
    /// tab_visible tells whether tab is the active tab of the focused card of the shown space, where the eyes of a person are.
    pub fn tab_visible(&self, tab: &str) -> bool {
        self.focused_content_card()
            .and_then(|card| self.card_data(&card).ok().and_then(card_data::active_tab))
            .is_some_and(|active| active["id"] == tab)
    }

    /// tab_label returns the name of tab in its notification: the title that its view reported, else the title of the tab, else its
    /// id.
    pub fn tab_label(&self, tab: &str) -> String {
        if let Some(label) = self.labels.get(tab) {
            return label.clone();
        }
        self.card_of_tab(tab)
            .and_then(|card| self.card_data(&card).ok().cloned())
            .and_then(|data| {
                card_data::tabs_of(&data)
                    .into_iter()
                    .find(|held| held["id"] == tab)
            })
            .and_then(|held| held["title"].as_str().map(str::to_string))
            .unwrap_or_else(|| tab.to_string())
    }

    /// keep_system_notice keeps or removes the system notice of a notice with the fields fields of the view call `tab.notify` of tab,
    /// or `page.notify` of plugin for None: a notice with `system: true` of a tab that is not visible, or of a page, is kept under its
    /// tab or its plugin, and every other notice removes the one kept there.
    pub fn keep_system_notice(&mut self, tab: Option<&str>, plugin: &str, fields: &Value) {
        let key = tab.unwrap_or(plugin);
        let system = fields["system"] == true;
        match tab {
            Some(tab) if system && !self.tab_visible(tab) => {
                let title = self.tab_label(tab);
                self.system_notices
                    .keep(tab, &title, &SystemNotices::body(fields));
            }
            None if system => {
                self.system_notices
                    .keep(plugin, plugin, &SystemNotices::body(fields));
            }
            _ => self.system_notices.forget(key),
        }
    }
}
