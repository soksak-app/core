//! The protections of the memory saver of a window: the reasons that keep a tab loaded, from the one enumeration of
//! [tab memory](../../../docs/spec/exposure.md#tab-memory). This module gives the reasons that the state of the window holds:
//! `shown`, `keep:modified`, `keep:busy`, `kept`, `off`, `undeclared` and `background`; `recent` follows from the time a tab was
//! hidden, and `media`, `media-unknown`, `capture` and `form` are the result of a decision that reads the document regions of the tab
//! ([memory saver](../../../docs/spec/plugins.md#memory-saver)). It also holds the unload and the restore of a tab: an unload marks
//! a hidden tab unloaded, which leaves its surface out of the next placement, and ends when the host took that placement; a show of
//! the unloaded tab places its surface again and reads the session file of the tab, and the restore ends when the host took that
//! placement and that read ended, with whether the file gave a region a session history. At each decision the window
//! asks each document region of the record of its views ([view regions](crate::view_regions)) with `documentQuery`, and the replies
//! are the region reasons of the tab until the next decision. The triggers of the window are the delay deadline of each hidden tab,
//! from the time it was hidden, and the memory pressure reports of the host: `Model::memory_next` gives the window the next attempt of
//! either, one at a time, and `Model::memory_deadline` the earliest deadline, for which the window holds one timer.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use serde_json::{Map, Value, json};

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

/// REGION_REASONS are the reasons that the replies of the document regions of a tab give at a decision, in the order of [REASONS].
pub const REGION_REASONS: [&str; 4] = ["media", "media-unknown", "capture", "form"];

/// TRIGGERS are the triggers of an unload: the delay deadline, a memory pressure report and the command `core.tab.unload`.
pub const TRIGGERS: [&str; 3] = ["delay", "pressure", "command"];

/// LEVELS are the levels of a memory pressure report of the host ([memory pressure](../../../docs/spec/hosts.md#memory-pressure)).
pub const LEVELS: [&str; 3] = ["normal", "warn", "critical"];

/// DELAY is the default of the setting `memorySaverDelay`, 120 minutes, which a window without a value of the setting takes.
pub const DELAY: Duration = Duration::from_secs(120 * 60);

/// Relief is the run of the memory pressure in progress: seq, the number of the report that started its round, and the tabs whose
/// attempt in this round did not unload them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Relief {
    seq: u64,
    tried: BTreeSet<String>,
}

