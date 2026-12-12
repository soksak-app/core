//! Document regions in a surface page. This is the "document region" of docs/spec/native-surfaces.md.
//!
//! A surface page attaches an external document to one of its elements. The host places a document webview inside the
//! webview of that surface, lays it out with the insets that the page reported, and sends the document state only to
//! that surface. The document webview is a subview of the surface webview, so it moves and hides together with the
//! surface. It is closed when the surface is removed or the surface page is loaded again.
//!
//! Commands run outside the main thread and native work runs on the main thread. A cleanup that started on the main
//! thread is not awaited.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::framework::{Manager, Webview, Window};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::application_log::{log_error, log_failure};
use crate::event_log::Level;
use crate::event_record::emit_host;
use crate::exposure::{self, on_main};
use crate::platform::{self, DocumentOptions, Handle, Platform};
use crate::presentation_wait::{
    PresentationWait, ViewPlacement, presentation_abandoned_payload, trace_presentation_join,
};
use crate::source_origins::ViewSourceOrigins;
use crate::surfaces::{Placement, require_region, surface_handle};
use crate::surfaces::{ViewStart, view_origin_directory};
use crate::view_lifecycle::{
    ViewLifecycle, ViewSpec, is_queue_full, view_process_ended_event, view_stop_reason,
    view_stopped_event,
};
use crate::windows::{
    ViewSourceEventStream, WindowData, emit_window, window_data, window_data_if_registered,
    with_native_owner,
};

/// The directory inside the configuration directory that holds the persistent site data of document regions. It differs
/// from the storage of the app document.
/// (docs/spec/native-surfaces.md#document-regions).
pub(crate) const DOCUMENT_DATA: &str = "document-data";
/// The folder of the configuration directory that holds the data folder of each plugin, which its views read from their start values
/// (docs/spec/native-surfaces.md#view-surfaces).
pub(crate) const PLUGIN_DATA: &str = "plugin-data";

/// A document region call of a surface page. Each call uses only the fields that it needs.
#[derive(Clone, Debug, Deserialize)]
pub struct Request {
    pub surface: String,
    pub document: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub zoom: Option<f64>,
    #[serde(default)]
    pub offset: Option<i32>,
    /// The JSON value that documentPost sends to a plugin document.
    #[serde(default)]
    pub message: Option<serde_json::Value>,
    /// The stream of a subscribe request: elements or requests.
    #[serde(default)]
    pub stream: String,
    /// The subscription of an unsubscribe request.
    #[serde(default)]
    pub handle: Option<u64>,
    /// The base64 interactionState that documentAttach restores into the new region before its first load.
    #[serde(default, rename = "interactionState")]
    pub interaction_state: Option<String>,
    /// The capture options of a documentCapture request.
    #[serde(default)]
    pub options: Option<CaptureOptions>,
}

/// The options argument of documentCapture. Native serves the still and scroll modes, so a sequence is validated and then refused,
/// and any other mode is refused.
#[derive(Clone, Debug, Deserialize)]
pub struct CaptureOptions {
    pub mode: String,
    /// The interval of a sequence, above zero.
    #[serde(default)]
    pub every: Option<i64>,
    /// The frame count of a sequence, above zero when `for` is absent.
    #[serde(default)]
    pub count: Option<i64>,
    /// The duration of a sequence, above zero when `count` is absent.
    #[serde(default, rename = "for")]
    pub for_: Option<i64>,
}

/// The reply of native to a capture: the path of the written PNG, or the frames of a sequence.
#[derive(Clone, Debug, PartialEq)]
pub enum CaptureResult {
    Path(String),
    Frames { frames: Vec<String>, count: u64 },
}

/// The reply of documentQuery: whether the region plays audible media, whether capture is active and whether a frame holds a
/// form flag (docs/spec/plugins.md#memory-saver).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Report {
    pub media: bool,
    pub capture: bool,
    pub form: bool,
}

/// Turns the query reply of native, {media, capture, form} or {error}, into the report of the document, or into the error
/// that names the document.
pub fn parse_report(document: &str, reply: &str) -> Result<Report, String> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Reply {
        Failure { error: String },
        Report(Report),
    }
    match serde_json::from_str::<Reply>(reply) {
        Ok(Reply::Failure { error }) => Err(format!("document {document}: {error}")),
        Ok(Reply::Report(report)) => Ok(report),
        _ => Err(format!(
            "document {document} answered an invalid query reply: {reply}"
        )),
    }
}

/// One match of a box query: its border box in CSS pixels of the region and the requested computed style values
/// (docs/spec/native-surfaces.md#box-query).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DocumentBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub style: BTreeMap<String, String>,
}

/// The reply of documentBoxes: the number of matches of the selector, whether the reply holds fewer matches than that number,
/// and the box of each match in document order.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Boxes {
    pub total: u64,
    pub truncated: bool,
    pub boxes: Vec<DocumentBox>,
}

/// Turns the box reply of native, {total, truncated, boxes} or {error}, into the boxes. A reply {error} is the refusal of native and
/// its text is the error unchanged; a value that is not a box reply, with a field missing or of another type, is an invalid reply.
pub fn parse_boxes(reply: &str) -> Result<Boxes, String> {
    #[derive(Deserialize)]
    struct Refusal {
        error: String,
    }
    if let Ok(Refusal { error }) = serde_json::from_str::<Refusal>(reply) {
        return Err(error);
    }
    serde_json::from_str::<Boxes>(reply)
        .map_err(|_| format!("document boxes answered an invalid reply: {reply}"))
}

/// The reply of a stream subscription: the handle that ends it.
#[derive(Serialize)]
pub struct Subscription {
    pub handle: u64,
}

/// A change of the collection of a stream of a document region, which the caller applies to the native document.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamEffect {
    pub key: Key,
    pub stream: String,
    pub on: bool,
}

/// One message of a document stream for one subscription, which is sent only to the surface that made the subscription.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamDelivery {
    pub surface: String,
    pub handle: u64,
    pub stream: String,
    pub message: Value,
}

/// The outcome of a stream message of native. ack is true for a snapshot, which native is acknowledged with seq after the deliveries.
#[derive(Debug, Default, PartialEq)]
pub struct StreamResult {
    pub deliveries: Vec<StreamDelivery>,
    pub ack: bool,
    pub seq: u64,
}

/// The event of a stream message, sent to the window of the surface that made the subscription.
#[derive(Clone, Serialize)]
struct StreamEvent {
    surface: String,
    document: String,
    stream: String,
    handle: u64,
    message: Value,
}

/// A message of a plugin document, {"message": value} or {"error": reason}: the payload of the document-message
/// event of the owning surface, or the reason that the host writes to the application log.
pub enum Message {
    Forward(serde_json::Value),
    Failure(String),
}

pub fn document_message(surface: &str, document: &str, value: &str) -> Result<Message, String> {
    let received: serde_json::Value = serde_json::from_str(value)
        .map_err(|error| format!("document message {document} is not JSON: {error}"))?;
    if let Some(reason) = received.get("error").and_then(|reason| reason.as_str()) {
        return Ok(Message::Failure(reason.to_string()));
    }
    match received.get("message") {
        Some(message) => Ok(Message::Forward(serde_json::json!({
            "surface": surface,
            "document": document,
            "message": message,
        }))),
        None => Err(format!(
            "document message {document} has neither message nor error"
        )),
    }
}

impl Request {
    /// The text scale of the document (docs/spec/text-size.md). It is an error when it is absent or not a finite
    /// positive number.
    /// The interactionState that documentAttach restores, or None. An empty value is an error.
    pub fn restore_state(&self) -> Result<Option<&str>, String> {
        match self.interaction_state.as_deref() {
            Some("") => Err("document interactionState must not be empty".into()),
            state => Ok(state),
        }
    }

    pub fn zoom_factor(&self) -> Result<f64, String> {
        match self.zoom {
            Some(zoom) if zoom.is_finite() && zoom > 0.0 => Ok(zoom),
            _ => Err("document zoom must be a finite positive number".into()),
        }
    }
}

/// The value of the document-state event.
#[derive(Clone, Serialize)]
struct State {
    surface: String,
    document: String,
    state: Value,
}

#[derive(Clone, Serialize)]
struct Event {
    surface: String,
    document: String,
    event: Value,
}

/// A pair of a surface and a document name.
pub type Key = (String, String);

/// Checks that the calling surface caller is request.surface and that the document name is valid, and returns the key.
/// When caller is None, the calling webview is not a surface of this window.
pub fn check(caller: Option<&str>, request: &Request) -> Result<Key, String> {
    if caller != Some(request.surface.as_str()) {
        return Err(format!(
            "this document is not surface {:?}",
            request.surface
        ));
    }
    if !valid_name(&request.document) {
        return Err(format!("invalid document name {:?}", request.document));
    }
    Ok((request.surface.clone(), request.document.clone()))
}

/// Reports whether name is a document region name: a lowercase letter or digit, then up to 63 lowercase letters, digits
/// or hyphens. The root document of a surface has the empty name, which is not a document region name.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The stream names of a document region (docs/spec/native-surfaces.md#document-streams).
const ELEMENTS: &str = "elements";
const REQUESTS: &str = "requests";

/// The number of request entries that a document region keeps for a new subscription.
const REQUEST_LOG_LIMIT: usize = 200;

/// The text of a stream message that is not a JSON object with the fields of the stream protocol.
const NOT_JSON: &str = "document stream message is not JSON";

/// Checks that a stream name is elements or requests.
fn check_stream(name: &str) -> Result<(), String> {
    match name {
        ELEMENTS | REQUESTS => Ok(()),
        _ => Err(format!("unknown document stream {name:?}")),
    }
}

/// Returns the error of an acknowledgement that native refuses. It names the document, the stream and the seq.
pub fn stream_ack_refusal(key: &Key, stream: &str, seq: u64) -> String {
    format!(
        "document {:?} stream {stream}: seq {seq} was not sent",
        key.1
    )
}

/// Reads a string field of a stream message. A missing or null field is the empty text.
fn text_field(value: Option<&Value>) -> Result<String, String> {
    match value {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(NOT_JSON.to_string()),
    }
}

/// A subscription of a stream of a document region.
struct Subscriber {
    key: Key,
    stream: String,
}

/// The request log of a document region: the most recent entries and the number of entries dropped since the last reset.
#[derive(Default)]
struct RequestLog {
    entries: Vec<Value>,
    dropped: u64,
}

/// The entries message of the request log: the entries and the dropped count.
fn entries_message(log: &RequestLog) -> Value {
    json!({"type": "entries", "entries": log.entries, "dropped": log.dropped})
}

#[derive(Default)]
struct StreamState {
    next: u64,
    subscribers: BTreeMap<u64, Subscriber>,
    logs: HashMap<Key, RequestLog>,
}

impl StreamState {
    fn count(&self, key: &Key, stream: &str) -> usize {
        self.subscribers
            .values()
            .filter(|subscriber| subscriber.key == *key && subscriber.stream == stream)
            .count()
    }

    /// The message of each subscription of a stream of the region, in the order of the handles.
    fn deliveries(&self, key: &Key, stream: &str, message: &Value) -> Vec<StreamDelivery> {
        self.subscribers
            .iter()
            .filter(|(_, subscriber)| subscriber.key == *key && subscriber.stream == stream)
            .map(|(handle, _)| StreamDelivery {
                surface: key.0.clone(),
                handle: *handle,
                stream: stream.to_string(),
                message: message.clone(),
            })
            .collect()
    }

    /// Removes the subscriptions whose region matches and returns the turn-off effects of the element streams that lose their
    /// last subscriber. The request collection of a region does not depend on its subscriptions, so it has no effect.
    fn remove_subscriptions(&mut self, matches: impl Fn(&Key) -> bool) -> Vec<StreamEffect> {
        let mut lost = BTreeSet::new();
        self.subscribers.retain(|_, subscriber| {
            if matches(&subscriber.key) {
                lost.insert((subscriber.key.clone(), subscriber.stream.clone()));
                false
            } else {
                true
            }
        });
        lost.into_iter()
            .filter(|(key, stream)| stream == ELEMENTS && self.count(key, stream) == 0)
            .map(|(key, stream)| StreamEffect {
                key,
                stream,
                on: false,
            })
            .collect()
    }

    /// Removes the subscriptions and the request logs of the closed regions that match. A closed region has no native stream
    /// left to turn off, so no effect is returned.
    fn remove_regions(&mut self, matches: impl Fn(&Key) -> bool) {
        self.remove_subscriptions(&matches);
        self.logs.retain(|key, _| !matches(key));
    }
}

/// The stream subscriptions and the request logs of the document regions of a window. The host counts the subscriptions of each
/// region and stream; the first elements subscription turns the collection of the element tree on and the last removal turns it
/// off. A region collects its requests and keeps its request log from its attach to its removal, whether a page subscribes or not
/// (docs/spec/native-surfaces.md#document-streams). The methods do not call native, so the caller applies the returned effects on
/// the main thread.
#[derive(Default)]
pub struct Streams(Mutex<StreamState>);

impl Streams {
    fn lock(&self) -> MutexGuard<'_, StreamState> {
        self.0
            .lock()
            // default: a thread that stopped while holding the lock changed the maps only by one insert, remove or read, so the
            // state is consistent, and that stop was already reported as a panic report.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Creates the request log of a region that is being attached and returns the effect that turns its request collection on.
    /// It is an error when the region already has a request log.
    pub fn attach(&self, key: &Key) -> Result<Vec<StreamEffect>, String> {
        let mut state = self.lock();
        if state.logs.contains_key(key) {
            return Err(format!("document {:?} already has a request log", key.1));
        }
        state.logs.insert(key.clone(), RequestLog::default());
        Ok(vec![StreamEffect {
            key: key.clone(),
            stream: REQUESTS.to_string(),
            on: true,
        }])
    }

    /// Registers a subscription of a stream on the region key. It returns the handle, the effects to apply, and the first message
    /// of the subscriber, which is the request log of a requests subscription. A requests subscription of a region without a
    /// request log is an error.
    pub fn subscribe(
        &self,
        key: &Key,
        stream: &str,
    ) -> Result<(u64, Vec<StreamEffect>, Option<Value>), String> {
        check_stream(stream)?;
        let mut state = self.lock();
        let initial = if stream == REQUESTS {
            let log = state
                .logs
                .get(key)
                .ok_or_else(|| format!("document {:?} has no request log", key.1))?;
            Some(entries_message(log))
        } else {
            None
        };
        state.next += 1;
        let handle = state.next;
        state.subscribers.insert(
            handle,
            Subscriber {
                key: key.clone(),
                stream: stream.to_string(),
            },
        );
        let mut effects = Vec::new();
        if stream == ELEMENTS && state.count(key, stream) == 1 {
            effects.push(StreamEffect {
                key: key.clone(),
                stream: stream.to_string(),
                on: true,
            });
        }
        Ok((handle, effects, initial))
    }

    /// Removes a subscription whose stream native refused to turn on. No effect is returned, because native did not turn the stream on.
    pub fn abandon(&self, handle: u64) {
        self.lock().subscribers.remove(&handle);
    }

    /// Ends the subscription handle of the region key. It is an error when the handle is not a subscription of that region.
    pub fn unsubscribe(&self, key: &Key, handle: u64) -> Result<Vec<StreamEffect>, String> {
        let mut state = self.lock();
        let stream = match state.subscribers.get(&handle) {
            Some(subscriber) if subscriber.key == *key => subscriber.stream.clone(),
            _ => {
                return Err(format!(
                    "document stream handle {handle} is not subscribed to document {:?}",
                    key.1
                ));
            }
        };
        state.subscribers.remove(&handle);
        let mut effects = Vec::new();
        if stream == ELEMENTS && state.count(key, &stream) == 0 {
            effects.push(StreamEffect {
                key: key.clone(),
                stream,
                on: false,
            });
        }
        Ok(effects)
    }

    /// Removes the subscriptions of a closed region and releases its request log.
    pub fn remove_region(&self, key: &Key) {
        self.lock().remove_regions(|region| region == key);
    }

    /// Removes the subscriptions of the closed regions of a surface and releases their request logs.
    pub fn remove_surface(&self, surface: &str) {
        self.lock().remove_regions(|region| region.0 == surface);
    }

    /// Removes every subscription of the main page of a window and returns the turn-off effects of the element streams that lose
    /// their last subscriber. Every subscription of a window is made by its main page, so this ends the subscriptions of all
    /// surfaces of the window. The regions remain until the page loads again, so they keep their request collection and their
    /// request logs.
    pub fn remove_page(&self) -> Vec<StreamEffect> {
        self.lock().remove_subscriptions(|_| true)
    }

    /// The number of subscriptions of a stream of a region.
    pub fn subscribers(&self, key: &Key, stream: &str) -> usize {
        self.lock().count(key, stream)
    }

    /// The number of entries in the request log of a region and the number of entries it dropped since the last reset, or None
    /// for a region without a request log.
    pub fn log_state(&self, key: &Key) -> Option<(usize, u64)> {
        self.lock()
            .logs
            .get(key)
            .map(|log| (log.entries.len(), log.dropped))
    }

    /// Handles one stream message of native for the region key. A request entry for a region without a request log arrives after
    /// the removal of the region, whose document is closing, so it is not kept.
    pub fn deliver(&self, key: &Key, value: &str) -> Result<StreamResult, String> {
        let envelope: Value = serde_json::from_str(value).map_err(|_| NOT_JSON.to_string())?;
        let stream = text_field(envelope.get("stream"))?;
        let message = envelope
            .get("message")
            .ok_or_else(|| NOT_JSON.to_string())?;
        let kind = text_field(message.get("type"))?;
        let seq = match message.get("seq") {
            None | Some(Value::Null) => None,
            Some(seq) => Some(seq.as_u64().ok_or_else(|| NOT_JSON.to_string())?),
        };
        let entries = match message.get("entries") {
            None | Some(Value::Null) => None,
            Some(Value::Array(entries)) => Some(entries.clone()),
            Some(_) => return Err(NOT_JSON.to_string()),
        };
        check_stream(&stream)?;
        let mut state = self.lock();
        match (stream.as_str(), kind.as_str()) {
            (ELEMENTS, "snapshot") => {
                let seq = seq.ok_or_else(|| {
                    r#"document stream "elements" snapshot has no seq"#.to_string()
                })?;
                let deliveries = state.deliveries(key, ELEMENTS, message);
                Ok(StreamResult {
                    deliveries,
                    ack: true,
                    seq,
                })
            }
            (REQUESTS, "entries") => {
                let entries = entries.ok_or_else(|| {
                    r#"document stream "requests" entries message has no entries"#.to_string()
                })?;
                let Some(log) = state.logs.get_mut(key) else {
                    return Ok(StreamResult::default());
                };
                log.entries.extend(entries.iter().cloned());
                if log.entries.len() > REQUEST_LOG_LIMIT {
                    let overflow = log.entries.len() - REQUEST_LOG_LIMIT;
                    log.dropped += overflow as u64;
                    log.entries.drain(..overflow);
                }
                let body = json!({"type": "entries", "entries": entries, "dropped": log.dropped});
                let deliveries = state.deliveries(key, REQUESTS, &body);
                Ok(StreamResult {
                    deliveries,
                    ..StreamResult::default()
                })
            }
            (_, "reset") => {
                if stream == REQUESTS
                    && let Some(log) = state.logs.get_mut(key)
                {
                    log.entries.clear();
                    log.dropped = 0;
                }
                let body = json!({"type": "reset"});
                let deliveries = state.deliveries(key, &stream, &body);
                Ok(StreamResult {
                    deliveries,
                    ..StreamResult::default()
                })
            }
            _ => Err(format!(
                "document stream {stream:?} sent an unknown message type {kind:?}"
            )),
        }
    }
}

/// The document regions of a window. The value is the address of the document webview, and 0 for a region that is being
/// created.
#[derive(Default)]
pub struct Documents(
    Mutex<HashMap<Key, Handle>>,
    ViewChannels,
    ViewLifecycle,
    PresentationWait,
    Mutex<std::collections::HashSet<String>>,
);

