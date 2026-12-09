//! The notices of the views of a window and its system notifications ([tab reports](../../../docs/spec/plugins.md#tab-reports),
//! [plugin notices](../../../docs/spec/notifications.md#plugin-notices)): `tab.notify` gives the card of the tab of a view a notice
//! with the tab as its source, `page.notify` gives the plugin of a view a notice, and `tab.progress`, `tab.done`, `page.progress` and
//! `page.done` run the progress and the end of a progress notice. A notice with `system: true` is kept under its tab, or under its
//! plugin for a plugin notice, while it is not visible; the window posts each new or changed kept notice through the host call `notify`
//! and removes each one that left through `notificationRemove`, as the mygo workbench and the page do. `core.notifications` reports
//! the state of the notification center.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{
    layout::{card_data, state::read_state},
    notices::CardNotice,
    shell::{Model, Screen},
};

/// NOTICE_FIELDS are the fields of a notice of `tab.notify` and `page.notify`.
const NOTICE_FIELDS: [&str; 5] = ["kind", "title", "text", "action", "system"];

/// check_fields refuses params of `tab.notify` or `page.notify` that are no object or hold a field that a notice does not have.
fn check_fields(command: &str, params: &Value) -> Result<(), String> {
    let object = params
        .as_object()
        .ok_or_else(|| format!("view call {command} requires a notice object, not {params}"))?;
    match object
        .keys()
        .find(|key| !NOTICE_FIELDS.contains(&key.as_str()))
    {
        Some(extra) => Err(format!(
            "a notice takes only kind, title, text, action and system; found {extra}"
        )),
        None => Ok(()),
    }
}

