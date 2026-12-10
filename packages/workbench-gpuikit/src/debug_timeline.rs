//! The timeline of the debug view ([timeline](../../../docs/spec/debug.md#timeline)): the rows of the event files of `logs/` that the
//! host call `logQuery` answers page by page, each the text line of its event in the form of `sok debug query`, which the crate of the
//! query writes. The view holds at most `HOLD_LIMIT` rows in the order of their key; a filter, an older page and the rows around a
//! row change them, and the selected rows save as their lines. While it is shown with following on, the timeline adds the rows that
//! `debug-log-changed` announces and tells the host through `debugFollow` that it follows
//! ([following](../../../docs/spec/debug.md#timeline-following)).

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};

use jiff::Timestamp;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use soksak_sok::log_query::{LogCursor, log_line};

use crate::{debug::DebugOperation, shell::Model};

/// PAGE_ROWS is the number of rows of a page that the view asks for.
pub const PAGE_ROWS: usize = 500;

/// HOLD_LIMIT is the number of rows that the view holds at most.
pub const HOLD_LIMIT: usize = 2000;

/// CONTEXT_ROWS is the number of rows before and after a row that its context brings.
pub const CONTEXT_ROWS: usize = 5;

/// WARNING is the warning beside the save button of the selected rows ([privacy](../../../docs/spec/logging.md#privacy)).
pub const WARNING: &str = "저장한 파일에는 입력한 글자가 들어 있을 수 있다.";

/// NOT_SHOWN is the error of a command of the timeline while no timeline is shown.
pub const NOT_SHOWN: &str = "the debug timeline is not shown";

/// MEMBERS are the members of the filter in the order of `core.debug.timeline.filter`.
pub const MEMBERS: [&str; 13] = [
    "channel",
    "level",
    "class",
    "layer",
    "text",
    "event",
    "event_prefix",
    "surface",
    "session",
    "cid",
    "run",
    "from",
    "to",
];

/// FIELDS are the text fields of the filter: the member of each, its element and its placeholder.
pub const FIELDS: [(&str, &str, &str); 10] = [
    ("text", "core.debug.timeline.text", "찾을 글자"),
    ("class", "core.debug.timeline.class", "class"),
    ("event", "core.debug.timeline.event", "event 이름"),
    (
        "event_prefix",
        "core.debug.timeline.event-prefix",
        "event 이름의 앞부분",
    ),
    ("surface", "core.debug.timeline.surface", "surface"),
    ("session", "core.debug.timeline.session", "session"),
    ("cid", "core.debug.timeline.cid", "correlation identifier"),
    ("run", "core.debug.timeline.run", "run 식별자"),
    ("from", "core.debug.timeline.from", "시작 시각 (UTC)"),
    ("to", "core.debug.timeline.to", "끝 시각 (UTC)"),
];

/// CHOICES are the selection boxes of the filter: the member of each, its element, its label and its values.
pub const CHOICES: [(&str, &str, &str, &[&str]); 3] = [
    (
        "channel",
        "core.debug.timeline.channel",
        "channel",
        &["other", "debug", "all"],
    ),
    (
        "level",
        "core.debug.timeline.level",
        "가장 낮은 level",
        &["error", "warn", "info", "debug", "trace"],
    ),
    (
        "layer",
        "core.debug.timeline.layer",
        "layer",
        &[
            "all",
            "native",
            "host",
            "workbench",
            "page",
            "plugin",
            "sidecar",
            "sok",
        ],
    ),
];

/// EVENT_FILE matches the path of an event file of `logs/`: `<role>-<boot>.jsonl` with its generations `.<n>`, the boot holding
/// `.debug` of a debug file ([files](../../../docs/spec/logging.md#query)).
static EVENT_FILE: LazyLock<Regex> = LazyLock::new(|| {
    // invariant: a constant pattern, which the tests of this module compile.
    Regex::new(r"^logs/[a-z]+-[^/]+\.jsonl(\.[1-9][0-9]*)?$").expect("the pattern of an event file")
});