impl Documents {
    /// Returns the failures and the records of the view surfaces of the window.
    pub fn lifecycle(&self) -> &ViewLifecycle {
        &self.2
    }

    /// Whether a close removed the surface. A relay comes from a view, so a surface that is created again has its view before
    /// any relay of it. The workbench can relay a registration of a
    /// view while the close of its surface runs, and the host discards that relay (docs/spec/exposure.md#relay).
    pub fn surface_ended(&self, surface: &str) -> bool {
        self.ended().contains(surface)
    }

    /// Marks the surface as removed by a close.
    pub(crate) fn end_surface(&self, surface: &str) {
        self.ended().insert(surface.to_string());
    }

    fn ended(&self) -> std::sync::MutexGuard<'_, std::collections::HashSet<String>> {
        self.4
            .lock()
            // default: the set is only changed by one insert or remove, so it is consistent after a thread stopped while it
            // held the lock.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The presentation wait of the views of the window (presentation_wait.rs).
    pub fn presentation(&self) -> &PresentationWait {
        &self.3
    }
}

#[cfg(feature = "diagnostics")]
impl Documents {
    /// Returns the number of names of the document regions, including the names whose document is being created.
    pub fn count(&self) -> usize {
        self.lock().len()
    }

    /// Returns the document regions whose document is created, with the address of each document. A name that is being
    /// created has the address 0 and is not returned.
    pub fn attached(&self) -> Vec<(Key, Handle)> {
        self.lock()
            .iter()
            .filter(|(_, handle)| **handle != 0)
            .map(|(key, handle)| (key.clone(), *handle))
            .collect()
    }
}

impl Documents {
    /// The view channels of the window. A view record leaves with the view of its surface.
    pub fn views(&self) -> &ViewChannels {
        &self.1
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Key, Handle>> {
        self.0
            .lock()
            // default: a thread that stopped while holding the lock also changed the map only by one insert, remove or
            // read, so the map is consistent, and that stop was already reported as a panic report.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Takes a name. It is an error when the same name already exists.
    pub fn reserve(&self, key: &Key) -> Result<(), String> {
        let mut all = self.lock();
        if all.contains_key(key) {
            return Err(format!("document {:?} is already attached", key.1));
        }
        all.insert(key.clone(), 0);
        Ok(())
    }

    /// Writes the address of the created document to the taken name. It is false when the name was removed in the
    /// meantime.
    pub fn set(&self, key: &Key, handle: Handle) -> bool {
        match self.lock().get_mut(key) {
            Some(slot) => {
                *slot = handle;
                true
            }
            None => false,
        }
    }

    /// Returns the address of a created document.
    pub fn get(&self, key: &Key) -> Result<Handle, String> {
        match self.lock().get(key) {
            Some(&handle) if handle != 0 => Ok(handle),
            _ => Err(format!("document {:?} is not attached", key.1)),
        }
    }

    /// Removes a name and returns the address of its document. The address is 0 when the name was being created.
    pub fn remove(&self, key: &Key) -> Result<Handle, String> {
        let handle = self
            .lock()
            .remove(key)
            .ok_or_else(|| format!("document {:?} is not attached", key.1))?;
        if key.1 == VIEW_NAME {
            self.1.forget(&key.0);
        }
        Ok(handle)
    }

    /// Removes every name of a surface and returns the addresses of the created documents.
    pub fn remove_surface(&self, surface: &str) -> Vec<Handle> {
        let mut removed = Vec::new();
        self.1.forget(surface);
        self.lock().retain(|key, handle| {
            if key.0 != surface {
                return true;
            }
            if *handle != 0 {
                removed.push(*handle);
            }
            false
        });
        removed
    }

    /// The key of each address of a created document.
    pub fn names(&self) -> HashMap<Handle, Key> {
        self.lock()
            .iter()
            .filter(|&(_, &handle)| handle != 0)
            .map(|(key, &handle)| (handle, key.clone()))
            .collect()
    }

    /// The addresses of created documents.
    pub fn all(&self) -> Vec<Handle> {
        self.lock()
            .values()
            .copied()
            .filter(|&handle| handle != 0)
            .collect()
    }
}

/// The text of the view channel script that each view configuration runs (docs/spec/native-surfaces.md#view-surfaces). The
/// application sets it once at startup from the bundled frontend.
static VIEW_CHANNEL: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Sets the view channel script. It is an error when the script is already set.
pub fn set_view_channel(text: &str) -> Result<(), String> {
    VIEW_CHANNEL
        .set(text.to_string())
        .map_err(|_| "the view channel script is already set".to_string())
}

/// The view channel of one view surface: the plugin, the ready document, which is the page identity of the view, and the
/// performance.timeOrigin that the ready document states. An empty document and a zero time origin mean that no ready document
/// is recorded (docs/spec/plugin-processes.md, rule 4).
#[derive(Clone)]
enum ViewProject {
    Unbound,
    Bound(Option<String>),
}

struct ViewChannel {
    project: ViewProject,
    plugin: String,
    document: String,
    time_origin: f64,
    origin: ViewOrigin,
    /// Set by the first ready message of the view, which writes host.trace.view.process-ready once.
    process_ready: bool,
    /// The navigations that the last document state of the view reported. A higher count starts a new document.
    navigations: u64,
    /// The calls that the view has open, by id, with the plugin and the command of each.
    calls: BTreeMap<u64, String>,
    /// Set by the first call of the view. A view.error after it is shown on the error display path only.
    called: bool,
}

/// The local identity of one native view document. It does not depend on a native handle, which can be reused after release.
#[derive(Clone, Debug)]
struct ViewOrigin {
    instance: std::sync::Arc<()>,
    generation: u64,
}

/// The result of checking a native callback before it enters the view channel.
#[derive(Debug, PartialEq, Eq)]
enum ViewIngress {
    Current,
    Cancelled,
    ProducerError(RetiredViewError),
}

#[derive(Debug, PartialEq, Eq)]
enum RetiredViewError {
    Channel(String),
    View(String),
}

/// The view channels of a window, by surface. A navigation clears the ready document, so a post cannot reach a document that
/// the view has not reported.
#[derive(Default)]
pub struct ViewChannels(Mutex<HashMap<String, ViewChannel>>);

#[derive(Deserialize)]
struct ViewReceived {
    message: Option<Value>,
    error: Option<String>,
}

/// Parses errors from a retired view while leaving valid calls and replies for cancellation.
fn retired_view_error(surface: &str, value: &str) -> Option<RetiredViewError> {
    let received: ViewReceived = match serde_json::from_str(value) {
        Ok(received) => received,
        Err(error) => {
            return Some(RetiredViewError::Channel(format!(
                "{surface}: view message is not JSON: {error}"
            )));
        }
    };
    if let Some(error) = received.error {
        return Some(RetiredViewError::Channel(error));
    }
    let Some(message) = received.message else {
        return Some(RetiredViewError::Channel(format!(
            "{surface}: view message has neither message nor error"
        )));
    };
    let Some(fields) = message.as_object() else {
        let error = match serde_json::from_value::<ViewEvent>(message) {
            Err(error) => error,
            Ok(_) => return None,
        };
        return Some(RetiredViewError::Channel(format!(
            "{surface}: view event is not an object: {error}"
        )));
    };
    match fields.get("event").and_then(Value::as_str) {
        Some("view.error") => {}
        Some("view.ready") => return None,
        Some(event) => {
            return Some(RetiredViewError::Channel(format!(
                "{surface}: view event {event:?} is unknown"
            )));
        }
        None if fields.get("reply").is_some_and(|value| !value.is_null())
            || fields.get("command").is_some_and(|value| !value.is_null())
            || fields.get("cancel").is_some_and(|value| !value.is_null()) =>
        {
            return None;
        }
        None => {
            let error = match serde_json::from_value::<ViewEvent>(message) {
                Err(error) => error,
                Ok(_) => return None,
            };
            return Some(RetiredViewError::Channel(format!(
                "{surface}: view event is not an object: {error}"
            )));
        }
    }
    let Some(reason) = message
        .get("reason")
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
    else {
        return Some(RetiredViewError::Channel(format!(
            "{surface}: view.error has no reason"
        )));
    };
    if is_queue_full(reason) {
        Some(RetiredViewError::Channel(reason.to_string()))
    } else {
        Some(RetiredViewError::View(reason.to_string()))
    }
}

/// Writes an error produced by a retired view with the plugin and surface captured by its callback.
fn report_retired_view_error(plugin: &str, surface: &str, error: RetiredViewError) {
    match error {
        RetiredViewError::Channel(reason) => log_error("view channel", reason),
        RetiredViewError::View(reason) => log_error(&format!("view {plugin} {surface}"), reason),
    }
}

/// Stops dispatch when a callback belongs to a retired view, while retaining its explicit producer error.
fn accept_view_message(
    channels: &ViewChannels,
    plugin: &str,
    surface: &str,
    origin: &ViewOrigin,
    value: &str,
) -> bool {
    match channels.ingress(surface, origin, value) {
        ViewIngress::Current => true,
        ViewIngress::Cancelled => false,
        ViewIngress::ProducerError(error) => {
            report_retired_view_error(plugin, surface, error);
            false
        }
    }
}

/// Writes the trace record for a callback canceled after its view identity retired.
fn record_view_message_cancelled(surface: &str, reason: &str) {
    emit_host(
        Level::Debug,
        "host.trace.view.callback-cancelled",
        json!({"surface": surface, "reason": reason}),
    );
}

/// Whether origin still owns surface in a window that has not been removed.
fn view_callback_retired_reason(
    window: &Window,
    surface: &str,
    origin: &ViewOrigin,
) -> Option<&'static str> {
    match window_data(window) {
        Err(_) => Some("window-closed"),
        Ok(data) if !data.documents.views().is_current(surface, origin) => Some("retired-origin"),
        Ok(_) => None,
    }
}

#[derive(Deserialize)]
struct ViewEvent {
    event: String,
    #[serde(default)]
    plugin: String,
    #[serde(default)]
    document: String,
    // The time origin stays a JSON value here, so a value of another type reaches the view.ready error instead of failing the
    // decoding of every view event.
    #[serde(default)]
    time_origin: Option<Value>,
    #[serde(default)]
    reason: String,
}

/// The document state of a view (docs/spec/native-surfaces.md, document-state). The decoder checks that loading is a JSON boolean; the
/// ready record follows navigations, because loading is also true for each progress change of a navigation.
#[derive(Deserialize)]
struct ViewState {
    #[allow(dead_code)]
    loading: bool,
    /// The URL of the document of the view, which WebKit reports as the committed URL.
    #[serde(default)]
    url: String,
    navigations: Option<u64>,
}

#[derive(Debug, PartialEq)]
enum ViewDispatch {
    Reply(Value),
    Call(Value),
    Log(ViewLogCall),
    Ready(Result<bool, String>),
}

#[derive(Clone, Debug, PartialEq)]
struct ViewLogCall {
    id: u64,
    plugin: String,
    surface: String,
    generation: u64,
    document: String,
    time_origin: f64,
    request: Value,
    request_error: Option<String>,
}

impl ViewChannels {
    /// Records that the view of surface made a call.
    pub fn mark_called(&self, surface: &str) {
        if let Some(channel) = self.lock().get_mut(surface) {
            channel.called = true;
        }
    }

    /// Reports whether the view of surface has made a call. A surface without a view has made none.
    pub fn has_called(&self, surface: &str) -> bool {
        self.lock()
            .get(surface)
            .is_some_and(|channel| channel.called)
    }

    fn dispatch(&self, surface: &str, value: &str) -> Result<ViewDispatch, String> {
        self.dispatch_with_decoder(surface, value, |value| {
            serde_json::from_str(value)
                .map_err(|error| format!("{surface}: view message is not JSON: {error}"))
        })
    }

    fn dispatch_with_decoder(
        &self,
        surface: &str,
        value: &str,
        mut decode: impl FnMut(&str) -> Result<ViewReceived, String>,
    ) -> Result<ViewDispatch, String> {
        let received = decode(value)?;
        let message = received.message.as_ref();
        if message.and_then(|message| message.get("reply")).is_some() {
            return self.reply_received(surface, received).map(|payload| {
                ViewDispatch::Reply(payload.expect("the reply field selected the reply handler"))
            });
        }
        let field = |name| {
            message
                .and_then(|message| message.get(name))
                .filter(|value| !value.is_null())
        };
        if field("command").is_some() || field("cancel").is_some() {
            if field("command").and_then(Value::as_str) == Some("runtime.log") {
                return self
                    .log_call_received(surface, received)
                    .map(ViewDispatch::Log);
            }
            return self.call_received(surface, received).map(|payload| {
                ViewDispatch::Call(payload.expect("a command or cancel selected the call handler"))
            });
        }
        Ok(ViewDispatch::Ready(
            self.message_received(surface, received),
        ))
    }

    fn log_call_received(
        &self,
        surface: &str,
        received: ViewReceived,
    ) -> Result<ViewLogCall, String> {
        let message = received
            .message
            .ok_or_else(|| format!("{surface}: view message has neither message nor error"))?;
        let id = message
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{surface}: runtime.log call has no integer id"))?;
        let mut request_error = if message
            .get("cancel")
            .is_some_and(|cancel| !cancel.is_null())
        {
            Some(format!(
                "view call {id} cancel must be true and name no command"
            ))
        } else if let Some(cids) = message.get("cids") {
            match cause_cids_of(Some(cids)) {
                Err(refusal) => Some(format!("runtime.log call {id} {refusal}")),
                Ok(cids) if !cids.is_empty() => Some(format!(
                    "runtime.log call {id} carries cids; log events carry their own cids"
                )),
                Ok(_) => None,
            }
        } else {
            None
        };
        // default: a runtime.log call without params carries a null request.
        let request = message.get("params").cloned().unwrap_or(Value::Null);
        let channels = self.lock();
        let channel = channels.get(surface).ok_or_else(|| {
            format!("{surface}: view channel message of a surface without a view")
        })?;
        if (channel.document.is_empty() || channel.time_origin == 0.0) && request_error.is_none() {
            request_error = Some(format!("{surface}: runtime.log call has no ready page"));
        }
        Ok(ViewLogCall {
            id,
            plugin: channel.plugin.clone(),
            surface: surface.to_string(),
            generation: channel.origin.generation,
            document: channel.document.clone(),
            time_origin: channel.time_origin,
            request,
            request_error,
        })
    }

    /// The refusal of a runtime.log call whose plugin or generation is not that of the current view of its surface. It names the
    /// plugin and generation of the call and of the view, as the Go host does (docs/spec/logging.md#policy). None when the call
    /// belongs to the current view.
    fn log_refusal(&self, call: &ViewLogCall) -> Option<String> {
        let channels = self.lock();
        let Some(channel) = channels.get(&call.surface) else {
            return Some(format!(
                "{}: runtime.log of plugin {} generation {}: the surface has no view",
                call.surface, call.plugin, call.generation
            ));
        };
        if channel.plugin == call.plugin && channel.origin.generation == call.generation {
            return None;
        }
        Some(format!(
            "{}: runtime.log of plugin {} generation {}: the view of {} has plugin {} generation {}",
            call.surface,
            call.plugin,
            call.generation,
            call.surface,
            channel.plugin,
            channel.origin.generation
        ))
    }

