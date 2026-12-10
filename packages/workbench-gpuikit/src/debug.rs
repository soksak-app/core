//! The debug view of a window ([debug view](../../../docs/spec/debug.md)): opening records the statuses of the window into `logs/`
//! through `debugRecord` and lists the files of `logs/` through `debugFiles`; the view shows a file that `debugRead` answers and saves
//! a file through `debugSave`, and shows a state file as a tree, which it compares with another state file. The status `core.debug`
//! reports the view.

use std::sync::LazyLock;

use base64::Engine;
use jiff::{Timestamp, tz::TimeZone};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{components_debug::ShownImage, debug_timeline::Timeline, shell::Model};

/// CLOSED is the error of a command of the view while the view is closed.
pub const CLOSED: &str = "the debug view is not open";

/// PNG_ADDRESS starts the data address of a PNG file that `debugRead` answers.
const PNG_ADDRESS: &str = "data:image/png;base64,";

/// DebugEntry is a file of `logs/` as `debugFiles` answers it: its path relative to the configuration folder, its size in bytes and
/// its modification time in milliseconds since the epoch.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DebugEntry {
    pub path: String,
    pub size: u64,
    pub modified: i64,
}

/// Listed is the list of the view: the files newest first and the facts that the row of each file shows, its size and its local
/// modification time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub entries: Vec<DebugEntry>,
    pub facts: Vec<String>,
}

/// Content is the content of a shown file: the text of a text file or the image of a PNG file.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Text(String),
    Image(ShownImage),
}

/// Viewing is the file that the view shows: its path, its size, whether its start was left out, and its content.
#[derive(Clone, Debug, PartialEq)]
pub struct Viewing {
    pub path: String,
    pub size: u64,
    pub truncated: bool,
    pub content: Content,
}

/// STATE_HOSTS are the hosts that a state file names: the application names of the framework adapters
/// ([hosts](../../../docs/spec/hosts.md)).
const STATE_HOSTS: [&str; 4] = ["wailsv3", "tauriv2", "mygo", "gpuikit"];

/// VERSION_MEMBERS are the members of `versions` of a state file: the core version, the version of the operating system and the
/// installed plugins.
const VERSION_MEMBERS: [&str; 3] = ["core", "os", "installed"];

/// STATE_FILE matches the path of a state file of the list, `logs/state-<time>.json`.
static STATE_FILE: LazyLock<Regex> =
    // invariant: a constant pattern, which the tests of this module compile.
    LazyLock::new(|| {
        Regex::new(r"^logs/state-[^/]+\.json$").expect("the pattern of a state file")
    });

/// IDENTIFIER matches a key that a path of a comparison joins with `.`.
static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| {
    // invariant: a constant pattern, which the tests of this module compile.
    Regex::new(r"^[A-Za-z_][A-Za-z0-9_-]*$").expect("the pattern of an identifier")
});

/// State is a parsed state file, whose members keep the order of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct State(Map<String, Value>);

/// Difference is a path whose value differs between the shown state file and the other one: the JSON text of the value in each file,
/// or None in a file that lacks the path.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    pub path: String,
    pub a: Option<String>,
    pub b: Option<String>,
}

impl Difference {
    /// line returns the line of the difference, `path: <value in the shown file> -> <value in the other file>` with (none) for a
    /// value that a file lacks.
    pub fn line(&self) -> String {
        // default: a value that a file lacks shows as (none).
        let value = |text: &Option<String>| text.clone().unwrap_or_else(|| "(없음)".to_string());
        format!("{}: {} -> {}", self.path, value(&self.a), value(&self.b))
    }
}

/// StateShown is the state file that the view shows: its path, its state, its tree lines, and the state file that it is compared
/// with and their differences.
#[derive(Clone, Debug, PartialEq)]
pub struct StateShown {
    pub path: String,
    pub state: State,
    pub lines: Vec<String>,
    pub with: Option<String>,
    pub differences: Vec<Difference>,
}

/// DebugOperation is the running or last save of the view: its action, the file that it saves, its state, and for a save of the logs
/// folder whose place the person chose, the written and the listed bytes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DebugOperation {
    pub action: &'static str,
    pub path: Option<String>,
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

