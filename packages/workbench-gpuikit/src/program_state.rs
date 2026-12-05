//! The program state of a tab, which the window follows on the surface of the tab and reports as the `program` of the tab in
//! `core.grid` ([program state](../../../docs/spec/program-state.md)), and from which the tab overlays that list `apps` match a tab
//! ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).

use serde_json::{Value, json};

use crate::shell::Model;

/// State is whether the program of a tab rests at its prompt, works or waits for the person
/// ([value](../../../docs/spec/program-state.md#value)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Working,
    Blocked,
}

impl State {
    /// name returns the value of the member `state`.
    pub fn name(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Working => "working",
            State::Blocked => "blocked",
        }
    }
}

/// ProgramState is the program state of a tab ([value](../../../docs/spec/program-state.md#value)): its state, the process id of the
/// foreground program of the tab or None when the tab runs no program, and the name of the program that the plugin recognizes in
/// the tab or None when it names none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramState {
    pub state: State,
    pub pid: Option<u64>,
    pub app: Option<String>,
}

impl ProgramState {
    /// value returns the program state as `core.grid` reports it, `{state, pid, app}`.
    pub fn value(&self) -> Value {
        json!({"state": self.state.name(), "pid": self.pid, "app": self.app})
    }
}

impl Model {
    /// program returns the program state of the tab id, or None while the tab has none.
    pub fn program(&self, id: &str) -> Option<&ProgramState> {
        self.programs.get(id)
    }

    /// take_program takes program, the new program state of the tab id or None when it ended, and then stores in each tab of the
    /// active space of the shown project the overlays that the tab is offered and does not store yet, after those that it stores, so
    /// an overlay that matched a tab stays an overlay of it while the tab exists; a tab that no overlay matched stores no member
    /// `overlays` ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    pub fn take_program(&mut self, id: &str, program: Option<ProgramState>) {
        match program {
            Some(program) => self.programs.insert(id.to_string(), program),
            None => self.programs.remove(id),
        };
        let Some(record) = self.opened().map(|project| &project.record) else {
            return;
        };
        let mut offered = Vec::new();
        for tab in crate::tab_overlays::active_tabs(record) {
            let Some(tab_id) = tab["id"].as_str() else {
                continue;
            };
            let names = self.tab_overlays(tab);
            let stored = tab["overlays"].as_array();
            let has = |name: &String| stored.is_some_and(|stored| stored.contains(&json!(name)));
            if names.iter().any(|name| !has(name)) {
                offered.push((tab_id.to_string(), names));
            }
        }
        if offered.is_empty() {
            return;
        }
        let shown = self.shown.clone();
        let Some(project) = self
            .projects
            .iter_mut()
            .find(|project| Some(&project.id) == shown.as_ref())
        else {
            return;
        };
        for tab in crate::tab_overlays::active_tabs_mut(&mut project.record) {
            let Some((_, names)) = offered.iter().find(|(id, _)| tab["id"] == id.as_str()) else {
                continue;
            };
            // default: a tab without the member `overlays` stores no overlay yet.
            let mut stored: Vec<Value> = tab["overlays"].as_array().cloned().unwrap_or_default();
            for name in names {
                if !stored.contains(&json!(name)) {
                    stored.push(json!(name));
                }
            }
            tab["overlays"] = Value::Array(stored);
        }
    }
}
