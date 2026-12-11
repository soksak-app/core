//! The event writer of the layer `workbench` for one window ([writers](../../../docs/spec/logging.md#writers)): the workbench queues
//! the start of its window, `workbench.start`, and a record `workbench.record.error` for each error that it shows, and delivers them to
//! the writer of the host in batches through the host call `log`. The workbench runs in the process of the host, so it reads the wall
//! clock and the monotonic clock of the host at each event, as a producer of the host does, and the writer of the host applies the
//! policy in force to each event of a batch.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use soksak_host::{
    bounds::{RECORD_PLACE_BYTES, RECORD_TEXT_BYTES, cut_text},
    event_log::monotonic_ns,
};

use crate::{host_calls::Calls, shell::Model};

/// BATCH_EVENTS is the most events of one call `log`, the bound of a batch of the page ([bounds](../../../docs/spec/logging.md#bounds)).
pub const BATCH_EVENTS: usize = 256;

/// URL is the address of the start of a workbench that is no document.
pub const URL: &str = "gpuikit://workbench";

/// command_event returns `workbench.command` of a command request that ended after micros: its name and ok, at the level debug, or
/// at the level warn with error, the code and the text of its failure ([entrances](../../../docs/spec/logging.md#entrances)).
pub fn command_event(name: &str, micros: u64, error: Option<&str>) -> Event {
    let mut fields = json!({"name": name, "micros": micros, "ok": error.is_none()});
    let level = match error {
        Some(error) => {
            fields["error"] = json!(error);
            "warn"
        }
        None => "debug",
    };
    Event::now(level, "workbench.command", fields)
}

/// Event is one queued event of the workbench: the clocks at its occurrence, its level, its name and its fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub ts_us: u64,
    pub mono_ns: u64,
    pub level: &'static str,
    pub event: &'static str,
    pub fields: Value,
}

impl Event {
    /// now returns the event name at the level level with fields, read at the wall clock and the monotonic clock of now.
    pub(crate) fn now(level: &'static str, event: &'static str, fields: Value) -> Self {
        // default: a wall clock before the epoch gives 0, which the writer of the host refuses with its error.
        let ts_us = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_micros() as u64);
        Self {
            ts_us,
            mono_ns: monotonic_ns(),
            level,
            event,
            fields,
        }
    }
}

/// start_identity writes the random bytes raw as a version 4 UUID, the form of the page identity of the main page and of the start of
/// the mygo workbench.
fn start_identity(mut raw: [u8; 16]) -> String {
    raw[6] = raw[6] & 0x0f | 0x40;
    raw[8] = raw[8] & 0x3f | 0x80;
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    format!(
        "{}-{}-{}-{}-{}",
        hex(&raw[..4]),
        hex(&raw[4..6]),
        hex(&raw[6..8]),
        hex(&raw[8..10]),
        hex(&raw[10..])
    )
}

impl Model {
    /// record_start queues `workbench.start` with the time at which the workbench of the window started, in milliseconds since the
    /// epoch, and the address [URL], before every event that the model queued while the workbench was built, which belong to that
    /// start.
    pub fn record_start(&mut self, started: SystemTime) {
        // default: a wall clock before the epoch gives 0, which states a clock that is wrong.
        let started_at = started
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        let mut raw = [0u8; 16];
        match (self.random.0)(&mut raw) {
            Ok(()) => self.start = start_identity(raw),
            Err(error) => self.fail("workbench start", error),
        }
        self.started_at = started_at;
        self.events.insert(
            0,
            Event::now(
                "info",
                "workbench.start",
                json!({"started_at": started_at, "url": URL}),
            ),
        );
    }

    /// record_error queues the record `workbench.record.error` of the error text of the place place that the window shows, its place
    /// and its text cut to their bounds with `truncated` when a cut took bytes ([bounds](../../../docs/spec/logging.md#bounds)).
    pub fn record_error(&mut self, place: &str, text: &str) {
        self.record("error", "workbench.record.error", place, text);
    }