/// DebugView is the debug view of a window: whether it is open, the state file and the captures that its opening recorded, the listed
/// files, the shown file and whether the pane shows its end in the next frame, the shown timeline and the count of the timelines it
/// showed, whether the host was told that the view follows the event files, the shown state file, the scroll position of the pane, the
/// save operation and the error of the last failed step or operation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebugView {
    pub open: bool,
    pub recorded: Option<String>,
    pub captures: Vec<String>,
    pub listed: Listed,
    pub viewing: Option<Viewing>,
    pub tail: bool,
    pub timeline: Option<Timeline>,
    pub tokens: u64,
    pub told: bool,
    pub state: Option<StateShown>,
    pub scroll: f32,
    pub operation: Option<DebugOperation>,
    pub error: Option<String>,
}

impl Model {
    /// debug_opening opens the debug view as a new opening: the other screens close and the record and the list of an earlier
    /// opening end. It returns false when the view is open already, which then records nothing.
    pub fn debug_opening(&mut self) -> bool {
        if self.debug.open {
            return false;
        }
        self.settings.open = false;
        self.settings.front = false;
        self.debug = DebugView {
            open: true,
            told: self.debug.told,
            ..DebugView::default()
        };
        true
    }

    /// debug_opened takes the answers of the record and of the list of an opening; the failure of a step is the error of the view,
    /// which the error display shows.
    pub fn debug_opened(
        &mut self,
        recorded: Result<(String, Vec<String>), String>,
        listed: Result<Listed, String>,
    ) {
        match recorded {
            Ok((path, captures)) => {
                self.debug.recorded = Some(path);
                self.debug.captures = captures;
            }
            Err(error) => self.debug_step_failed("record", error),
        }
        match listed {
            Ok(listed) => self.debug.listed = listed,
            Err(error) => self.debug_step_failed("list", error),
        }
    }

    /// debug_step_failed keeps the failure of the step step of an opening as the error of the view and shows it.
    fn debug_step_failed(&mut self, step: &str, error: String) {
        let text = format!("{step}: {error}");
        self.debug.error = Some(text.clone());
        self.fail("debug", text);
    }

    /// debug_close closes the view, which keeps the record of its opening and its last operation.
    pub fn debug_close(&mut self) {
        self.debug.open = false;
        self.debug.viewing = None;
        self.debug.timeline = None;
        self.debug.state = None;
        self.debug.tail = false;
    }

    /// debug_shown fails while the view is closed.
    pub fn debug_shown(&self) -> Result<(), String> {
        match self.debug.open {
            true => Ok(()),
            false => Err(CLOSED.to_string()),
        }
    }

    /// debug_list shows the list of the view again.
    pub fn debug_list(&mut self) -> Result<(), String> {
        self.debug_shown()?;
        self.debug.viewing = None;
        self.debug.timeline = None;
        self.debug.state = None;
        self.debug.tail = false;
        Ok(())
    }

    /// debug_viewed takes the answer of `debugRead`: the view shows the file, a text from its end, or keeps what it showed and fails
    /// with the error of the read.
    pub fn debug_viewed(&mut self, read: Result<Viewing, String>) -> Result<(), String> {
        match read {
            Ok(viewing) => {
                self.debug.tail = matches!(viewing.content, Content::Text(_));
                self.debug.viewing = Some(viewing);
                self.debug.timeline = None;
                self.debug.state = None;
                self.debug.error = None;
                Ok(())
            }
            Err(error) => {
                let text = format!("view: {error}");
                self.debug.error = Some(text.clone());
                Err(text)
            }
        }
    }

    /// debug_failed keeps error of the step step as the error of the view and returns it as the error of the command.
    fn debug_failed(&mut self, step: &str, error: String) -> String {
        let text = format!("{step}: {error}");
        self.debug.error = Some(text.clone());
        text
    }

    /// debug_state_files returns the state files of the list, in path order.
    pub fn debug_state_files(&self) -> Vec<String> {
        state_files(&self.debug.listed.entries)
    }

