//! The notice center of a window ([notifications](../../../docs/spec/notifications.md)): every notice that the window gives enters
//! the center as an entry, each error that the window shows as an error notice of the core and each notice of `core.notices.add` as a
//! notice of its card or its plugin. `core.notices` reports the entries in center order, the progress entries first and then the
//! other entries newest first, and the center keeps its entries in `notices.json` of the application configuration directory through
//! the host call `workspace` ([notice center](../../../docs/spec/notifications.md#notice-center)).

use jiff::{SignedDuration, Timestamp, ZonedDateTime, civil::Date};
use serde_json::{Map, Value, json};

use crate::{
    layout::card_data,
    registry::{INVALID_PARAMS, Refusal},
    shell::Model,
    toasts::notice_line,
};

/// KINDS are the kinds of a notice.
pub const KINDS: [&str; 5] = ["success", "info", "warning", "error", "progress"];

/// TITLE_MAX is the most characters of the title of a notice.
const TITLE_MAX: usize = 120;

/// TEXT_MAX is the most characters of the text of a notice.
const TEXT_MAX: usize = 1024;

/// LABEL_MAX is the most characters of the label of an action.
const LABEL_MAX: usize = 24;

/// ACTIONS_MAX is the most actions of a notice.
const ACTIONS_MAX: usize = 2;

/// KEPT is how long the center keeps an entry of a kind other than `error` after its `at`.
const KEPT: SignedDuration = SignedDuration::from_hours(7 * 24);

/// FILE is the file of the configuration directory that keeps the entries.
pub const FILE: &str = "notices.json";

/// ORDER is the order of the host calls of the store of the center, so a write follows the read and each write follows the one
/// before it.
pub const ORDER: &str = "notices";

/// NOTICE_COMMANDS are the commands of the center that the model runs and that refuse their invalid params with -32602.
pub const NOTICE_COMMANDS: [&str; 9] = [
    "core.notices.add",
    "core.notices.filter",
    "core.notices.progress",
    "core.notices.done",
    "core.notices.read",
    "core.notices.read-all",
    "core.notices.clear",
    "core.notices.clear-all",
    "core.notices.show",
];

/// Clock is the source of the time of the window, the local time of the system or the time that a test gives. A source is no part
/// of what a window shows, so every two sources are equal.
#[derive(Clone, Copy)]
pub struct Clock(pub fn() -> ZonedDateTime);

impl PartialEq for Clock {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Clock")
    }
}

/// system_clock returns the time of the system in its time zone.
pub fn system_clock() -> ZonedDateTime {
    ZonedDateTime::now()
}

/// Notice is an entry of the center with the fields of a notice
/// ([notices](../../../docs/spec/notifications.md#notices)): `progress` is set only for the kind `progress`, where None is a progress
/// of unknown amount, and `at` is the ISO 8601 time of its latest occurrence with its offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub source: Value,
    pub actions: Vec<Value>,
    pub progress: Option<f64>,
    pub at: String,
    pub count: u64,
    pub read: bool,
}

impl Notice {
    /// value returns the notice as `core.notices` reports it and `notices.json` keeps it.
    pub fn value(&self) -> Value {
        let mut value = json!({
            "id": self.id, "kind": self.kind, "title": self.title, "text": self.text, "source": self.source,
            "actions": self.actions, "at": self.at, "count": self.count, "read": self.read,
        });
        if self.kind == "progress" {
            value["progress"] = json!(self.progress);
        }
        value
    }

    /// read reads an entry of `notices.json` in its current form and refuses any other form with what it found.
    pub fn read(value: &Value) -> Result<Self, String> {
        let fields = value
            .as_object()
            .ok_or_else(|| format!("an entry is {value}, not an object"))?;
        let text_of = |key: &str| {
            fields
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("an entry has the {key} {}", show(fields.get(key))))
        };
        let id = text_of("id")?;
        let kind = text_of("kind")?;
        let entry = |error: String| format!("the entry {id}: {error}");
        check_kind(&kind).map_err(entry)?;
        let title = text_of("title")?;
        check_text("title", &title, 1, TITLE_MAX).map_err(entry)?;
        let text = text_of("text")?;
        check_text("text", &text, 0, TEXT_MAX).map_err(entry)?;
        // default: a stored notice without source has the source null.
        let source = fields.get("source").cloned().unwrap_or(Value::Null);
        check_source(&source).map_err(entry)?;
        let actions = match fields.get("actions") {
            Some(Value::Array(actions)) if actions.len() <= ACTIONS_MAX => actions.clone(),
            other => return Err(entry(format!("the actions are {}", show(other)))),
        };
        for action in &actions {
            check_action_form(action).map_err(entry)?;
        }
        let progress = match (kind.as_str(), fields.get("progress")) {
            ("progress", Some(Value::Null)) => None,
            ("progress", Some(progress)) => Some(check_progress(progress).map_err(entry)?),
            (_, None) => None,
            (_, Some(progress)) => {
                return Err(entry(format!("a {kind} entry has the progress {progress}")));
            }
        };
        let at = text_of("at")?;
        at.parse::<Timestamp>()
            .map_err(|error| entry(format!("the at {at:?} is no ISO 8601 time: {error}")))?;
        let count = fields
            .get("count")
            .and_then(Value::as_u64)
            .filter(|count| *count >= 1)
            .ok_or_else(|| entry(format!("the count is {}", show(fields.get("count")))))?;
        let read = fields
            .get("read")
            .and_then(Value::as_bool)
            .ok_or_else(|| entry(format!("the read is {}", show(fields.get("read")))))?;
        Ok(Self {
            id,
            kind,
            title,
            text,
            source,
            actions,
            progress,
            at,
            count,
            read,
        })
    }

    /// instant returns the instant of `at`, which the notice checked when it was made or read.
    fn instant(&self) -> Timestamp {
        match self.at.parse() {
            Ok(instant) => instant,
            Err(error) => panic!("the notice {} holds the at {}: {error}", self.id, self.at),
        }
    }

    /// group returns the group of the center that holds the entry at the time now: `progress` for a progress entry, and else
    /// `today`, `yesterday` or the day of its `at` as YYYY-MM-DD in the time zone of now.
    pub fn group(&self, now: &ZonedDateTime) -> String {
        if self.kind == "progress" {
            return "progress".to_string();
        }
        let day = self
            .instant()
            .to_zoned_datetime(now.time_zone().clone())
            .date();
        let today = now.date();
        match day {
            day if day == today => "today".to_string(),
            // silent: the day before the earliest day has no yesterday, so no day matches it.
            day if Some(day) == today.yesterday().ok() => "yesterday".to_string(),
            day => day.to_string(),
        }
    }

    /// time returns the time of its `at` as HH:MM in the time zone of now, which the side column of its entry shows.
    pub fn time(&self, now: &ZonedDateTime) -> String {
        let at = self.instant().to_zoned_datetime(now.time_zone().clone());
        format!("{:02}:{:02}", at.hour(), at.minute())
    }

    /// expired returns whether the center no longer keeps the entry at the time now: an entry of a kind other than `error` 7 days
    /// after its `at`.
    fn expired(&self, now: &ZonedDateTime) -> bool {
        self.kind != "error" && now.timestamp().duration_since(self.instant()) >= KEPT
    }
}