/// MemorySaver is the state of the memory saver of a window: the surfaces whose views report work in progress through
/// `context.tab.keep("busy", true)`, the unloaded tabs with the trigger of each unload whose placement the host has not taken yet,
/// the restoring tabs, seq, the number of the last memory pressure report, 0 before the first, the region reasons of each tab that
/// the last decision on it found, the history of each restoring tab whose session file was read, and the restoring tabs whose
/// placement the host took. The triggers keep the time of the last observation of the tabs, the time each hidden tab was hidden, the
/// last time each tab was shown, the deadline that a protection or a failure at a deadline moved one delay later, the level of the
/// last memory pressure report, None before the first, the tabs whose attempt of the delay or the pressure runs, the run of the
/// pressure in progress, and the settings `memorySaver` and `memorySaverDelay` that the last observation read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySaver {
    busy: BTreeSet<String>,
    unloaded: BTreeMap<String, Option<&'static str>>,
    restoring: BTreeSet<String>,
    seq: u64,
    regions: BTreeMap<String, Vec<&'static str>>,
    histories: BTreeMap<String, bool>,
    mounted: BTreeSet<String>,
    now: Option<Instant>,
    hidden: BTreeMap<String, Instant>,
    shown_at: BTreeMap<String, Instant>,
    deadlines: BTreeMap<String, Instant>,
    level: Option<&'static str>,
    attempts: BTreeSet<String>,
    relief: Option<Relief>,
    settings: Option<(bool, Duration)>,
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
        let shown = self.tab_shown(tab);
        // A tab is recent while it was shown less than the delay before the last observation; a window that observed nothing yet has
        // no recent tab.
        let recent = !shown
            && match (self.memory.now, self.memory.shown_at.get(tab)) {
                (Some(now), Some(at)) => now.saturating_duration_since(*at) < self.memory_delay(),
                _ => false,
            };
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
            ("recent", recent),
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

    /// tab_memory_status returns the status `core.tab.memory`: the settings `memorySaver` and `memorySaverDelay`, the last memory
    /// pressure report, and for each tab that a space of the projects of the window holds its plugin, its state and the reasons that
    /// protect it ([tab memory](../../../docs/spec/exposure.md#tab-memory)). The level is that of the last report, `normal` before
    /// the first. The gpuikit window keeps the times of a tab on the monotonic clock, which has no wall time, so `hiddenAt`,
    /// `unloadAt` and `checkedAt` are null; a read before the tab state store is open fails as the reasons of a tab fail.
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
                let mut reasons = self.memory_reasons(&tab)?;
                let state = self.tab_memory_state(&tab);
                // An unloaded tab is protected by nothing: the reasons that kept it loaded before its unload, such as `recent`,
                // do not protect it now ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
                if state == "unloaded" {
                    reasons.clear();
                }
                Ok(json!({
                    "tab": tab,
                    "kind": "tab",
                    "plugin": plugin,
                    "state": state,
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
            // default: no pressure report yet means normal, as the tab memory spec states.
            "pressure": {"level": self.memory.level.unwrap_or("normal"), "seq": self.memory.seq},
            "tabs": tabs,
        }))
    }

    /// tab_shown returns whether the tab tab is shown: the shown tab of a card of the shown space, or the tab of a shown layer of the
    /// shown space, whose hidden layer is a hidden tab ([layers](../../../docs/spec/plugins.md#layers)).
    fn tab_shown(&self, tab: &str) -> bool {
        !self.browsing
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
                    .any(|layer| layer.shown && layer.id() == tab))
    }

    /// memory_delay returns the setting `memorySaverDelay` in minutes as a duration, and [DELAY] for a window without its value.
    fn memory_delay(&self) -> Duration {
        self.applied("memorySaverDelay")
            .0
            .as_f64()
            .filter(|minutes| *minutes > 0.)
            .map_or(DELAY, |minutes| Duration::from_secs_f64(minutes * 60.))
    }

    /// memory_enabled returns whether the setting `memorySaver` is on.
    fn memory_enabled(&self) -> bool {
        self.applied("memorySaver").0 == Value::Bool(true)
    }

    /// memory_observe takes now, the monotonic time of an observation of the tabs of the window: a tab seen first while hidden, as a
    /// tab mounted without being shown, takes now as its hidden time; a hidden tab that is shown loses its hidden time and its moved
    /// deadline, a shown tab takes now as the last time it was shown, and a shown tab that is hidden takes now as its hidden time. A
    /// tab that left every space of the window leaves the triggers. A change of the settings `memorySaver` or `memorySaverDelay`
    /// during a memory pressure level other than normal starts a run of the pressure, as a report does; turning the setting on keeps
    /// each hidden time ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub(crate) fn memory_observe(&mut self, now: Instant) {
        self.memory.now = Some(now);
        let tabs: Vec<String> = self
            .held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str().map(str::to_string))
            .collect();
        for tab in &tabs {
            let shown = self.tab_shown(tab);
            let memory = &mut self.memory;
            let hidden = memory.hidden.contains_key(tab);
            let known = hidden || memory.shown_at.contains_key(tab);
            match (known, shown, hidden) {
                (true, false, true) => {}
                (_, false, _) => {
                    memory.hidden.insert(tab.clone(), now);
                }
                (_, true, hidden) => {
                    if hidden {
                        memory.hidden.remove(tab);
                        memory.deadlines.remove(tab);
                        memory.regions.remove(tab);
                    }
                    memory.shown_at.insert(tab.clone(), now);
                }
            }
        }
        let held: BTreeSet<String> = tabs.into_iter().collect();
        self.memory.hidden.retain(|tab, _| held.contains(tab));
        self.memory.shown_at.retain(|tab, _| held.contains(tab));
        self.memory.deadlines.retain(|tab, _| held.contains(tab));
        self.memory.attempts.retain(|tab| held.contains(tab));
        let settings = Some((self.memory_enabled(), self.memory_delay()));
        if self.memory.settings.is_some() && self.memory.settings != settings {
            self.start_relief();
        }
        self.memory.settings = settings;
    }

    /// memory_pressure takes report, a memory pressure report `{level, seq}` of the host: a level other than normal starts a run of
    /// the pressure unless one runs, and a report of another form is refused with
    /// `memory pressure report <report> is not {level, seq}` ([memory pressure](../../../docs/spec/hosts.md#memory-pressure)).
    pub fn memory_pressure(&mut self, report: &Value) -> Result<(), String> {
        let level = report["level"]
            .as_str()
            .and_then(|level| LEVELS.into_iter().find(|known| *known == level));
        let (Some(level), Some(seq), Some(2)) = (
            level,
            report["seq"].as_u64(),
            report.as_object().map(Map::len),
        ) else {
            return Err(format!(
                "memory pressure report {report} is not {{level, seq}}"
            ));
        };
        self.memory.level = Some(level);
        self.memory.seq = seq;
        self.start_relief();
        Ok(())
    }

    /// start_relief starts a run of the pressure while the level of the last report is warn or critical, unless one runs.
    fn start_relief(&mut self) {
        let pressed = self.memory.level.is_some_and(|level| level != "normal");
        if pressed && self.memory.relief.is_none() {
            self.memory.relief = Some(Relief {
                seq: self.memory.seq,
                tried: BTreeSet::new(),
            });
        }
    }

    /// scheduled returns whether the delay may unload the tab tab, whose surface the placement held holds: a loaded hidden tab whose
    /// attempt does not run and that no reason protects but `recent`, which its deadline passes, and the reasons of its regions, which
    /// the decision reads.
    fn scheduled(&self, tab: &str, held: &Held) -> bool {
        self.memory.hidden.contains_key(tab)
            && !self.memory.attempts.contains(tab)
            && placed(held, tab)
            && self
                .unload_standing(tab, "delay", false)
                .is_ok_and(|standing| standing.iter().all(|reason| *reason == "recent"))
    }

    /// tab_deadline returns the deadline of the hidden tab tab: its moved deadline, or one delay after it was hidden.
    fn tab_deadline(&self, tab: &str) -> Option<Instant> {
        self.memory.deadlines.get(tab).copied().or_else(|| {
            self.memory
                .hidden
                .get(tab)
                .map(|hidden| *hidden + self.memory_delay())
        })
    }

    /// memory_deadline returns the earliest deadline of the tabs that the delay may unload, whose surfaces the placement held holds,
    /// and None while the setting is off, an attempt of the delay or the pressure runs, or a run of the pressure goes on.
    pub(crate) fn memory_deadline(&self, held: &Held) -> Option<Instant> {
        if !self.memory_enabled()
            || !self.memory.attempts.is_empty()
            || self.memory.relief.is_some()
        {
            return None;
        }
        self.memory
            .hidden
            .keys()
            .filter(|tab| self.scheduled(tab, held))
            .filter_map(|tab| self.tab_deadline(tab))
            .min()
    }

    /// memory_next returns the next attempt of the triggers, a tab and its trigger, while no attempt of the delay or the pressure
    /// runs, and marks its attempt running until it ends. A run of the pressure goes first: it takes the loaded tabs whose surfaces
    /// the placement held holds and that no reason protects but `recent` and the reasons of the regions, least recently shown first,
    /// and a tab that was never shown before them; a run whose level became normal, whose setting is off or that finds no candidate
    /// ends, the last with `workbench.tab.unload.skipped` and the reasons of the loaded tabs. Else the hidden tab whose deadline passed
    /// first is the attempt of the delay ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub(crate) fn memory_next(&mut self, held: &Held) -> Option<(String, &'static str)> {
        if !self.memory.attempts.is_empty() {
            return None;
        }
        let enabled = self.memory_enabled();
        if let Some(relief) = self.memory.relief.clone() {
            if !enabled || !self.memory.level.is_some_and(|level| level != "normal") {
                self.memory.relief = None;
            } else {
                let mut candidates: Vec<String> = self
                    .held_tabs()
                    .iter()
                    .filter_map(|tab| tab["id"].as_str().map(str::to_string))
                    .filter(|tab| !relief.tried.contains(tab) && placed(held, tab))
                    .filter(|tab| {
                        self.unload_standing(tab, "pressure", false)
                            .is_ok_and(|standing| standing.is_empty())
                    })
                    .collect();
                // default: a tab that was never shown goes first.
                candidates.sort_by_key(|tab| self.memory.shown_at.get(tab).copied());
                match candidates.into_iter().next() {
                    Some(tab) => {
                        if let Some(relief) = self.memory.relief.as_mut() {
                            relief.tried.insert(tab.clone());
                        }
                        self.memory.attempts.insert(tab.clone());
                        return Some((tab, "pressure"));
                    }
                    None => {
                        let reasons = self.loaded_reasons();
                        self.events.push(Event::now(
                            "info",
                            "workbench.tab.unload.skipped",
                            json!({"trigger": "pressure", "seq": relief.seq, "reasons": reasons}),
                        ));
                        self.memory.relief = None;
                    }
                }
            }
        }
        let now = self.memory.now?;
        if !enabled {
            return None;
        }
        let due = self
            .memory
            .hidden
            .keys()
            .filter(|tab| self.scheduled(tab, held))
            .filter_map(|tab| {
                self.tab_deadline(tab)
                    .map(|deadline| (deadline, tab.clone()))
            })
            .filter(|(deadline, _)| *deadline <= now)
            .min()?;
        self.memory.attempts.insert(due.1.clone());
        Some((due.1, "delay"))
    }

    /// loaded_reasons returns the reasons that protect the loaded tabs of the window under pressure, without `recent`, in the order of
    /// [REASONS].
    fn loaded_reasons(&self) -> Vec<&'static str> {
        let reasons: BTreeSet<&'static str> = self
            .held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str())
            .filter(|tab| self.tab_memory_state(tab) == "loaded")
            // silent: a tab whose reasons do not read before the tab state store opens adds none.
            .flat_map(|tab| self.memory_reasons(tab).unwrap_or_default())
            .filter(|reason| *reason != "recent")
            .collect();
        REASONS
            .into_iter()
            .filter(|reason| reasons.contains(reason))
            .collect()
    }

    /// attempt_ended ends the attempt of the tab tab with trigger: an unload ends the round of a run of the pressure, so the next round
    /// takes every candidate again, and a delay deadline that a region protected or that failed moves one delay later.
    pub(crate) fn attempt_ended(
        &mut self,
        tab: &str,
        trigger: &str,
        unloaded: bool,
        postpone: bool,
    ) {
        self.memory.attempts.remove(tab);
        if unloaded && let Some(relief) = self.memory.relief.as_mut() {
            relief.seq = self.memory.seq;
            relief.tried.clear();
        }
        if trigger == "delay"
            && postpone
            && let Some(now) = self.memory.now
        {
            let next = now + self.memory_delay();
            self.memory.deadlines.insert(tab.to_string(), next);
        }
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
                self.skipped(tab, trigger, standing);
                false
            }
            Err(error) => {
                self.attempt_ended(tab, trigger, false, false);
                self.fail("memory saver", error);
                false
            }
        }
    }

    /// skipped ends the attempt of the tab tab with trigger that the reasons standing ended with `workbench.tab.unload.skipped`; a
    /// reason of the regions at a delay deadline moves the deadline one delay later.
    fn skipped(&mut self, tab: &str, trigger: &'static str, standing: Vec<&'static str>) {
        let regions = standing
            .iter()
            .any(|reason| REGION_REASONS.contains(reason));
        self.attempt_ended(tab, trigger, false, regions);
        self.events.push(Event::now(
            "info",
            "workbench.tab.unload.skipped",
            json!({"trigger": trigger, "seq": self.memory.seq, "reasons": standing}),
        ));
    }

    /// unload_unread ends the unload of the tab tab with trigger whose read of the sessions of its regions failed with error: the tab
    /// stays loaded, with `workbench.tab.unload.failed` through the error display.
    pub(crate) fn unload_unread(&mut self, tab: &str, trigger: &'static str, error: &str) {
        self.attempt_ended(tab, trigger, false, true);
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
                self.skipped(tab, trigger, standing);
                false
            }
            Err(error) => {
                self.attempt_ended(tab, trigger, false, false);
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
                Some(trigger) => self.skipped(&tab, trigger, vec!["shown"]),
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
            self.attempt_ended(&tab, trigger, true, false);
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
            self.attempt_ended(&tab, trigger, false, true);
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
