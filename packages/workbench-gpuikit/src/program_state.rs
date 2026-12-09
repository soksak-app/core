//! The program state of a tab, which the window follows on the surface of the tab and reports as the `program` of the tab in
//! `core.grid` ([program state](../../../docs/spec/program-state.md)), and from which the tab overlays that list `apps` match a tab
//! ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).

use std::collections::HashSet;

use serde::Serialize;
use serde_json::{Value, json, ser::Formatter};

use crate::{layout::spaces::space_tabs, shell::Model};

/// STATES are the program states from the first to the last ([value](../../../docs/spec/program-state.md#value)).
const STATES: [State; 3] = [State::Idle, State::Working, State::Blocked];

/// LARGEST_PID is 2^53, the largest whole number that a JSON number of the page holds exactly, which is the largest process id that a
/// value gives.
const LARGEST_PID: f64 = 9_007_199_254_740_992.0;

/// APP_MAX is the longest app of a value in characters, Unicode scalar values ([value](../../../docs/spec/program-state.md#value)).
pub const APP_MAX: usize = 64;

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

/// value_text returns the JSON text of value in the form of the value text
/// ([form of the value text](../../../docs/spec/program-state.md#form-of-the-value-text)): the members of each object in code point
/// order of their names at every level, since the order of `str` that `sort_all_objects` follows is the byte order of UTF-8, which is
/// code point order; each number as JavaScript writes the double that it denotes, which `JsNumbers` writes; and each text with only
/// the quotation mark, the reverse solidus and the control characters escaped, as serde_json escapes a text.
pub fn value_text(value: &Value) -> Result<String, String> {
    let mut ordered = value.clone();
    ordered.sort_all_objects();
    let mut text = Vec::new();
    ordered
        .serialize(&mut serde_json::Serializer::with_formatter(
            &mut text, JsNumbers,
        ))
        .map_err(|error| format!("the value text of {ordered} cannot be written: {error}"))?;
    String::from_utf8(text)
        .map_err(|error| format!("the value text of {ordered} is not UTF-8: {error}"))
}

/// page_text returns the JSON text of value as the page writes it with JSON.stringify: the members in their order, with no space,
/// and each number as JsNumbers writes it, so the texts that the workbench hands the host are those of the page
/// ([relay](../../../docs/spec/exposure.md#relay)).
pub fn page_text(value: &Value) -> String {
    let mut text = Vec::new();
    // silent: a value of serde_json writes to a buffer of memory without an error, and every text that it holds is UTF-8.
    let _ = value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut text, JsNumbers,
    ));
    String::from_utf8_lossy(&text).into_owned()
}

/// JsNumbers is the formatter of serde_json that writes each number as the shortest decimal of the double that it denotes in the
/// form of JavaScript, which ryu-js writes; serde_json writes 2.0 as `2.0`, -0 as `-0.0` and a whole number of 64 bits
/// exactly.
struct JsNumbers;

impl JsNumbers {
    fn number<W: ?Sized + std::io::Write>(writer: &mut W, number: f64) -> std::io::Result<()> {
        writer.write_all(ryu_js::Buffer::new().format(number).as_bytes())
    }
}

impl Formatter for JsNumbers {
    fn write_i64<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        value: i64,
    ) -> std::io::Result<()> {
        Self::number(writer, value as f64)
    }

    fn write_u64<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        value: u64,
    ) -> std::io::Result<()> {
        Self::number(writer, value as f64)
    }

    fn write_f64<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        value: f64,
    ) -> std::io::Result<()> {
        Self::number(writer, value)
    }
}