/// show returns the text of a member of an entry for an error: the JSON of the value, or `absent`.
fn show(value: Option<&Value>) -> String {
    value.map_or_else(|| "absent".to_string(), Value::to_string)
}

/// Filter is the filter of the center: every entry, the warnings and errors, or the progress entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Problems,
    Progress,
}

impl Filter {
    /// FILTERS are the filters in the order of the filter segment of the center.
    pub const FILTERS: [Filter; 3] = [Filter::All, Filter::Problems, Filter::Progress];

    /// named returns the filter of the name name, or None for another name.
    pub fn named(name: &str) -> Option<Self> {
        Self::FILTERS
            .into_iter()
            .find(|filter| filter.name() == name)
    }

    /// name returns the name of the filter in `core.notices` and `core.notices.filter`.
    pub fn name(self) -> &'static str {
        match self {
            Filter::All => "all",
            Filter::Problems => "problems",
            Filter::Progress => "progress",
        }
    }

    /// holds returns whether the filter shows notice.
    pub fn holds(self, notice: &Notice) -> bool {
        match self {
            Filter::All => true,
            Filter::Problems => matches!(notice.kind.as_str(), "warning" | "error"),
            Filter::Progress => notice.kind == "progress",
        }
    }
}

/// Store is the state of `notices.json` for the window: the window has not read it yet, it read it and writes each change, or the
/// host refused it, after which the window writes nothing so the refused file stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Unread,
    Read,
    Refused,
}

/// Line is a notice that the window shows on the status line of its card: the id of its entry, its card and its tab, the number of
/// the errors that the window had shown when it arrived, which places it among the toasts, and the place of its arrival among the
/// card and sidebar notices, which orders it among the notices that arrived after the same error.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    pub card: String,
    pub tab: String,
    pub after: u64,
    pub arrival: u64,
}

/// SidebarLine is a notice that the window shows on the status line of a card sidebar: the id of its entry, its sidebar
/// `<card>:<side>`, its card, and the number of the errors that the window had shown when it arrived and the place of its arrival,
/// which place it among the toasts as they place a [Line] ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarLine {
    pub id: String,
    pub sidebar: String,
    pub card: String,
    pub after: u64,
    pub arrival: u64,
}

/// SideNotice is a notice that a sidebar gives: its sidebar, its card, null for a window sidebar, the plugin that it comes from,
/// its kind, its title, its text, its actions and the full cause of a text that cut it, which the log line of the occurrence holds
/// after the text ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
#[derive(Clone, Debug, PartialEq)]
pub struct SideNotice {
    pub sidebar: String,
    pub card: Option<String>,
    pub plugin: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub actions: Vec<Value>,
    pub cause: Option<String>,
}

/// CardNotice is a notice that a tab of a card gives: its card and its tab, its kind, its title, its text and its actions
/// ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
#[derive(Clone, Debug, PartialEq)]
pub struct CardNotice {
    pub card: String,
    pub tab: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub actions: Vec<Value>,
}

/// Notices is the notice center of a window: whether it is open, its filter, the entries in the order of their arrival, the id of
/// the shown entry, the card notices that the status lines show in the order of their arrival, the state of its file and whether a
/// change waits for its write.
#[derive(Clone, Debug, PartialEq)]
pub struct Notices {
    pub open: bool,
    pub filter: Filter,
    pub entries: Vec<Notice>,
    pub shown: Option<String>,
    pub lines: Vec<Line>,
    /// sidebar_lines are the notices that the status lines of the card sidebars show, in the order of their arrival.
    pub sidebar_lines: Vec<SidebarLine>,
    pub store: Store,
    pub unwritten: bool,
    /// prefix starts the id of each notice of the window, a random id drawn when the window starts, so a notice of this window takes
    /// no id of a notice that the file keeps from an earlier window.
    prefix: String,
    count: u64,
    /// arrivals counts the occurrences of the card and sidebar notices, which order their lines.
    arrivals: u64,
}