    /// debug_listed_state fails with the step step unless path is a state file of the list.
    fn debug_listed_state(&mut self, step: &str, path: &str) -> Result<(), String> {
        match self.debug_state_files().iter().any(|file| file == path) {
            true => Ok(()),
            false => {
                Err(self.debug_failed(step, format!("{path} is not a state file of the list")))
            }
        }
    }

    /// debug_state starts `core.debug.state {path}`, which the view refuses while it is closed or for a path that is not a state file
    /// of the list.
    pub fn debug_state(&mut self, path: &str) -> Result<(), String> {
        self.debug_shown()?;
        self.debug.error = None;
        self.debug_listed_state("state", path)
    }

    /// debug_state_read takes the read state file path: the view shows its tree in place of what it showed, or keeps what it showed
    /// and fails with the error of the read.
    pub fn debug_state_read(
        &mut self,
        path: String,
        read: Result<State, String>,
    ) -> Result<(), String> {
        let state = read.map_err(|error| self.debug_failed("state", error))?;
        let lines = state_lines(&state);
        self.debug.state = Some(StateShown {
            path,
            state,
            lines,
            with: None,
            differences: Vec::new(),
        });
        self.debug.viewing = None;
        self.debug.timeline = None;
        self.debug.tail = false;
        Ok(())
    }

    /// debug_compare starts `core.debug.state.compare {with}` and returns the state file to read, or None when an empty with ends
    /// the comparison. The view refuses it while it is closed or shows no state file, and refuses the shown file and a path that is
    /// not a state file of the list.
    pub fn debug_compare(&mut self, with: &str) -> Result<Option<String>, String> {
        self.debug_shown()?;
        let Some(shown) = self.debug.state.as_ref() else {
            return Err("the debug state is not shown".to_string());
        };
        let shown = shown.path.clone();
        self.debug.error = None;
        if with.is_empty() {
            if let Some(state) = self.debug.state.as_mut() {
                state.with = None;
                state.differences = Vec::new();
            }
            return Ok(None);
        }
        if with == shown {
            return Err(self.debug_failed("compare", format!("{with} is the shown state file")));
        }
        self.debug_listed_state("compare", with)?;
        Ok(Some(with.to_string()))
    }

    /// debug_compared takes the read state file with and lists the differences of the shown state file with it, or fails with the
    /// error of the read and keeps the comparison that the view showed.
    pub fn debug_compared(
        &mut self,
        with: String,
        read: Result<State, String>,
    ) -> Result<(), String> {
        let other = read.map_err(|error| self.debug_failed("compare", error))?;
        // A state file that the list replaced while the read ran has no comparison to show.
        if let Some(state) = self.debug.state.as_mut() {
            state.differences = compare_states(&state.state, &other);
            state.with = Some(with);
        }
        Ok(())
    }

    /// debug_saving starts the operation action of the file path, which a save of the logs folder knows only when the person chose
    /// its place.
    pub fn debug_saving(&mut self, action: &'static str, path: Option<&str>) {
        self.debug.operation = Some(DebugOperation {
            action,
            path: path.map(str::to_string),
            state: "running",
            written: None,
            total: None,
        });
        self.debug.error = None;
    }

    /// debug_save_all starts a save of the logs folder, which the view refuses while another runs.
    pub fn debug_save_all(&mut self) -> Result<(), String> {
        self.debug_shown()?;
        if let Some(running) = self
            .debug
            .operation
            .as_ref()
            .filter(|operation| operation.action == "save-all" && operation.state == "running")
        {
            // default: a save whose path is not chosen yet waits on the open save panel.
            let place = running.path.as_deref().unwrap_or("the save panel is open");
            let refused = format!("debug: a save of the logs folder is running: {place}");
            self.debug.error = Some(format!("save-all: {refused}"));
            return Err(refused);
        }
        self.debug_saving("save-all", None);
        Ok(())
    }