/// DENIED_LINE is the last line of the tooltip of a tab whose system notice the window keeps, and of the tab list button of its card,
/// while the permission of the notification center is denied ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
pub const DENIED_LINE: &str = "System notifications are turned off for this application.";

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
    /// tab_tip returns the tooltip of the tab tab with the name name: the name, and while the permission is denied and the window
    /// keeps a system notice of the tab, the line [DENIED_LINE] after it.
    pub fn tab_tip(&self, tab: &str, name: &str) -> String {
        self.denied_tip(name, self.system_notices.kept.contains_key(tab))
    }

    /// tab_list_tip returns the tooltip of the tab list button of a card with the tabs tabs whose label is label: the label, and while
    /// the permission is denied and the window keeps a system notice of one of the tabs, the line [DENIED_LINE] after it.
    pub fn tab_list_tip(&self, tabs: &[String], label: &str) -> String {
        let kept = tabs
            .iter()
            .any(|tab| self.system_notices.kept.contains_key(tab));
        self.denied_tip(label, kept)
    }

    /// denied_tip returns text, with the line [DENIED_LINE] after it while the permission is denied and kept is true.
    fn denied_tip(&self, text: &str, kept: bool) -> String {
        match kept && self.system_notices.authorization == "denied" {
            true => format!("{text}\n{DENIED_LINE}"),
            false => text.to_string(),
        }
    }

    /// tab_notify runs the view call `tab.notify` of the view of tab of plugin: it gives the card of the tab a notice with the fields
    /// of `tab.notify` and the tab as its source, keeps a system notice under the tab, and answers the id of the notice.
    pub fn tab_notify(
        &mut self,
        tab: &str,
        plugin: &str,
        params: &Value,
    ) -> Result<String, String> {
        check_fields("tab.notify", params)?;
        let (kind, title, text, actions, system) = self
            .notice_fields(params, plugin)
            .map_err(|refusal| refusal.message)?;
        let card = self.tab_card(tab).ok_or_else(|| format!("no tab {tab}"))?;
        let told = (title.clone(), text.clone());
        let id = self.give_card_notice(CardNotice {
            card,
            tab: tab.to_string(),
            kind,
            title,
            text,
            actions,
        })?;
        // The title of the notification is the label that the tab shows: its reported title, else its stored title.
        let label = match self.tab_label(tab) {
            Some(label) => label.to_string(),
            None => self
                .notices
                .entry(&id)
                // default: tab_fields gives a card source its label as text; the empty label is not reached.
                .and_then(|entry| entry.source["label"].as_str().map(str::to_string))
                .unwrap_or_default(),
        };
        self.system_notice(tab, &label, (&told.0, &told.1), system);
        Ok(id)
    }

    /// page_notify runs the view call `page.notify` of a view of plugin: it gives the plugin a notice with the fields of `tab.notify`,
    /// keeps a system notice under the plugin, and answers the id of the notice.
    pub fn page_notify(&mut self, plugin: &str, params: &Value) -> Result<String, String> {
        check_fields("page.notify", params)?;
        let mut params = params.clone();
        params["plugin"] = json!(plugin);
        self.add_notice(&params).map_err(|refusal| refusal.message)
    }

    /// system_notice keeps the notice with the title and the text told under key, a tab or a plugin, with title as the title of its
    /// notification, while it is a system notice and key is not visible; any other notice of key removes the kept one, as a later
    /// notice of a tab replaces its notification ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) fn system_notice(
        &mut self,
        key: &str,
        title: &str,
        told: (&str, &str),
        system: bool,
    ) {
        if !system || self.system_visible(key) {
            self.system_notices.kept.remove(key);
            return;
        }
        // The body is the text of the notice, or its title when it has no text.
        let body = match told.1.is_empty() {
            true => told.0,
            false => told.1,
        };
        self.system_notices.kept.insert(
            key.to_string(),
            Kept {
                title: title.to_string(),
                body: body.to_string(),
            },
        );
    }

    /// system_visible returns whether key is visible: a tab that is the active tab of the focused card of the work screen, or a plugin
    /// whose surface that tab is.
    fn system_visible(&self, key: &str) -> bool {
        if self.screen() != Screen::Work {
            return false;
        }
        self.focused_card()
            .and_then(|card| self.card_data(card).ok())
            .and_then(card_data::active_tab)
            .is_some_and(|tab| tab["id"] == key || tab["plugin"] == key)
    }

    /// holds_tab returns whether a content card of a project of the window holds the tab tab.
    pub(crate) fn holds_tab(&self, tab: &str) -> bool {
        self.tab_card(tab).is_some()
    }

    /// tab_card returns the content card of a project of the window that holds the tab tab, or None.
    fn tab_card(&self, tab: &str) -> Option<String> {
        self.open
            .iter()
            .filter_map(|id| self.project(id))
            .flat_map(|project| project.record["spaces"].as_array().into_iter().flatten())
            // silent: a stored layout that does not read holds no tab here; the window shows its error where it reads the layout.
            .filter_map(|space| read_state(&space["layout"]["state"]).ok())
            .find_map(|root| {
                root.cards()
                    .into_iter()
                    .find(|card| {
                        card.data.as_ref().is_some_and(|data| {
                            card_data::tabs_of(data)
                                .iter()
                                .any(|held| held["id"] == tab)
                        })
                    })
                    .map(|card| card.id.clone())
            })
    }

    /// system_calls drops each kept notice whose tab or plugin is visible or gone, and returns the host calls that bring the
    /// notification center to the kept notices: `notify` for each new or changed one and `notificationRemove` for each one that left.
    pub fn system_calls(&mut self) -> Vec<(&'static str, Value)> {
        let keys: Vec<String> = self.system_notices.kept.keys().cloned().collect();
        for key in keys {
            let held =
                self.plugins.iter().any(|loaded| loaded.id == key) || self.tab_card(&key).is_some();
            if !held || self.system_visible(&key) {
                self.system_notices.kept.remove(&key);
            }
        }
        let notices = &mut self.system_notices;
        let mut calls = Vec::new();
        for (key, kept) in &notices.kept {
            if notices.posted.get(key) == Some(kept) {
                continue;
            }
            notices.posted.insert(key.clone(), kept.clone());
            calls.push((
                "notify",
                json!({"surface": key, "title": kept.title, "body": kept.body}),
            ));
        }
        let left: Vec<String> = notices
            .posted
            .keys()
            .filter(|key| !notices.kept.contains_key(*key))
            .cloned()
            .collect();
        for key in left {
            notices.posted.remove(&key);
            notices.accepted.retain(|accepted| *accepted != key);
            calls.push(("notificationRemove", json!({"surface": key})));
        }
        calls
    }

    /// notification_state takes the state `{authorization, error}` that the host reported, and refuses another form.
    pub fn notification_state(&mut self, state: &Value) -> Result<(), String> {
        let authorization = state["authorization"]
            .as_str()
            .ok_or_else(|| format!("the notification state {state} names no authorization"))?;
        let error = match &state["error"] {
            Value::Null => None,
            Value::String(error) => Some(error.clone()),
            error => return Err(format!("the notification error {error} is not a text")),
        };
        self.system_notices.authorization = authorization.to_string();
        self.system_notices.error = error;
        Ok(())
    }

    /// notification_failed records the failure error of the operation operation of the notification center.
    pub fn notification_failed(&mut self, operation: &str, error: &str) {
        self.system_notices.error = Some(format!("{operation}: {error}"));
    }

    /// notification_posted takes the event `notification-posted` of the notification of surface, which the center accepted: a posted
    /// notification that the center did not accept before joins `posted`.
    pub fn notification_posted(&mut self, surface: &str) {
        let notices = &mut self.system_notices;
        if notices.posted.contains_key(surface)
            && !notices.accepted.iter().any(|tab| tab == surface)
        {
            notices.accepted.push(surface.to_string());
        }
    }

    /// notifications_status returns `core.notifications`: `{authorization, error, posted}`.
    pub fn notifications_status(&self) -> Value {
        let notices = &self.system_notices;
        json!({"authorization": notices.authorization, "error": notices.error, "posted": notices.accepted})
    }
}