impl Notices {
    /// new returns the closed center without entries whose ids start with prefix.
    pub fn new(prefix: String) -> Self {
        Self {
            open: false,
            filter: Filter::All,
            entries: Vec::new(),
            shown: None,
            lines: Vec::new(),
            sidebar_lines: Vec::new(),
            store: Store::Unread,
            unwritten: false,
            prefix,
            count: 0,
            arrivals: 0,
        }
    }

    /// next_arrival returns the place of the arrival of a card or sidebar notice after every earlier one.
    fn next_arrival(&mut self) -> u64 {
        self.arrivals += 1;
        self.arrivals
    }

    /// next_id returns an id that no notice of the window took.
    fn next_id(&mut self) -> String {
        self.count += 1;
        format!("{}-{}", self.prefix, self.count)
    }

    /// entry returns the entry of id.
    pub fn entry(&self, id: &str) -> Option<&Notice> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// changed marks the entries changed, so the window writes them to its file.
    fn changed(&mut self) {
        self.unwritten = true;
    }

    /// add adds notice as the newest entry.
    fn add(&mut self, notice: Notice) {
        self.entries.push(notice);
        self.changed();
    }

    /// remove removes the entries that gone names, the status lines of their notices, and the mark of the shown entry when it is
    /// removed.
    fn remove(&mut self, gone: impl Fn(&Notice) -> bool) {
        let before = self.entries.len();
        self.entries.retain(|entry| !gone(entry));
        let entries = &self.entries;
        self.lines
            .retain(|line| entries.iter().any(|entry| entry.id == line.id));
        self.sidebar_lines
            .retain(|line| entries.iter().any(|entry| entry.id == line.id));
        if self
            .shown
            .as_ref()
            .is_some_and(|shown| self.entry(shown).is_none())
        {
            self.shown = None;
        }
        if self.entries.len() != before {
            self.changed();
        }
    }

    /// expire removes the entries that the center no longer keeps at the time now.
    pub fn expire(&mut self, now: &ZonedDateTime) {
        self.remove(|entry| entry.expired(now));
    }

    /// mark_read marks the entries that which names read.
    pub fn mark_read(&mut self, which: impl Fn(&Notice) -> bool) {
        for entry in self.entries.iter_mut().filter(|entry| !entry.read) {
            if which(entry) {
                entry.read = true;
                self.unwritten = true;
            }
        }
    }

    /// ordered returns the entries in center order: the progress entries, then the other entries, each newest first.
    pub fn ordered(&self) -> Vec<&Notice> {
        let mut entries: Vec<(usize, &Notice)> = self.entries.iter().enumerate().collect();
        entries.sort_by(|(a_at, a), (b_at, b)| {
            (b.kind == "progress")
                .cmp(&(a.kind == "progress"))
                .then_with(|| b.instant().cmp(&a.instant()))
                .then_with(|| b_at.cmp(a_at))
        });
        entries.into_iter().map(|(_, entry)| entry).collect()
    }

    /// unread returns the number of the unread entries.
    pub fn unread(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.read).count()
    }

    /// problems returns whether an unread entry is a warning or an error.
    pub fn problems(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| !entry.read && matches!(entry.kind.as_str(), "warning" | "error"))
    }

    /// take_stored takes the document of `notices.json` that the host read, null for a file that does not exist: the stored entries
    /// come before the entries that the window gave before the read, the expired entries at the time now leave, and the window writes
    /// the result when it changed the stored list. A document of another form refuses the file, and the window then writes nothing.
    pub fn take_stored(&mut self, document: &Value, now: &ZonedDateTime) -> Result<(), String> {
        let stored = match document {
            Value::Null => Vec::new(),
            document => read_document(document).inspect_err(|_| self.store = Store::Refused)?,
        };
        let given = std::mem::take(&mut self.entries);
        self.unwritten = !given.is_empty();
        self.entries = stored;
        self.entries.extend(given);
        self.store = Store::Read;
        self.expire(now);
        Ok(())
    }

    /// take_write returns the argument of the host call `workspace` that writes the entries, with the expired entries at the time now
    /// removed, when a change waits for its write and the window read the file, and None otherwise.
    pub fn take_write(&mut self, now: &ZonedDateTime) -> Option<Value> {
        if self.store != Store::Read || !self.unwritten {
            return None;
        }
        self.expire(now);
        self.unwritten = false;
        let notices: Vec<Value> = self.entries.iter().map(Notice::value).collect();
        Some(json!({"kind": "noticesPut", "notices": notices}))
    }
}

/// read_document reads the entries of the document `{format, notices}` that the host read; the host refuses another format.
fn read_document(document: &Value) -> Result<Vec<Notice>, String> {
    let notices = document["notices"].as_array().ok_or_else(|| {
        format!(
            "{FILE}: notices is {}, not a list",
            show(document.get("notices"))
        )
    })?;
    notices
        .iter()
        .map(|entry| Notice::read(entry).map_err(|error| format!("{FILE}: {error}")))
        .collect()
}