/// QUERIED are the members of the filter that the query takes by the same name, each left out while it is empty.
const QUERIED: [&str; 8] = [
    "class",
    "text",
    "event",
    "event_prefix",
    "surface",
    "session",
    "cid",
    "run",
];

/// UTC_TIME matches the form of a time of the filter. jiff reads RFC 3339 times with offsets, lowercase separators and nanoseconds,
/// which the filter refuses, so the form is matched first and jiff then refuses a date that the calendar does not have.
static UTC_TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,6})?Z$")
        // invariant: a constant pattern, which the tests of this module compile.
        .expect("the pattern of a UTC time")
});

/// Filter is the filter of the timeline: the value of each member of MEMBERS, an empty text for a member that leaves the rows open.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter(BTreeMap<&'static str, String>);

impl Default for Filter {
    /// default returns the filter of a new timeline: the channel other, the level trace, every layer and no other member.
    fn default() -> Self {
        Self(
            MEMBERS
                .iter()
                .map(|member| {
                    let value = match *member {
                        "channel" => "other",
                        "level" => "trace",
                        "layer" => "all",
                        _ => "",
                    };
                    (*member, value.to_string())
                })
                .collect(),
        )
    }
}

impl Filter {
    /// value returns the value of member.
    pub fn value(&self, member: &str) -> &str {
        self.0.get(member).map_or("", String::as_str)
    }

    /// changed returns the filter with the members of params, which must give at least one member of MEMBERS as a text.
    fn changed(&self, params: &Value) -> Result<Self, String> {
        let given = params
            .as_object()
            .filter(|given| !given.is_empty())
            .ok_or_else(|| format!("timeline filter needs {}", MEMBERS.join(", ")))?;
        let mut filter = self.clone();
        for (name, value) in given {
            let member = MEMBERS
                .iter()
                .find(|member| *member == name)
                .ok_or_else(|| format!("timeline filter has no member {name}"))?;
            let text = value
                .as_str()
                .ok_or_else(|| format!("timeline filter {name} must be a text, found {value}"))?;
            filter.0.insert(member, text.to_string());
        }
        Ok(filter)
    }

    /// query returns the request of `logQuery` for the filter: the members that it leaves open are not in it, and the UTC times are
    /// `from_us` and `to_us`. The host refuses another value with the text of the query.
    pub fn query(&self) -> Result<Map<String, Value>, String> {
        let mut request = Map::new();
        request.insert("channel".into(), self.value("channel").into());
        request.insert("level".into(), self.value("level").into());
        if self.value("layer") != "all" {
            request.insert("layer".into(), self.value("layer").into());
        }
        for member in QUERIED {
            if !self.value(member).is_empty() {
                request.insert(member.into(), self.value(member).into());
            }
        }
        for (member, bound) in [("from", "from_us"), ("to", "to_us")] {
            if let Some(micros) = time_bound(member, self.value(member))? {
                request.insert(bound.into(), micros.into());
            }
        }
        Ok(request)
    }
}

/// time_bound returns the microseconds since the epoch of the UTC time value of the filter member member, or None for an empty value.
fn time_bound(member: &str, value: &str) -> Result<Option<i64>, String> {
    if value.is_empty() {
        return Ok(None);
    }
    let invalid = || {
        format!(
            "log query {member} {} is not a UTC time like 2026-10-08T22:53:20.123456Z",
            Value::from(value)
        )
    };
    if !UTC_TIME.is_match(value) {
        return Err(invalid());
    }
    let time: Timestamp = value.parse().map_err(|_| invalid())?;
    Ok(Some(time.as_microsecond()))
}

/// Row is a row of the event files: the process of its event, the key of the event and its text line.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub role: String,
    pub boot: String,
    pub ts_us: i64,
    pub seq: i64,
    pub line: String,
}