    /// debug_save_all_started takes the answer of `debugSaveAll`, which it returns: `{saved: null}` of a cancelled save panel ends the
    /// save, and `{saved, total}` starts the write of the host, which its events count and end.
    pub fn debug_save_all_started(
        &mut self,
        started: Result<Value, String>,
    ) -> Result<Value, String> {
        let started = self.debug_saved(started)?;
        let Some(saved) = started["saved"].as_str() else {
            return match started["saved"] {
                Value::Null => Ok(started),
                _ => Err(format!("debugSaveAll answered {started}, which is no save")),
            };
        };
        let total = started["total"]
            .as_u64()
            .ok_or_else(|| format!("debugSaveAll answered {started}, which is no save"))?;
        self.debug.operation = Some(DebugOperation {
            action: "save-all",
            path: Some(saved.to_string()),
            state: "running",
            written: Some(0),
            total: Some(total),
        });
        Ok(started)
    }

    /// debug_save_event takes the host event name of a save of the logs folder: `debug-save-progress {saved, written, total}` counts
    /// the written bytes, and `debug-save-done {saved, error}` ends the save, whose failure is the error of the view. A payload of
    /// another form fails with the event.
    pub fn debug_save_event(&mut self, name: &str, payload: &Value) -> Result<(), String> {
        let saved = payload["saved"].as_str().map(str::to_string);
        match name {
            "debug-save-progress" => {
                let (Some(saved), Some(written), Some(total)) = (
                    saved,
                    payload["written"].as_u64(),
                    payload["total"].as_u64(),
                ) else {
                    return Err(format!(
                        "{name} carries {payload}, which is no progress of a save"
                    ));
                };
                self.debug.operation = Some(DebugOperation {
                    action: "save-all",
                    path: Some(saved),
                    state: "running",
                    written: Some(written),
                    total: Some(total),
                });
            }
            _ => {
                let (Some(saved), Some(error)) = (
                    saved,
                    match &payload["error"] {
                        Value::Null => Some(None),
                        Value::String(error) => Some(Some(error.clone())),
                        _ => None,
                    },
                ) else {
                    return Err(format!(
                        "{name} carries {payload}, which is no end of a save"
                    ));
                };
                // The counts belong to the save of the same file; a window that did not see the start counts none.
                let seen = self
                    .debug
                    .operation
                    .as_ref()
                    .filter(|operation| operation.path.as_deref() == Some(saved.as_str()));
                // default: a save that reported no total has written nothing of nothing.
                let total = seen.and_then(|operation| operation.total).unwrap_or(0);
                // default: a save that reported no count has written nothing.
                let written = seen.and_then(|operation| operation.written).unwrap_or(0);
                let (state, written) = match error {
                    None => ("done", total),
                    Some(_) => ("failed", written),
                };
                self.debug.operation = Some(DebugOperation {
                    action: "save-all",
                    path: Some(saved),
                    state,
                    written: Some(written),
                    total: Some(total),
                });
                if let Some(error) = error {
                    let text = format!("save-all: {error}");
                    self.debug.error = Some(text.clone());
                    self.fail("debug", text);
                }
            }
        }
        Ok(())
    }

    /// debug_writing returns the written and the listed bytes of a save of the logs folder whose write runs.
    pub fn debug_writing(&self) -> Option<(u64, u64)> {
        self.debug
            .operation
            .as_ref()
            .filter(|operation| operation.action == "save-all" && operation.state == "running")
            .and_then(|operation| Some((operation.written?, operation.total?)))
    }

    /// debug_saved ends the running operation with the answer of its host call, which it returns, or fails with the error of the call.
    pub fn debug_saved(&mut self, saved: Result<Value, String>) -> Result<Value, String> {
        let Some(operation) = self.debug.operation.as_mut() else {
            return Err("a save of the debug view ended without its operation".to_string());
        };
        match saved {
            Ok(saved) => {
                operation.state = "done";
                Ok(saved)
            }
            Err(error) => {
                operation.state = "failed";
                let text = format!("{}: {error}", operation.action);
                self.debug.error = Some(text.clone());
                Err(text)
            }
        }
    }

