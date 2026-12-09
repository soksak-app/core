//! The protections of the memory saver of a window: the reasons that keep a tab loaded, from the one enumeration of
//! [tab memory](../../../docs/spec/exposure.md#tab-memory). This module gives the reasons that the state of the window holds:
//! `shown`, `keep:modified`, `keep:busy`, `kept`, `off`, `undeclared` and `background`; `recent` follows from the time a tab was
//! hidden, and `media`, `media-unknown`, `capture` and `form` are the result of a decision that reads the document regions of the tab
//! ([memory saver](../../../docs/spec/plugins.md#memory-saver)). It also holds the unload and the restore of a tab: an unload marks
//! a hidden tab unloaded, which leaves its surface out of the next placement, and ends when the host took that placement; a show of
//! the unloaded tab places its surface again, and the restore ends when the host took that placement. The gpuikit workbench places
//! no document region, so an unload reads no session history and a restore carries `history` false.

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

/// NEVER are the reasons of a tab that can never be unloaded: such a tab takes no mark `kept` and its context menu has no item.
pub const NEVER: [&str; 2] = ["undeclared", "background"];

/// KEEP_ITEM is the name of the item of the context menu of a tab that toggles its mark `kept`.
pub const KEEP_ITEM: &str = "메모리에 유지";

/// TRIGGERS are the triggers of an unload: the delay deadline, a memory pressure report and the command `core.tab.unload`.
pub const TRIGGERS: [&str; 3] = ["delay", "pressure", "command"];