impl Row {
    /// id returns the identity of the row, its process and its seq.
    fn id(&self) -> (String, String, i64) {
        (self.role.clone(), self.boot.clone(), self.seq)
    }

    /// key returns the key that orders the rows.
    fn key(&self) -> (i64, &str, &str, i64) {
        (self.ts_us, &self.role, &self.boot, self.seq)
    }

    /// cursor returns the key of the row as the query takes it.
    fn cursor(&self) -> Value {
        json!({"ts_us": self.ts_us, "role": self.role, "boot": self.boot, "seq": self.seq})
    }
}

/// Answer is a row of an answer of `logQuery`, which the view reads: the process, the event and, for a row around another, whether it
/// is a neighbour.
#[derive(Deserialize)]
struct Answer {
    role: String,
    boot: String,
    event: Value,
    #[serde(default)]
    context: Option<bool>,
}

/// Answered is the part of an answer of `logQuery` that the view reads.
#[derive(Deserialize)]
struct Answered {
    rows: Vec<Answer>,
    next: Option<LogCursor>,
    tail: BTreeMap<String, i64>,
    rejected: Vec<String>,
}

/// Page is a page that `logQuery` answered: its rows in the order of the query with whether each is a neighbour, the cursor of the
/// page after it, the greatest seq of each process, and the error of each event file that the query left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub rows: Vec<(Row, bool)>,
    pub next: Option<LogCursor>,
    pub tail: BTreeMap<String, i64>,
    pub rejected: Vec<String>,
}

/// read_page reads the answer of `logQuery`.
pub fn read_page(answer: Value) -> Result<Page, String> {
    let shown = answer.to_string();
    let answered: Answered = serde_json::from_value(answer)
        .map_err(|error| format!("logQuery answered {shown}, which is no page: {error}"))?;
    let rows = answered
        .rows
        .into_iter()
        .map(|answer| {
            let number = |name: &str| {
                answer.event[name].as_i64().ok_or_else(|| {
                    format!(
                        "the event of {}-{} has no {name}: {}",
                        answer.role, answer.boot, answer.event
                    )
                })
            };
            let row = Row {
                ts_us: number("ts_us")?,
                seq: number("seq")?,
                line: log_line(&answer.event.to_string())?,
                role: answer.role.clone(),
                boot: answer.boot.clone(),
            };
            Ok((row, answer.context == Some(true)))
        })
        .collect::<Result<_, String>>()?;
    Ok(Page {
        rows,
        next: answered.next,
        tail: answered.tail,
        rejected: answered.rejected,
    })
}

/// Timeline is the shown timeline: its filter, the held rows in key order, the rows held only as context, whether an older row may
/// exist, the tail of the page that showed it and of its last read, whether it follows the files, the rows added and left out since
/// it was shown, the selected rows by identity, and the token that tells a read that ends later whether the timeline was replaced.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub filter: Filter,
    pub rows: Vec<Row>,
    context: HashSet<(String, String, i64)>,
    pub older: bool,
    pub start: BTreeMap<String, i64>,
    pub tail: BTreeMap<String, i64>,
    pub following: bool,
    pub appended: usize,
    pub omitted: usize,
    selected: HashMap<(String, String, i64), Row>,
    pub token: u64,
}

impl Timeline {
    /// shown_line returns the line of row as the view shows it: a row held only as context is indented by two spaces.
    pub fn shown_line(&self, row: &Row) -> String {
        match self.context.contains(&row.id()) {
            true => format!("  {}", row.line),
            false => row.line.clone(),
        }
    }

    /// is_context returns whether row is held only as context.
    pub fn is_context(&self, row: &Row) -> bool {
        self.context.contains(&row.id())
    }

    /// is_selected returns whether row is selected.
    pub fn is_selected(&self, row: &Row) -> bool {
        self.selected.contains_key(&row.id())
    }