    /// debug_status returns the value of the status `core.debug`
    /// ([status](../../../docs/spec/debug.md#status)).
    pub fn debug_status(&self) -> Value {
        let debug = &self.debug;
        let viewing = debug.viewing.as_ref().map(|viewing| {
            let (kind, length) = match &viewing.content {
                Content::Text(text) => ("text", text.chars().count()),
                Content::Image(_) => ("image", 0),
            };
            json!({"path": viewing.path, "size": viewing.size, "truncated": viewing.truncated, "kind": kind,
                "length": length, "loaded": true})
        });
        json!({
            "open": debug.open,
            "recorded": debug.recorded,
            "captures": debug.captures,
            "entries": debug.listed.entries,
            "viewing": viewing,
            "timeline": self.timeline_status(),
            "state": debug.state.as_ref().map(|state| json!({"path": state.path, "lines": state.lines.len(),
                "with": state.with, "differences": state.differences.len()})),
            "scroll": debug.scroll,
            "operation": debug.operation,
            "error": debug.error,
        })
    }
}

/// read_recorded reads the answer of `debugRecord`: the path of the state file and the captures, which a host that writes none leaves
/// out.
pub fn read_recorded(answer: &Value) -> Result<(String, Vec<String>), String> {
    let refused = || format!("debugRecord answered {answer}, which is no record");
    let path = answer["path"].as_str().ok_or_else(refused)?.to_string();
    let captures = match answer.get("captures") {
        None => Vec::new(),
        Some(captures) => serde_json::from_value(captures.clone()).map_err(|_| refused())?,
    };
    Ok((path, captures))
}

/// read_listed reads the answer of `debugFiles`, sorts the files newest first, by the time of modification and then by the path, and
/// writes the facts of each file with the modification time in zone in the form of the language of locale.
pub fn read_listed(answer: Value, locale: &str, zone: &TimeZone) -> Result<Listed, String> {
    let mut entries: Vec<DebugEntry> = serde_json::from_value(answer)
        .map_err(|error| format!("debugFiles answered no list of files: {error}"))?;
    entries.sort_by(|left, right| {
        right
            .modified
            .cmp(&left.modified)
            .then_with(|| left.path.cmp(&right.path))
    });
    let facts = entries
        .iter()
        .map(|entry| {
            time_text(entry.modified, locale, zone)
                .map(|time| format!("{} · {time}", size_text(entry.size)))
        })
        .collect::<Result<_, _>>()?;
    Ok(Listed { entries, facts })
}

/// read_viewing reads the answer of `debugRead`: a text file with its text, or a PNG file with its data address.
pub fn read_viewing(answer: &Value) -> Result<Viewing, String> {
    let refused = || format!("debugRead answered {answer}, which is no file");
    let path = answer["path"].as_str().ok_or_else(refused)?.to_string();
    let size = answer["size"].as_u64().ok_or_else(refused)?;
    let truncated = answer["truncated"].as_bool().ok_or_else(refused)?;
    let content = match answer["kind"].as_str() {
        Some("text") => Content::Text(answer["text"].as_str().ok_or_else(refused)?.to_string()),
        Some("image") => {
            let address = answer["image"].as_str().ok_or_else(refused)?;
            let encoded = address.strip_prefix(PNG_ADDRESS).ok_or_else(|| {
                format!("{path}: the host answered an image without a PNG data address")
            })?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|error| format!("{path}: {error}"))?;
            Content::Image(ShownImage::png(bytes))
        }
        _ => return Err(refused()),
    };
    Ok(Viewing {
        path,
        size,
        truncated,
        content,
    })
}

/// size_text writes a size in bytes below 1 KiB and in kilobytes or megabytes with one decimal above, as the page writes it.
pub fn size_text(size: u64) -> String {
    const KIB: f64 = 1024.;
    match size {
        size if size < 1024 => format!("{size} B"),
        size if size < 1024 * 1024 => format!("{:.1} KB", size as f64 / KIB),
        size => format!("{:.1} MB", size as f64 / KIB / KIB),
    }
}

/// megabytes writes a count of bytes in megabytes with one decimal, as the progress of a save of the logs folder shows it.
pub fn megabytes(size: u64) -> String {
    format!("{:.1}", size as f64 / 1024. / 1024.)
}

