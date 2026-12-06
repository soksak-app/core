//! The debug view of a window ([debug view](../../../docs/spec/debug.md)): opening records the statuses of the window into `logs/`
//! through `debugRecord` and lists the files of `logs/` through `debugFiles`; the view shows a file that `debugRead` answers and saves
//! a file through `debugSave`. The status `core.debug` reports the view.

use base64::Engine;
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{components_debug::DebugImage, shell::Model};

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
    Image(DebugImage),
}

/// Viewing is the file that the view shows: its path, its size, whether its start was left out, and its content.
#[derive(Clone, Debug, PartialEq)]
pub struct Viewing {
    pub path: String,
    pub size: u64,
    pub truncated: bool,
    pub content: Content,
}

/// DebugOperation is the running or last save of the view: its action, the file that it saves and its state.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DebugOperation {
    pub action: &'static str,
    pub path: Option<String>,
    pub state: &'static str,
}

/// DebugView is the debug view of a window: whether it is open, the state file and the captures that its opening recorded, the listed
/// files, the shown file and whether the pane shows its end in the next frame, the scroll position of the pane, the save operation and
/// the error of the last failed step or operation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebugView {
    pub open: bool,
    pub recorded: Option<String>,
    pub captures: Vec<String>,
    pub listed: Listed,
    pub viewing: Option<Viewing>,
    pub tail: bool,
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

    /// debug_saving starts the operation action of the file path.
    pub fn debug_saving(&mut self, action: &'static str, path: &str) {
        self.debug.operation = Some(DebugOperation {
            action,
            path: Some(path.to_string()),
            state: "running",
        });
        self.debug.error = None;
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
                Content::Text(text) => ("text", text.encode_utf16().count()),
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
            "timeline": null,
            "state": null,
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
            Content::Image(DebugImage::png(bytes))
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
    let locale = sys_locale::get_locale().unwrap_or_else(|| "C".to_string());
    let zone =
        TimeZone::try_system().map_err(|error| format!("the time zone of the system: {error}"))?;
    Ok((locale, zone))
}
