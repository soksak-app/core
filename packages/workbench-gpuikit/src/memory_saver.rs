//! The protections of the memory saver of a window: the reasons that keep a tab loaded, from the one enumeration of
//! [tab memory](../../../docs/spec/exposure.md#tab-memory). This module gives the reasons that the state of the window holds:
//! `shown`, `keep:modified`, `keep:busy`, `kept`, `off`, `undeclared` and `background`; `recent` follows from the time a tab was
//! hidden, and `media`, `media-unknown`, `capture` and `form` are the result of a decision that reads the document regions of the tab
//! ([memory saver](../../../docs/spec/plugins.md#memory-saver)).

use std::collections::BTreeSet;

use serde_json::Value;

use crate::{shell::Model, tab_overlays::cards_of};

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

/// MemorySaver is the state of the memory saver of a window: the surfaces whose views report work in progress through
/// `context.tab.keep("busy", true)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySaver {
    busy: BTreeSet<String>,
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
}