/// time_text writes a modification time in milliseconds since the epoch in zone in the form of the language of locale, as a page
/// writes a date: Korean has its own form and any other language has the form of English.
pub fn time_text(modified: i64, locale: &str, zone: &TimeZone) -> Result<String, String> {
    let moment = Timestamp::from_millisecond(modified)
        .map_err(|error| format!("the modification time {modified}: {error}"))?
        .to_zoned_datetime(zone.clone());
    let hour = match moment.hour() % 12 {
        0 => 12,
        hour => hour,
    };
    let afternoon = moment.hour() >= 12;
    let clock = format!("{hour}:{:02}:{:02}", moment.minute(), moment.second());
    // default: a locale without a language part names no language and takes the English form.
    let language = locale.split(['-', '_']).next().unwrap_or_default();
    Ok(match language {
        "ko" => format!(
            "{}. {}. {}. {} {clock}",
            moment.year(),
            moment.month(),
            moment.day(),
            if afternoon { "오후" } else { "오전" }
        ),
        _ => format!(
            "{}/{}/{}, {clock} {}",
            moment.month(),
            moment.day(),
            moment.year(),
            if afternoon { "PM" } else { "AM" }
        ),
    })
}

/// system_time returns the locale and the time zone of the system, with which the list writes the modification times. A process
/// whose environment names no locale (no LC_ALL, LC_MESSAGES or LANG on Linux) runs in the POSIX locale C, whose language is not
/// Korean.
pub fn system_time() -> Result<(String, TimeZone), String> {
    // default: a system that reports no locale has the POSIX locale C.
    let locale = sys_locale::get_locale().unwrap_or_else(|| "C".to_string());
    let zone =
        TimeZone::try_system().map_err(|error| format!("the time zone of the system: {error}"))?;
    Ok((locale, zone))
}

/// state_files returns the state files of entries, `logs/state-<time>.json`, in path order.
pub fn state_files(entries: &[DebugEntry]) -> Vec<String> {
    let mut files: Vec<String> = entries
        .iter()
        .map(|entry| entry.path.clone())
        .filter(|path| STATE_FILE.is_match(path))
        .collect();
    files.sort();
    files
}

/// read_state reads the answer of `debugRead` of the state file path, which must be text.
pub fn read_state(path: &str, answer: &Value) -> Result<State, String> {
    let refused = || format!("debugRead answered {answer}, which is no file");
    match answer["kind"].as_str() {
        Some("text") => parse_state(
            path,
            answer["text"].as_str().ok_or_else(refused)?,
            answer["truncated"].as_bool().ok_or_else(refused)?,
        ),
        Some(kind) => Err(format!("{path}: a state file must be text, found {kind}")),
        None => Err(refused()),
    }
}

/// found returns the text of a member in an error: its JSON text, and `undefined` for a member that the state file lacks.
fn found(value: Option<&Value>) -> String {
    value.map_or_else(|| "undefined".to_string(), Value::to_string)
}

/// parse_state reads the text of the state file file, or fails with an error that names the file and what was found
/// ([state](../../../docs/spec/debug.md#state)).
pub fn parse_state(file: &str, text: &str, truncated: bool) -> Result<State, String> {
    if truncated {
        return Err(format!(
            "{file}: the text was cut at the read limit, so the state cannot be read"
        ));
    }
    let state: Value =
        serde_json::from_str(text).map_err(|error| format!("{file}: not JSON: {error}"))?;
    let Value::Object(state) = state else {
        let start: String = text.chars().take(80).collect();
        return Err(format!("{file}: not a state object: {start}"));
    };
    if !state.get("time").is_some_and(Value::is_string) {
        return Err(format!(
            "{file}: time must be a string, found {}",
            found(state.get("time"))
        ));
    }
    if !state
        .get("host")
        .and_then(Value::as_str)
        .is_some_and(|host| STATE_HOSTS.contains(&host))
    {
        return Err(format!(
            "{file}: host {} is not one of {}",
            found(state.get("host")),
            STATE_HOSTS.join(", ")
        ));
    }
    let Some(versions) = state.get("versions").and_then(Value::as_object) else {
        return Err(format!(
            "{file}: versions must be an object, found {}",
            found(state.get("versions"))
        ));
    };
    if versions.len() != VERSION_MEMBERS.len()
        || !VERSION_MEMBERS
            .iter()
            .all(|name| versions.contains_key(*name))
    {
        return Err(format!(
            "{file}: versions must have exactly the members core, os and installed, found {}",
            Value::from(versions.keys().cloned().collect::<Vec<_>>())
        ));
    }
    // `workbench` is the value that the workbench sent, the array of its status entries, so an object is as valid as an array.
    if !state
        .get("workbench")
        .is_some_and(|workbench| workbench.is_object() || workbench.is_array())
    {
        return Err(format!(
            "{file}: workbench must be an object or an array, found {}",
            found(state.get("workbench"))
        ));
    }
    if !state.get("windows").is_some_and(Value::is_array) {
        return Err(format!(
            "{file}: windows must be an array, found {}",
            found(state.get("windows"))
        ));
    }
    Ok(State(state))
}

