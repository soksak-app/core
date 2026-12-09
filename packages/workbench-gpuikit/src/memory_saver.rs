//! The protections of the memory saver of a window: the reasons that keep a tab loaded, from the one enumeration of
//! [tab memory](../../../docs/spec/exposure.md#tab-memory). This module gives the reasons that the state of the window holds:
//! `shown`, `keep:modified`, `keep:busy`, `kept`, `off`, `undeclared` and `background`; `recent` follows from the time a tab was
//! hidden, and `media`, `media-unknown`, `capture` and `form` are the result of a decision that reads the document regions of the tab
//! ([memory saver](../../../docs/spec/plugins.md#memory-saver)). It also holds the unload and the restore of a tab: an unload marks
//! a hidden tab unloaded, which leaves its surface out of the next placement, and ends when the host took that placement; a show of
//! the unloaded tab places its surface again and reads the session file of the tab, and the restore ends when the host took that
//! placement and that read ended, with whether the file gave a region a session history. At each decision the window
//! asks each document region of the record of its views ([view regions](crate::view_regions)) with `documentQuery`, and the replies
//! are the region reasons of the tab until the next decision.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::{events::Event, placement::Held, shell::Model, tab_overlays::cards_of};

/// REASONS is the one enumeration of the reasons that protect a tab, in the order in which a list of reasons names them.
pub const REASONS: [&str; 12] = [
    "shown",
    "recent",
    "keep:modified",
    "keep:busy",
    "media",
    "media-unknown",
    "capture",
    "form",
    "kept",
    "off",
    "undeclared",
    "background",
];

/// REGION_REASONS are the reasons that the replies of the document regions of a tab give at a decision, in the order of [REASONS].
pub const REGION_REASONS: [&str; 4] = ["media", "media-unknown", "capture", "form"];

/// TRIGGERS are the triggers of an unload: the delay deadline, a memory pressure report and the command `core.tab.unload`.
pub const TRIGGERS: [&str; 3] = ["delay", "pressure", "command"];

/// MemorySaver is the state of the memory saver of a window: the surfaces whose views report work in progress through
/// `context.tab.keep("busy", true)`, the unloaded tabs with the trigger of each unload whose placement the host has not taken yet,
/// the restoring tabs, seq, the number of the last memory pressure report, 0 before the first, the region reasons of each tab that
/// the last decision on it found, the history of each restoring tab whose session file was read, and the restoring tabs whose
/// placement the host took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySaver {
    busy: BTreeSet<String>,
    unloaded: BTreeMap<String, Option<&'static str>>,
    restoring: BTreeSet<String>,
    seq: u64,
    regions: BTreeMap<String, Vec<&'static str>>,
    histories: BTreeMap<String, bool>,
    mounted: BTreeSet<String>,
}

/// region_reasons returns the region reasons of the replies of one decision: `media`, `capture` and `form` of each reply that holds
/// them true, and `media-unknown` for a reply that failed, in the order of [REASONS].
pub fn region_reasons(replies: &[Result<Value, String>]) -> Vec<&'static str> {
    REGION_REASONS
        .into_iter()
        .filter(|reason| {
            replies.iter().any(|reply| match reply {
                Ok(reply) => *reason != "media-unknown" && reply[*reason] == Value::Bool(true),
                Err(_) => *reason == "media-unknown",
            })
        })
        .collect()
}

/// waived returns the reasons that an unload with trigger does not wait for: the command is the person's own decision and does not
/// wait for `recent` and the reasons of the document regions, and a memory pressure report does not wait for `recent`
/// ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
fn waived(trigger: &str) -> &'static [&'static str] {
    match trigger {
        "command" => &["recent", "media", "media-unknown", "capture", "form"],
        "pressure" => &["recent"],
        _ => &[],
    }
}

/// placed returns whether the placement held holds the surface id.
fn placed(held: &Held, id: &str) -> bool {
    held.surfaces.iter().any(|surface| surface["id"] == id)
}