/// program_value checks value, a program state value that a status of a surface or the event `program.state` of a background
/// session reports ([value](../../../docs/spec/program-state.md#value)): an object whose only members are `state`, one of the
/// program states, `pid`, a positive whole number or null, and `app`, a text of 1 to 64 characters or null, gives its program state,
/// and null gives None. Any other value fails with the text of the problem that follows the source of the error, which holds the
/// value text of the value.
pub fn program_value(value: &Value) -> Result<Option<ProgramState>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let read = || {
        let object = value.as_object().filter(|object| object.len() == 3)?;
        let state = object.get("state")?.as_str()?;
        let state = STATES.into_iter().find(|known| known.name() == state)?;
        let pid = match object.get("pid")? {
            Value::Null => None,
            // A whole number written with a fraction part, such as 5.0, is the number that the JSON text means.
            Value::Number(number) => Some(
                number
                    .as_f64()
                    .filter(|pid| pid.fract() == 0.0 && (1.0..=LARGEST_PID).contains(pid))
                    .map(|pid| pid as u64)?,
            ),
            _ => return None,
        };
        let app = match object.get("app")? {
            Value::Null => None,
            Value::String(app) if (1..=APP_MAX).contains(&app.chars().count()) => Some(app.clone()),
            _ => return None,
        };
        Some(ProgramState { state, pid, app })
    };
    if let Some(state) = read() {
        return Ok(Some(state));
    }
    let states: Vec<&str> = STATES.iter().map(|state| state.name()).collect();
    let text = value_text(value)?;
    Err(format!(
        "program value {text} is not null or an object with only the members state, pid and app, where state is one of {}, pid is a positive integer or null and app is a text of 1 to {APP_MAX} characters or null",
        states.join(", ")
    ))
}

impl Model {
    /// program returns the program state of the tab id, or None while the tab has none: the value of the program status of its
    /// surface, else the value of its background session
    /// ([background sessions](../../../docs/spec/program-state.md#background-sessions)).
    pub fn program(&self, id: &str) -> Option<&ProgramState> {
        self.programs
            .get(id)
            .or_else(|| self.background_programs.get(id))
    }

    /// program_status takes value, the value that the watch of the program status of the surface of the tab delivered: a valid value
    /// becomes the program state of the tab from its surface and withdraws the error of the tab, and a refused value gives the tab no
    /// program state from its surface and shows `<plugin> exposes <status> on tab <tab>: <problem>` with the source
    /// `program <tab>`. A tab that no space of the projects of the window holds, or whose loaded plugin declares another program
    /// status or none, has no follow of the status `status`, so a value for it crossed the end of its follow: the window drops it and
    /// records `workbench.status.late` ([following](../../../docs/spec/program-state.md#following)).
    pub fn program_status(&mut self, tab: &str, status: &str, value: &Value) {
        let Some((plugin, status)) = self
            .program_source(tab)
            .filter(|(_, followed)| followed == status)
        else {
            self.status_late(tab, status);
            return;
        };
        let program = match program_value(value) {
            Ok(program) => {
                self.show_program_error(tab, None);
                program
            }
            Err(problem) => {
                self.show_program_error(
                    tab,
                    Some(format!("{plugin} exposes {status} on tab {tab}: {problem}")),
                );
                None
            }
        };
        self.take_program(tab, program);
    }

    /// program_event takes value, the member `program` of the event `program.state` that the sidecar sidecar sent for the background
    /// session of the tab, null for an event without it: a valid value becomes the program state of the tab from its background
    /// session and withdraws the error of the tab, and a refused value gives the tab no program state from the session and shows
    /// `<sidecar> reports program.state on tab <tab>: <problem>` with the source `program <tab>`
    /// ([background sessions](../../../docs/spec/program-state.md#background-sessions)).
    pub fn program_event(&mut self, tab: &str, sidecar: &str, value: &Value) {
        let program = match program_value(value) {
            Ok(program) => {
                self.show_program_error(tab, None);
                program
            }
            Err(problem) => {
                self.show_program_error(
                    tab,
                    Some(format!(
                        "{sidecar} reports program.state on tab {tab}: {problem}"
                    )),
                );
                None
            }
        };
        match program {
            Some(program) => self.background_programs.insert(tab.to_string(), program),
            None => self.background_programs.remove(tab),
        };
        self.store_offered_overlays();
    }