/// control returns whether character is a control character, U+0000 to U+001F or U+007F to U+009F.
fn control(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// check_text refuses a text field name of fewer than min or more than max characters or with a control character.
fn check_text(name: &str, value: &str, min: usize, max: usize) -> Result<(), String> {
    let length = value.chars().count();
    if length < min || length > max || value.chars().any(control) {
        return Err(format!(
            "{name} must be {min} to {max} characters without control characters"
        ));
    }
    Ok(())
}

/// check_kind refuses a kind that is not one of [KINDS].
fn check_kind(kind: &str) -> Result<(), String> {
    match KINDS.contains(&kind) {
        true => Ok(()),
        false => Err(format!(
            "kind must be one of {}, not {kind:?}",
            KINDS.join(", ")
        )),
    }
}

/// check_progress returns the progress value, a number from 0 to 1, and refuses another value.
fn check_progress(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|progress| (0. ..=1.).contains(progress))
        .ok_or_else(|| format!("progress must be a number from 0 to 1 or null, not {value}"))
}

/// check_action_form refuses an action that is not `{label, command, params}` with a label of 1 to [LABEL_MAX] characters, a
/// command name and params that are an object when present.
fn check_action_form(action: &Value) -> Result<(), String> {
    let fields = action
        .as_object()
        .ok_or_else(|| format!("an action is {action}, not an object"))?;
    if let Some(key) = fields
        .keys()
        .find(|key| !matches!(key.as_str(), "label" | "command" | "params"))
    {
        return Err(format!("an action has the member {key}"));
    }
    let label = fields
        .get("label")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("the label of an action is {}", show(fields.get("label"))))?;
    check_text("the label of an action", label, 1, LABEL_MAX)?;
    if !fields
        .get("command")
        .is_some_and(|command| command.as_str().is_some_and(|command| !command.is_empty()))
    {
        return Err(format!(
            "the command of an action is {}",
            show(fields.get("command"))
        ));
    }
    match fields.get("params") {
        None | Some(Value::Object(_)) => Ok(()),
        Some(params) => Err(format!(
            "the params of an action are {params}, not an object"
        )),
    }
}

/// check_source refuses a source that is none of the forms of a notice; a card source keeps the title of its tab in `label`.
fn check_source(source: &Value) -> Result<(), String> {
    let texts = |keys: &[&str]| {
        keys.iter()
            .all(|key| source[*key].as_str().is_some_and(|value| !value.is_empty()))
    };
    let members = source.as_object().map_or(0, Map::len);
    let valid = match source["kind"].as_str() {
        Some("card") => members == 5 && texts(&["card", "tab", "plugin", "label"]),
        Some("sidebar") => {
            members == 4
                && texts(&["sidebar", "plugin"])
                && (source["card"].is_null() || texts(&["card"]))
                && source.get("card").is_some()
        }
        Some("plugin") => members == 2 && texts(&["plugin"]),
        Some("settings") | Some("core") => members == 1,
        _ => false,
    };
    match valid {
        true => Ok(()),
        false => Err(format!("the source is {source}")),
    }
}

/// invalid returns the refusal of the invalid params of a command of the center.
fn invalid(message: String) -> Refusal {
    Refusal {
        code: INVALID_PARAMS,
        message,
    }
}

impl Model {
    /// now returns the time of the window.
    pub fn now(&self) -> ZonedDateTime {
        (self.clock.0)()
    }