/// keep_params reads the params of the view call `tab.keep`, `{reason, on}` with the reason `busy`, the one reason that a view
/// reports, and on a boolean, and returns on; another reason or another form is refused.
pub fn keep_params(params: &Value) -> Result<bool, String> {
    match (params["reason"].as_str(), params["on"].as_bool()) {
        (Some("busy"), Some(on)) => Ok(on),
        (Some(reason), Some(_)) => Err(format!("unknown keep reason: {reason}")),
        _ => Err(format!(
            "view call tab.keep requires {{reason, on}} with a text and a boolean, not {params}"
        )),
    }
}

impl Model {
    /// tab_keep applies the view call `tab.keep {reason: "busy", on}` of the view of the surface surface: the tab has the protection
    /// `keep:busy` while on is true.
    pub fn tab_keep(&mut self, surface: &str, params: &Value) -> Result<(), String> {
        match keep_params(params)? {
            true => self.memory.busy.insert(surface.to_string()),
            false => self.memory.busy.remove(surface),
        };
        Ok(())
    }

    /// forget_busy ends the protection `keep:busy` of each surface whose view keep does not hold: the protection ends when the
    /// surface is disposed.
    pub(crate) fn forget_busy(&mut self, keep: impl Fn(&str) -> bool) {
        self.memory.busy.retain(|surface| keep(surface));
    }