    fn is_current_log_source(&self, call: &ViewLogCall, origin: &ViewOrigin) -> bool {
        if call.generation != origin.generation {
            return false;
        }
        self.lock().get(&call.surface).is_some_and(|channel| {
            channel.origin.generation == origin.generation
                && std::sync::Arc::ptr_eq(&channel.origin.instance, &origin.instance)
                && channel.plugin == call.plugin
                && channel.document == call.document
                && channel.time_origin == call.time_origin
        })
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, ViewChannel>> {
        self.0
            .lock()
            // default: the map is only changed by one insert, update or remove, so it is consistent after a thread stopped
            // while it held the lock.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Records the plugin of the view of surface. It runs when the view is created.
    pub fn register(&self, surface: &str, plugin: &str, generation: u64) {
        self.register_origin(surface, plugin, generation);
    }

    /// Registers a view before its native document loads and returns its local callback identity.
    fn register_origin(&self, surface: &str, plugin: &str, generation: u64) -> ViewOrigin {
        self.register_origin_project(surface, plugin, generation, ViewProject::Unbound)
    }

    fn register_origin_project(
        &self,
        surface: &str,
        plugin: &str,
        generation: u64,
        project: ViewProject,
    ) -> ViewOrigin {
        let origin = ViewOrigin {
            instance: std::sync::Arc::new(()),
            generation,
        };
        self.lock().insert(
            surface.to_string(),
            ViewChannel {
                project,
                plugin: plugin.to_string(),
                document: String::new(),
                time_origin: 0.0,
                origin: origin.clone(),
                process_ready: false,
                navigations: 0,
                calls: BTreeMap::new(),
                called: false,
            },
        );
        origin
    }

    /// Checks the local origin of one native callback before it enters message dispatch.
    fn ingress(&self, surface: &str, origin: &ViewOrigin, value: &str) -> ViewIngress {
        if self.is_current(surface, origin) {
            return ViewIngress::Current;
        }
        if let Some(error) = retired_view_error(surface, value) {
            return ViewIngress::ProducerError(error);
        }
        emit_host(
            Level::Debug,
            "host.trace.view.callback-cancelled",
            json!({"surface": surface, "reason": "retired-origin"}),
        );
        ViewIngress::Cancelled
    }

    /// Whether origin still owns the view channel of surface.
    fn is_current(&self, surface: &str, origin: &ViewOrigin) -> bool {
        self.lock().get(surface).is_some_and(|channel| {
            channel.origin.generation == origin.generation
                && std::sync::Arc::ptr_eq(&channel.origin.instance, &origin.instance)
        })
    }

    /// Removes the channel only when origin still owns surface.
    fn forget_if_current(&self, surface: &str, origin: &ViewOrigin) {
        let mut channels = self.lock();
        if channels.get(surface).is_some_and(|channel| {
            channel.origin.generation == origin.generation
                && std::sync::Arc::ptr_eq(&channel.origin.instance, &origin.instance)
        }) {
            channels.remove(surface);
        }
    }

    fn forget_generation(&self, surface: &str, generation: u64) -> Option<String> {
        let mut channels = self.lock();
        if channels
            .get(surface)
            .is_none_or(|channel| channel.origin.generation != generation)
        {
            return None;
        }
        channels.remove(surface).map(|channel| channel.plugin)
    }

    pub(crate) fn plugin(&self, surface: &str) -> Option<String> {
        self.lock()
            .get(surface)
            .map(|channel| channel.plugin.clone())
    }

    pub(crate) fn generation(&self, surface: &str) -> Option<u64> {
        self.lock()
            .get(surface)
            .map(|channel| channel.origin.generation)
    }

    /// Records that the view of surface has a ready message, and returns its plugin when this is its first ready message since it was
    /// created. A view without a channel returns None.
    pub fn first_ready(&self, surface: &str) -> Option<String> {
        let mut channels = self.lock();
        let channel = channels.get_mut(surface)?;
        if channel.process_ready {
            return None;
        }
        channel.process_ready = true;
        Some(channel.plugin.clone())
    }

    /// Ends the open calls of the view of surface with the reason process-ended, and returns the plugin and the command of each in the
    /// order of their ids (docs/spec/native-surfaces.md#view-surfaces).
    /// Returns the origin of the view that owns surface, or None when the surface has no view channel.
    fn current_origin(&self, surface: &str) -> Option<ViewOrigin> {
        self.lock()
            .get(surface)
            .map(|channel| channel.origin.clone())
    }

    pub fn end_calls(&self, surface: &str) -> Vec<(String, String)> {
        let mut channels = self.lock();
        let Some(channel) = channels.get_mut(surface) else {
            return Vec::new();
        };
        let calls = std::mem::take(&mut channel.calls);
        calls
            .into_values()
            .map(|command| (channel.plugin.clone(), command))
            .collect()
    }

    /// Records that the main page answered the call id of the view of surface, so the call is no longer open.
    pub fn answer_call(&self, surface: &str, generation: u64, id: u64) {
        if let Some(channel) = self
            .lock()
            .get_mut(surface)
            .filter(|channel| channel.origin.generation == generation)
        {
            channel.calls.remove(&id);
        }
    }

    /// Removes the record of the view of surface.
    pub fn forget(&self, surface: &str) {
        self.lock().remove(surface);
    }

    /// Removes all view identities of a window that has been destroyed.
    pub fn forget_all(&self) {
        self.lock().clear();
    }

    /// Whether the surface has a view.
    pub fn has(&self, surface: &str) -> bool {
        self.lock().contains_key(surface)
    }

    /// Returns the surfaces that have a view, in order.
    pub fn surfaces(&self) -> Vec<String> {
        let mut surfaces: Vec<String> = self.lock().keys().cloned().collect();
        surfaces.sort();
        surfaces
    }

    /// Returns the ready document of the view of surface, or None when the view has none.
    pub fn ready_document(&self, surface: &str) -> Option<String> {
        self.lock()
            .get(surface)
            .map(|channel| channel.document.clone())
            .filter(|document| !document.is_empty())
    }

    /// Records a reply that the host forwards to the view, at the debug level (docs/spec/logging.md).
    fn record_view_reply(plugin: &str, surface: &str, id: u64, outcome: &str) {
        emit_host(
            Level::Debug,
            "host.view.reply",
            json!({"plugin": plugin, "surface": surface, "id": id, "outcome": outcome}),
        );
    }

    /// Dispatches one message of the sok-view handler of the view of surface, which is {"message": value} or {"error": reason}.
    /// It returns Ok(true) when the message makes the view ready, and the reason that the host logs for any other failure.
    pub fn message(&self, surface: &str, value: &str) -> Result<bool, String> {
        let received: ViewReceived = serde_json::from_str(value)
            .map_err(|error| format!("{surface}: view message is not JSON: {error}"))?;
        self.message_received(surface, received)
    }

    fn message_received(&self, surface: &str, received: ViewReceived) -> Result<bool, String> {
        if let Some(error) = received.error {
            return Err(error);
        }
        let message = received
            .message
            .ok_or_else(|| format!("{surface}: view message has neither message nor error"))?;
        let event: ViewEvent = serde_json::from_value(message)
            .map_err(|error| format!("{surface}: view event is not an object: {error}"))?;
        let plugin = self
            .lock()
            .get(surface)
            .map(|channel| channel.plugin.clone())
            .ok_or_else(|| {
                format!("{surface}: view channel message of a surface without a view")
            })?;
        match event.event.as_str() {
            "view.ready" => {
                let time_origin = event
                    .time_origin
                    .as_ref()
                    .and_then(Value::as_f64)
                    .filter(|value| value.is_finite() && *value > 0.0);
                let Some(time_origin) =
                    time_origin.filter(|_| event.plugin == plugin && !event.document.is_empty())
                else {
                    return Err(format!(
                        "{surface}: view.ready names plugin {:?}, document {:?}, and time origin {}, want plugin {plugin:?}, a document and a positive finite time origin",
                        event.plugin,
                        event.document,
                        event
                            .time_origin
                            .as_ref()
                            .map_or_else(|| "absent".to_string(), Value::to_string)
                    ));
                };
                if let Some(channel) = self.lock().get_mut(surface) {
                    channel.document = event.document;
                    channel.time_origin = time_origin;
                }
                Ok(true)
            }
            "view.error" => {
                if is_queue_full(&event.reason) {
                    return Err(event.reason);
                }
                if event.reason.is_empty() {
                    return Err(format!("{surface}: view.error has no reason"));
                }
                // A failure of the page before its first call is written on the error display path of the view, with its plugin
                // and surface (docs/spec/native-surfaces.md#view-surfaces). The view continues, so the message is accepted.
                log_error(&format!("view {plugin} {surface}"), &event.reason);
                Ok(false)
            }
            other => Err(format!("{surface}: view event {other:?} is unknown")),
        }
    }

    /// Returns the view-reply payload of a reply of the view of surface, or None when the message has no reply field. A reply has an
    /// integer id and exactly one of result and error; an error has an integer code and a message.
    pub fn reply(&self, surface: &str, value: &str) -> Result<Option<Value>, String> {
        let received: ViewReceived = serde_json::from_str(value)
            .map_err(|error| format!("{surface}: view message is not JSON: {error}"))?;
        self.reply_received(surface, received)
    }

    fn reply_received(
        &self,
        surface: &str,
        received: ViewReceived,
    ) -> Result<Option<Value>, String> {
        let Some(message) = received.message else {
            return Ok(None);
        };
        let Some(reply) = message.get("reply") else {
            return Ok(None);
        };
        let id = reply
            .as_u64()
            .ok_or_else(|| format!("{surface}: view reply has no integer id"))?;
        let plugin = self
            .lock()
            .get(surface)
            .map(|channel| channel.plugin.clone())
            .ok_or_else(|| {
                format!("{surface}: view channel message of a surface without a view")
            })?;
        match (message.get("result"), message.get("error")) {
            (Some(_), Some(_)) => Err(format!(
                "{surface}: view reply {id} has both a result and an error"
            )),
            (None, None) => Err(format!(
                "{surface}: view reply {id} has neither a result nor an error"
            )),
            (Some(result), None) => {
                Self::record_view_reply(&plugin, surface, id, "result");
                Ok(Some(json!({
                    "surface": surface,
                    "plugin": plugin,
                    "id": id,
                    "result": result,
                })))
            }
            (None, Some(error)) => {
                let code = error.get("code").and_then(Value::as_i64).ok_or_else(|| {
                    format!("{surface}: view reply {id} has an error without an integer code")
                })?;
                let text = error
                    .get("message")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
                    .ok_or_else(|| {
                        format!("{surface}: view reply {id} has an error without a message")
                    })?;
                Self::record_view_reply(&plugin, surface, id, "error");
                Ok(Some(json!({
                    "surface": surface,
                    "plugin": plugin,
                    "id": id,
                    "error": {"code": code, "message": text},
                })))
            }
        }
    }

    /// Returns the view-call payload of a call request or a cancel of the view of surface, or None when the message is neither.
    /// A call request is {"id", "command", "params"}; a cancel is {"id", "cancel": true} and its payload is {"id", "cancel": true}
    /// with the surface and plugin. A cancel that is not true or that names a command is an error.
    pub fn call(&self, surface: &str, value: &str) -> Result<Option<Value>, String> {
        let received: ViewReceived = serde_json::from_str(value)
            .map_err(|error| format!("{surface}: view message is not JSON: {error}"))?;
        self.call_received(surface, received)
    }

    fn call_received(
        &self,
        surface: &str,
        received: ViewReceived,
    ) -> Result<Option<Value>, String> {
        let Some(mut message) = received.message else {
            return Ok(None);
        };
        let field = |name: &str| message.get(name).filter(|value| !value.is_null());
        if field("command").is_none() && field("cancel").is_none() {
            return Ok(None);
        }
        let id = message
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("{surface}: view call has no integer id"))?;
        let cancel = field("cancel");
        if cancel.is_some_and(|cancel| *cancel != Value::Bool(true) || field("command").is_some()) {
            return Err(format!(
                "{surface}: view call {id} cancel must be true and name no command"
            ));
        }
        let command = match cancel {
            Some(_) => None,
            None => Some(
                field("command")
                    .and_then(Value::as_str)
                    .filter(|command| !command.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| format!("{surface}: view call {id} has an empty command"))?,
            ),
        };
        let plugin = self
            .lock()
            .get(surface)
            .map(|channel| channel.plugin.clone())
            .ok_or_else(|| {
                format!("{surface}: view channel message of a surface without a view")
            })?;
        let Some(command) = command else {
            return Ok(Some(json!({
                "surface": surface,
                "plugin": plugin,
                "id": id,
                "cancel": true,
            })));
        };
        // The cids of the cause of the call are forwarded only when the call has some.
        let cids = cause_cids_of(message.get("cids"))
            .map_err(|refusal| format!("{surface}: view call {id} {refusal}"))?;
        // The call is open until the main page answers it (docs/spec/native-surfaces.md#view-surfaces).
        if let Some(channel) = self.lock().get_mut(surface) {
            channel.calls.insert(id, command.clone());
        }
        let mut payload = json!({
            "surface": surface,
            "plugin": plugin,
            "id": id,
            "command": command,
        });
        payload["params"] = message
            .get_mut("params")
            .map(Value::take)
            .unwrap_or(Value::Null); // default: a call without params sends null to its command.
        if !cids.is_empty() {
            payload["cids"] = json!(cids);
        }
        // A call that goes to the main page is recorded at the debug level, so a call without its host.view.reply shows as a record
        // without a reply (docs/spec/logging.md).
        emit_host(
            Level::Debug,
            "host.view.call",
            json!({"plugin": plugin, "surface": surface, "id": id, "command": command}),
        );
        Ok(Some(payload))
    }

    /// Records the navigation state of the view of surface. A navigation that starts after the last state clears the ready document
    /// of the view; the progress of a navigation keeps it, because the document that sent the ready message is still the one loading.
    pub fn state(&self, surface: &str, state: &str) -> Result<(), String> {
        let loaded: ViewState = serde_json::from_str(state)
            .map_err(|error| format!("{surface}: view state is not JSON: {error}"))?;
        let Some(navigations) = loaded.navigations else {
            return Err(format!("{surface}: view state has no navigations"));
        };
        let mut channels = self.lock();
        let Some(channel) = channels.get_mut(surface) else {
            return Ok(());
        };
        if navigations < channel.navigations {
            return Err(format!(
                "{surface}: view state counts {navigations} navigations, below the {} counted before",
                channel.navigations
            ));
        }
        if navigations > channel.navigations {
            channel.navigations = navigations;
            channel.document.clear();
            channel.time_origin = 0.0;
        }
        Ok(())
    }

    /// Returns the error for a post to the view of surface that has no ready document.
    pub fn check_post(&self, surface: &str) -> Result<(), String> {
        match self.ready_document(surface) {
            Some(_) => Ok(()),
            None => Err(format!("{surface} has no ready document")),
        }
    }
}

/// The name of the view web view of a view surface. No composition region has an empty name, so the view cannot collide with a
/// region, and the view closes with the other documents of its surface.
pub const VIEW_NAME: &str = "";

/// Returns the display label of the WebContent process of the view (region `VIEW_NAME`) or the document region of `plugin`
/// (docs/spec/plugin-processes.md#operating-system-display-labels).
pub fn process_label(plugin: &str, region: &str) -> String {
    if region == VIEW_NAME {
        format!("{PLUGIN_LABEL_PREFIX}{plugin}")
    } else {
        format!("{PLUGIN_LABEL_PREFIX}{plugin}/{region}")
    }
}

/// The prefix of the display label of a plugin process (`process_label`).
const PLUGIN_LABEL_PREFIX: &str = "soksak://plugin/";

/// Refuses a window sidecar send whose caller webview is a view, which sends only through `viewSidecarSend`
/// (docs/spec/sidecars.md). A view webview is labelled `process_label(plugin, VIEW_NAME)`, with no region after the plugin
/// id, so a document region, labelled with `/<region>`, and the main page and the surface pages stay admitted. Plugin ids
/// contain no `/`.
pub fn refuse_view_sidecar_send(caller: &str) -> Result<(), String> {
    let is_view = caller
        .strip_prefix(PLUGIN_LABEL_PREFIX)
        .is_some_and(|plugin| !plugin.is_empty() && !plugin.contains('/'));
    if is_view {
        return Err("view sidecar sends require their original source generation".to_string());
    }
    Ok(())
}

/// Creates the view web view of a view surface, with the view configuration (`view` is true), configures it and loads
/// soksak://<plugin>/<page> into it. When the configuration or the load does not succeed, the view is closed before the error
/// returns, and a failed close is reported with the failure. create, configure, load and close are the platform operations, and
/// they run on the main thread.
pub fn create_view(
    channel: &str,
    create: impl FnOnce(&str) -> Result<Handle, String>,
    configure: impl FnOnce(Handle) -> Result<(), String>,
    load: impl FnOnce(Handle, &str) -> Result<bool, String>,
    close: impl FnOnce(Handle) -> Result<(), String>,
    plugin: &str,
    page: &str,
) -> Result<Handle, String> {
    let handle = create(channel)?;
    let address = format!("soksak://{plugin}/{page}");
    let reason = match configure(handle).and_then(|()| load(handle, &address)) {
        Ok(true) => return Ok(handle),
        Ok(false) => format!("view cannot load {address}"),
        Err(error) => error,
    };
    close(handle).map_err(|closing| format!("{reason}; closing the view: {closing}"))?;
    Err(reason)
}

fn register_view_source_with_start(
    origins: &ViewSourceOrigins,
    views: &ViewChannels,
    events: &ViewSourceEventStream,
    surface: &str,
    plugin: &str,
    start: &ViewStart,
) -> Result<ViewOrigin, String> {
    register_view_source(
        origins,
        views,
        events,
        surface,
        plugin,
        ViewProject::Bound(start.project.as_ref().map(|project| project.root.clone())),
    )
}

fn register_view_source(
    origins: &ViewSourceOrigins,
    views: &ViewChannels,
    events: &ViewSourceEventStream,
    surface: &str,
    plugin: &str,
    project: ViewProject,
) -> Result<ViewOrigin, String> {
    let generation = origins.issue_view(surface)?;
    let origin = views.register_origin_project(surface, plugin, generation, project);
    if let Err(error) = events.send(
        "view-source-registered",
        crate::source_origins::view_source_origin_event(plugin, Some(surface), generation),
    ) {
        views.forget_if_current(surface, &origin);
        origins.end_view(surface, generation);
        return Err(error);
    }
    Ok(origin)
}

fn retire_view_before_replacement(
    data: &WindowData,
    surface: &str,
    plugin: &str,
    origin: &ViewOrigin,
    before_process_ended: impl FnOnce(),
    replace: impl FnOnce(),
) {
    data.documents.views().forget_if_current(surface, origin);
    if data
        .view_source_origins
        .end_view(surface, origin.generation)
        && let Err(error) = data.view_source_events.send(
            "view-source-ended",
            crate::source_origins::view_source_origin_event(
                plugin,
                Some(surface),
                origin.generation,
            ),
        )
    {
        log_error("view channel", error);
    }
    before_process_ended();
    let mut ended = view_process_ended_event(surface);
    ended["generation"] = json!(origin.generation);
    if let Err(error) = data.view_source_events.send("view-process-ended", ended) {
        log_error("view channel", error);
    }
    replace();
}

/// Creates the view of a view surface when the surface has none, and places the view over the whole surface. Call it on the
/// main thread.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_view(
    window: &Window,
    platform: &'static dyn platform::Platform,
    surface_handle: Handle,
    surface: &str,
    plugin: &str,
    page: &str,
    visible: bool,
    start: Arc<ViewStart>,
) -> Result<(), String> {
    let data = window_data(window)?;
    if !visible {
        // A view that is not shown ends its presentation wait, because its presentation cannot come (presentation_wait.rs).
        end_surface_presentation_wait(window, surface, "hidden");
    }
    data.documents.lifecycle().track(
        surface,
        surface_handle,
        plugin,
        page,
        visible,
        start.clone(),
    );
    // A view that failed beyond the restart limit is not created again until its surface is removed (docs/spec/plugin-processes.md,
    // rule 5).
    if data.documents.lifecycle().is_stopped(surface) {
        return Ok(());
    }
    let key: Key = (surface.to_string(), VIEW_NAME.to_string());
    let handle = match data.documents.get(&key) {
        Ok(handle) => handle,
        Err(_) => {
            data.documents.reserve(&key)?;
            let origin = register_view_source_with_start(
                &data.view_source_origins,
                data.documents.views(),
                &data.view_source_events,
                surface,
                plugin,
                &start,
            )?;
            let generation = origin.generation;
            match attach_view(
                window,
                platform,
                ViewAttachment {
                    surface,
                    surface_handle,
                    plugin,
                    page,
                    start,
                    origin: origin.clone(),
                },
            ) {
                Ok(handle) => {
                    if !data.documents.set(&key, handle) {
                        data.documents.views().forget_if_current(surface, &origin);
                        data.view_source_origins.end_view(surface, generation);
                        emit_source_ended(window, plugin, surface, generation);
                        platform.close_document(handle)?;
                        return Err(format!(
                            "surface {surface:?} closed while its view was created"
                        ));
                    }
                    // The element of the surface names the web view of the view page, which takes the keyboard.
                    crate::surface_elements::set_element(
                        window,
                        surface,
                        crate::surface_elements::SurfaceElement {
                            surface: surface_handle,
                            key: handle,
                        },
                    );
                    handle
                }
                Err(error) => {
                    take_back_name(&data, &key);
                    data.documents.views().forget_if_current(surface, &origin);
                    data.view_source_origins.end_view(surface, generation);
                    emit_source_ended(window, plugin, surface, generation);
                    return Err(error);
                }
            }
        }
    };
    platform.place_document(
        handle,
        platform::Insets {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        },
        visible,
    )
}

/// Creates the view configuration of a plugin page in the data directory and the installed folder of the plugin.
struct ViewAttachment<'a> {
    surface: &'a str,
    surface_handle: Handle,
    plugin: &'a str,
    page: &'a str,
    start: Arc<ViewStart>,
    origin: ViewOrigin,
}

fn attach_view(
    window: &Window,
    platform: &'static dyn platform::Platform,
    attachment: ViewAttachment<'_>,
) -> Result<Handle, String> {
    let ViewAttachment {
        surface,
        surface_handle,
        plugin,
        page,
        start,
        origin,
    } = attachment;
    let config = crate::config_directory(window.app_handle()).map_err(|e| e.to_string())?;
    let directory = config.join(DOCUMENT_DATA);
    let directory = directory.to_str().ok_or_else(|| {
        format!(
            "document data directory is not UTF-8: {}",
            directory.display()
        )
    })?;
    let folder = crate::installed::plugin_folder(&config, plugin)?;
    let folder = folder
        .to_str()
        .ok_or_else(|| format!("plugin folder is not UTF-8: {}", folder.display()))?
        .to_string();
    let channel = VIEW_CHANNEL
        .get()
        .ok_or_else(|| "the view channel script is not loaded".to_string())?;
    let state_window = window.clone();
    let state_surface = surface.to_string();
    let state_origin = origin.clone();
    let message_window = window.clone();
    let message_surface = surface.to_string();
    let message_plugin = plugin.to_string();
    let message_origin = origin.clone();
    let ended_window = window.clone();
    let ended_surface = surface.to_string();
    let ended_plugin = plugin.to_string();
    let ended_origin = origin.clone();
    create_view(
        channel,
        |channel| {
            platform.create_document(
                surface_handle,
                DocumentOptions {
                    directory,
                    folder: &folder,
                    plugin,
                    label: &process_label(plugin, VIEW_NAME),
                    channel: Some(channel),
                    shares_process: start.process.as_deref() == Some("plugin"),
                },
                Box::new(move |state: String| {
                    view_state(&state_window, &state_surface, &state_origin, &state)
                }),
            )
        },
        |document| {
            // The receiver is set before the page loads, so the first message of the page reaches it.
            platform.set_view_message(
                document,
                Box::new(move |value: String| {
                    view_message(
                        &message_window,
                        platform,
                        &message_surface,
                        &message_plugin,
                        &message_origin,
                        document,
                        &value,
                    )
                }),
            )?;
            platform.set_view_ended(
                document,
                Box::new(move || {
                    if let Some(reason) =
                        view_callback_retired_reason(&ended_window, &ended_surface, &ended_origin)
                    {
                        record_view_message_cancelled(&ended_surface, reason);
                        return;
                    }
                    log_error(
                        "view channel",
                        format!("{ended_surface}: the view process ended"),
                    );
                    view_failed(
                        &ended_window,
                        platform,
                        &ended_surface,
                        &ended_plugin,
                        &ended_origin,
                        document,
                        "process-ended",
                    );
                }),
            )?;
            let notice_window = window.clone();
            let notice_surface = surface.to_string();
            let notice_plugin = plugin.to_string();
            let notice_origin = origin.clone();
            platform.set_view_responsiveness(
                document,
                Box::new(move |responsive| {
                    if let Some(reason) = view_callback_retired_reason(
                        &notice_window,
                        &notice_surface,
                        &notice_origin,
                    ) {
                        record_view_message_cancelled(&notice_surface, reason);
                        return;
                    }
                    if !responsive {
                        end_presentation_wait_for_generation(
                            &notice_window,
                            &notice_surface,
                            notice_origin.generation,
                            "unresponsive",
                        );
                    }
                    let payload = view_responsiveness_notice(
                        &notice_surface,
                        &notice_plugin,
                        notice_origin.generation,
                        responsive,
                    );
                    if let Err(error) = crate::windows::emit_view_source_event(
                        &notice_window,
                        "view-responsiveness",
                        payload,
                    ) {
                        log_error("view channel", error);
                    }
                }),
            )?;
            let theme = crate::theme::get(window)?;
            let theme = crate::json_write::json_value(&theme).map_err(|error| error.to_string())?;
            platform.add_document_script(document, &theme_script(&theme))?;
            let config = crate::config_directory(window.app_handle()).map_err(|e| e.to_string())?;
            let data_folder = plugin_data_folder(&config, plugin)?;
            let accounts_folder =
                plugin_accounts_folder(&crate::account_run::root_of(window.app_handle())?, plugin)?;
            platform.add_document_script(
                document,
                &surface_start_script(
                    surface,
                    &start,
                    &crate::log_policy::stored_levels(),
                    &data_folder,
                    &accounts_folder,
                )?,
            )?;
            record_view_process_request(surface, plugin);
            Ok(())
        },
        |document, url| platform.load_document(document, url),
        |document| platform.close_document(document),
        plugin,
        page,
    )
}