    /// stamp returns the time of the window as the `at` of a notice, ISO 8601 with milliseconds and its offset.
    fn stamp(&self) -> String {
        self.now().strftime("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string()
    }

    /// note_error adds the error text that the window shows to the center as an unread error notice of the core, whose title and
    /// text come from its error line as its toast takes them, and returns its id
    /// ([notices](../../../docs/spec/notifications.md#notices)).
    pub(crate) fn note_error(&mut self, text: &str) -> String {
        let (title, text) = notice_line(text);
        let notice = Notice {
            id: self.notices.next_id(),
            kind: "error".to_string(),
            title,
            text,
            source: json!({"kind": "core"}),
            actions: Vec::new(),
            progress: None,
            at: self.stamp(),
            count: 1,
            read: false,
        };
        let id = notice.id.clone();
        self.notices.add(notice);
        id
    }

    /// notices_status returns the value of `core.notices`.
    pub fn notices_status(&self) -> Value {
        let center = &self.notices;
        let entries: Vec<Value> = center.ordered().into_iter().map(Notice::value).collect();
        json!({
            "open": center.open,
            "style": self.applied("noticeCenterStyle").0,
            "filter": center.filter.name(),
            "unread": center.unread(),
            "problems": center.problems(),
            "shown": center.shown,
            "entries": entries,
        })
    }

    /// notice_command runs the command of the center command with params and answers its result; params that the command refuses
    /// fail with -32602 ([commands and statuses](../../../docs/spec/notifications.md#commands-and-statuses)).
    pub fn notice_command(&mut self, command: &str, params: &Value) -> Result<Value, Refusal> {
        let id = || {
            params["id"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| invalid(format!("{command} takes id as a text")))
        };
        let entry = |model: &Model, id: &str| {
            model
                .notices
                .entry(id)
                .cloned()
                .ok_or_else(|| invalid(format!("notice {id} is not in the notice center")))
        };
        match command {
            "core.notices.add" => self.add_notice(params).map(Value::from),
            "core.notices.progress" => {
                let id = id()?;
                self.progress_entry(command, &id)?;
                let progress = match &params["progress"] {
                    Value::Null => None,
                    progress => Some(check_progress(progress).map_err(invalid)?),
                };
                self.update_entry(&id, |entry| entry.progress = progress);
                Ok(Value::Null)
            }
            "core.notices.done" => {
                let id = id()?;
                self.progress_entry(command, &id)?;
                let kind = match params["kind"].as_str() {
                    Some(kind @ ("success" | "error")) => kind.to_string(),
                    _ => {
                        return Err(invalid(format!(
                            "kind must be success or error, not {}",
                            params["kind"]
                        )));
                    }
                };
                let title = text_param(params, "title")?;
                check_text("title", &title, 1, TITLE_MAX).map_err(invalid)?;
                let at = self.stamp();
                self.update_entry(&id, |entry| {
                    entry.kind = kind;
                    entry.title = title;
                    entry.progress = None;
                    entry.at = at;
                });
                Ok(Value::Null)
            }
            "core.notices.read" => {
                let id = id()?;
                entry(self, &id)?;
                self.notices.mark_read(|entry| entry.id == id);
                Ok(Value::Null)
            }
            "core.notices.filter" => {
                let filter = params["filter"]
                    .as_str()
                    .and_then(Filter::named)
                    .ok_or_else(|| {
                        invalid(format!(
                            "filter must be all, problems or progress, not {}",
                            params["filter"]
                        ))
                    })?;
                self.notices.filter = filter;
                Ok(Value::Null)
            }
            "core.notices.read-all" => {
                self.notices.mark_read(|_| true);
                Ok(Value::Null)
            }
            "core.notices.clear" => {
                let group = params["group"]
                    .as_str()
                    .ok_or_else(|| invalid(format!("{command} takes group as a text")))?;
                check_group(group).map_err(invalid)?;
                let now = self.now();
                self.notices.remove(|entry| entry.group(&now) == group);
                Ok(Value::Null)
            }
            "core.notices.clear-all" => {
                self.notices.remove(|_| true);
                Ok(Value::Null)
            }
            "core.notices.show" => {
                let id = id()?;
                entry(self, &id)?;
                self.open_center();
                self.notices.shown = Some(id);
                Ok(Value::Null)
            }
            _ => Err(Refusal {
                code: crate::registry::FAILED,
                message: format!("{command} is no command of the notice center"),
            }),
        }
    }

    /// open_center opens the center, which removes the entries that it no longer keeps
    /// ([notice center](../../../docs/spec/notifications.md#notice-center)).
    pub fn open_center(&mut self) {
        if !self.notices.open {
            let now = self.now();
            self.notices.expire(&now);
        }
        self.notices.open = true;
    }

    /// progress_entry refuses an id that names no progress notice.
    fn progress_entry(&self, command: &str, id: &str) -> Result<(), Refusal> {
        match self.notices.entry(id) {
            Some(entry) if entry.kind == "progress" => Ok(()),
            Some(entry) => Err(invalid(format!(
                "{command}: notice {id} is a {} notice, not a progress notice",
                entry.kind
            ))),
            None => Err(invalid(format!(
                "{command}: notice {id} is not in the notice center"
            ))),
        }
    }

    /// update_entry changes the entry id with change.
    fn update_entry(&mut self, id: &str, change: impl FnOnce(&mut Notice)) {
        if let Some(entry) = self.notices.entries.iter_mut().find(|entry| entry.id == id) {
            change(entry);
            self.notices.changed();
        }
    }

    /// add_notice runs `core.notices.add {card?, plugin?, kind, title, text?, action?, system?}`: it checks the fields as
    /// `tab.notify` does, adds the notice of the card or the plugin as an unread entry, queues its log line and answers its id
    /// ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
    fn add_notice(&mut self, params: &Value) -> Result<String, Refusal> {
        let (source, plugin) = match (params.get("card"), params.get("plugin")) {
            (Some(card), None) => {
                let card = card
                    .as_str()
                    .ok_or_else(|| invalid(format!("card must be a text, not {card}")))?;
                let source = self.card_source(card).map_err(invalid)?;
                // default: the source of a card names its plugin as text; the empty text is not reached.
                let plugin = source["plugin"].as_str().unwrap_or_default().to_string();
                (source, plugin)
            }
            (None, Some(plugin)) => {
                let plugin = plugin
                    .as_str()
                    .ok_or_else(|| invalid(format!("plugin must be a text, not {plugin}")))?;
                if !self.plugins.iter().any(|loaded| loaded.id == plugin) {
                    return Err(invalid(format!("plugin {plugin} does not exist")));
                }
                (
                    json!({"kind": "plugin", "plugin": plugin}),
                    plugin.to_string(),
                )
            }
            _ => {
                return Err(invalid(
                    "a notice names exactly one of card and plugin".into(),
                ));
            }
        };
        let kind = text_param(params, "kind")?;
        check_kind(&kind).map_err(invalid)?;
        let title = text_param(params, "title")?;
        check_text("title", &title, 1, TITLE_MAX).map_err(invalid)?;
        let text = match params.get("text") {
            None => String::new(),
            Some(text) => text
                .as_str()
                .ok_or_else(|| invalid(format!("text must be a text, not {text}")))?
                .to_string(),
        };
        check_text("text", &text, 0, TEXT_MAX).map_err(invalid)?;
        let actions = match params.get("action") {
            None => Vec::new(),
            Some(action) => {
                check_action_form(action).map_err(invalid)?;
                // default: check_action_form requires a text command.
                self.check_plugin_command(&plugin, action["command"].as_str().unwrap_or_default())
                    .map_err(invalid)?;
                vec![action.clone()]
            }
        };
        if let Some(system) = params.get("system")
            && !system.is_boolean()
        {
            return Err(invalid(format!("system must be a boolean, not {system}")));
        }
        if source["kind"] == "card" {
            return self
                .give_card_notice(CardNotice {
                    // default: tab_fields gives the source its card as text; the empty card is not reached.
                    card: source["card"].as_str().unwrap_or_default().to_string(),
                    // default: the stored tab check does not require a text id, so a tab without one is named by the empty id.
                    tab: source["tab"].as_str().unwrap_or_default().to_string(),
                    kind,
                    title,
                    text,
                    actions,
                })
                .map_err(invalid);
        }
        let notice = Notice {
            id: self.notices.next_id(),
            kind,
            title,
            text,
            source,
            actions,
            progress: None,
            at: self.stamp(),
            count: 1,
            read: false,
        };
        self.record_occurrence(&format!("plugin {plugin}"), &notice);
        let id = notice.id.clone();
        self.notices.add(notice);
        Ok(id)
    }

    /// record_occurrence queues the log line of an occurrence of notice at the place place: an error notice writes its error line,
    /// and a notice of another kind its notice line ([notices](../../../docs/spec/notifications.md#notices)).
    fn record_occurrence(&mut self, place: &str, notice: &Notice) {
        match notice.kind.as_str() {
            "error" => self.record_error(
                place,
                &[notice.title.as_str(), notice.text.as_str()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(": "),
            ),
            kind => self.record_notice(place, kind, &notice.title),
        }
    }

    /// give_card_notice shows notice on the status line of its card and keeps it in the center, and returns the id of its entry. An
    /// occurrence with the kind and the title of a notice that the status line of the same card still shows merges into it: its count
    /// grows, its `at`, its text, its source and its actions take the new values, its entry is unread again, and it becomes the newest
    /// notice of the card. Each occurrence writes its log line. A card or a tab that no project of the window holds, and a field that
    /// `tab.notify` refuses, are refused ([notices](../../../docs/spec/notifications.md#notices),
    /// [card status line](../../../docs/spec/notifications.md#card-status-line)).
    pub fn give_card_notice(&mut self, notice: CardNotice) -> Result<String, String> {
        check_kind(&notice.kind)?;
        check_text("title", &notice.title, 1, TITLE_MAX)?;
        check_text("text", &notice.text, 0, TEXT_MAX)?;
        if notice.actions.len() > ACTIONS_MAX {
            return Err(format!(
                "a notice has at most {ACTIONS_MAX} actions, not {}",
                notice.actions.len()
            ));
        }
        for action in &notice.actions {
            check_action_form(action)?;
        }
        let source = self.tab_source(&notice.card, &notice.tab)?;
        let at = self.stamp();
        let after = self.next_failure;
        let arrival = self.notices.next_arrival();
        let center = &self.notices;
        let merged = center.lines.iter().position(|line| {
            line.card == notice.card
                && center
                    .entry(&line.id)
                    .is_some_and(|entry| entry.kind == notice.kind && entry.title == notice.title)
        });
        let id = match merged {
            Some(place) => {
                let mut line = self.notices.lines.remove(place);
                line.tab = notice.tab.clone();
                line.after = after;
                line.arrival = arrival;
                let id = line.id.clone();
                self.notices.lines.push(line);
                self.update_entry(&id, |entry| {
                    entry.count += 1;
                    entry.at = at;
                    entry.text = notice.text.clone();
                    entry.source = source;
                    entry.actions = notice.actions.clone();
                    entry.read = false;
                });
                id
            }
            None => {
                let id = self.notices.next_id();
                self.notices.add(Notice {
                    id: id.clone(),
                    kind: notice.kind.clone(),
                    title: notice.title.clone(),
                    text: notice.text.clone(),
                    source,
                    actions: notice.actions.clone(),
                    progress: None,
                    at,
                    count: 1,
                    read: false,
                });
                self.notices.lines.push(Line {
                    id: id.clone(),
                    card: notice.card.clone(),
                    tab: notice.tab.clone(),
                    after,
                    arrival,
                });
                id
            }
        };
        if let Some(entry) = self.notices.entry(&id).cloned() {
            self.record_occurrence(&format!("card {}", notice.card), &entry);
        }
        Ok(id)
    }

    /// give_sidebar_notice gives notice of a sidebar and returns the id of its entry: the notice of a card sidebar shows on the status
    /// line of that sidebar and stays in the center, and the notice of a window sidebar, which has no status line, shows in the center
    /// only. An occurrence with the kind and the title of a notice that the status line of the same sidebar still shows merges into
    /// it as a card notice does. Each occurrence writes its log line at the place `sidebar <sidebar>`. A field that `tab.notify`
    /// refuses is refused ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
    pub fn give_sidebar_notice(&mut self, notice: SideNotice) -> Result<String, String> {
        check_kind(&notice.kind)?;
        check_text("title", &notice.title, 1, TITLE_MAX)?;
        check_text("text", &notice.text, 0, TEXT_MAX)?;
        if notice.actions.len() > ACTIONS_MAX {
            return Err(format!(
                "a notice has at most {ACTIONS_MAX} actions, not {}",
                notice.actions.len()
            ));
        }
        for action in &notice.actions {
            check_action_form(action)?;
        }
        let source = json!({
            "kind": "sidebar", "sidebar": notice.sidebar, "card": notice.card, "plugin": notice.plugin,
        });
        check_source(&source)?;
        let at = self.stamp();
        let after = self.next_failure;
        let arrival = self.notices.next_arrival();
        let center = &self.notices;
        // A window sidebar shows no notice, so its notice merges with none.
        let merged = center.sidebar_lines.iter().position(|line| {
            line.sidebar == notice.sidebar
                && center
                    .entry(&line.id)
                    .is_some_and(|entry| entry.kind == notice.kind && entry.title == notice.title)
        });
        let id = match merged {
            Some(place) => {
                let mut line = self.notices.sidebar_lines.remove(place);
                line.after = after;
                line.arrival = arrival;
                let id = line.id.clone();
                self.notices.sidebar_lines.push(line);
                self.update_entry(&id, |entry| {
                    entry.count += 1;
                    entry.at = at;
                    entry.text = notice.text.clone();
                    entry.source = source;
                    entry.actions = notice.actions.clone();
                    entry.read = false;
                });
                id
            }
            None => {
                let id = self.notices.next_id();
                self.notices.add(Notice {
                    id: id.clone(),
                    kind: notice.kind.clone(),
                    title: notice.title.clone(),
                    text: notice.text.clone(),
                    source,
                    actions: notice.actions.clone(),
                    progress: None,
                    at,
                    count: 1,
                    read: false,
                });
                if let Some(card) = &notice.card {
                    self.notices.sidebar_lines.push(SidebarLine {
                        id: id.clone(),
                        sidebar: notice.sidebar.clone(),
                        card: card.clone(),
                        after,
                        arrival,
                    });
                }
                id
            }
        };
        let place = format!("sidebar {}", notice.sidebar);
        if let Some(entry) = self.notices.entry(&id).cloned() {
            match (&notice.cause, entry.kind.as_str()) {
                // The error line of an occurrence whose text cut its cause holds the full cause.
                (Some(cause), "error") => self.record_error(
                    &place,
                    &format!("{}: {}; full cause: {cause}", entry.title, entry.text),
                ),
                _ => self.record_occurrence(&place, &entry),
            }
        }
        Ok(id)
    }

    /// renew_sidebar_notice gives the entry id of a sidebar notice the title, the text, the actions and the source of notice without
    /// counting it again, as a warning whose line changed stands for the same state of its plugin
    /// ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
    pub(crate) fn renew_sidebar_notice(&mut self, id: &str, notice: &SideNotice) {
        let source = json!({
            "kind": "sidebar", "sidebar": notice.sidebar, "card": notice.card, "plugin": notice.plugin,
        });
        self.update_entry(id, |entry| {
            entry.title = notice.title.clone();
            entry.text = notice.text.clone();
            entry.actions = notice.actions.clone();
            entry.source = source;
        });
    }

    /// sidebar_line returns the notice that the status line of the card sidebar sidebar shows, its newest notice that is not closed,
    /// with its entry.
    pub fn sidebar_line(&self, sidebar: &str) -> Option<(&SidebarLine, &Notice)> {
        self.notices
            .sidebar_lines
            .iter()
            .rev()
            .filter(|line| line.sidebar == sidebar)
            .find_map(|line| Some((line, self.notices.entry(&line.id)?)))
    }

    /// withdraw_card_notice removes the card or sidebar notice id from its status line and the toasts and marks its entry read, as a
    /// recovered state withdraws the notice that it owns; it returns whether a status line showed the notice
    /// ([places](../../../docs/spec/notifications.md#places), [sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
    pub fn withdraw_card_notice(&mut self, id: &str) -> bool {
        let before = self.notices.lines.len() + self.notices.sidebar_lines.len();
        self.notices.lines.retain(|line| line.id != id);
        self.notices.sidebar_lines.retain(|line| line.id != id);
        if self.notices.lines.len() + self.notices.sidebar_lines.len() == before {
            return false;
        }
        self.notices.mark_read(|entry| entry.id == id);
        true
    }

    /// withdraw_tab_notices withdraws every card notice of the tab tab, as closing the tab does.
    pub fn withdraw_tab_notices(&mut self, tab: &str) {
        let ids: Vec<String> = self
            .notices
            .lines
            .iter()
            .filter(|line| line.tab == tab)
            .map(|line| line.id.clone())
            .collect();
        for id in ids {
            self.withdraw_card_notice(&id);
        }
    }

    /// close_notice runs `core.notices.close {id}`: it removes the notice from the toasts and the status lines and keeps its entry. An
    /// id that neither shows fails with `notice <id> is not shown`.
    pub(crate) fn close_notice(&mut self, id: &str) -> Result<(), String> {
        let shown = |model: &Self| {
            model.failures.len() + model.notices.lines.len() + model.notices.sidebar_lines.len()
        };
        let before = shown(&*self);
        self.failures.retain(|failure| failure.notice != id);
        self.notices.lines.retain(|line| line.id != id);
        self.notices.sidebar_lines.retain(|line| line.id != id);
        if shown(&*self) == before {
            return Err(format!("notice {id} is not shown"));
        }
        Ok(())
    }

    /// card_line returns the notice that the status line of the card card shows, the newest card notice of any of its tabs, with its
    /// entry.
    pub fn card_line(&self, card: &str) -> Option<(&Line, &Notice)> {
        self.notices
            .lines
            .iter()
            .rev()
            .filter(|line| line.card == card)
            .find_map(|line| Some((line, self.notices.entry(&line.id)?)))
    }

    /// notice_shown returns whether the window shows the notice id as a toast or on the status line of a card, which
    /// `core.notices.close` closes.
    pub fn notice_shown(&self, id: &str) -> bool {
        self.failures.iter().any(|failure| failure.notice == id)
            || self.notices.lines.iter().any(|line| line.id == id)
            || self.notices.sidebar_lines.iter().any(|line| line.id == id)
    }

    /// notice_card returns the card of the card entry entry while that card exists: a press on the entry focuses it and the entry
    /// shows its actions. An entry whose card no longer exists keeps its text and its chip only
    /// ([notice center](../../../docs/spec/notifications.md#notice-center)).
    pub fn notice_card(&self, entry: &Notice) -> Option<String> {
        let card = entry.source["card"].as_str()?;
        // default: a card that no longer exists answers an error, and the entry then has no card.
        self.card_data(card).ok().map(|_| card.to_string())
    }

    /// notice_chip returns the text of the source chip of the entry entry: the tab label that a card entry keeps, the name of the
    /// plugin of a plugin or a sidebar entry, its id while the plugin is not loaded, the word Settings for the settings and `soksak`
    /// for the core.
    pub fn notice_chip(&self, entry: &Notice) -> String {
        let source = &entry.source;
        match source["kind"].as_str() {
            // default: the check of a source (source_shape) admits a card source only with a text label, so the default is not reached.
            Some("card") => source["label"].as_str().unwrap_or_default().to_string(),
            Some("plugin") | Some("sidebar") => {
                // default: the check of a source admits a plugin or a sidebar source only with a text plugin, so the default is not
                // reached.
                let id = source["plugin"].as_str().unwrap_or_default();
                self.plugins
                    .iter()
                    .find(|plugin| plugin.id == id)
                    .map_or(id, |plugin| plugin.name.as_str())
                    .to_string()
            }
            Some("settings") => "설정".to_string(),
            _ => "soksak".to_string(),
        }
    }

    /// focused_card returns the card that the shown space of the shown project focuses.
    pub fn focused_card(&self) -> Option<&str> {
        self.opened()?.active_space()?["layout"]["focusedId"].as_str()
    }

    /// check_plugin_command refuses a command that the plugin plugin does not declare in `exposes`.
    fn check_plugin_command(&self, plugin: &str, command: &str) -> Result<(), String> {
        let declared = self
            .plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .and_then(|loaded| loaded.exposes.get("command"))
            .and_then(Value::as_array)
            .is_some_and(|commands| commands.iter().any(|entry| entry["name"] == command));
        match declared {
            true => Ok(()),
            false => Err(format!(
                "the action command {command} is not a command that plugin {plugin} declares"
            )),
        }
    }

    /// card_source returns the source of a notice of the content card card of a project of the window: the card, its active tab,
    /// the plugin of that tab and the title of that tab as its label. A card that no project of the window holds is refused.
    fn card_source(&self, card: &str) -> Result<Value, String> {
        let data = self.card_data(card)?;
        let tab = card_data::active_tab(data).ok_or_else(|| format!("card {card} shows no tab"))?;
        tab_fields(card, &tab)
    }

    /// tab_source returns the source of a notice of the tab tab of the content card card: the card, the tab, the plugin of the tab
    /// and the title of the tab as its label. A card that no project of the window holds and a tab that the card does not hold are
    /// refused.
    fn tab_source(&self, card: &str, tab: &str) -> Result<Value, String> {
        let data = self.card_data(card)?;
        let held = card_data::tabs_of(data)
            .into_iter()
            .find(|held| held["id"] == tab)
            .ok_or_else(|| format!("card {card} holds no tab {tab}"))?;
        tab_fields(card, &held)
    }

    /// card_data returns the stored data of the content card card of a project of the window, and refuses a card that no project
    /// holds.
    fn card_data(&self, card: &str) -> Result<&Value, String> {
        self.open
            .iter()
            .filter_map(|id| self.project(id))
            .flat_map(|project| project.record["spaces"].as_array().into_iter().flatten())
            .find_map(|space| card_node(&space["layout"]["state"]["root"], card))
            .map(|node| &node["data"])
            .filter(|data| !data.is_null())
            .ok_or_else(|| format!("card {card} does not exist"))
    }

    /// read_card_notices marks the entries of the notices of the content card card read, as focusing the card does
    /// ([places](../../../docs/spec/notifications.md#places)).
    pub(crate) fn read_card_notices(&mut self, card: &str) {
        self.notices
            .mark_read(|entry| entry.source["kind"] == "card" && entry.source["card"] == card);
    }
}

/// check_group refuses a group that is not `progress`, `today`, `yesterday` or a day as YYYY-MM-DD.
fn check_group(group: &str) -> Result<(), String> {
    match group {
        "progress" | "today" | "yesterday" => Ok(()),
        day => day.parse::<Date>().map(drop).map_err(|_| {
            format!("group must be progress, today, yesterday or a day as YYYY-MM-DD, not {day:?}")
        }),
    }
}

/// tab_fields returns the source of a notice of the stored tab tab of the card card: the card, the id and the plugin of the tab, and
/// its title as the label.
fn tab_fields(card: &str, tab: &Value) -> Result<Value, String> {
    let field = |key: &str| {
        tab[key]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .ok_or_else(|| format!("card {card}: its tab has the {key} {}", tab[key]))
    };
    Ok(json!({
        "kind": "card", "card": card, "tab": field("id")?, "plugin": field("plugin")?, "label": field("title")?,
    }))
}

/// card_node returns the stored node of the content card id under node.
fn card_node<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node["card"] == id {
        return Some(node);
    }
    if let Some(inner) = node.get("inner") {
        return card_node(inner, id);
    }
    node["kids"]
        .as_array()?
        .iter()
        .find_map(|kid| card_node(&kid["node"], id))
}

/// text_param returns the text member name of params, and refuses a member that is absent or no text.
fn text_param(params: &Value, name: &str) -> Result<String, Refusal> {
    match params[name].as_str() {
        Some(text) => Ok(text.to_string()),
        None => Err(invalid(format!(
            "{name} must be a text, not {}",
            params[name]
        ))),
    }
}