/// members returns the members of a container with their keys, `[index]` keys for an array, or None for a value or an empty
/// container, which is one line and one leaf.
fn members(value: &Value) -> Option<(bool, Vec<(String, &Value)>)> {
    match value {
        Value::Object(object) if !object.is_empty() => Some((
            false,
            object
                .iter()
                .map(|(key, member)| (key.clone(), member))
                .collect(),
        )),
        Value::Array(array) if !array.is_empty() => Some((
            true,
            array
                .iter()
                .enumerate()
                .map(|(index, member)| (index.to_string(), member))
                .collect(),
        )),
        _ => None,
    }
}

/// state_lines returns the tree lines of state in file order, indented two spaces by depth: `key: <JSON value>` for a value and for
/// an empty container, `key {n}` or `key [n]` for an object or an array with n members, and `[index]` as the key of an array element.
pub fn state_lines(state: &State) -> Vec<String> {
    fn walk(lines: &mut Vec<String>, value: &Value, key: &str, depth: usize) {
        let indent = "  ".repeat(depth);
        let Some((array, members)) = members(value) else {
            lines.push(format!("{indent}{key}: {value}"));
            return;
        };
        let size = match array {
            true => format!("[{}]", members.len()),
            false => format!("{{{}}}", members.len()),
        };
        lines.push(format!("{indent}{key} {size}"));
        for (name, member) in members {
            let name = match array {
                true => format!("[{name}]"),
                false => name,
            };
            walk(lines, member, &name, depth + 1);
        }
    }
    let mut lines = Vec::new();
    for (key, value) in &state.0 {
        walk(&mut lines, value, key, 0);
    }
    lines
}

/// member_path returns the path of the member name below path: `[index]` for an array element, `.name` for an identifier and
/// `["name"]` for another key.
fn member_path(path: &str, name: &str, array: bool) -> String {
    match (array, IDENTIFIER.is_match(name), path.is_empty()) {
        (true, _, _) => format!("{path}[{name}]"),
        (false, false, _) => format!("{path}[{}]", Value::from(name)),
        (false, true, true) => name.to_string(),
        (false, true, false) => format!("{path}.{name}"),
    }
}

/// leaves returns the paths of the values and the empty containers below value with their JSON texts, in file order.
fn leaves(value: &Value, path: &str, found: &mut Vec<(String, String)>) {
    match members(value) {
        None => found.push((path.to_string(), value.to_string())),
        Some((array, members)) => {
            for (name, member) in members {
                leaves(member, &member_path(path, &name, array), found);
            }
        }
    }
}

/// compare_states returns the paths of first whose value differs from second or that second lacks, in file order, and then the
/// paths that only second has.
pub fn compare_states(first: &State, second: &State) -> Vec<Difference> {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    leaves(&Value::Object(first.0.clone()), "", &mut left);
    leaves(&Value::Object(second.0.clone()), "", &mut right);
    let find = |leaves: &[(String, String)], path: &str| {
        leaves
            .iter()
            .find(|(found, _)| found == path)
            .map(|(_, text)| text.clone())
    };
    let shown = left.iter().filter_map(|(path, text)| {
        let other = find(&right, path);
        (other.as_ref() != Some(text)).then(|| Difference {
            path: path.clone(),
            a: Some(text.clone()),
            b: other,
        })
    });
    let added = right
        .iter()
        .filter(|(path, _)| find(&left, path).is_none())
        .map(|(path, text)| Difference {
            path: path.clone(),
            a: None,
            b: Some(text.clone()),
        });
    shown.chain(added).collect()
}