    /// with_page adds the rows of a page that the timeline does not hold, in key order, and leaves out the oldest rows past
    /// HOLD_LIMIT. A row that a page of the filter brings is a row of the filter from then on, and a row that the context brings and
    /// the timeline did not hold is held as context.
    fn with_page(&mut self, rows: &[(Row, bool)], as_context: bool) {
        let held: HashSet<_> = self.rows.iter().map(Row::id).collect();
        let mut fresh: Vec<Row> = Vec::new();
        for (row, _) in rows {
            if !held.contains(&row.id()) && !fresh.iter().any(|added| added.id() == row.id()) {
                fresh.push(row.clone());
            }
        }
        if as_context {
            self.context.extend(fresh.iter().map(Row::id));
        } else {
            for (row, _) in rows {
                self.context.remove(&row.id());
            }
        }
        self.rows.extend(fresh);
        self.rows
            .sort_by(|left, right| left.key().cmp(&right.key()));
        let shed = self.rows.len().saturating_sub(HOLD_LIMIT);
        for row in self.rows.drain(..shed) {
            self.context.remove(&row.id());
        }
        self.omitted += shed;
        self.older = self.older || shed > 0;
    }

    /// status returns the value of the timeline in the status `core.debug`.
    fn status(&self) -> Value {
        let mut status = json!({
            "following": self.following,
            "appended": self.appended,
            "start": self.start,
            "tail": self.tail,
            "held": self.rows.len(),
            "older": self.older,
            "omitted": self.omitted,
            "context": self.rows.iter().filter(|row| self.is_context(row)).count(),
            "selected": self.selected.len(),
            "warning": WARNING,
        });
        for member in MEMBERS {
            status[member] = self.filter.value(member).into();
        }
        status
    }
}

/// read_growth asks `logQuery` with request for the rows after the tail page by page until no page follows, and returns the rows of
/// the pages with the tail and the rejected files of the last page.
pub fn read_growth(
    calls: &dyn Fn(&str, Value) -> Result<Value, String>,
    request: Map<String, Value>,
) -> Result<Page, String> {
    let mut grown = read_page(calls("logQuery", Value::Object(request.clone()))?)?;
    while let Some(next) = grown.next.take() {
        let mut after = request.clone();
        after.insert(
            "after".into(),
            serde_json::to_value(&next).map_err(|error| format!("the cursor {next:?}: {error}"))?,
        );
        let page = read_page(calls("logQuery", Value::Object(after))?)?;
        grown.rows.extend(page.rows);
        grown.next = page.next;
        grown.tail = page.tail;
        grown.rejected = page.rejected;
    }
    Ok(grown)
}

/// is_event_file returns whether path is an event file of `logs/`.
pub fn is_event_file(path: &str) -> bool {
    EVENT_FILE.is_match(path)
}

/// Reading is a read of the timeline that a command starts: the request of `logQuery` and the token of the timeline that it reads for.
pub struct Reading {
    pub request: Map<String, Value>,
    pub token: u64,
}

impl Model {
    /// shown_timeline returns the shown timeline, or fails while the view is closed or shows no timeline.
    fn shown_timeline(&self) -> Result<&Timeline, String> {
        self.debug_shown()?;
        self.debug
            .timeline
            .as_ref()
            .ok_or_else(|| NOT_SHOWN.to_string())
    }

    /// timeline_failed keeps the failure of the step step as the error of the view and returns it as the error of the command.
    fn timeline_failed(&mut self, step: &str, error: String) -> String {
        let text = format!("{step}: {error}");
        self.debug.error = Some(text.clone());
        text
    }

    /// timeline_page keeps the files of another schema that the query of page left out, which the error display shows after the error
    /// of a failed step.
    fn timeline_rejected(&mut self, page: &Page) {
        for rejected in &page.rejected {
            self.fail("debug", format!("rejected: {rejected}"));
        }
    }