    /// memory_reasons returns the reasons of the state of the window that protect the tab tab, in the order of [REASONS], and refuses
    /// a tab that no space of the projects of the window holds and a read of `kept` before the tab state store is open.
    pub fn memory_reasons(&self, tab: &str) -> Result<Vec<&'static str>, String> {
        let held = self.held_tabs();
        let stored = held
            .iter()
            .find(|held| held["id"] == tab)
            .ok_or_else(|| format!("tab {tab} is no tab of window {}", self.window))?;
        let plugin = stored["plugin"]
            .as_str()
            .and_then(|plugin| self.plugins.iter().find(|loaded| loaded.id == plugin));
        // The surface of a shown layer of the shown space is a shown tab, and of a hidden layer a hidden tab
        // ([layers](../../../docs/spec/plugins.md#layers)).
        let shown = !self.browsing
            && (self
                .opened()
                .and_then(|project| project.active_space())
                .is_some_and(|space| {
                    cards_of(&space["layout"]["state"]["root"])
                        .iter()
                        .any(|card| card["data"]["activeId"] == tab)
                })
                || self
                    .shown_layers()
                    .iter()
                    .any(|layer| layer.shown && layer.id() == tab));
        let kept = self.tab_states.kept(tab)?;
        let off = self.applied("memorySaver").0 != Value::Bool(true);
        let background = plugin.is_some_and(|plugin| plugin.background);
        let undeclared = !background && plugin.is_none_or(|plugin| plugin.unload.is_none());
        let regions = self.memory.regions.get(tab);
        let region = |reason: &str| {
            regions.is_some_and(|regions| regions.iter().any(|held| *held == reason))
        };
        let held_reasons = [
            ("shown", shown),
            ("media", region("media")),
            ("media-unknown", region("media-unknown")),
            ("capture", region("capture")),
            ("form", region("form")),
            ("keep:modified", self.modified.contains(tab)),
            ("keep:busy", self.memory.busy.contains(tab)),
            ("kept", kept),
            ("off", off),
            ("undeclared", undeclared),
            ("background", background),
        ];
        Ok(REASONS
            .into_iter()
            .filter(|reason| held_reasons.iter().any(|(held, on)| held == reason && *on))
            .collect())
    }

    /// tab_memory_state returns the state of the tab tab: `unloaded` from the mark of its unload, `restoring` from the placement that
    /// shows it again until the host took that placement, and `loaded` otherwise.
    pub fn tab_memory_state(&self, tab: &str) -> &'static str {
        if self.memory.unloaded.contains_key(tab) {
            "unloaded"
        } else if self.memory.restoring.contains(tab) {
            "restoring"
        } else {
            "loaded"
        }
    }

    /// tab_unloaded returns whether the tab tab is unloaded, so a placement leaves its surface out and a request to it fails with
    /// `tab <id> is unloaded`.
    pub fn tab_unloaded(&self, tab: &str) -> bool {
        self.memory.unloaded.contains_key(tab)
    }

    /// begin_unload marks the loaded tab tab unloaded with trigger, one of [TRIGGERS], so the next placement leaves its surface out.
    /// A tab that is not loaded is refused with its state, and a tab with a reason that the trigger waits for is refused with
    /// `tab <id> is protected: <reasons>`; an unknown tab is refused as `memory_reasons` refuses it.
    pub fn begin_unload(&mut self, tab: &str, trigger: &'static str) -> Result<(), String> {
        let standing = self.unload_standing(tab, trigger, true)?;
        if !standing.is_empty() {
            return Err(format!("tab {tab} is protected: {}", standing.join(", ")));
        }
        self.memory.unloaded.insert(tab.to_string(), Some(trigger));
        Ok(())
    }

    /// unload_standing returns the reasons that protect the loaded tab tab from an unload with trigger, with the region reasons of
    /// the last decision when regions is true and without them otherwise; an unknown trigger, a tab that is not loaded and an
    /// unknown tab are refused as `begin_unload` refuses them.
    pub(crate) fn unload_standing(
        &self,
        tab: &str,
        trigger: &'static str,
        regions: bool,
    ) -> Result<Vec<&'static str>, String> {
        if !TRIGGERS.contains(&trigger) {
            return Err(format!("unknown unload trigger: {trigger}"));
        }
        let reasons = self.memory_reasons(tab)?;
        let state = self.tab_memory_state(tab);
        if state != "loaded" {
            return Err(format!("tab {tab} is {state}"));
        }
        Ok(reasons
            .into_iter()
            .filter(|reason| !waived(trigger).contains(reason))
            .filter(|reason| regions || !REGION_REASONS.contains(reason))
            .collect())
    }

    /// unload_admitted takes reasons, the region reasons that the decision on the tab tab found, and returns whether an unload with
    /// trigger may go on to read the sessions of its regions: a reason that the trigger waits for ends the attempt with
    /// `workbench.tab.unload.skipped` and its reasons, and a tab that is no longer loaded or held ends it with the error of the memory
    /// saver ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub(crate) fn unload_admitted(
        &mut self,
        tab: &str,
        trigger: &'static str,
        reasons: Vec<&'static str>,
    ) -> bool {
        self.memory.regions.insert(tab.to_string(), reasons);
        match self.unload_standing(tab, trigger, true) {
            Ok(standing) if standing.is_empty() => true,
            Ok(standing) => {
                self.events.push(Event::now(
                    "info",
                    "workbench.tab.unload.skipped",
                    json!({"trigger": trigger, "seq": self.memory.seq, "reasons": standing}),
                ));
                false
            }
            Err(error) => {
                self.fail("memory saver", error);
                false
            }
        }
    }

    /// unload_unread ends the unload of the tab tab with trigger whose read of the sessions of its regions failed with error: the tab
    /// stays loaded, with `workbench.tab.unload.failed` through the error display.
    pub(crate) fn unload_unread(&mut self, tab: &str, trigger: &'static str, error: &str) {
        let plugin = self.tab_plugin(tab);
        self.events.push(Event::now(
            "error",
            "workbench.tab.unload.failed",
            json!({"tab": tab, "plugin": plugin, "trigger": trigger, "reason": error}),
        ));
        self.fail("memory saver", format!("tab {tab}: unload failed: {error}"));
    }

    /// restore_refused takes the refusal reason of the stored session of a document region of the tab tab: the restore fails with
    /// `workbench.tab.restore.failed` through the error display, and the region attaches again without the session, so a restore
    /// that has not ended reports no history.
    pub(crate) fn restore_refused(&mut self, tab: &str, reason: &str) {
        if self.memory.restoring.contains(tab) {
            self.memory.histories.insert(tab.to_string(), false);
        }
        let plugin = self.tab_plugin(tab);
        self.events.push(Event::now(
            "error",
            "workbench.tab.restore.failed",
            json!({"tab": tab, "plugin": plugin, "reason": reason}),
        ));
        self.fail(
            "memory saver",
            format!("tab {tab}: restore failed: {reason}"),
        );
    }

    /// decide_unload takes reasons, the region reasons that the decision on the tab tab found, and begins its unload with trigger
    /// when no reason that the trigger waits for stands; otherwise the attempt ends with `workbench.tab.unload.skipped` and its
    /// reasons, and a tab that is no longer loaded or held ends it with the error of the memory saver. It returns whether the unload
    /// began ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub(crate) fn decide_unload(
        &mut self,
        tab: &str,
        trigger: &'static str,
        reasons: Vec<&'static str>,
    ) -> bool {
        self.memory.regions.insert(tab.to_string(), reasons);
        match self.unload_standing(tab, trigger, true) {
            Ok(standing) if standing.is_empty() => {
                self.memory.unloaded.insert(tab.to_string(), Some(trigger));
                true
            }
            Ok(standing) => {
                self.events.push(Event::now(
                    "info",
                    "workbench.tab.unload.skipped",
                    json!({"trigger": trigger, "seq": self.memory.seq, "reasons": standing}),
                ));
                false
            }
            Err(error) => {
                self.fail("memory saver", error);
                false
            }
        }
    }

    /// unload_waits returns whether the placement held still holds the surface of a tab whose unload waits for a placement, which the
    /// window then places with the lines of its last placement.
    pub(crate) fn unload_waits(&self, held: &Held) -> bool {
        self.memory
            .unloaded
            .iter()
            .any(|(tab, trigger)| trigger.is_some() && placed(held, tab))
    }

    /// memory_placing takes held, the placement that the window sends. An unloaded tab that it places is shown, so its restore begins;
    /// an unload that still waits for its placement ends instead with `workbench.tab.unload.skipped` and the reason `shown`, because
    /// the host still holds its surface. It returns the tabs whose restore began, whose session file the window reads before the view
    /// of the new surface attaches a region.
    pub(crate) fn memory_placing(&mut self, held: &Held) -> Vec<String> {
        let shown: Vec<(String, Option<&'static str>)> = self
            .memory
            .unloaded
            .iter()
            .filter(|(tab, _)| placed(held, tab))
            .map(|(tab, trigger)| (tab.clone(), *trigger))
            .collect();
        let mut restoring = Vec::new();
        for (tab, trigger) in shown {
            self.memory.unloaded.remove(&tab);
            match trigger {
                Some(trigger) => self.events.push(Event::now(
                    "info",
                    "workbench.tab.unload.skipped",
                    json!({"trigger": trigger, "seq": self.memory.seq, "reasons": ["shown"]}),
                )),
                None => {
                    self.memory.restoring.insert(tab.clone());
                    restoring.push(tab);
                }
            }
        }
        restoring
    }

    /// restore_read takes history, whether the session file that the restore of the tab tab read gives a region a session history,
    /// and ends the restore when the host already took its placement. A region that refused its session before keeps it false.
    pub(crate) fn restore_read(&mut self, tab: &str, history: bool) {
        if !self.memory.restoring.contains(tab) {
            return;
        }
        self.memory
            .histories
            .entry(tab.to_string())
            .or_insert(history);
        if self.memory.mounted.contains(tab) {
            self.restore_ended(tab);
        }
    }

    /// restore_ended ends the restore of the tab tab, whose placement the host took and whose session file was read, with
    /// `workbench.tab.restored` and its history ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    fn restore_ended(&mut self, tab: &str) {
        self.memory.restoring.remove(tab);
        self.memory.mounted.remove(tab);
        // default: restore_read gives each tab that it ends its history.
        let history = self.memory.histories.remove(tab).unwrap_or_default();
        let plugin = self.tab_plugin(tab);
        self.events.push(Event::now(
            "info",
            "workbench.tab.restored",
            json!({"tab": tab, "plugin": plugin, "history": history}),
        ));
    }

    /// memory_placed takes held, the placement that the host took: each unload whose surface it left out ends with
    /// `workbench.tab.unloaded`, and each restoring tab that it places ends its mount, so its restore ends with
    /// `workbench.tab.restored` once its session file was read. A tab that left every space of the window leaves the memory saver.
    pub(crate) fn memory_placed(&mut self, held: &Held) {
        let tabs: BTreeSet<String> = self
            .held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str().map(str::to_string))
            .collect();
        self.memory.unloaded.retain(|tab, _| tabs.contains(tab));
        self.memory.restoring.retain(|tab| tabs.contains(tab));
        let restoring = self.memory.restoring.clone();
        self.memory.mounted.retain(|tab| restoring.contains(tab));
        self.memory
            .histories
            .retain(|tab, _| restoring.contains(tab));
        // A tab whose surface the placement left out has no regions, and a later decision asks again.
        self.memory
            .regions
            .retain(|tab, _| tabs.contains(tab) && placed(held, tab));
        let released: Vec<(String, &'static str)> = self
            .memory
            .unloaded
            .iter_mut()
            .filter(|(tab, _)| !placed(held, tab))
            .filter_map(|(tab, trigger)| trigger.take().map(|trigger| (tab.clone(), trigger)))
            .collect();
        for (tab, trigger) in released {
            let plugin = self.tab_plugin(&tab);
            self.events.push(Event::now(
                "info",
                "workbench.tab.unloaded",
                json!({"tab": tab, "plugin": plugin, "trigger": trigger}),
            ));
        }
        let mounted: Vec<String> = self
            .memory
            .restoring
            .iter()
            .filter(|tab| placed(held, tab))
            .cloned()
            .collect();
        for tab in mounted {
            self.memory.mounted.insert(tab.clone());
            if self.memory.histories.contains_key(&tab) {
                self.restore_ended(&tab);
            }
        }
    }

    /// memory_place_failed takes error, the failure of a placement: each unload that waited for it returns its tab to loaded with
    /// `workbench.tab.unload.failed`, and each restore that waited for it ends with `workbench.tab.restore.failed`, both through the
    /// error display.
    pub(crate) fn memory_place_failed(&mut self, error: &str) {
        let failed: Vec<(String, &'static str)> = self
            .memory
            .unloaded
            .iter()
            .filter_map(|(tab, trigger)| trigger.map(|trigger| (tab.clone(), trigger)))
            .collect();
        for (tab, trigger) in failed {
            self.memory.unloaded.remove(&tab);
            let plugin = self.tab_plugin(&tab);
            self.events.push(Event::now(
                "error",
                "workbench.tab.unload.failed",
                json!({"tab": tab, "plugin": plugin, "trigger": trigger, "reason": error}),
            ));
            self.fail("memory saver", format!("tab {tab}: unload failed: {error}"));
        }
        self.memory.mounted.clear();
        self.memory.histories.clear();
        for tab in std::mem::take(&mut self.memory.restoring) {
            let plugin = self.tab_plugin(&tab);
            self.events.push(Event::now(
                "error",
                "workbench.tab.restore.failed",
                json!({"tab": tab, "plugin": plugin, "reason": error}),
            ));
            self.fail(
                "memory saver",
                format!("tab {tab}: restore failed: {error}"),
            );
        }
    }

    /// tab_plugin returns the plugin of the tab tab that a space of the window holds, and the empty text for a tab that none holds.
    fn tab_plugin(&self, tab: &str) -> String {
        self.held_tabs()
            .iter()
            .find(|held| held["id"] == tab)
            .and_then(|held| held["plugin"].as_str())
            // default: memory_placed removes a tab that left every space before it emits an event of it, so each event names a held tab.
            .unwrap_or_default()
            .to_string()
    }
}