/// Records the navigation state of a view. A failure is written to the application log.
fn view_state(window: &Window, surface: &str, origin: &ViewOrigin, state: &str) {
    let Some(data) = window_data_if_registered(window) else {
        record_view_message_cancelled(surface, "window-closed");
        return;
    };
    if !data.documents.views().is_current(surface, origin) {
        record_view_message_cancelled(surface, "retired-origin");
        return;
    }
    if let Err(error) = data.documents.views().state(surface, state) {
        log_error("view channel", error);
        return;
    }
    // The state carries the URL of the document, which WebKit reports at its commit, so it is the committed URL of the view.
    if let Ok(loaded) = serde_json::from_str::<ViewState>(state)
        && !loaded.url.is_empty()
    {
        data.documents
            .lifecycle()
            .note_committed(surface, &loaded.url);
    }
}

/// Dispatches a message of the sok-view handler of the view document of surface. The ready message makes the view receive the current
/// theme. A failure is written to the application log, and a queue overflow of the view ends its failure (view_failed).
fn view_message(
    window: &Window,
    platform: &'static dyn Platform,
    surface: &str,
    plugin: &str,
    origin: &ViewOrigin,
    document: Handle,
    value: &str,
) {
    let data = match window_data(window) {
        Ok(data) => data,
        Err(_) => {
            if let Some(error) = retired_view_error(surface, value) {
                report_retired_view_error(plugin, surface, error);
            }
            record_view_message_cancelled(surface, "window-closed");
            return;
        }
    };
    if !accept_view_message(data.documents.views(), plugin, surface, origin, value) {
        return;
    }
    let ready = match data.documents.views().dispatch(surface, value) {
        Ok(ViewDispatch::Reply(payload)) => {
            let payload = tag_view_generation(payload, origin.generation);
            if let Err(error) =
                crate::windows::emit_view_source_event(window, "view-reply", payload)
            {
                log_error("view channel", error);
            }
            return;
        }
        Ok(ViewDispatch::Log(call)) => {
            view_log_message(window, platform, surface, origin, document, call);
            return;
        }
        Ok(ViewDispatch::Call(payload)) => {
            if let Ok(data) = window_data(window) {
                data.documents.views().mark_called(surface);
            }
            let payload = tag_view_generation(payload, origin.generation);
            if let Err(error) = crate::windows::emit_view_source_event(window, "view-call", payload)
            {
                log_error("view channel", error);
            }
            return;
        }
        Ok(ViewDispatch::Ready(ready)) => ready,
        Err(error) => {
            log_error("view channel", error);
            return;
        }
    };
    match ready {
        Ok(true) => {
            let first = window_data(window)
                // default: a window that closed has no view to record.
                .ok()
                .and_then(|data| data.documents.views().first_ready(surface));
            if let Some(plugin) = first {
                record_view_process_ready(surface, &plugin);
            }
            if let Err(error) = post_theme(window, surface) {
                log_error("view channel", error);
            }
        }
        Ok(false) => {
            // A page failure sends view-stopped to the surface, so the workbench shows it instead of the loading state
            // (docs/spec/native-surfaces.md#view-surfaces).
            let called =
                window_data(window).is_ok_and(|data| data.documents.views().has_called(surface));
            match view_error_stop(surface, plugin, value, called) {
                Ok(Some(payload)) => {
                    if let Err(error) =
                        crate::windows::emit_view_source_event(window, "view-stopped", payload)
                    {
                        log_error("view channel", error);
                    }
                }
                Ok(None) => {}
                Err(error) => log_error("view channel", error),
            }
        }
        Err(error) => {
            let overflow = is_queue_full(&error);
            log_error("view channel", error);
            if overflow {
                view_failed(
                    window,
                    platform,
                    surface,
                    plugin,
                    origin,
                    document,
                    "queue-overflow",
                );
            }
        }
    }
}

/// Processes a view writer request against its registered page and posts the same-id reply directly to the native document.
fn view_log_message(
    window: &Window,
    platform: &'static dyn Platform,
    surface: &str,
    origin: &ViewOrigin,
    document: Handle,
    call: ViewLogCall,
) {
    let Ok(data) = window_data(window) else {
        record_view_message_cancelled(surface, "window-closed");
        return;
    };
    if !data.documents.views().is_current_log_source(&call, origin) {
        record_view_message_cancelled(surface, "retired-origin");
        if let Some(refusal) = data.documents.views().log_refusal(&call) {
            log_error("view channel", refusal);
        }
        return;
    }
    let log = window.state::<std::sync::Arc<crate::event_log::EventLog>>();
    let result = match &call.request_error {
        Some(error) => Err(error.clone()),
        None => crate::event_relay::view_log_command(
            &log,
            call.request.clone(),
            &call.plugin,
            &call.surface,
            &call.document,
            call.time_origin,
        ),
    };
    if !data.documents.views().is_current_log_source(&call, origin) {
        record_view_message_cancelled(surface, "retired-origin");
        return;
    }
    let response = view_log_reply_message(call.id, &result).to_string();
    let reply_window = window.clone();
    let reply_surface = call.surface.clone();
    let reply_origin = origin.clone();
    let reply_call = call.clone();
    let posted = on_main(window, move || {
        let current = window_data(&reply_window)?;
        if current.view_source_origins.current_view(&reply_surface) != Some(reply_origin.generation)
            || !current
                .documents
                .views()
                .is_current_log_source(&reply_call, &reply_origin)
            || current
                .documents
                .get(&(reply_surface.clone(), VIEW_NAME.to_string()))?
                != document
        {
            return Ok(None);
        }
        platform.post_document(document, &response).map(Some)
    });
    match posted {
        Ok(Some(true)) => {}
        Ok(Some(false)) => log_view_log_delivery_error(
            surface,
            result.err(),
            "the native document refused the runtime.log reply".to_string(),
        ),
        Ok(None) => record_view_message_cancelled(surface, "retired-origin"),
        Err(error) => log_view_log_delivery_error(surface, result.err(), error),
    }
}

fn log_view_log_delivery_error(surface: &str, request_error: Option<String>, post_error: String) {
    let error = match request_error {
        Some(request_error) => {
            format!("{request_error}; posting its view reply failed: {post_error}")
        }
        None => format!("posting the view runtime.log reply failed: {post_error}"),
    };
    log_error(&format!("view channel {surface}"), error);
}

fn view_log_reply_message(id: u64, result: &Result<Value, String>) -> Value {
    match result {
        Ok(value) => json!({"sok": 1, "id": id, "result": value}),
        Err(error) => json!({"sok": 1, "id": id, "error": {"code": -32000, "message": error}}),
    }
}

/// Handles the failure of the view document of surface: its process ended, or its message queue overflowed. The view is closed, and it
/// is created again unless the failure stops the restarts (docs/spec/plugin-processes.md, rule 5). A document that is not the current
/// view of the surface was already replaced, so its failure is not counted again.
/// Returns the view-stopped payload of a view.error message whose reason is not a queue overflow, for a view that has made no call yet
/// (called is false), or None for any other message. A value that is not JSON is an error of the view channel.
pub fn view_error_stop(
    surface: &str,
    plugin: &str,
    value: &str,
    called: bool,
) -> Result<Option<serde_json::Value>, String> {
    if called {
        return Ok(None);
    }
    let parsed: serde_json::Value = serde_json::from_str(value)
        .map_err(|error| format!("{surface}: view message is not JSON: {error}"))?;
    let Some(message) = parsed.get("message") else {
        return Ok(None);
    };
    if message.get("event").and_then(serde_json::Value::as_str) != Some("view.error") {
        return Ok(None);
    }
    let Some(reason) = message.get("reason").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };
    if reason.is_empty() || is_queue_full(reason) {
        return Ok(None);
    }
    Ok(Some(crate::view_lifecycle::view_failed_event(
        surface, plugin, reason,
    )))
}

fn view_failed(
    window: &Window,
    platform: &'static dyn Platform,
    surface: &str,
    plugin: &str,
    origin: &ViewOrigin,
    document: Handle,
    caller: &str,
) {
    let data = match window_data(window) {
        Ok(data) => data,
        Err(_) => {
            record_view_message_cancelled(surface, "window-closed");
            return;
        }
    };
    if !data.documents.views().is_current(surface, origin) {
        record_view_message_cancelled(surface, "retired-origin");
        return;
    }
    let key: Key = (surface.to_string(), VIEW_NAME.to_string());
    // default: a surface without this view, or with another view handle, means that the failure belongs to a view that was already
    // closed or replaced, so the failure is not counted again.
    match data.documents.get(&key) {
        Ok(current) if current == document => {}
        _ => return,
    }
    // The view ends here, whether its process ended or its queue overflowed (docs/spec/logging.md#principles).
    data.documents.lifecycle().record_end(surface, caller);
    // The open calls are taken before the view is removed, because the removal drops the channel of the view.
    let open_calls = data.documents.views().end_calls(surface);
    // The runs of the view end with its process (docs/spec/native-surfaces.md#program-runs).
    data.program_runs.end_view(surface);
    // The file watches of the view document end with it (docs/spec/native-surfaces.md#file-watches).
    data.file_watches.end_view(&crate::file_watches::View {
        surface: surface.to_string(),
        generation: origin.generation,
    });
    retire_view_before_replacement(
        &data,
        surface,
        plugin,
        origin,
        || {
            end_presentation_wait_for_generation(
                window,
                surface,
                origin.generation,
                "process-ended",
            )
        },
        || {
            // The page forgets the regions that the host closed with the ended view (docs/spec/native-surfaces.md#view-surfaces).
            if let Err(error) = data.documents.remove(&key) {
                return log_error("view channel", error);
            }
            for (plugin, command) in &open_calls {
                record_view_call_peer_lost(plugin, command);
            }
            log_failure("view channel", platform.close_document(document));
            // The regions of the view belong to the composition of the ended document, so they close with it, and the view that is created
            // again attaches them again (docs/spec/native-surfaces.md#view-surfaces, regions).
            let (region_documents, region_images) =
                remove_view_regions(&data.documents, &data.streams, &data.images, surface);
            let regions_closed = !region_documents.is_empty() || !region_images.is_empty();
            for handle in region_documents {
                log_failure("view channel", platform.close_document(handle));
            }
            for handle in region_images {
                log_failure("view channel", platform.close_image(handle));
            }
            if regions_closed {
                exposure::window_changed(window);
            }
            let record = data.documents.lifecycle().spec(surface);
            if !data.documents.lifecycle().fail(surface, Instant::now()) {
                let dialog = record.as_ref().is_some_and(|spec| spec.start.is_dialog());
                log_error(
                    "view channel",
                    format!("{surface}: {}", view_stop_reason(surface, dialog)),
                );
                let Some(spec) = record else {
                    return log_error(
                        "view channel",
                        format!(
                            "{surface}: the view record is missing, so the view-stopped event is not sent"
                        ),
                    );
                };
                if let Err(error) = crate::windows::emit_view_source_event(
                    window,
                    "view-stopped",
                    view_stopped_event(surface, &spec.plugin, dialog),
                ) {
                    log_error("view channel", error);
                }
                return;
            }
            let Some(spec) = record else {
                return log_error(
                    "view channel",
                    format!(
                        "{surface}: the view record is missing, so the view is not created again"
                    ),
                );
            };
            if let Err(error) = sync_view(
                window,
                platform,
                spec.surface_handle,
                surface,
                &spec.plugin,
                &spec.page,
                spec.visible,
                spec.start,
            ) {
                log_error("view channel", error);
            }
        },
    );
}

#[path = "view_reload.rs"]
mod view_reload;
#[cfg(test)]
pub(crate) use view_reload::reload_record;
pub use view_reload::reload_view;

fn emit_source_ended(window: &Window, plugin: &str, surface: &str, generation: u64) {
    if let Err(error) = crate::windows::emit_view_source_event(
        window,
        "view-source-ended",
        crate::source_origins::view_source_origin_event(plugin, Some(surface), generation),
    ) {
        log_error("view channel", error);
    }
}

fn tag_view_generation(mut payload: Value, generation: u64) -> Value {
    payload["generation"] = json!(generation);
    payload
}

/// Posts message to the native document of handle and returns whether the document accepted it. The native post touches a WebKit
/// web view, which only the main thread may use, so the post runs as the task that dispatch runs on the main thread.
pub(crate) fn post_document_via(
    dispatch: impl FnOnce(Box<dyn FnOnce() -> Result<bool, String> + Send>) -> Result<bool, String>,
    handle: Handle,
    message: String,
) -> Result<bool, String> {
    dispatch(Box::new(move || {
        platform::current()?.post_document(handle, &message)
    }))
}

/// Posts the current theme to the ready document of the view of surface, with the field sok 1.
fn post_theme(window: &Window, surface: &str) -> Result<(), String> {
    let theme = crate::theme::get(window)?;
    let data = window_data(window)?;
    let handle = data
        .documents
        .get(&(surface.to_string(), VIEW_NAME.to_string()))?;
    let message =
        theme_message(&crate::json_write::json_value(&theme).map_err(|error| error.to_string())?)
            .to_string();
    if post_document_via(|task| on_main(window, task), handle, message)? {
        Ok(())
    } else {
        Err(format!("{surface}: the view document refused the message"))
    }
}

/// Posts the reply of the main page to the view of reply.surface. The main page must be the caller, and the view must have a
/// ready document, as for the theme (docs/spec/native-surfaces.md#view-surfaces).
/// Posts a command request of the main page to the view of request.surface (docs/spec/native-surfaces.md#view-surfaces).
pub fn view_request(webview: &Webview, request: ViewRequest) -> Result<Value, String> {
    workbench_view_request(
        &crate::exposure::main_window(webview, "view request")?,
        request,
    )
}

/// The command request of [view_request] from the workbench of window.
pub fn workbench_view_request(window: &Window, request: ViewRequest) -> Result<Value, String> {
    let message = view_request_message(&request)?;
    let posted = post_for_view_generation(window, &request.surface, request.generation, message)?;
    Ok(view_request_disposition(request.generation, posted))
}

fn view_request_disposition(generation: u64, posted: bool) -> Value {
    if posted {
        Value::Null
    } else {
        json!({"cancelled": true, "sourceGeneration": generation})
    }
}

pub fn view_reply(webview: &Webview, reply: ViewReply) -> Result<(), String> {
    workbench_view_reply(&crate::exposure::main_window(webview, "view reply")?, reply)
}

/// The reply of [view_reply] from the workbench of window.
pub fn workbench_view_reply(window: &Window, reply: ViewReply) -> Result<(), String> {
    let message = view_reply_message(&reply)?;
    let window_name = window.label().to_string();
    dispatch_view_reply(
        &reply,
        &window_name,
        || post_for_view_generation(window, &reply.surface, reply.generation, message),
        || {
            window_data(window)?.documents.views().answer_call(
                &reply.surface,
                reply.generation,
                reply.id,
            );
            Ok(())
        },
    )
}

fn dispatch_view_reply(
    reply: &ViewReply,
    window: &str,
    post: impl FnOnce() -> Result<bool, String>,
    answer: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let posted = post()?;
    let mut fields = json!({
        "window": window,
        "page": reply.page,
        "surface": reply.surface,
        "generation": reply.generation,
        "id": reply.id,
        "outcome": if reply.error.is_some() { "error" } else { "result" },
        "disposition": if posted { "posted" } else { "discarded" },
    });
    if !posted {
        fields["reason"] = json!("view-generation-not-current");
    }
    emit_host(Level::Debug, "host.view.reply.dispatch", fields);
    if posted {
        answer()?;
    }
    Ok(())
}

/// Posts the event of a subscription to the view of event.surface. The main page must be the caller, and the view must have a ready
/// document, as for a reply (docs/spec/native-surfaces.md#view-surfaces).
pub fn view_event(webview: &Webview, event: ViewEventRequest) -> Result<bool, String> {
    workbench_view_event(&crate::exposure::main_window(webview, "view event")?, event)
}

/// The event of [view_event] from the workbench of window.
pub fn workbench_view_event(window: &Window, event: ViewEventRequest) -> Result<bool, String> {
    let message = view_event_message(&event)?;
    post_for_view_generation(window, &event.surface, event.generation, message)
}

/// Posts only while the exact native view generation is current. The check and post run in one main-thread task.
fn post_for_view_generation(
    window: &Window,
    surface: &str,
    generation: u64,
    message: Value,
) -> Result<bool, String> {
    let window = window.clone();
    let message = message.to_string();
    let surface = surface.to_string();
    let task_window = window.clone();
    on_main(&window, move || {
        let data = window_data(&task_window)?;
        crate::source_origins::post_if_generation_current(
            generation,
            data.view_source_origins.current_view(&surface),
            || data.documents.views().generation(&surface) == Some(generation),
            || {
                data.documents.views().check_post(&surface)?;
                let handle = data
                    .documents
                    .get(&(surface.clone(), VIEW_NAME.to_string()))?;
                let accepted = platform::current()?.post_document(handle, &message)?;
                if accepted {
                    Ok(true)
                } else {
                    Err(format!("{surface}: the view document refused the message"))
                }
            },
        )
    })
}