    /// debug_timeline starts `core.debug.timeline`: the newest page of the filter of a new timeline.
    pub fn debug_timeline(&mut self) -> Result<Map<String, Value>, String> {
        self.debug_shown()?;
        self.debug.error = None;
        let mut request = Filter::default().query()?;
        request.insert("order".into(), "desc".into());
        request.insert("limit".into(), PAGE_ROWS.into());
        Ok(request)
    }

    /// fresh_timeline returns the timeline of the newest page page of filter, which keeps selected and following.
    fn fresh_timeline(
        &mut self,
        filter: Filter,
        page: &Page,
        selected: HashMap<(String, String, i64), Row>,
        following: bool,
    ) -> Timeline {
        self.debug.tokens += 1;
        let mut rows: Vec<Row> = page.rows.iter().map(|(row, _)| row.clone()).collect();
        rows.reverse();
        Timeline {
            filter,
            rows,
            context: HashSet::new(),
            older: page.next.is_some(),
            start: page.tail.clone(),
            tail: page.tail.clone(),
            following,
            appended: 0,
            omitted: 0,
            selected,
            token: self.debug.tokens,
        }
    }

    /// debug_timeline_shown takes the newest page of a new timeline: the view shows the timeline in place of what it showed, at its
    /// end, or shows no timeline and fails with the error of the read.
    pub fn debug_timeline_shown(&mut self, read: Result<Page, String>) -> Result<(), String> {
        let page = match read {
            Ok(page) => page,
            Err(error) => {
                self.debug.timeline = None;
                return Err(self.timeline_failed("timeline", error));
            }
        };
        let timeline = self.fresh_timeline(Filter::default(), &page, HashMap::new(), true);
        self.debug.timeline = Some(timeline);
        self.debug.viewing = None;
        self.debug.state = None;
        self.debug.tail = true;
        self.timeline_rejected(&page);
        Ok(())
    }

    /// debug_filter starts `core.debug.timeline.filter` with params and returns the filter and the request of its newest page.
    pub fn debug_filter(&mut self, params: &Value) -> Result<(Filter, Map<String, Value>), String> {
        let filter = self.shown_timeline()?.filter.changed(params)?;
        self.debug.error = None;
        let mut request = filter
            .query()
            .map_err(|error| self.timeline_failed("filter", error))?;
        request.insert("order".into(), "desc".into());
        request.insert("limit".into(), PAGE_ROWS.into());
        Ok((filter, request))
    }

    /// debug_filtered takes the newest page of filter: the timeline shows its rows and keeps its selection and its following, or
    /// keeps its rows and fails with the error of the read.
    pub fn debug_filtered(
        &mut self,
        filter: Filter,
        read: Result<Page, String>,
    ) -> Result<(), String> {
        let page = read.map_err(|error| self.timeline_failed("filter", error))?;
        let Some(shown) = self.debug.timeline.as_ref() else {
            return Ok(());
        };
        let (selected, following) = (shown.selected.clone(), shown.following);
        let timeline = self.fresh_timeline(filter, &page, selected, following);
        self.debug.timeline = Some(timeline);
        self.timeline_rejected(&page);
        Ok(())
    }

    /// debug_older starts `core.debug.timeline.older` and returns the read of the page before the oldest held row, or None when no
    /// older row exists. The view refuses it at HOLD_LIMIT rows.
    pub fn debug_older(&mut self) -> Result<Option<Reading>, String> {
        let shown = self.shown_timeline()?;
        let (Some(oldest), true) = (shown.rows.first(), shown.older) else {
            return Ok(None);
        };
        let (held, token, after) = (shown.rows.len(), shown.token, oldest.cursor());
        let mut request = shown.filter.query()?;
        self.debug.error = None;
        if held >= HOLD_LIMIT {
            return Err(self.timeline_failed(
                "older",
                format!("the timeline holds {HOLD_LIMIT} rows; narrow the filter or the time"),
            ));
        }
        request.insert("order".into(), "desc".into());
        request.insert("limit".into(), PAGE_ROWS.min(HOLD_LIMIT - held).into());
        request.insert("after".into(), after);
        Ok(Some(Reading { request, token }))
    }