    /// record_info queues the record `workbench.record.info` of the text text at the place place, a state without a failure.
    pub fn record_info(&mut self, place: &str, text: &str) {
        self.record("info", "workbench.record.info", place, text);
    }

    /// record_notice queues the record `workbench.record.info` of a notice of the kind kind, other than `error`, with the title title
    /// that appeared at the place place: its text is the log line `notice <kind>: <where>: <title>`
    /// ([notices](../../../docs/spec/notifications.md#notices)).
    pub fn record_notice(&mut self, place: &str, kind: &str, title: &str) {
        let line = format!("notice {kind}: {place}: {title}");
        self.record("info", "workbench.record.info", place, &line);
    }

    /// record queues the record event at level with its place and its text cut to their bounds, with `truncated` when a cut took
    /// bytes ([bounds](../../../docs/spec/logging.md#bounds)).
    fn record(&mut self, level: &'static str, event: &'static str, place: &str, text: &str) {
        let (place, place_cut) = cut_text(place, RECORD_PLACE_BYTES);
        let (text, text_cut) = cut_text(text, RECORD_TEXT_BYTES);
        let mut fields = json!({"where": place, "text": text});
        if place_cut || text_cut {
            fields["truncated"] = json!(true);
        }
        self.events.push(Event::now(level, event, fields));
    }

    /// record_view_event_cancel queues `workbench.view.event.cancel` with plugin, surface and event, the view event of the view of
    /// surface of plugin that the window does not deliver, such as a status value that a newer value replaced during a run
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    pub fn record_view_event_cancel(&mut self, plugin: &str, surface: &str, event: &str) {
        self.events.push(Event::now(
            "debug",
            "workbench.view.event.cancel",
            json!({"plugin": plugin, "surface": surface, "event": event}),
        ));
    }

    /// record_tab_state_orphan queues `workbench.tab.state.orphan` with the key tab of the entry that the reconcile of the tab state
    /// store at load removed ([memory saver events](../../../docs/spec/logging.md#memory-saver-events)).
    pub fn record_tab_state_orphan(&mut self, tab: &str) {
        self.events.push(Event::now(
            "info",
            "workbench.tab.state.orphan",
            json!({"tab": tab}),
        ));
    }

    /// record_tab_state_stored queues `workbench.tab.state.stored` with the key tab of the entry that the tab state store wrote and
    /// bytes, the size of the written file ([memory saver events](../../../docs/spec/logging.md#memory-saver-events)).
    pub fn record_tab_state_stored(&mut self, tab: &str, bytes: u64) {
        self.events.push(Event::now(
            "debug",
            "workbench.tab.state.stored",
            json!({"tab": tab, "bytes": bytes}),
        ));
    }

    /// status_late queues `workbench.status.late` of a value of the status status of the tab that a watch delivered after the follow
    /// of that status ended, which changes no state and shows no error
    /// ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
    pub fn status_late(&mut self, tab: &str, status: &str) {
        self.events.push(Event::now(
            "info",
            "workbench.status.late",
            json!({"tab": tab, "status": status}),
        ));
    }

    /// take_batch takes the first [BATCH_EVENTS] queued events, None while none is queued.
    pub fn take_batch(&mut self) -> Option<Vec<Event>> {
        if self.events.is_empty() {
            return None;
        }
        let count = self.events.len().min(BATCH_EVENTS);
        Some(self.events.drain(..count).collect())
    }
}

/// send delivers events, the events of the start start, to the writer of the host with the request `{action: "batch", events}` of
/// the host call `log`, which is the argument itself, as the host takes it.
pub fn send(calls: &Calls, start: &str, events: Vec<Event>) -> Result<(), String> {
    let events: Vec<Value> = events
        .into_iter()
        .map(|event| {
            json!({
                "ts_us": event.ts_us, "mono_ns": event.mono_ns, "level": event.level, "event": event.event,
                "fields": event.fields, "start": start,
            })
        })
        .collect();
    calls("log", json!({"action": "batch", "events": events})).map(drop)
}