/// Posts a sidecar message to each routed view of the pair (docs/spec/native-surfaces.md#view-surfaces). The posts run in one
/// main-thread task that the sidecar reader does not wait for, so the messages of a session reach a view in the order in which
/// the sidecar sent them. A route whose view generation is no longer current is removed and recorded; a post that the current
/// view refuses is written to the application log.
pub(crate) fn post_sidecar_message(
    window: &Window,
    message: &crate::sidecars::Message,
    views: Vec<(String, u64)>,
) {
    let text = crate::sidecar_routes::view_message(&message.surface, &message.cids, &message.body);
    let sidecar = message.sidecar.clone();
    let id = message.surface.clone();
    let task_window = window.clone();
    log_failure(
        "view sidecar route",
        window
            .post(move || {
                // A window that closed has no view to post to.
                let Ok(data) = window_data(&task_window) else {
                    return;
                };
                for (surface, generation) in views {
                    let current = data.view_source_origins.current_view(&surface)
                        == Some(generation)
                        && data.documents.views().generation(&surface) == Some(generation);
                    if !current {
                        data.sidecar_routes
                            .remove_view(&sidecar, &id, &surface, generation);
                        emit_host(
                            Level::Debug,
                            "host.view.sidecar.discard",
                            json!({
                                "surface": surface,
                                "sidecar": sidecar,
                                "id": id,
                                "generation": generation,
                                "reason": "view-generation-not-current",
                            }),
                        );
                        continue;
                    }
                    if data.documents.views().ready_document(&surface).is_none() {
                        log_error(
                            "view sidecar route",
                            format!("{surface}: no ready document"),
                        );
                        continue;
                    }
                    let posted = data
                        .documents
                        .get(&(surface.clone(), VIEW_NAME.to_string()))
                        .and_then(|handle| platform::current()?.post_document(handle, &text));
                    match posted {
                        Ok(true) => {}
                        Ok(false) => log_error(
                            "view sidecar route",
                            format!("{surface}: the view document refused the message"),
                        ),
                        Err(error) => {
                            log_error("view sidecar route", format!("{surface}: {error}"))
                        }
                    }
                }
            })
            .map_err(|e| e.to_string()),
    );
}

/// The reason of `host.view.theme.deferred`.
const THEME_DEFERRED_REASON: &str =
    "the view has no ready document; its ready message receives the current theme";

/// Writes `host.view.theme.deferred` for a theme change that the view of surface receives with its ready message.
pub(crate) fn record_theme_deferred(surface: &str) {
    crate::event_record::emit_host(
        crate::event_log::Level::Debug,
        "host.view.theme.deferred",
        serde_json::json!({"surface": surface, "reason": THEME_DEFERRED_REASON}),
    );
}

/// Posts the current theme to each view of the window that has a ready document. A view without one receives the current theme with
/// its ready message, and the skip is recorded ([`record_theme_deferred`]).
pub(crate) fn post_theme_to_views(window: &Window) -> Result<(), String> {
    let data = window_data(window)?;
    for surface in data.documents.views().surfaces() {
        if data.documents.views().ready_document(&surface).is_none() {
            record_theme_deferred(&surface);
            continue;
        }
        if let Err(error) = post_theme(window, &surface) {
            log_error("view channel", error);
        }
    }
    Ok(())
}

/// The operation that a document call of another webview than the main page is refused for.
const SURFACE_OPERATIONS: &str = "surface operations";

/// Checks the surface id and the document name of a request of the main caller of window and returns the key and the window.
fn owner(window: &Window, request: &Request) -> Result<(Key, Window), String> {
    let key = check(Some(request.surface.as_str()), request)?;
    Ok((key, window.clone()))
}