    /// program_end ends the program state of the background session of the tab, which ended because the surface of the tab mounted
    /// or the tab left the window, and withdraws the error of its value
    /// ([background sessions](../../../docs/spec/program-state.md#background-sessions)).
    pub fn program_end(&mut self, tab: &str) {
        if self.background_programs.remove(tab).is_some() {
            self.store_offered_overlays();
        }
        self.show_program_error(tab, None);
    }

    /// forget_left_programs ends the program state of each tab that left every space of the projects of the window and withdraws
    /// the error of its value ([value](../../../docs/spec/program-state.md#value)).
    pub fn forget_left_programs(&mut self) {
        let held: HashSet<String> = self
            .held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str().map(str::to_string))
            .collect();
        self.programs.retain(|tab, _| held.contains(tab));
        self.background_programs.retain(|tab, _| held.contains(tab));
        self.withdraw(|failure| {
            failure
                .place
                .strip_prefix("program ")
                .is_some_and(|tab| !held.contains(tab))
        });
    }

    /// tab_read runs `core.tab.read {tab}`, which reads the visible rows of the screen of the background session of the tab: a tab
    /// that no layout of the window holds is refused with `core.tab.read: tab <tab> is not open`, and a tab without a background
    /// session with `core.tab.read: tab <tab> has no background session`
    /// ([background sessions](../../../docs/spec/plugins.md#background-sessions)). The gpuikit window opens no background session,
    /// so it mounts the surface of every tab and each tab of the window has none.
    pub fn tab_read(&self, tab: &str) -> Result<Value, String> {
        if !self.held_tabs().iter().any(|held| held["id"] == tab) {
            return Err(format!("core.tab.read: tab {tab} is not open"));
        }
        Err(format!(
            "core.tab.read: tab {tab} has no background session"
        ))
    }

    /// held_tabs returns the stored tabs of every space of the projects of the window, the tab of a layer among them in its home card
    /// ([layers](crate::layers)).
    pub(crate) fn held_tabs(&self) -> Vec<Value> {
        self.open
            .iter()
            .filter_map(|id| self.project(id))
            // silent: a project whose stored layout the window cannot read shows no tab, so it holds no tab.
            .filter_map(|project| space_tabs(&project.record).ok())
            .flatten()
            .collect()
    }

    /// program_source returns the plugin of the tab and the program status that it declares, or None for a tab that no space of the
    /// projects of the window holds or whose loaded plugin declares no program status.
    fn program_source(&self, tab: &str) -> Option<(String, String)> {
        let held = self.held_tabs();
        let plugin = held.iter().find(|held| held["id"] == tab)?["plugin"].as_str()?;
        let status = self
            .plugins
            .iter()
            .find(|loaded| loaded.id == plugin)?
            .program
            .clone()?;
        Some((plugin.to_string(), status))
    }

    /// show_program_error shows text, the error of the program value of the tab, with the source `program <tab>` in place of an
    /// earlier one, keeps an error of the same text as it is shown, and withdraws the error for None.
    fn show_program_error(&mut self, tab: &str, text: Option<String>) {
        let place = format!("program {tab}");
        if let Some(text) = &text
            && self
                .failures
                .iter()
                .any(|failure| failure.place == place && failure.text == *text)
        {
            return;
        }
        self.withdraw(|failure| failure.place == place);
        if let Some(text) = text {
            self.fail(&place, text);
        }
    }

    /// take_program takes program, the new program state of the tab id from its surface or None when it ended, and then stores the
    /// overlays that the tabs are offered (store_offered_overlays).
    pub fn take_program(&mut self, id: &str, program: Option<ProgramState>) {
        match program {
            Some(program) => self.programs.insert(id.to_string(), program),
            None => self.programs.remove(id),
        };
        self.store_offered_overlays();
    }

    /// store_offered_overlays stores in each tab of the active space of the shown project the overlays that the tab is offered and
    /// does not store yet, after those that it stores, so an overlay that matched a tab stays an overlay of it while the tab exists;
    /// a tab that no overlay matched stores no member `overlays` ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    fn store_offered_overlays(&mut self) {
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