/// MemorySaver is the state of the memory saver of a window: the surfaces whose views report work in progress through
/// `context.tab.keep("busy", true)`, the unloaded tabs with the trigger of each unload whose placement the host has not taken yet,
/// the restoring tabs, and seq, the number of the last memory pressure report, 0 before the first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySaver {
    busy: BTreeSet<String>,
    unloaded: BTreeMap<String, Option<&'static str>>,
    restoring: BTreeSet<String>,
    seq: u64,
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

    /// memory_tab returns the id of the tab of a command of the memory saver, `core.tab.unload`, `core.tab.keep` or `core.tab.menu`:
    /// a text that names a tab of a space of the projects of the window. Another value is refused with `unknown tab <value>`, the
    /// value as JSON, which the request refuses as invalid params ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
    pub fn memory_tab(&self, tab: &Value) -> Result<String, String> {
        let held = tab
            .as_str()
            .filter(|id| self.held_tabs().iter().any(|held| held["id"] == *id));
        match held {
            Some(id) => Ok(id.to_string()),
            None => Err(format!("unknown tab {tab}")),
        }
    }

    /// keep_tab runs `core.tab.keep {tab, keep}`: it sets (true) or clears (false) the mark `kept` of the tab tab in the tab state
    /// store with one `workbench.tab.keep.changed` for each change, and changes nothing when the mark is keep already. A tab that can
    /// never be unloaded is refused with `tab <id> can never be unloaded: <reason>` ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
    pub fn keep_tab(&mut self, tab: &str, keep: bool) -> Result<(), String> {
        let reasons = self.memory_reasons(tab)?;
        let kept = reasons.contains(&"kept");
        if let Some(never) = reasons.into_iter().find(|reason| NEVER.contains(reason)) {
            return Err(format!("tab {tab} can never be unloaded: {never}"));
        }
        if kept == keep {
            return Ok(());
        }
        self.tab_states.set_kept(tab, keep)?;
        self.events.push(Event::now(
            "info",
            "workbench.tab.keep.changed",
            json!({"tab": tab, "keep": keep}),
        ));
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
        let shown = !self.browsing
            && self
                .opened()
                .and_then(|project| project.active_space())
                .is_some_and(|space| {
                    cards_of(&space["layout"]["state"]["root"])
                        .iter()
                        .any(|card| card["data"]["activeId"] == tab)
                });
        let kept = self.tab_states.kept(tab)?;
        let off = self.applied("memorySaver").0 != Value::Bool(true);
        let background = plugin.is_some_and(|plugin| plugin.background);
        let undeclared = !background && plugin.is_none_or(|plugin| plugin.unload.is_none());
        let held_reasons = [
            ("shown", shown),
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

    /// tab_memory_status returns the status `core.tab.memory`: the settings `memorySaver` and `memorySaverDelay`, the last memory
    /// pressure report, and for each tab that a space of the projects of the window holds its plugin, its state and the reasons that
    /// protect it ([tab memory](../../../docs/spec/exposure.md#tab-memory)). The gpuikit window takes no memory pressure report, keeps
    /// no time at which a tab was hidden and runs no delay, so the level is `normal` and `hiddenAt`, `unloadAt` and `checkedAt` are
    /// null; a read before the tab state store is open fails as the reasons of a tab fail.
    pub fn tab_memory_status(&self) -> Result<Value, String> {
        let tabs = self
            .held_tabs()
            .iter()
            .filter_map(|held| {
                held["id"]
                    .as_str()
                    .map(|id| (id.to_string(), held["plugin"].clone()))
            })
            .map(|(tab, plugin)| {
                let reasons = self.memory_reasons(&tab)?;
                Ok(json!({
                    "tab": tab,
                    "kind": "tab",
                    "plugin": plugin,
                    "state": self.tab_memory_state(&tab),
                    "reasons": reasons,
                    "hiddenAt": null,
                    "unloadAt": null,
                    "checkedAt": null,
                }))
            })
            .collect::<Result<Vec<Value>, String>>()?;
        Ok(json!({
            "enabled": self.applied("memorySaver").0,
            "delay": self.applied("memorySaverDelay").0,
            "pressure": {"level": "normal", "seq": self.memory.seq},
            "tabs": tabs,
        }))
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
        if !TRIGGERS.contains(&trigger) {
            return Err(format!("unknown unload trigger: {trigger}"));
        }
        let reasons = self.memory_reasons(tab)?;
        let state = self.tab_memory_state(tab);
        if state != "loaded" {
            return Err(format!("tab {tab} is {state}"));
        }
        let standing: Vec<&str> = reasons
            .into_iter()
            .filter(|reason| !waived(trigger).contains(reason))
            .collect();
        if !standing.is_empty() {
            return Err(format!("tab {tab} is protected: {}", standing.join(", ")));
        }
        self.memory.unloaded.insert(tab.to_string(), Some(trigger));
        Ok(())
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
    /// the host still holds its surface.
    pub(crate) fn memory_placing(&mut self, held: &Held) {
        let shown: Vec<(String, Option<&'static str>)> = self
            .memory
            .unloaded
            .iter()
            .filter(|(tab, _)| placed(held, tab))
            .map(|(tab, trigger)| (tab.clone(), *trigger))
            .collect();
        for (tab, trigger) in shown {
            self.memory.unloaded.remove(&tab);
            match trigger {
                Some(trigger) => self.events.push(Event::now(
                    "info",
                    "workbench.tab.unload.skipped",
                    json!({"trigger": trigger, "seq": self.memory.seq, "reasons": ["shown"]}),
                )),
                None => {
                    self.memory.restoring.insert(tab);
                }
            }
        }
    }

    /// memory_placed takes held, the placement that the host took: each unload whose surface it left out ends with
    /// `workbench.tab.unloaded`, and each restoring tab that it places ends its restore with `workbench.tab.restored`. A tab that
    /// left every space of the window leaves the memory saver.
    pub(crate) fn memory_placed(&mut self, held: &Held) {
        let tabs: BTreeSet<String> = self
            .held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str().map(str::to_string))
            .collect();
        self.memory.unloaded.retain(|tab, _| tabs.contains(tab));
        self.memory.restoring.retain(|tab| tabs.contains(tab));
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
        let restored: Vec<String> = self
            .memory
            .restoring
            .iter()
            .filter(|tab| placed(held, tab))
            .cloned()
            .collect();
        for tab in restored {
            self.memory.restoring.remove(&tab);
            let plugin = self.tab_plugin(&tab);
            self.events.push(Event::now(
                "info",
                "workbench.tab.restored",
                json!({"tab": tab, "plugin": plugin, "history": false}),
            ));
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