/// Creates a hidden document region inside a surface. It is an error when the same name already exists. The attach takes the
/// name, creates the region and registers it in one task of the main thread, where a close of the surface and a reload of its
/// page also run, so neither finds a name of the attach or a region without a name (docs/spec/native-surfaces.md#region-lifetime).
pub fn attach(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_attach(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The attach of [attach] for the main caller of window.
pub fn workbench_attach(window: &Window, request: Request) -> Result<(), String> {
    let (key, window) = owner(window, &request)?;
    let platform = platform::current()?;
    let restore = request.restore_state()?.map(str::to_string);
    let data = window_data(&window)?;
    let host = window.clone();
    on_main(&window, move || {
        attach_on_main(&host, &data, &key, platform, restore)
    })
}

/// The attach of a checked request. Call it on the main thread.
fn attach_on_main(
    window: &Window,
    data: &WindowData,
    key: &Key,
    platform: &'static dyn platform::Platform,
    restore: Option<String>,
) -> Result<(), String> {
    require_region(&data.compositions, &key.0, &key.1, "document", None)?;
    data.documents.reserve(key)?;
    // The request log exists before native can send an entry of the region.
    let effects = match data.streams.attach(key) {
        Ok(effects) => effects,
        Err(error) => {
            take_back_name(data, key);
            return Err(error);
        }
    };
    let handle = match create(
        window,
        key,
        platform,
        data.overlay.background_of(&key.0),
        restore,
        effects,
    ) {
        Ok(handle) => handle,
        Err(error) => {
            take_back_name(data, key);
            data.streams.remove_region(key);
            return Err(error);
        }
    };
    if !data.documents.set(key, handle) {
        data.streams.remove_region(key);
        platform.close_document(handle)?;
        return Err(format!(
            "document {:?} lost its name while it was created",
            key.1
        ));
    }
    Ok(())
}

/// Takes back the name of a document region whose creation failed. Everything that removes a name runs on the main thread, as
/// the attach does, so a failure is a defect that the record reports.
fn take_back_name(data: &WindowData, key: &Key) {
    if let Err(error) = data.documents.remove(key) {
        log_error(
            &format!("document {}", key.1),
            format!("remove the reserved name: {error}"),
        );
    }
}

/// The native operations that configure a document region after its creation. `PlatformDocument` runs them on the platform,
/// and the tests of the creation run operations that fail.
trait DocumentNative {
    fn restore(&self, document: Handle, state: &str) -> Result<(), String>;
    fn appearance(&self, document: Handle, dark: bool) -> Result<(), String>;
    fn background(&self, document: Handle, enabled: bool) -> Result<(), String>;
    fn message(&self, document: Handle, message: Box<dyn Fn(String) + Send>) -> Result<(), String>;
    fn stream(&self, document: Handle, stream: Box<dyn Fn(String) + Send>) -> Result<(), String>;
    fn stream_on(&self, document: Handle, stream: &str, on: bool) -> Result<bool, String>;
    fn event(&self, document: Handle, event: Box<dyn Fn(String) + Send>) -> Result<(), String>;
    fn close(&self, document: Handle) -> Result<(), String>;
}

/// The document operations of the platform.
struct PlatformDocument(&'static dyn Platform);

impl DocumentNative for PlatformDocument {
    fn restore(&self, document: Handle, state: &str) -> Result<(), String> {
        self.0.restore_document(document, state)
    }
    fn appearance(&self, document: Handle, dark: bool) -> Result<(), String> {
        self.0.set_document_appearance(document, dark)
    }
    fn background(&self, document: Handle, enabled: bool) -> Result<(), String> {
        self.0.set_document_background(document, enabled)
    }
    fn message(&self, document: Handle, message: Box<dyn Fn(String) + Send>) -> Result<(), String> {
        self.0.set_document_message(document, message)
    }
    fn stream(&self, document: Handle, stream: Box<dyn Fn(String) + Send>) -> Result<(), String> {
        self.0.set_document_stream(document, stream)
    }
    fn stream_on(&self, document: Handle, stream: &str, on: bool) -> Result<bool, String> {
        self.0.set_document_stream_on(document, stream, on)
    }
    fn event(&self, document: Handle, event: Box<dyn Fn(String) + Send>) -> Result<(), String> {
        self.0.set_document_event(document, event)
    }
    fn close(&self, document: Handle) -> Result<(), String> {
        self.0.close_document(document)
    }
}

/// The configuration of a created document region.
struct DocumentSetup {
    /// The name of the region.
    name: String,
    /// The interaction state that the region restores before it loads anything.
    restore: Option<String>,
    /// Whether the document shows the dark scheme.
    dark: bool,
    /// Whether a dialog of the window is open, which dims the document.
    dialog: bool,
    /// The receiver of the messages of a plugin document.
    message: Box<dyn Fn(String) + Send>,
    /// The receiver of the stream messages.
    stream: Box<dyn Fn(String) + Send>,
    /// The stream effects of the attach of the region.
    effects: Vec<StreamEffect>,
    /// The receiver of the document events.
    event: Box<dyn Fn(String) + Send>,
}

/// Configures a created document region: it restores the history, sets the appearance and the background, sets the receivers of
/// the messages and the streams, applies the stream effects of the attach and sets the receiver of the events. When a step fails,
/// the document is closed before the error returns, and a failed close is reported with the failure. It runs on the main thread.
fn configure_document(
    native: &dyn DocumentNative,
    document: Handle,
    setup: DocumentSetup,
) -> Result<(), String> {
    let Err(reason) = configure_steps(native, document, setup) else {
        return Ok(());
    };
    native
        .close(document)
        .map_err(|closing| format!("{reason}; closing the document: {closing}"))?;
    Err(reason)
}

/// The steps of configure_document, in their order.
fn configure_steps(
    native: &dyn DocumentNative,
    document: Handle,
    setup: DocumentSetup,
) -> Result<(), String> {
    // The history is restored before anything else uses the new region, so it loads the restored entry first.
    if let Some(state) = &setup.restore {
        native
            .restore(document, state)
            .map_err(|refusal| format!("document {}: {refusal}", setup.name))?;
    }
    native.appearance(document, setup.dark)?;
    native.background(document, setup.dialog)?;
    native.message(document, setup.message)?;
    native.stream(document, setup.stream)?;
    // The region collects its requests from the start of its first document: native applies the collection when the
    // document script reports that it is ready, which happens after this task.
    for effect in &setup.effects {
        if !native.stream_on(document, &effect.stream, effect.on)? {
            return Err(format!(
                "document {:?} does not accept stream {:?}",
                setup.name, effect.stream
            ));
        }
    }
    native.event(document, setup.event)
}

/// Creates a document webview inside the surface webview, applies the stream effects of its attach and returns its address.
fn create(
    window: &Window,
    key: &Key,
    platform: &'static dyn platform::Platform,
    dialog: bool,
    restore: Option<String>,
    effects: Vec<StreamEffect>,
) -> Result<Handle, String> {
    let host = window.clone();
    let (surface_id, name) = key.clone();
    let state_host = host.clone();
    let state_surface = surface_id.clone();
    let state_document = name.clone();
    let changed = Box::new(move |state: String| {
        let state = match serde_json::from_str(&state) {
            Ok(state) => state,
            Err(error) => {
                log_error(
                    "document-state",
                    format!("the state is not JSON: {error}: {state}"),
                );
                return;
            }
        };
        let payload = State {
            surface: state_surface.clone(),
            document: state_document.clone(),
            state,
        };
        if let Err(error) = emit_window(&state_host, "document-state", payload) {
            log_error("document-state", error);
        }
        exposure::window_changed(&state_host);
    });
    let surface = surface_handle(&host, &surface_id)?;
    let directory = crate::config_directory(host.app_handle())
        .map_err(|e| e.to_string())?
        .join(DOCUMENT_DATA);
    let directory = directory.to_str().ok_or_else(|| {
        format!(
            "document data directory is not UTF-8: {}",
            directory.display()
        )
    })?;
    let plugin = window_data(&host)?
        .surface_plugins
        .lock()
        // default: a lock that a panicking thread poisoned still holds the surface plugins, which are only read;
        // the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get(&surface_id)
        .cloned()
        .ok_or_else(|| format!("surface {surface_id:?} has no composition declaration"))?;
    let config = crate::config_directory(host.app_handle()).map_err(|e| e.to_string())?;
    let folder = crate::installed::plugin_folder(&config, &plugin)?;
    let folder = folder
        .to_str()
        .ok_or_else(|| format!("plugin folder is not UTF-8: {}", folder.display()))?
        .to_string();
    // Every step that can fail without the document runs before its creation, so configure_document is the only step after it.
    let dark = crate::theme::is_dark(&host)?;
    let label = process_label(&plugin, &name);
    let handle = platform.create_document(
        surface,
        DocumentOptions {
            directory,
            folder: &folder,
            plugin: &plugin,
            label: &label,
            channel: None,
            shares_process: false,
        },
        changed,
    )?;
    let message_host = host.clone();
    let message_surface = surface_id.clone();
    let message_document = name.clone();
    let message = Box::new(move |value: String| {
        let place = format!("document message {message_document}");
        match document_message(&message_surface, &message_document, &value) {
            Ok(Message::Forward(payload)) => {
                if let Err(error) = emit_window(&message_host, "document-message", payload) {
                    log_error(&place, error);
                }
            }
            Ok(Message::Failure(reason)) => log_error(&place, reason),
            Err(error) => log_error(&place, error),
        }
    });
    let stream_host = host.clone();
    let stream_key = (surface_id.clone(), name.clone());
    let stream =
        Box::new(move |value: String| deliver_stream(&stream_host, platform, &stream_key, &value));
    let event_host = host.clone();
    let event_surface = surface_id.clone();
    let event_document = name.clone();
    let event = Box::new(move |value: String| {
        let event = match serde_json::from_str(&value) {
            Ok(event) => event,
            Err(error) => {
                log_error(
                    "document-event",
                    format!("the event is not JSON: {error}: {value}"),
                );
                return;
            }
        };
        if let Err(error) = emit_window(
            &event_host,
            "document-event",
            Event {
                surface: event_surface.clone(),
                document: event_document.clone(),
                event,
            },
        ) {
            log_error("document-event", error);
        }
        exposure::window_changed(&event_host);
    });
    configure_document(
        &PlatformDocument(platform),
        handle,
        DocumentSetup {
            name: name.clone(),
            restore,
            dark,
            dialog,
            message,
            stream,
            effects,
            event,
        },
    )?;
    Ok(handle)
}

/// Runs work on the main thread for an open document region.
fn with_document<T: Send + 'static>(
    window: &Window,
    request: &Request,
    work: impl FnOnce(Handle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (key, window) = owner(window, request)?;
    let data = window_data(&window)?;
    require_region(&data.compositions, &key.0, &key.1, "document", None)?;
    // The lookup and the use happen in one task of the main thread. A close also happens on the main thread together
    // with the unregistration, so the looked-up address is not released during this task.
    on_main(&window, move || work(data.documents.get(&key)?))
}

/// Sends a JSON message to the current plugin document of a region.
pub fn post(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_post(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The post of [post] for the main caller of window.
pub fn workbench_post(window: &Window, request: Request) -> Result<(), String> {
    let platform = platform::current()?;
    let message = request
        .message
        .clone()
        .ok_or("documentPost requires a JSON message")?
        .to_string();
    let name = request.document.clone();
    with_document(window, &request, move |handle| {
        if platform.post_document(handle, &message)? {
            Ok(())
        } else {
            Err(format!("document {name} shows no plugin document"))
        }
    })
}

pub fn load(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_load(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The load of [load] for the main caller of window.
pub fn workbench_load(window: &Window, request: Request) -> Result<(), String> {
    let platform = platform::current()?;
    let url = request.url.clone();
    with_document(window, &request, move |handle| {
        if platform.load_document(handle, &url)? {
            Ok(())
        } else {
            Err(format!(
                "only http, https, file, and sok addresses can be opened: {url:?}"
            ))
        }
    })
}

/// Sets the page zoom of a document as the text scale.
pub fn zoom(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_zoom(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The zoom of [zoom] for the main caller of window.
pub fn workbench_zoom(window: &Window, request: Request) -> Result<(), String> {
    let platform = platform::current()?;
    let zoom = request.zoom_factor()?;
    with_document(window, &request, move |handle| {
        if platform.zoom_document(handle, zoom)? {
            Ok(())
        } else {
            Err(format!("document zoom {zoom} was rejected"))
        }
    })
}

/// The capture options of a request as the JSON object that native reads. A request without options, or whose options have no mode,
/// or with a mode outside still, sequence and scroll, is refused before the region is read. A sequence is validated, and then refused because the Rust
/// hosts do not serve it yet (docs/spec/host-contract.md, documents.capture.sequence-native).
pub fn capture_options_json(request: &Request) -> Result<String, String> {
    let options = match &request.options {
        Some(options) => options,
        None => return Err("document capture needs options with a mode".into()),
    };
    match options.mode.as_str() {
        "" => Err("document capture needs options with a mode".into()),
        "still" | "scroll" => Ok(serde_json::json!({ "mode": options.mode }).to_string()),
        "sequence" => {
            // default: a missing every is zero, which the check below refuses with its message.
            if options.every.unwrap_or(0) <= 0 {
                return Err("sequence capture needs every above zero".into());
            }
            // default: a missing count or for is zero, which the check below refuses with its message.
            if options.count.unwrap_or(0) <= 0 && options.for_.unwrap_or(0) <= 0 {
                return Err("sequence capture needs count or for above zero".into());
            }
            Err("document capture mode sequence is not implemented by the host".into())
        }
        mode => Err(format!(
            "document capture mode {mode} is not implemented by the host"
        )),
    }
}

/// The reply of native to a capture (docs/spec/host-contract.md, documents.capture.reply and documents.capture.frames-reply).
/// `{error}` is the refusal with its text. `{path}` is the non-empty path of the PNG. `{frames, count}` is the result of a
/// sequence. Every other reply, and a reply that is not JSON, is an invalid reply.
pub fn capture_result(reply: &str) -> Result<CaptureResult, String> {
    #[derive(Deserialize)]
    struct Reply {
        path: Option<String>,
        error: Option<String>,
        frames: Option<Vec<String>>,
        count: Option<u64>,
    }
    let invalid = || format!("document capture answered an invalid reply: {reply}");
    let parsed: Reply = serde_json::from_str(reply).map_err(|_| invalid())?;
    if let Some(error) = parsed.error {
        return Err(error);
    }
    if let Some(frames) = parsed.frames {
        return match (parsed.count, parsed.path) {
            (Some(count), None) => Ok(CaptureResult::Frames { frames, count }),
            _ => Err(invalid()),
        };
    }
    match (parsed.path, parsed.count) {
        (Some(path), None) if !path.is_empty() => Ok(CaptureResult::Path(path)),
        _ => Err(invalid()),
    }
}

/// The id of a capture: 16 random bytes as 32 lowercase hexadecimal characters.
pub fn capture_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the random source of the system gives no bytes");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The reply of a documentCapture call, `{id}`, which the page waits on with the document-capture event of the same id
/// (docs/spec/host-contract.md, documents.capture.call-replies-id-then-event).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaptureReply {
    pub id: String,
}

/// Starts the still capture of a document region (docs/spec/native-surfaces.md#region-capture). The call replies at once with the
/// capture id, a 32-character lowercase hexadecimal string minted from 16 random bytes; the image is written as a PNG under
/// `<config-dir>/logs/captures/` on the main thread, and one `document-capture` event to the calling surface carries its path or
/// its error.
pub fn capture(
    window: &Window,
    webview: &Webview,
    request: Request,
) -> Result<CaptureReply, String> {
    crate::exposure::main_window(webview, SURFACE_OPERATIONS)?;
    workbench_capture(window, request)
}

/// The capture of [capture] for the main caller of window.
pub fn workbench_capture(window: &Window, request: Request) -> Result<CaptureReply, String> {
    let options = capture_options_json(&request)?;
    let platform = platform::current()?;
    let id = capture_id();
    let directory = window
        .state::<crate::workspace::Workspace>()
        .directory()
        .join("logs")
        .join("captures")
        .join(&id);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("capture folder {}: {error}", directory.display()))?;
    let path = directory.join("still.png").to_string_lossy().into_owned();
    let surface = request.surface.clone();
    let document = request.document.clone();
    let event_window = window.clone();
    let reply_id = id.clone();
    with_document(window, &request, move |handle| {
        platform.capture_document(
            handle,
            &options,
            &path,
            Box::new(move |reply| {
                let payload = capture_payload(&surface, &document, &reply_id, &reply);
                if let Err(error) = emit_window(&event_window, "document-capture", payload) {
                    log_error("document capture", error);
                }
            }),
        )
    })?;
    Ok(CaptureReply { id })
}

/// The payload of the document-capture event: the path of the image, the frames of a sequence, or the error text of the failure.
fn capture_payload(surface: &str, document: &str, id: &str, reply: &str) -> Value {
    match capture_result(reply) {
        Ok(CaptureResult::Path(path)) => {
            json!({"surface": surface, "document": document, "id": id, "path": path})
        }
        Ok(CaptureResult::Frames { frames, count }) => {
            json!({"surface": surface, "document": document, "id": id, "frames": frames, "count": count})
        }
        Err(error) => json!({"surface": surface, "document": document, "id": id, "error": error}),
    }
}

/// Asks a document region for its media, capture and form state (docs/spec/plugins.md#memory-saver). The reply of native
/// arrives later on the main thread, and this call waits for it outside the main thread.
pub fn query(webview: &Webview, request: Request) -> Result<Report, String> {
    workbench_query(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The query of [query] for the main caller of window.
pub fn workbench_query(window: &Window, request: Request) -> Result<Report, String> {
    let platform = platform::current()?;
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    with_document(window, &request, move |handle| {
        platform.query_document(
            handle,
            Box::new(move |reply| {
                if sender.send(reply).is_err() {
                    log_error("document query", "the caller stopped waiting for the reply");
                }
            }),
        )
    })?;
    let reply = receiver
        .recv()
        .map_err(|_| format!("document {} gave no query reply", request.document))?;
    parse_report(&request.document, &reply)
}

/// A box query of a surface page: the document region, the selector and the CSS property names (docs/spec/native-surfaces.md#box-query).
#[derive(Clone, Debug, Deserialize)]
pub struct BoxRequest {
    #[serde(flatten)]
    pub request: Request,
    pub selector: String,
    #[serde(default)]
    pub properties: Vec<String>,
}

/// Measures the elements of a document region that match the selector (docs/spec/native-surfaces.md#box-query). The reply of native
/// arrives later on the main thread, and this call waits for it outside the main thread.
pub fn boxes(webview: &Webview, request: BoxRequest) -> Result<Boxes, String> {
    workbench_boxes(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The box query of [boxes] for the main caller of window.
pub fn workbench_boxes(window: &Window, request: BoxRequest) -> Result<Boxes, String> {
    if request.selector.contains('\0') {
        return Err("selector must not contain a NUL character".into());
    }
    let platform = platform::current()?;
    let properties = crate::json_write::write_json_string(&request.properties)
        .map_err(|error| error.to_string())?;
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let selector = request.selector.clone();
    with_document(window, &request.request, move |handle| {
        platform.box_document(
            handle,
            &selector,
            &properties,
            Box::new(move |reply| {
                if sender.send(reply).is_err() {
                    log_error("document boxes", "the caller stopped waiting for the reply");
                }
            }),
        )
    })?;
    let reply = receiver
        .recv()
        .map_err(|_| format!("document {} gave no boxes reply", request.request.document))?;
    parse_boxes(&reply)
}

/// Returns the interactionState of a document region as base64, empty when the web view yields none.
pub fn interaction_state(webview: &Webview, request: Request) -> Result<String, String> {
    workbench_interaction_state(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The interactionState of [interaction_state] for the main caller of window.
pub fn workbench_interaction_state(window: &Window, request: Request) -> Result<String, String> {
    let platform = platform::current()?;
    let name = request.document.clone();
    with_document(window, &request, move |handle| {
        platform
            .document_interaction_state(handle)?
            .ok_or_else(|| format!("document {name} is closed"))
    })
}

/// The action number and the distance of a go request. entry needs a nonzero offset, and the other actions take no
/// offset.
pub fn go_action(request: &Request) -> Result<(i32, i32), String> {
    let action = match request.action.as_str() {
        "back" => 0,
        "forward" => 1,
        "reload" => 2,
        "stop" => 3,
        "entry" => 4,
        other => return Err(format!("unknown document action {other:?}")),
    };
    match (action, request.offset) {
        (4, Some(offset)) if offset != 0 => Ok((action, offset)),
        (4, _) => Err("document action entry requires a non-zero offset".into()),
        (_, Some(_)) => Err(format!(
            "document action {:?} does not take an offset",
            request.action
        )),
        (_, None) => Ok((action, 0)),
    }
}

/// Runs history navigation, opening a history entry, reload and stop, and returns whether it ran.
pub fn go(webview: &Webview, request: Request) -> Result<bool, String> {
    workbench_go(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The navigation of [go] for the main caller of window.
pub fn workbench_go(window: &Window, request: Request) -> Result<bool, String> {
    let platform = platform::current()?;
    let (action, offset) = go_action(&request)?;
    with_document(window, &request, move |handle| {
        platform.go_document(handle, action, offset)
    })
}

pub fn detach(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_detach(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The detach of [detach] for the main caller of window.
pub fn workbench_detach(window: &Window, request: Request) -> Result<(), String> {
    let (key, window) = owner(window, &request)?;
    let data = window_data(&window)?;
    require_region(&data.compositions, &key.0, &key.1, "document", None)?;
    let platform = platform::current()?;
    // The unregistration and the close happen in one task of the main thread.
    on_main(&window, move || {
        let handle = data.documents.remove(&key)?;
        if handle != 0 {
            platform.close_document(handle)?;
        }
        // The closed region ends its subscriptions and releases its request log.
        data.streams.remove_region(&key);
        Ok(())
    })?;
    exposure::window_changed(&window);
    Ok(())
}

/// Ends the subscriptions of a surface whose page loaded a new document, ends the runs of the programs of its view, and removes its
/// document regions. The regions close with the page, so their request logs are released. It returns the handles of the regions for
/// the caller to close.
pub fn remove_surface_for_reload(
    documents: &Documents,
    streams: &Streams,
    program_runs: &crate::program_run::ProgramRuns,
    surface: &str,
) -> Vec<Handle> {
    // The view of the surface closes with its documents (docs/spec/logging.md#principles).
    documents
        .lifecycle()
        .record_end(surface, "documents-reloaded");
    // The reload ends the view, so the runs of its programs end with the reason process-ended, as at the end of the view process; the
    // view that the reloaded page creates runs its programs again (docs/spec/native-surfaces.md#program-runs).
    program_runs.end_view(surface);
    documents.views().forget(surface);
    streams.remove_surface(surface);
    documents.remove_surface(surface)
}

/// Removes the document and image regions of a view surface whose view process ended, after the view itself was removed, and
/// returns their handles for the caller to close. The regions belong to the composition of the ended document, so the view that
/// is created again attaches them again (docs/spec/native-surfaces.md#view-surfaces, regions). The image generation of the
/// surface advances, so a frame of a closed region is stale.
pub fn remove_view_regions(
    documents: &Documents,
    streams: &Streams,
    images: &crate::images::Images,
    surface: &str,
) -> (Vec<Handle>, Vec<Handle>) {
    // The regions close with the ended document, so their request logs are released.
    streams.remove_surface(surface);
    let closed_documents = documents.remove_surface(surface);
    images.begin_generation(surface);
    (closed_documents, images.remove_surface(surface))
}

/// Ends every subscription of the main page of a window whose web content process ended, and turns off the element streams
/// that lose their last subscriber in the regions that remain until the page reloads; the regions keep their request
/// collection and their request logs. Each failed turn-off is logged with the name of its document.
pub(crate) fn main_page_process_ended(window: &Window) -> Result<(), String> {
    let data = window_data(window)?;
    let platform = platform::current()?;
    for effect in data.streams.remove_page() {
        log_failure(
            &format!("document stream {}", effect.key.1),
            apply_effects(platform, &data.documents, std::slice::from_ref(&effect)),
        );
    }
    Ok(())
}

/// What the close of a surface leaves for the page of its window: the presentation waits that ended without presentation, the
/// view source that ended with its plugin and generation, and the failures to report.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct SurfaceClose {
    pub abandoned: usize,
    pub ended: Option<(String, u64)>,
    pub errors: Vec<String>,
}

/// Ends the presentation waits and the view source of a closed surface in `data`, the records of its window that the layout turn
/// of the sync holds (end_removed_surface). `current` is the lookup of the window's records when the close runs on the main
/// thread. A window that closed before the close ran has no page to tell: the close of the window abandoned its presentation waits and removed its page (windows.rs,
/// the Destroyed event), so the close returns no notice and records the cancellation.
pub(crate) fn end_closed_surface(
    data: &WindowData,
    current: &Result<std::sync::Arc<WindowData>, String>,
    surface: &str,
) -> SurfaceClose {
    let mut close = SurfaceClose::default();
    // The file watches of the surface end with it (docs/spec/native-surfaces.md#file-watches).
    data.file_watches.end_surface(surface);
    // The close of the documents of the surface ends the presentation wait of its view with the reason closed
    // (view.presentation-wait.surface-close-ends-it).
    match data.documents.presentation().end_surface(surface, "closed") {
        Ok(ended) => close.abandoned = ended.len(),
        Err(error) => close.errors.push(error.to_string()),
    }
    data.documents.presentation().forget_surface(surface);
    if let Some(generation) = data.view_source_origins.current_view(surface)
        && let Some(plugin) = data
            .documents
            .views()
            .forget_generation(surface, generation)
        && data.view_source_origins.end_view(surface, generation)
    {
        close.ended = Some((plugin, generation));
    }
    if current.is_err() {
        record_view_message_cancelled(surface, "window-closed");
        close.abandoned = 0;
        close.ended = None;
    }
    close
}

/// Ends the view, the presentation waits and the request logs of a surface that a sync removes, in `data`, the records of
/// its window. Call it on the main thread, in the step of the sync that then closes the document regions and the surface
/// (surfaces::close_surface_natives).
pub(crate) fn end_removed_surface(window: &Window, data: &WindowData, surface: &str) {
    // A view of the surface ends with it (docs/spec/logging.md#principles).
    data.documents.end_surface(surface);
    data.documents
        .lifecycle()
        .record_end(surface, "surface-removed");
    data.documents.lifecycle().forget(surface);
    let close = end_closed_surface(data, &window_data(window), surface);
    for error in close.errors {
        log_error("view channel", error);
    }
    report_ended_presentation_waits(window, surface, "closed", Ok(close.abandoned));
    if let Some((plugin, generation)) = close.ended {
        emit_source_ended(window, &plugin, surface, generation);
    }
    // The regions close with the surface, so their request logs are released.
    data.streams.remove_surface(surface);
}

/// Sets the background of each document and image region. The failure of one does not stop the rest.
fn set_regions_background(
    documents: HashMap<Handle, Key>,
    images: HashMap<Handle, crate::images::Key>,
    dialog: Option<String>,
    enabled: bool,
    document: impl Fn(Handle, bool) -> Result<(), String>,
    image: impl Fn(Handle, bool) -> Result<(), String>,
) {
    // The page and the regions of the dialog surface are the dialog, so they stay unblurred.
    let blurred = |surface: &str| enabled && dialog.as_deref() != Some(surface);
    for (handle, key) in documents {
        log_failure("document background", document(handle, blurred(&key.0)));
    }
    for (handle, key) in images {
        log_failure("image background", image(handle, blurred(&key.0)));
    }
}

/// Blurs the document and image regions while a dialog is open. It does not wait.
pub(crate) fn set_background(window: &Window, enabled: bool) {
    let Ok(data) = window_data(window) else {
        return;
    };
    let platform = match platform::current() {
        Ok(platform) => platform,
        Err(error) => return log_error("document background", error),
    };
    // The document address is looked up on the main thread. It is the same thread as the close, so a released address
    // is not used.
    log_failure(
        "document background",
        window
            .post(move || {
                set_regions_background(
                    data.documents.names(),
                    data.images.names(),
                    data.overlay.dialog_surface(),
                    enabled,
                    |handle, enabled| platform.set_document_background(handle, enabled),
                    |handle, enabled| platform.set_image_background(handle, enabled),
                );
            })
            .map_err(|e| e.to_string()),
    );
}

/// Sends a stream event to the window. The page of the surface receives only the events of its own surface.
fn emit_stream_event(
    window: &Window,
    key: &Key,
    stream: &str,
    handle: u64,
    message: Value,
) -> Result<(), String> {
    emit_window(
        window,
        "document-stream",
        StreamEvent {
            surface: key.0.clone(),
            document: key.1.clone(),
            stream: stream.to_string(),
            handle,
            message,
        },
    )
    .map_err(|error| error.to_string())
}

/// Applies the effects to the native documents. It fails with the name of the stream that native refused.
fn apply_effects(
    platform: &dyn Platform,
    documents: &Documents,
    effects: &[StreamEffect],
) -> Result<(), String> {
    for effect in effects {
        let document = documents.get(&effect.key)?;
        if !platform.set_document_stream_on(document, &effect.stream, effect.on)? {
            return Err(format!(
                "document {:?} does not accept stream {:?}",
                effect.key.1, effect.stream
            ));
        }
    }
    Ok(())
}

/// Delivers a stream message of a document region to the subscriptions of its stream, and acknowledges a snapshot to native after the
/// delivery. It runs on the main thread.
fn deliver_stream(window: &Window, platform: &'static dyn Platform, key: &Key, value: &str) {
    let place = format!("document stream {}", key.1);
    // A window that closed has no subscription to deliver to.
    let Ok(data) = window_data(window) else {
        return;
    };
    let result = match data.streams.deliver(key, value) {
        Ok(result) => result,
        Err(error) => return log_error(&place, error),
    };
    for delivery in result.deliveries {
        if let Err(error) = emit_stream_event(
            window,
            key,
            &delivery.stream,
            delivery.handle,
            delivery.message,
        ) {
            log_error(&place, error);
        }
    }
    if !result.ack {
        return;
    }
    let outcome = data
        .documents
        .get(key)
        .and_then(|handle| platform.ack_document_stream(handle, result.seq));
    match outcome {
        Ok(true) => {}
        Ok(false) => log_error(&place, stream_ack_refusal(key, ELEMENTS, result.seq)),
        Err(error) => log_error(&place, error),
    }
}

/// Subscribes to a stream of a document region and returns the handle. The first message of a requests subscription is the request log,
/// and the subscription receives it before the entries that follow it.
pub fn subscribe(webview: &Webview, request: Request) -> Result<Subscription, String> {
    workbench_subscribe(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The subscription of [subscribe] for the main caller of window.
pub fn workbench_subscribe(window: &Window, request: Request) -> Result<Subscription, String> {
    let (key, window) = owner(window, &request)?;
    check_stream(&request.stream)?;
    let data = window_data(&window)?;
    require_region(&data.compositions, &key.0, &key.1, "document", None)?;
    let platform = platform::current()?;
    let stream = request.stream.clone();
    let host = window.clone();
    let handle = on_main(&window, move || {
        data.documents.get(&key)?;
        let (handle, effects, initial) = data.streams.subscribe(&key, &stream)?;
        if let Some(message) = initial {
            emit_stream_event(&host, &key, &stream, handle, message)?;
        }
        if let Err(error) = apply_effects(platform, &data.documents, &effects) {
            data.streams.abandon(handle);
            return Err(error);
        }
        Ok(handle)
    })?;
    Ok(Subscription { handle })
}

/// Ends a subscription of a document region. The last removal of the elements stream turns its collection off.
pub fn unsubscribe(webview: &Webview, request: Request) -> Result<(), String> {
    workbench_unsubscribe(
        &crate::exposure::main_window(webview, SURFACE_OPERATIONS)?,
        request,
    )
}

/// The end of a subscription of [unsubscribe] for the main caller of window.
pub fn workbench_unsubscribe(window: &Window, request: Request) -> Result<(), String> {
    let (key, window) = owner(window, &request)?;
    let handle = request
        .handle
        .ok_or_else(|| "document stream unsubscribe requires a handle".to_string())?;
    let data = window_data(&window)?;
    require_region(&data.compositions, &key.0, &key.1, "document", None)?;
    let platform = platform::current()?;
    on_main(&window, move || {
        let effects = data.streams.unsubscribe(&key, handle)?;
        apply_effects(platform, &data.documents, &effects)
    })
}

/// Reads a field whose value is a JSON value from the map of a view message. A null value is kept as Value::Null, because it is a value
/// (docs/spec/native-surfaces.md#view-surfaces). An absent field is None, which the caller refuses or defaults.
pub(crate) fn value_field<'de, A: MapAccess<'de>>(map: &mut A) -> Result<Option<Value>, A::Error> {
    map.next_value::<Value>().map(Some)
}

/// A reply of the main page to a call request of a view: a result or an error (docs/spec/native-surfaces.md#view-surfaces). A null
/// result is the result of a command without a value, so it is kept as a value.
pub struct ViewReply {
    pub page: String,
    pub surface: String,
    pub generation: u64,
    pub id: u64,
    pub result: Option<Value>,
    pub error: Option<ViewReplyError>,
}

impl<'de> Deserialize<'de> for ViewReply {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = ViewReply;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a view reply")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut surface = None;
                let mut page = None;
                let mut generation = None;
                let mut id = None;
                let mut result = None;
                let mut error = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "page" => page = map.next_value::<Option<String>>()?,
                        "surface" => surface = map.next_value::<Option<String>>()?,
                        "generation" => generation = map.next_value::<Option<u64>>()?,
                        "id" => id = map.next_value::<Option<u64>>()?,
                        "result" => result = value_field(&mut map)?,
                        "error" => error = map.next_value::<Option<ViewReplyError>>()?,
                        _ => {
                            map.next_value::<de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(ViewReply {
                    page: page.ok_or_else(|| de::Error::missing_field("page"))?,
                    surface: surface.ok_or_else(|| de::Error::missing_field("surface"))?,
                    generation: generation.ok_or_else(|| de::Error::missing_field("generation"))?,
                    id: id.ok_or_else(|| de::Error::missing_field("id"))?,
                    result,
                    error,
                })
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

/// The error of a view reply, with the code and the message of the call envelope.
#[derive(Deserialize, Debug, PartialEq)]
pub struct ViewReplyError {
    pub code: i64,
    pub message: String,
}

/// An event that the main page pushes to the view of surface: its name and its data (docs/spec/native-surfaces.md#view-surfaces).
/// A null data is a value; an absent data is None and is refused.
pub struct ViewEventRequest {
    pub surface: String,
    pub generation: u64,
    pub event: String,
    pub data: Option<Value>,
}

impl<'de> Deserialize<'de> for ViewEventRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = ViewEventRequest;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a view event")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut surface = None;
                let mut generation = None;
                let mut event = None;
                let mut data = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "surface" => surface = map.next_value::<Option<String>>()?,
                        "generation" => generation = map.next_value::<Option<u64>>()?,
                        "event" => event = map.next_value::<Option<String>>()?,
                        "data" => data = value_field(&mut map)?,
                        _ => {
                            map.next_value::<de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(ViewEventRequest {
                    surface: surface.ok_or_else(|| de::Error::missing_field("surface"))?,
                    generation: generation.ok_or_else(|| de::Error::missing_field("generation"))?,
                    event: event.ok_or_else(|| de::Error::missing_field("event"))?,
                    data,
                })
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

/// A command request that the main page sends to the view of surface: the command, its id, its params and the correlation identifiers
/// of its cause, which are empty when the cause has none (docs/spec/native-surfaces.md#view-surfaces).
pub struct ViewRequest {
    pub surface: String,
    pub generation: u64,
    pub id: u64,
    pub command: String,
    pub params: Option<Value>,
    /// The caller of the request (docs/spec/exposure.md#the-caller-of-a-command); the member is required, and a value that is no
    /// caller is refused by view_request_message.
    pub caller: Value,
    pub cids: Vec<String>,
}

/// Whether value is the caller of a command request: {"kind": "surface", "surface"} with a non-empty surface, {"kind": "core"} or
/// {"kind": "outside"}, with no other member (docs/spec/exposure.md#the-caller-of-a-command).
pub fn valid_command_caller(value: &Value) -> bool {
    let Some(members) = value.as_object() else {
        return false;
    };
    match members.get("kind").and_then(Value::as_str) {
        Some("surface") => {
            members.len() == 2
                && members
                    .get("surface")
                    .and_then(Value::as_str)
                    .is_some_and(|surface| !surface.is_empty())
        }
        Some("core" | "outside") => members.len() == 1,
        _ => false,
    }
}

impl<'de> Deserialize<'de> for ViewRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = ViewRequest;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a view request")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut surface = None;
                let mut generation = None;
                let mut id = None;
                let mut command = None;
                let mut params = None;
                let mut caller = None;
                let mut cids = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "surface" => surface = map.next_value::<Option<String>>()?,
                        "generation" => generation = map.next_value::<Option<u64>>()?,
                        "id" => id = map.next_value::<Option<u64>>()?,
                        "command" => command = map.next_value::<Option<String>>()?,
                        "params" => params = value_field(&mut map)?,
                        "caller" => caller = Some(map.next_value::<Value>()?),
                        "cids" => cids = map.next_value::<Option<Vec<String>>>()?,
                        _ => {
                            map.next_value::<de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(ViewRequest {
                    surface: surface.ok_or_else(|| de::Error::missing_field("surface"))?,
                    generation: generation.ok_or_else(|| de::Error::missing_field("generation"))?,
                    id: id.ok_or_else(|| de::Error::missing_field("id"))?,
                    command: command.ok_or_else(|| de::Error::missing_field("command"))?,
                    params,
                    caller: caller.ok_or_else(|| de::Error::missing_field("caller"))?,
                    // default: an absent cids member is an empty list, and a null member counts as absent (docs/spec/native-host.md).
                    cids: cids.unwrap_or_default(),
                })
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

/// Returns the host message of a command request: {"sok", "id", "command", "params", "caller"}, with the member "cids" when the request
/// has cids. A request has an id, a command and a caller, and a request without params carries null. A cids list that a log line cannot hold is
/// refused (docs/spec/logging.md#correlation-identifier).
pub fn view_request_message(request: &ViewRequest) -> Result<Value, String> {
    if request.generation == 0 {
        return Err("view request source generation must be positive".to_string());
    }
    crate::source_origins::validate_view_source_generation_limit(
        request.generation,
        "view request",
    )?;
    if request.id == 0 {
        return Err("view request has no id".to_string());
    }
    if request.command.is_empty() {
        return Err(format!("view request {} has an empty command", request.id));
    }
    if !valid_cause_cids(&request.cids) {
        return Err(format!(
            "view request {} cids must be non-empty strings without a quote, a backslash or a control character",
            request.id
        ));
    }
    if !valid_command_caller(&request.caller) {
        return Err(format!("view request {} has no valid caller", request.id));
    }
    let mut message = json!({
        "sok": 1,
        "id": request.id,
        "command": request.command,
        "params": request.params,
        "caller": request.caller,
    });
    if !request.cids.is_empty() {
        message["cids"] = json!(request.cids);
    }
    Ok(message)
}

/// Returns the cids member of a view message: none for an absent member, otherwise the list, whose identifiers must all be
/// non-empty strings without a quote, a backslash or a control character (docs/spec/logging.md#correlation-identifier). A null member is
/// refused like any other non-list, because the spec defines only an omitted list.
fn cause_cids_of(value: Option<&Value>) -> Result<Vec<String>, String> {
    const REFUSAL: &str =
        "cids must be non-empty strings without a quote, a backslash or a control character";
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    match serde_json::from_value::<Vec<String>>(value.clone()) {
        Ok(cids) if valid_cause_cids(&cids) => Ok(cids),
        Ok(_) | Err(_) => Err(REFUSAL.to_string()),
    }
}

/// Reports whether every identifier is a non-empty string without a quote, a backslash or a control character, which a log line holds.
fn valid_cause_cids(cids: &[String]) -> bool {
    cids.iter().all(|cid| {
        !cid.is_empty()
            && !cid
                .chars()
                .any(|c| c == '"' || c == '\\' || c < ' ' || c == '\u{7f}')
    })
}

/// Returns the theme message of a view: {"sok", "event": "theme", "data": theme}, as every event carries its value in data.
pub fn theme_message(theme: &Value) -> Value {
    json!({"sok": 1, "event": "theme", "data": theme})
}

/// Returns the host message of an event push: {"sok", "event", "data"}. An empty name and an absent data are errors.
pub fn view_event_message(event: &ViewEventRequest) -> Result<Value, String> {
    if event.generation == 0 {
        return Err("view event source generation must be positive".to_string());
    }
    crate::source_origins::validate_view_source_generation_limit(event.generation, "view event")?;
    if event.event.is_empty() {
        return Err("view event has an empty event name".to_string());
    }
    let Some(data) = &event.data else {
        return Err(format!("view event {} has no data", event.event));
    };
    Ok(json!({"sok": 1, "event": event.event, "data": data}))
}

/// Returns the message that the host posts to the view for a reply: {"sok", "id", "result"} or {"sok", "id", "error"}.
pub fn view_reply_message(reply: &ViewReply) -> Result<Value, String> {
    if reply.page.is_empty() {
        return Err("view reply names no page".to_string());
    }
    if reply.generation == 0 {
        return Err("view reply source generation must be positive".to_string());
    }
    crate::source_origins::validate_view_source_generation_limit(reply.generation, "view reply")?;
    match (&reply.result, &reply.error) {
        (None, None) => Err(format!(
            "view reply {} has neither a result nor an error",
            reply.id
        )),
        (Some(_), Some(_)) => Err(format!(
            "view reply {} has both a result and an error",
            reply.id
        )),
        (None, Some(error)) if error.message.is_empty() => Err(format!(
            "view reply {} has an error without a message",
            reply.id
        )),
        (None, Some(error)) => Ok(json!({
            "sok": 1,
            "id": reply.id,
            "error": {"code": error.code, "message": error.message}
        })),
        (Some(result), None) => Ok(json!({"sok": 1, "id": reply.id, "result": result})),
    }
}

/// Records a responsiveness notice of the view of surface: it writes the trace event of the notice and returns the payload of the
/// view-responsiveness event that the window receives. The notice ends no call of the view (docs/spec/native-surfaces.md#view-surfaces).
pub fn view_responsiveness_notice(
    surface: &str,
    plugin: &str,
    generation: u64,
    responsive: bool,
) -> Value {
    let fields = json!({"plugin": plugin, "surface": surface});
    if responsive {
        emit_host(Level::Debug, "host.trace.view.responsive", fields);
    } else {
        emit_host(Level::Debug, "host.trace.view.unresponsive", fields);
    }
    json!({"surface": surface, "plugin": plugin, "generation": generation, "responsive": responsive})
}

/// Writes host.trace.view.process-request for the view of surface that is created.
pub fn record_view_process_request(surface: &str, plugin: &str) {
    emit_host(
        Level::Debug,
        "host.trace.view.process-request",
        json!({"plugin": plugin, "surface": surface}),
    );
}

/// Writes host.trace.view.process-ready for the view of surface whose first ready message arrived.
pub fn record_view_process_ready(surface: &str, plugin: &str) {
    emit_host(
        Level::Debug,
        "host.trace.view.process-ready",
        json!({"plugin": plugin, "surface": surface}),
    );
}

#[cfg(test)]
#[path = "view_responsiveness_test.rs"]
mod tests;

#[cfg(test)]
#[path = "documents_test.rs"]
mod creation_test;

#[cfg(test)]
#[path = "documents_capture_test.rs"]
mod capture_test;

#[cfg(test)]
#[path = "exposure_relay_ended_test.rs"]
mod relay_ended_test;
#[cfg(test)]
#[path = "documents_reload_bindings_test.rs"]
mod reload_bindings_test;

/// The document-start script that sets window.sokTheme to the frozen theme value {scheme, tokens}, which the first page script of a
/// view reads (docs/spec/native-surfaces.md#view-surfaces).
pub fn theme_script(theme: &Value) -> String {
    format!("window.sokTheme = Object.freeze({theme});")
}

/// Creates the data folder of `plugin` in the configuration directory `config` with mode 0700, so only the person reads what the
/// plugin keeps there, and returns its absolute path (docs/spec/native-surfaces.md#view-surfaces).
pub fn plugin_data_folder(
    config: &std::path::Path,
    plugin: &str,
) -> Result<std::path::PathBuf, String> {
    if !config.is_absolute() {
        return Err(format!(
            "plugin data folder of {plugin}: configuration directory {} is not absolute",
            config.display()
        ));
    }
    let folder = config.join(PLUGIN_DATA).join(plugin);
    crate::platform::current()?
        .create_private_directories(&folder)
        .map_err(|error| format!("plugin data folder of {plugin}: {error}"))?;
    Ok(folder)
}

/// sorted_text writes value as JSON text with the members of each object in the order of their names, so a start script is the same
/// text whether the build of serde_json keeps the order of the members (preserve_order, which the gpuikit workbench turns on for the
/// whole build of an application) or sorts them.
fn sorted_text(value: &Value) -> String {
    fn sorted(value: &Value) -> Value {
        match value {
            Value::Object(members) => {
                let mut names: Vec<&String> = members.keys().collect();
                names.sort();
                Value::Object(
                    names
                        .into_iter()
                        .map(|name| (name.clone(), sorted(&members[name])))
                        .collect(),
                )
            }
            Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
            other => other.clone(),
        }
    }
    sorted(value).to_string()
}

/// The folder of the account homes of `plugin` in the shared root `root`, `<shared root>/<plugin>`, which this does not create: an
/// add creates it (docs/spec/plugins.md#account-homes).
pub fn plugin_accounts_folder(
    root: &std::path::Path,
    plugin: &str,
) -> Result<std::path::PathBuf, String> {
    crate::account_run::homes_of(root, plugin)
}

/// The document-start script that sets window.sokSurface to the frozen start values of the view of surface, which the first page
/// script of the view reads (docs/spec/native-surfaces.md#view-surfaces). A value that the surface has none of is carried as JSON
/// null, except the origin, which must be present and of its form; a missing or malformed origin is refused. `levels` is the stored
/// level of each class of the host writer, `data_folder` is the data folder of the plugin of the view and `accounts_folder` the
/// folder of its account homes, which the host adds to the values that the page sent.
pub fn surface_start_script(
    surface: &str,
    start: &ViewStart,
    levels: &serde_json::Map<String, Value>,
    data_folder: &std::path::Path,
    accounts_folder: &std::path::Path,
) -> Result<String, String> {
    let params = start
        .params
        .as_ref()
        .map_or_else(|| "null".to_string(), sorted_text);
    let directory = view_origin_directory(surface, start.origin.as_ref())?.map_or_else(
        || "null".to_string(),
        |directory| Value::String(directory).to_string(),
    );
    let project = start.project.as_ref().map_or_else(
        || "null".to_string(),
        |project| {
            let id = Value::String(project.id.clone());
            let root = Value::String(project.root.clone());
            format!("Object.freeze({{\"id\":{id},\"root\":{root}}})")
        },
    );
    let declarations = start
        .declarations
        .as_ref()
        .map_or_else(|| "{}".to_string(), sorted_text);
    crate::surfaces::check_view_diagnostics(surface, start.diagnostics.as_ref())?;
    let diagnostics = match start.diagnostics.as_ref() {
        Some(value @ Value::Object(_)) => format!("Object.freeze({})", sorted_text(value)),
        _ => "null".to_string(),
    };
    crate::surfaces::check_view_section(surface, start.section.as_ref())?;
    let section = match start.section.as_ref() {
        Some(value @ Value::Object(_)) => format!("Object.freeze({})", sorted_text(value)),
        _ => "null".to_string(),
    };
    crate::surfaces::check_view_dialog(surface, start.section.as_ref(), start.dialog.as_ref())?;
    let dialog = match start.dialog.as_ref() {
        Some(value @ Value::Object(_)) => format!("Object.freeze({})", sorted_text(value)),
        _ => "null".to_string(),
    };
    crate::surfaces::check_view_icon(surface, start.icon.as_ref())?;
    let icon = match start.icon.as_ref() {
        Some(value @ Value::String(_)) => value.to_string(),
        _ => "null".to_string(),
    };
    let levels = sorted_text(&Value::Object(levels.clone()));
    let data_folder = Value::String(
        data_folder
            .to_str()
            .ok_or_else(|| {
                format!(
                    "view start data folder {} is not UTF-8",
                    data_folder.display()
                )
            })?
            .to_string(),
    );
    let accounts_folder = Value::String(
        accounts_folder
            .to_str()
            .ok_or_else(|| {
                format!(
                    "view start accounts folder {} is not UTF-8",
                    accounts_folder.display()
                )
            })?
            .to_string(),
    );
    let id = Value::String(surface.to_string());
    Ok(format!(
        "window.sokSurface = Object.freeze({{\"surface\":{id},\"params\":{params},\"origin\":Object.freeze({{\"directory\":{directory}}}),\"project\":{project},\"declarations\":Object.freeze({declarations}),\"diagnostics\":{diagnostics},\"section\":{section},\"dialog\":{dialog},\"icon\":{icon},\"levels\":Object.freeze({levels}),\"dataFolder\":{data_folder},\"accountsFolder\":{accounts_folder}}});"
    ))
}

#[cfg(test)]
#[path = "view_theme_test.rs"]
mod theme_tests;

#[cfg(test)]
#[path = "surface_close_test.rs"]
mod surface_close_tests;

#[cfg(test)]
#[path = "presentation_end_test.rs"]
mod presentation_end_tests;

#[cfg(test)]
#[path = "view_start_test.rs"]
mod start_tests;

/// Writes host.call.peer-lost {plugin, command, reason: process-ended} for a view call that was open when its view process ended
/// (docs/spec/native-surfaces.md#view-surfaces).
pub fn record_view_call_peer_lost(plugin: &str, command: &str) {
    emit_host(
        Level::Error,
        "host.call.peer-lost",
        json!({"plugin": plugin, "command": command, "reason": "process-ended"}),
    );
}

/// Writes host.call.peer-lost for each view call that was open when the host ended its view on a reload (core.tab.reload,
/// core.service.reload, the project switch of a service, docs/spec/native-surfaces.md#view-surfaces).
/// The host ended the view on purpose and the new view makes its calls again, so each record has the reason view-reloaded at info.
pub(crate) fn record_view_calls_reloaded(open_calls: &[(String, String)]) {
    for (plugin, command) in open_calls {
        emit_host(
            Level::Info,
            "host.call.peer-lost",
            json!({"plugin": plugin, "command": command, "reason": "view-reloaded"}),
        );
    }
}

#[cfg(test)]
#[path = "view_call_peer_test.rs"]
mod call_peer_tests;

/// The handle of the view of surface, or the error `surface "<surface>" has no view`: the only refusal of the lookup is a surface
/// without a view document.
fn view_handle_of(documents: &Documents, surface: &str) -> Result<Handle, String> {
    documents
        .get(&(surface.to_string(), VIEW_NAME.to_string()))
        .map_err(|_| format!("surface {surface:?} has no view"))
}

/// Takes the bytes that the binary store of the view of surface keeps under id, through take, and releases the id. A surface without a
/// view gives the error `surface "<surface>" has no view`, and the error text of the native take is passed on unchanged
/// (docs/spec/native-surfaces.md#document-regions). The caller must satisfy the thread precondition of the supplied native take.
pub fn take_view_binary_of(
    documents: &Documents,
    surface: &str,
    id: &str,
    take: impl FnOnce(Handle, &str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    take(view_handle_of(documents, surface)?, id)
}

/// Stores bytes with their content type in the binary store of the view of surface through put, which mints the id, and returns the id,
/// which the view downloads from its binary path. A surface without a view gives the error `surface "<surface>" has no view`, and the
/// error text of the native put is passed on unchanged (docs/spec/native-surfaces.md#document-regions). The caller must satisfy the
/// thread precondition of the supplied native put.
pub fn put_view_binary_of(
    documents: &Documents,
    surface: &str,
    bytes: &[u8],
    content_type: &str,
    put: impl FnOnce(Handle, &[u8], &str) -> Result<String, String>,
) -> Result<String, String> {
    put(view_handle_of(documents, surface)?, bytes, content_type)
}

#[cfg(test)]
#[path = "document_post_test.rs"]
mod post_tests;

/// Ends the presentation wait of the view of surface with reason, and writes the failure of the end to the application log.
/// Joins each changed visible root placement to the open layout transaction of window with ticket
/// (docs/spec/plugin-processes.md, rule 6). A surface without a view document has no presentation to wait for, so it is skipped.
pub(crate) fn join_shown_views(
    window: &Window,
    platform: &'static dyn Platform,
    ticket: u64,
    placements: &[Placement],
) -> Result<ViewJoinOutcome, String> {
    let data = window_data(window)?;
    let mut outcome = ViewJoinOutcome::default();
    let requested: Vec<(&str, Option<u64>, ViewPlacement)> = placements
        .iter()
        .map(|placement| {
            (
                placement.id.as_str(),
                data.documents.views().generation(placement.id.as_str()),
                ViewPlacement {
                    frame: [placement.x, placement.y, placement.w, placement.h],
                    visible: placement.visible,
                },
            )
        })
        .collect();
    for (surface, generation) in data.documents.presentation().joinable(&requested) {
        if data.documents.lifecycle().spec(surface).is_none() {
            continue;
        }
        let key: Key = (surface.to_string(), VIEW_NAME.to_string());
        let Ok(view) = data.documents.get(&key) else {
            continue;
        };
        if !data
            .documents
            .presentation()
            .begin(surface, generation, ticket)
        {
            return Err(format!(
                "view {surface} generation {generation} already waits for layout ticket {ticket}"
            ));
        }
        let presented_window = window.clone();
        let presented_surface = surface.to_string();
        let presented: Box<dyn FnOnce() + Send> = Box::new(move || {
            trace_presentation_join(
                "presented",
                &presented_surface,
                generation,
                ticket,
                None,
                None,
            );
            // The completion is recorded here, before the queued end runs, so a hide that runs first ends no wait.
            if let Some(data) = window_data_if_registered(&presented_window) {
                data.documents.presentation().mark_presented(
                    &presented_surface,
                    generation,
                    ticket,
                );
            }
            let ended = platform::current().and_then(|platform| {
                platform.enqueue_ui(Box::new(move || {
                    end_ticket_presentation_wait(
                        &presented_window,
                        &presented_surface,
                        generation,
                        ticket,
                        "presented",
                    )
                }))
            });
            if let Err(error) = ended {
                log_error("view channel", error);
            }
        });
        let ended_window = window.clone();
        let ended_surface = surface.to_string();
        // The native join ended by itself, by a press or key event that ended the hold or by the close of the view.
        let ended: Box<dyn FnOnce(&str) + Send> = Box::new(move |reason: &str| {
            let reason = reason.to_string();
            let queued = platform::current().and_then(|platform| {
                platform.enqueue_ui(Box::new(move || {
                    end_ticket_presentation_wait(
                        &ended_window,
                        &ended_surface,
                        generation,
                        ticket,
                        &reason,
                    )
                }))
            });
            if let Err(error) = queued {
                log_error("view channel", error);
            }
        });
        let joined = with_native_owner(window, move |owner| {
            platform.join_view(owner, ticket, view, presented, ended)
        });
        trace_presentation_join(
            "result",
            surface,
            generation,
            ticket,
            Some(matches!(&joined, Ok(Some(_)))),
            None,
        );
        match joined {
            Ok(Some(abandon)) => {
                data.documents
                    .presentation()
                    .attach_abandon(surface, generation, ticket, abandon);
                // WebKit reports a page process unresponsive only after input or a load, so a visible view whose process stops
                // before it presents sends no end; the next press or key event ends the hold and the join with it, and no wait
                // ends by time (docs/spec/native-surfaces.md#layout-transaction).
                outcome.joined.push((surface.to_string(), generation));
            }
            Ok(None) => data
                .documents
                .presentation()
                .remove_unjoined(surface, generation, ticket),
            Err(error) => {
                data.documents
                    .presentation()
                    .remove_unjoined(surface, generation, ticket);
                return Err(error.to_string());
            }
        };
    }
    Ok(outcome)
}

#[derive(Default)]
pub(crate) struct ViewJoinOutcome {
    /// The generations that joined the open transaction of the ticket.
    pub joined: Vec<(String, u64)>,
}

/// Ends every presentation join for a view generation and reports each abandoned layout ticket.
fn end_presentation_wait_for_generation(
    window: &Window,
    surface: &str,
    generation: u64,
    reason: &str,
) {
    let result = window_data(window).and_then(|data| {
        data.documents
            .presentation()
            .end_generation(surface, generation, reason)
            .map(|ended| ended.len())
            .map_err(|error| error.to_string())
    });
    report_ended_presentation_waits(window, surface, reason, result);
}

/// Ends every presentation join for a hidden or closed surface.
fn end_surface_presentation_wait(window: &Window, surface: &str, reason: &str) {
    let result = window_data(window).and_then(|data| {
        data.documents
            .presentation()
            .end_surface(surface, reason)
            .map(|ended| ended.len())
            .map_err(|error| error.to_string())
    });
    report_ended_presentation_waits(window, surface, reason, result);
}

/// Ends only the join identified by its surface, view generation and layout ticket.
fn end_ticket_presentation_wait(
    window: &Window,
    surface: &str,
    generation: u64,
    ticket: u64,
    reason: &str,
) {
    let result = end_ticket_waits(&window_data(window), surface, generation, ticket, reason);
    report_ended_presentation_waits(window, surface, reason, result);
}

/// Ends the join of surface, generation and ticket in `records`, the lookup of the records of its window when the deferred end runs on
/// the main thread, and returns the number of waits that ended without presentation. A window that closed before the end ran
/// abandoned every presentation wait on its Destroyed event (windows.rs), so the end has no join to end and records its cancellation.
pub(crate) fn end_ticket_waits(
    records: &Result<std::sync::Arc<WindowData>, String>,
    surface: &str,
    generation: u64,
    ticket: u64,
    reason: &str,
) -> Result<usize, String> {
    let Ok(data) = records else {
        record_view_message_cancelled(surface, "window-closed");
        return Ok(0);
    };
    data.documents
        .presentation()
        .end(surface, generation, ticket, reason)
        .map(usize::from)
        .map_err(|error| error.to_string())
}

fn report_ended_presentation_waits(
    window: &Window,
    surface: &str,
    reason: &str,
    result: Result<usize, String>,
) {
    report_ended_presentation_waits_to(
        &mut |payload| {
            emit_window(window, "view-presentation-abandoned", payload)
                .map_err(|error| error.to_string())
        },
        surface,
        reason,
        result,
    );
}

/// Reports the waits of surface that ended with reason: each wait that ended without presentation sends the
/// view-presentation-abandoned notice through `notify`, and an error of the end or of a notice is written to the application log. A
/// wait that input ended is ordinary input of a person, a key down before the view presented its change, so its record is the gated
/// host.trace.view.presentation-abandoned that the end wrote and not an error.
pub(crate) fn report_ended_presentation_waits_to(
    notify: &mut dyn FnMut(Value) -> Result<(), String>,
    surface: &str,
    reason: &str,
    result: Result<usize, String>,
) {
    match result {
        Ok(ended) if reason != "presented" => {
            for _ in 0..ended {
                let payload = presentation_abandoned_payload(surface, reason);
                if let Err(error) = notify(payload) {
                    log_error("view channel", error);
                }
            }
        }
        Ok(_) => {}
        Err(error) => log_error("view channel", error),
    }
}

/// Abandons the joins of a canceled ticket after removing its waits, so late callbacks cannot affect a later ticket.
pub(crate) fn abandon_layout_presentation_waits(
    window: &Window,
    ticket: u64,
) -> Result<(), String> {
    let Ok(data) = window_data(window) else {
        return Ok(());
    };
    data.documents.presentation().abandon_ticket(ticket)
}

/// Removes all presentation waits before the owner-wide layout cancellation of a window reload.
pub(crate) fn abandon_all_layout_presentation_waits(window: &Window) -> Result<(), String> {
    let data = window_data(window)?;
    data.documents.presentation().abandon_all()
}

#[cfg(test)]
#[path = "view_origin_test.rs"]
mod view_origin_tests;

#[cfg(test)]
#[path = "../tests/view_source_origins/view_generation_test.rs"]
mod view_generation_tests;

#[cfg(test)]
#[path = "sidecar_grant_view_test.rs"]
mod sidecar_grant_view_test;

#[cfg(test)]
#[path = "view_sidecar_project_test.rs"]
mod view_sidecar_project_test;

#[cfg(test)]
#[path = "view_sidecar_send_test.rs"]
mod view_sidecar_send_test;

#[cfg(test)]
#[path = "view_sidecar_cids_test.rs"]
mod view_sidecar_cids_test;

#[cfg(test)]
#[path = "view_sidecar_enqueue_test.rs"]
mod view_sidecar_enqueue_test;

#[cfg(test)]
#[path = "sidecar_root_admission_test.rs"]
mod sidecar_root_admission_test;

#[path = "sidecar_view_answer.rs"]
mod sidecar_view_answer;
pub use sidecar_view_answer::view_sidecar_send_answered;

#[cfg(test)]
#[path = "window_sidecar_admission_test.rs"]
mod window_sidecar_admission_test;

#[cfg(test)]
#[path = "window_sidecar_answer_test.rs"]
mod window_sidecar_answer_test;

/// Private main-workbench bridge. Plugin runtime.sidecar.send carries no source authority.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewSidecarSendRequest {
    pub source: String,
    pub generation: u64,
    pub sidecar: String,
    pub surface: String,
    pub body: Box<serde_json::value::RawValue>,
    pub cids: Option<Vec<String>>,
    /// True when the caller waits for the reply, as the answer of sidecarSend does.
    #[serde(default)]
    pub answer: bool,
    /// The folder setting that a request reads through its folder grant; None is a project request.
    #[serde(default)]
    pub grant: Option<String>,
}
impl ViewSidecarSendRequest {
    /// Refuses the request with the text of its first failing field, in the order that the Go decoder checks them
    /// (docs/spec/sidecars.md, sidecars.view-send.refusal-texts).
    fn check(&self) -> Result<(), String> {
        for (field, value) in [
            ("source", &self.source),
            ("surface", &self.surface),
            ("sidecar", &self.sidecar),
        ] {
            if value.is_empty() {
                return Err(format!("viewSidecarSend requires a non-empty {field}"));
            }
        }
        if self.generation == 0 {
            return Err("viewSidecarSend source generation must be positive".into());
        }
        crate::source_origins::validate_view_source_generation_limit(
            self.generation,
            "viewSidecarSend",
        )?;
        if self.source != self.surface {
            return Err(format!(
                "surface {} cannot send to sidecar surface {}",
                self.source, self.surface
            ));
        }
        if self.grant.as_deref() == Some("") {
            return Err("viewSidecarSend grant must be a non-empty name".into());
        }
        Ok(())
    }
}

/// Private native-view authority. Its root and exact origin are copied together;
/// admission holds both retirement ledgers through the nonblocking enqueue.
enum SidecarOrigin<'a> {
    View(ViewOrigin),
    Background(crate::source_origins::BackgroundTicket<'a>),
}
pub(crate) struct ViewSidecarAuthority<'a> {
    data: &'a crate::windows::WindowData,
    surface: String,
    origin: SidecarOrigin<'a>,
    pub(crate) root: String,
}
pub(crate) struct ViewSidecarLease<'a> {
    _source: std::sync::MutexGuard<'a, crate::source_origins::ViewSourceOriginsState>,
    _views: std::sync::MutexGuard<'a, HashMap<String, ViewChannel>>,
}
impl ViewSidecarAuthority<'_> {
    pub(crate) fn lease(&self) -> Result<ViewSidecarLease<'_>, String> {
        let source = match &self.origin {
            SidecarOrigin::View(origin) => self
                .data
                .view_source_origins
                .lease_current(&self.surface, origin.generation)?,
            SidecarOrigin::Background(ticket) => ticket.lease()?,
        };
        let views = self.data.documents.views().lock();
        let live = match &self.origin {
            SidecarOrigin::View(origin) => views.get(&self.surface).is_some_and(|view| {
                view.origin.generation == origin.generation
                    && std::sync::Arc::ptr_eq(&view.origin.instance, &origin.instance)
            }),
            SidecarOrigin::Background(_) => !views.contains_key(&self.surface),
        };
        if !live {
            return Err(format!("sidecar source {} changed ownership", self.surface));
        }
        Ok(ViewSidecarLease {
            _source: source,
            _views: views,
        })
    }
}

/// The authority of a mounted view's send: its source generation and the project root of its mount.
fn view_authority<'a>(
    data: &'a crate::windows::WindowData,
    request: &ViewSidecarSendRequest,
) -> Result<ViewSidecarAuthority<'a>, String> {
    let _source = data
        .view_source_origins
        .lease_current(&request.source, request.generation)?;
    let views = data.documents.views().lock();
    let view = views
        .get(&request.source)
        .filter(|view| view.origin.generation == request.generation)
        .ok_or_else(|| format!("view source {} is retired", request.source))?;
    let root = match &view.project {
        ViewProject::Bound(Some(root)) if !root.is_empty() => root.clone(),
        _ => {
            return Err(format!(
                "mounted surface {} has no committed project",
                request.source
            ));
        }
    };
    Ok(ViewSidecarAuthority {
        data,
        surface: request.source.clone(),
        origin: SidecarOrigin::View(view.origin.clone()),
        root,
    })
}

pub fn view_sidecar_send<O: crate::sidecars::Owner>(
    data: &crate::windows::WindowData,
    sidecars: &crate::sidecars::Sidecars<O>,
    owner: &O,
    request: ViewSidecarSendRequest,
) -> Result<(), String> {
    request.check()?;
    let authority = view_authority(data, &request)?;
    // default: cids is optional; a send that names no correlation identifier, with an absent or null member, sends none
    // (docs/spec/sidecars.md).
    let cids = request.cids.as_deref().unwrap_or(&[]);
    let Some(setting) = &request.grant else {
        return sidecars.send_from_view(
            owner,
            &request.sidecar,
            &request.surface,
            &request.body,
            cids,
            &authority,
        );
    };
    // A grant request sends the folder of the setting of the plugin of the view as root (docs/spec/sidecars.md#requests).
    let plugin = view_plugin(data, &request)?;
    let home = std::env::home_dir().ok_or("the home folder is unknown")?;
    let folder = crate::sidecar_grant::resolve_grant_folder(
        &sidecars.config_directory(),
        &home,
        &plugin,
        &request.sidecar,
        setting,
    )?;
    sidecars.send_grant_from_view(
        owner,
        &request.sidecar,
        &request.surface,
        folder.to_str().ok_or("the real path is not UTF-8")?,
        crate::sidecars::Payload {
            body: &request.body,
            cids,
        },
        &authority,
    )
}

/// The plugin of the view of the request, checked against its generation as view_authority checks it.
fn view_plugin(
    data: &crate::windows::WindowData,
    request: &ViewSidecarSendRequest,
) -> Result<String, String> {
    let views = data.documents.views().lock();
    let view = views
        .get(&request.source)
        .filter(|view| view.origin.generation == request.generation)
        .ok_or_else(|| format!("view source {} is retired", request.source))?;
    // The plugin of a view is never empty: the sync check (surfaces.rs) refuses a surface without one before its view is created.
    Ok(view.plugin.clone())
}

/// The window send of an answered request: it is admitted like window_sidecar_send, and the returned wait ends with the reply
/// whose surface and correlation identifiers equal the request's (docs/spec/persistent-services.md#owned-session-messages).
pub fn window_sidecar_send_answered<O: crate::sidecars::Owner>(
    data: &crate::windows::WindowData,
    sidecars: &crate::sidecars::Sidecars<O>,
    owner: &O,
    sidecar: &str,
    surface: &str,
    body: &serde_json::value::RawValue,
    cids: &[String],
) -> Result<crate::sidecars::AnswerWaiter, String> {
    let ticket = data.view_source_origins.background_ticket(surface)?;
    if data.documents.views().has(surface) {
        return Err(format!(
            "mounted surface {surface} requires viewSidecarSend with its original source generation"
        ));
    }
    let authority = ViewSidecarAuthority {
        data,
        surface: surface.to_string(),
        origin: SidecarOrigin::Background(ticket),
        root: owner.root()?,
    };
    sidecars.send_answered(sidecar, surface, cids, || {
        sidecars.send_from_window(owner, sidecar, surface, body, cids, &authority)
    })
}

/// Runs the declared program of a view call of its surface, in the project folder of the view
/// (docs/spec/native-surfaces.md#program-runs). It answers the reply of an exit, and None for a run that ended before its exit.
/// The plugin of the view of surface in the window, which owns the data files that the view names (docs/spec/native-surfaces.md#data-files).
pub fn data_file_plugin(
    data: &crate::windows::WindowData,
    surface: &str,
) -> Result<String, String> {
    let views = data.documents.views().lock();
    views
        .get(surface)
        .map(|view| view.plugin.clone())
        .ok_or_else(|| format!("data file: surface {surface} has no view"))
}

pub fn program_run(
    data: &crate::windows::WindowData,
    environment: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    config: &std::path::Path,
    call: crate::program_run::RunCall,
) -> Result<Option<serde_json::Value>, String> {
    let (plugin, project) = {
        let views = data.documents.views().lock();
        let view = views
            .get(&call.surface)
            .ok_or_else(|| format!("program run: the surface {} shows no view", call.surface))?;
        let project = match &view.project {
            ViewProject::Bound(Some(root)) if !root.is_empty() => {
                Some(std::path::PathBuf::from(root))
            }
            _ => None,
        };
        (view.plugin.clone(), project)
    };
    let plugin_folder = crate::installed::plugin_folder(config, &plugin);
    let request = crate::program_run::Request {
        surface: call.surface,
        plugin,
        id: call.id,
        name: call.name,
        args: call.args,
        project,
        plugin_folder,
        environment,
        account: None,
    };
    let finished = data.program_runs.run(request)?;
    Ok(crate::program_run::reply(&finished))
}

/// Watches paths for the view document of a call and answers {watch} after the system holds every path
/// (docs/spec/native-surfaces.md#file-watches). A surface whose view is not of the generation of the call is refused.
pub fn files_watch(
    window: &Window,
    call: crate::file_watches::WatchCall,
) -> Result<crate::file_watches::WatchReply, String> {
    let data = window_data(window)?;
    let view = crate::file_watches::View {
        surface: call.surface,
        generation: call.generation,
    };
    if !view_generation_current(&data, &view.surface, view.generation) {
        return Err(crate::file_watches::no_view(&view));
    }
    let task_window = window.clone();
    let surface = view.surface.clone();
    let generation = view.generation;
    let watch = data
        .file_watches
        .watch(&view, &call.paths, call.recursive, move || {
            std::sync::Arc::new(move |watch, delivered| {
                post_file_change(&task_window, &surface, generation, watch, delivered);
            })
        })?;
    Ok(crate::file_watches::WatchReply { watch })
}

/// Releases one reference of a watch of the view document of a call (docs/spec/native-surfaces.md#file-watches).
pub fn files_unwatch(
    window: &Window,
    call: crate::file_watches::UnwatchCall,
) -> Result<(), String> {
    let data = window_data(window)?;
    data.file_watches.unwatch(
        &crate::file_watches::View {
            surface: call.surface,
            generation: call.generation,
        },
        call.watch,
    )
}

/// Whether the view of surface is the document of generation.
fn view_generation_current(data: &WindowData, surface: &str, generation: u64) -> bool {
    data.view_source_origins.current_view(surface) == Some(generation)
        && data.documents.views().generation(surface) == Some(generation)
}

/// Posts files.changed {watch} to the view document of a watch, as one task of the main thread that the watcher does not wait for. A
/// document that is no longer current receives nothing; its watcher closes with it.
fn post_file_change(
    window: &Window,
    surface: &str,
    generation: u64,
    watch: u64,
    delivered: Box<dyn FnOnce() + Send>,
) {
    let text = crate::file_watches::change_message(watch).to_string();
    let surface = surface.to_string();
    let task_window = window.clone();
    log_failure(
        "file watch",
        window
            .post(move || {
                delivered();
                // A window that closed has no view to post to.
                let Ok(data) = window_data(&task_window) else {
                    return;
                };
                if !view_generation_current(&data, &surface, generation)
                    || data.documents.views().ready_document(&surface).is_none()
                {
                    return;
                }
                let posted = data
                    .documents
                    .get(&(surface.clone(), VIEW_NAME.to_string()))
                    .and_then(|handle| platform::current()?.post_document(handle, &text));
                match posted {
                    Ok(true) => {}
                    Ok(false) => log_error(
                        "file watch",
                        format!("{surface}: the view document refused the message"),
                    ),
                    Err(error) => log_error("file watch", format!("{surface}: {error}")),
                }
            })
            .map_err(|error| error.to_string()),
    );
}

/// Ends the open run of a view call of its surface (docs/spec/native-surfaces.md#program-runs).
pub fn program_cancel(data: &crate::windows::WindowData, call: crate::program_run::CancelCall) {
    data.program_runs.cancel(&call.surface, call.id);
}

/// Runs an account program of a plugin in the window, in the data folder of the plugin
/// (docs/spec/native-surfaces.md#account-runs). It answers the reply of an exit, and None for a run that ended before its exit.
pub fn account_run(
    data: &crate::windows::WindowData,
    environment: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    config: &std::path::Path,
    call: crate::program_run::AccountRunCall,
) -> Result<Option<serde_json::Value>, String> {
    let refuse = |reason: String| {
        crate::event_record::emit_host(
            crate::event_log::Level::Error,
            "host.program.refused",
            serde_json::json!({"plugin": call.plugin, "run": call.run, "name": call.name, "reason": reason}),
        );
        reason
    };
    if call.run == 0 {
        return Err(refuse(
            "program run: run must be a positive integer".to_string(),
        ));
    }
    let valid_plugin = call
        .plugin
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_lowercase)
        && call
            .plugin
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !valid_plugin {
        return Err(refuse(format!(
            "account home: plugin {} is not a plugin identifier",
            call.plugin
        )));
    }
    let declarations = crate::program_run::parse_declarations(&call.programs).map_err(refuse)?;
    let data_folder = plugin_data_folder(config, &call.plugin).map_err(refuse)?;
    let request = crate::program_run::Request {
        surface: call.plugin.clone(),
        plugin_folder: crate::installed::plugin_folder(config, &call.plugin),
        plugin: call.plugin.clone(),
        id: call.run,
        name: call.name.clone(),
        args: call.args.clone(),
        project: Some(data_folder),
        environment,
        account: Some(declarations),
    };
    let finished = data.program_runs.run(request)?;
    Ok(crate::program_run::reply(&finished))
}

/// Ends the open account run of a plugin (docs/spec/native-surfaces.md#account-runs).
pub fn account_run_cancel(
    data: &crate::windows::WindowData,
    call: crate::program_run::AccountRunCancelCall,
) {
    data.program_runs.cancel_account(&call.plugin, call.run);
}

/// Generic window/background boundary. Native-view sends use view_sidecar_send.
pub fn window_sidecar_send<O: crate::sidecars::Owner>(
    data: &crate::windows::WindowData,
    sidecars: &crate::sidecars::Sidecars<O>,
    owner: &O,
    sidecar: &str,
    surface: &str,
    body: &serde_json::value::RawValue,
    cids: &[String],
) -> Result<(), String> {
    let ticket = data.view_source_origins.background_ticket(surface)?;
    if data.documents.views().has(surface) {
        return Err(format!(
            "mounted surface {surface} requires viewSidecarSend with its original source generation"
        ));
    }
    let authority = ViewSidecarAuthority {
        data,
        surface: surface.to_string(),
        origin: SidecarOrigin::Background(ticket),
        root: owner.root()?,
    };
    sidecars.send_from_window(owner, sidecar, surface, body, cids, &authority)
}