    /// debug_older_read takes the page before the oldest held row and puts its rows in front of the held ones; a read for a timeline
    /// that was replaced changes nothing.
    pub fn debug_older_read(
        &mut self,
        token: u64,
        read: Result<Page, String>,
    ) -> Result<(), String> {
        let page = read.map_err(|error| self.timeline_failed("older", error))?;
        let Some(timeline) = self
            .debug
            .timeline
            .as_mut()
            .filter(|timeline| timeline.token == token)
        else {
            return Ok(());
        };
        let omitted = timeline.omitted;
        timeline.with_page(&page.rows, false);
        timeline.older = page.next.is_some() || timeline.omitted > omitted;
        self.timeline_rejected(&page);
        Ok(())
    }

    /// held_row returns the held row at row.
    fn held_row(&self, row: &Value) -> Result<Row, String> {
        let shown = self.shown_timeline()?;
        row.as_u64()
            // silent: a row that is no usize is refused below as no held row.
            .and_then(|index| shown.rows.get(usize::try_from(index).ok()?))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "timeline row {row} is not one of the {} rows",
                    shown.rows.len()
                )
            })
    }

    /// debug_select runs `core.debug.timeline.select {row, selected}`.
    pub fn debug_select(&mut self, params: &Value) -> Result<(), String> {
        let chosen = self.held_row(&params["row"])?;
        let selected = params["selected"].as_bool().ok_or_else(|| {
            format!(
                "timeline selected must be a boolean, found {}",
                params["selected"]
            )
        })?;
        let Some(timeline) = self.debug.timeline.as_mut() else {
            return Err(NOT_SHOWN.to_string());
        };
        match selected {
            true => timeline.selected.insert(chosen.id(), chosen),
            false => timeline.selected.remove(&chosen.id()),
        };
        Ok(())
    }

    /// debug_context starts `core.debug.timeline.context {row}` and returns the read of the rows around the row in the channel of the
    /// filter.
    pub fn debug_context(&mut self, params: &Value) -> Result<Reading, String> {
        let chosen = self.held_row(&params["row"])?;
        let shown = self.shown_timeline()?;
        let mut request = Map::new();
        request.insert("channel".into(), shown.filter.value("channel").into());
        request.insert("around".into(), chosen.cursor());
        request.insert("earlier".into(), CONTEXT_ROWS.into());
        request.insert("later".into(), CONTEXT_ROWS.into());
        let token = shown.token;
        self.debug.error = None;
        Ok(Reading { request, token })
    }

    /// debug_context_read takes the rows around a row: the rows that the timeline did not hold are held as context.
    pub fn debug_context_read(
        &mut self,
        token: u64,
        read: Result<Page, String>,
    ) -> Result<(), String> {
        let page = read.map_err(|error| self.timeline_failed("context", error))?;
        if let Some(timeline) = self
            .debug
            .timeline
            .as_mut()
            .filter(|timeline| timeline.token == token)
        {
            timeline.with_page(&page.rows, true);
        }
        Ok(())
    }

    /// debug_save_rows starts `core.debug.timeline.save` and returns the argument of `debugSaveText`: the name with the UTC time now and
    /// the lines of the selected rows in timeline order, each ended by a line feed.
    pub fn debug_save_rows(&mut self, now: Timestamp) -> Result<Value, String> {
        let shown = self.shown_timeline()?;
        let mut rows: Vec<&Row> = shown.selected.values().collect();
        if rows.is_empty() {
            return Err(
                self.timeline_failed("save-rows", "no timeline row is selected".to_string())
            );
        }
        rows.sort_by(|left, right| left.key().cmp(&right.key()));
        let text: String = rows.iter().map(|row| format!("{}\n", row.line)).collect();
        let name = format!("soksak-timeline-{}.txt", now.strftime("%Y%m%dT%H%M%SZ"));
        self.debug.operation = Some(DebugOperation {
            action: "save-rows",
            path: Some(name.clone()),
            state: "running",
            written: None,
            total: None,
        });
        self.debug.error = None;
        Ok(json!({"name": name, "text": text}))
    }

    /// debug_following returns whether the view follows the event files: it is open, its timeline is shown and following is on.
    pub fn debug_following(&self) -> bool {
        self.debug.open
            && self
                .debug
                .timeline
                .as_ref()
                .is_some_and(|timeline| timeline.following)
    }

    /// debug_growth returns the read of the rows after the tail of the shown timeline while it follows, or None.
    pub fn debug_growth(&self) -> Result<Option<Reading>, String> {
        let Some(timeline) = self
            .debug
            .timeline
            .as_ref()
            .filter(|_| self.debug_following())
        else {
            return Ok(None);
        };
        let mut request = timeline.filter.query()?;
        request.insert("order".into(), "asc".into());
        request.insert("limit".into(), PAGE_ROWS.into());
        request.insert("since".into(), json!(timeline.tail));
        Ok(Some(Reading {
            request,
            token: timeline.token,
        }))
    }

    /// debug_grown takes the rows that the files grew by and returns whether the timeline changed: the rows that it does not hold are
    /// added and counted, and the tail of the read is kept. A read for a timeline that was replaced or stopped following is dropped,
    /// and a read that fails stops following.
    pub fn debug_grown(&mut self, token: u64, read: Result<Page, String>) -> Result<bool, String> {
        let page = match read {
            Ok(page) => page,
            Err(error) => {
                if let Some(timeline) = self.debug.timeline.as_mut() {
                    timeline.following = false;
                }
                return Err(self.timeline_failed("follow", error));
            }
        };
        let Some(timeline) = self
            .debug
            .timeline
            .as_mut()
            .filter(|timeline| timeline.token == token && timeline.following)
        else {
            return Ok(false);
        };
        let held = timeline.rows.len() + timeline.omitted;
        timeline.with_page(&page.rows, false);
        let added = timeline.rows.len() + timeline.omitted - held;
        timeline.appended += added;
        let moved = timeline.tail != page.tail;
        timeline.tail = page.tail.clone();
        self.timeline_rejected(&page);
        Ok(added > 0 || moved || !page.rejected.is_empty())
    }

    /// debug_follow runs `core.debug.timeline.follow {on}` and returns whether it resumed following, which first reads what grew;
    /// the same state again changes nothing.
    pub fn debug_follow(&mut self, params: &Value) -> Result<bool, String> {
        let on = params["on"]
            .as_bool()
            .ok_or_else(|| format!("timeline follow must be a boolean, found {}", params["on"]))?;
        self.shown_timeline()?;
        let Some(timeline) = self
            .debug
            .timeline
            .as_mut()
            .filter(|timeline| timeline.following != on)
        else {
            return Ok(false);
        };
        timeline.following = on;
        self.debug.error = None;
        Ok(on)
    }

    /// debug_told keeps whether the host was told that the view follows and returns the state to tell when it changed.
    pub fn debug_told(&mut self) -> Option<bool> {
        let following = self.debug_following();
        (following != self.debug.told).then(|| {
            self.debug.told = following;
            following
        })
    }

    /// debug_follow_refused shows the error of a refused `debugFollow`.
    pub fn debug_follow_refused(&mut self, error: String) {
        let text = self.timeline_failed("follow", error);
        self.fail("debug", text);
    }

    /// timeline_status returns the value of the shown timeline in the status `core.debug`, or null.
    pub fn timeline_status(&self) -> Value {
        self.debug
            .timeline
            .as_ref()
            .map_or(Value::Null, Timeline::status)
    }
}
