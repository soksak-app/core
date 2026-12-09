//! The page channel of a document region on Windows (docs/spec/native-surfaces.md#document-regions-on-windows, the bullet Script): the
//! script of the region, which runs in the script world `soksak-document` that the DevTools protocol of its WebView2 makes, and the
//! state of its channel, which turns what the script posts through the binding of that world into the reports, the messages, the
//! events and the streams of the region, as the page channel of Linux (packages/native/src/platform/linux/document_page.c) does.

use std::cell::RefCell;
use std::collections::HashSet;

use ::windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2_8, ICoreWebView2_11,
    ICoreWebView2DevToolsProtocolEventReceivedEventArgs,
    ICoreWebView2DevToolsProtocolEventReceivedEventArgs2,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, DevToolsProtocolEventReceivedEventHandler,
    ExecuteScriptCompletedHandler, take_pwstr,
};

use super::super::Handle;
use super::application_log::log_error;
use super::ui_thread::error;
use super::{Region, core_of, region_of, report};

/// The script world of the host in a document.
pub(super) const WORLD: &str = "soksak-document";

/// The binding of the script world, which `Runtime.bindingCalled` delivers.
pub(super) const BINDING: &str = "soksakDocument";

/// The capture script of the page world, in every frame document at its creation before the scripts of the page: WebView2 exposes no
/// capture state, so it keeps the live camera and microphone tracks that `getUserMedia` gave the page and dispatches `soksak-capture-on`
/// on the window when the first one starts and `soksak-capture-off` when the last one ends, which the script of the world hears.
pub(super) const CAPTURE_SCRIPT: &str = r#"(() => {
const devices = globalThis.MediaDevices?.prototype;
const tracks = globalThis.MediaStreamTrack?.prototype;
if (!devices?.getUserMedia || !tracks) return;
const live = new Set();
const report = () => dispatchEvent(new Event(live.size ? 'soksak-capture-on' : 'soksak-capture-off'));
const drop = (track) => { if (live.delete(track) && live.size === 0) report(); };
const add = (track) => {
  if (track.readyState !== 'live' || live.has(track)) return;
  live.add(track);
  track.addEventListener('ended', () => drop(track), { once: true });
  if (live.size === 1) report();
};
const ask = devices.getUserMedia;
devices.getUserMedia = function getUserMedia(...values) {
  return ask.apply(this, values).then((stream) => { for (const track of stream.getTracks()) add(track); return stream; });
};
const stop = tracks.stop;
tracks.stop = function () { stop.call(this); drop(this); };
const clone = tracks.clone;
tracks.clone = function () { const copy = clone.call(this); if (live.has(this)) add(copy); return copy; };
})();"#;

/// The script of a region, in every frame document at its creation. Each frame posts its form flag, its capture flag and the press of the
/// primary button;
/// the main frame posts its scroll position, the link under the pointer, the messages of its streams and, in a plugin document, its
/// messages. The binding is read at each post, so the script does not depend on the order in which the world receives it.
pub(super) const SCRIPT: &str = r#"(() => {
const post = (value) => { const send = globalThis.soksakDocument; if (typeof send === 'function') send(JSON.stringify(value)); };
const bytes = crypto.getRandomValues(new Uint8Array(16));
const frame = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
let edited = false;
addEventListener('input', (event) => {
  if (edited || !event.isTrusted) return;
  const target = event.composedPath()[0];
  if (!(target instanceof Element) || !(target.matches('input, textarea, select') || target.isContentEditable)) return;
  edited = true; post({ kind: 'form', frame, edited: true });
}, true);
const clear = () => { if (!edited) return; edited = false; post({ kind: 'form', frame, edited: false }); };
addEventListener('submit', clear, true);
addEventListener('pagehide', clear);
addEventListener('pointerdown', (event) => {
  if (event.isTrusted && event.isPrimary && event.button === 0) post({ kind: 'click' });
}, true);
let captured = false;
const capture = (on) => { if (captured === on) return; captured = on; post({ kind: 'capture', frame, capture: on }); };
addEventListener('soksak-capture-on', (event) => { if (event.target === window) capture(true); });
addEventListener('soksak-capture-off', (event) => { if (event.target === window) capture(false); });
addEventListener('pagehide', () => capture(false));
if (window !== window.top) return;
const scroll = () => post({ kind: 'scroll', x: window.scrollX, y: window.scrollY });
addEventListener('scroll', scroll, { capture: true, passive: true });
addEventListener('load', scroll);
scroll();
if (location.protocol === 'soksak:') {
  const refusal = (value, ancestors) => {
    if (value === null || typeof value === 'string' || typeof value === 'boolean') return '';
    if (typeof value === 'number') return Number.isFinite(value) ? '' : 'the message holds a number that is not finite, which is not JSON';
    if (typeof value !== 'object') return 'the message holds ' + (value === undefined ? 'undefined' : 'a ' + typeof value) + ', which is not JSON';
    const array = Array.isArray(value);
    const proto = Object.getPrototypeOf(value);
    if (proto !== null && proto !== (array ? Array.prototype : Object.prototype)) {
      const type = proto.constructor?.name || 'object';
      return 'the message holds ' + (/^[AEIO]/.test(type) ? 'an ' : 'a ') + type + ', which is not JSON';
    }
    if (ancestors.includes(value)) return 'the message holds a cycle, which is not JSON';
    const keys = Reflect.ownKeys(value).filter((key) => !(array && key === 'length'));
    if (keys.length !== Object.keys(value).length) return 'the message holds a property that JSON does not keep, which is not JSON';
    for (const item of array ? value : Object.values(value)) {
      const reason = refusal(item, [...ancestors, value]);
      if (reason) return reason;
    }
    return '';
  };
  addEventListener('message', (event) => {
    if (event.source !== window) return;
    let reason = '';
    try { reason = refusal(event.data, []); } catch (error) { reason = 'the message could not be read: ' + String(error); }
    post(reason ? { kind: 'message', error: reason } : { kind: 'message', message: JSON.stringify(event.data) });
  });
}
const page = () => {
  const send = (value) => post({ kind: 'page', ...value });
  let elements = false; let marked = false;
  const identities = new WeakMap(); let identity = 0;
  const identityOf = (element) => { let value = identities.get(element); if (value === undefined) { value = ++identity; identities.set(element, value); } return value; };
  const tree = new MutationObserver(() => { if (marked) return; marked = true; send({ changed: true }); });
  globalThis.soksakSnapshot = (seq) => {
    marked = false; const nodes = []; let total = 0;
    const walk = (element, depth) => {
      total++;
      if (nodes.length < 500) nodes.push({ node: identityOf(element), depth, tag: element.localName, id: element.getAttribute('id') ?? '',
        class: element.getAttribute('class') ?? '' });
      for (const child of element.children) walk(child, depth + 1);
    };
    if (document.documentElement) walk(document.documentElement, 0);
    return JSON.stringify({ type: 'snapshot', seq, nodes, total, truncated: total > 500 });
  };
  let resources = null;
  const entry = (item) => ({ url: item.name, type: item.entryType === 'navigation' ? 'navigation' : (item.initiatorType || 'other'),
    start: item.startTime, duration: item.duration });
  globalThis.soksakStream = (name, on) => {
    if (name === 'elements') {
      if (on === elements) return null;
      elements = on;
      if (on) { tree.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ['id', 'class'] });
        marked = true; send({ changed: true }); }
      else { tree.disconnect(); marked = false; }
      return null;
    }
    if (name === 'requests') {
      if (on === (resources !== null)) return null;
      if (on) {
        send({ requests: JSON.stringify({ type: 'entries', entries: performance.getEntriesByType('navigation').map(entry) }) });
        resources = new PerformanceObserver((list) => send({ requests: JSON.stringify({ type: 'entries', entries: list.getEntries().map(entry) }) }));
        resources.observe({ type: 'resource', buffered: true });
      } else { resources.disconnect(); resources = null; }
      return null;
    }
    throw new Error('unknown stream ' + name);
  };
  let link = null;
  const point = (target) => {
    const anchor = target instanceof Element ? target.closest('a[href]') : null;
    const next = anchor ? anchor.href : null;
    if (next !== link) { link = next; send({ link: link ?? '' }); }
  };
  addEventListener('mouseover', (event) => point(event.target), true);
  addEventListener('mouseout', (event) => { if (!event.relatedTarget) point(null); }, true);
  addEventListener('pagehide', () => point(null));
  addEventListener('pageshow', (event) => {
    if (!event.persisted) return;
    if (elements) { tree.disconnect(); elements = false; marked = false; }
    if (resources !== null) { resources.disconnect(); resources = null; }
    send({ ready: true });
  });
  send({ ready: true });
};
if (document.readyState === 'loading') addEventListener('DOMContentLoaded', page, { once: true }); else page();
})();"#;

/// The box script of Linux (packages/native/src/platform/linux/document_page.c), the body of a function of `selector` and `properties`, which
/// returns the JSON text of the reply of the box query.
pub(super) const BOXES_SCRIPT: &str = r#"const measure = () => {let names; try { names = JSON.parse(properties); } catch (error) { return { error: 'properties must be a JSON array' }; }if (!Array.isArray(names)) return { error: 'properties must be an array' };for (const name of names) { if (typeof name !== 'string') return { error: 'property must be a string' }; if (!/^[a-z][a-z0-9-]*$/.test(name) || !CSS.supports(name, 'inherit')) return { error: 'unknown style property ' + name };}let found; try { found = document.querySelectorAll(selector); } catch (error) { return { error: 'invalid selector ' + selector + ': ' + error.message }; }const boxes = [];for (const element of Array.prototype.slice.call(found, 0, 500)) { const rect = element.getBoundingClientRect(); const computed = getComputedStyle(element); const style = {}; for (const name of names) style[name] = computed.getPropertyValue(name); boxes.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, style });}return { total: found.length, truncated: found.length > 500, boxes };};return JSON.stringify(measure());"#;

/// A call of the host into the script of the main frame, which runs with `Runtime.evaluate` in the context of the world of that frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Call {
    /// Tells the script whether the stream "elements" or "requests" is on.
    Stream(&'static str, bool),
    /// Takes the snapshot seq of the element tree.
    Snapshot(u64),
}

impl Call {
    /// The expression of the call.
    pub(super) fn expression(self) -> String {
        match self {
            Self::Stream(name, on) => format!("soksakStream({name:?}, {on})"),
            Self::Snapshot(seq) => format!("soksakSnapshot({seq})"),
        }
    }
}

/// What a change of the channel asks of its region.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Effect {
    /// `{"stream": name, "message": message}` to the receiver of the streams.
    Stream(&'static str, String),
    /// `{"message": value}` or `{"error": reason}` to the receiver of the messages of a plugin document.
    Message(String),
    /// An event of the region, such as `{"type":"click"}`, to the receiver of the events.
    Event(String),
    /// The scroll position of the main frame.
    Scroll(f64, f64),
    /// The address of the link under the pointer, empty for none.
    Link(String),
    /// A call into the script of the main frame.
    Evaluate(Call),
}

/// The state of the channel of a region, the fields of the page channel of Linux: whether the script of the document is ready, whether
/// each stream is on, whether the element tree changed since the last snapshot, the last snapshot seq that was sent and the one that waits
/// for its acknowledgement (0 for none), whether a snapshot is being taken and whether a new document replaced the one that it is taken
/// of, the frames whose form is edited, the frames that capture the camera or the microphone, and whether the main frame committed a
/// document.
#[derive(Debug, Default)]
pub(super) struct Channel {
    ready: bool,
    elements: bool,
    requests: bool,
    dirty: bool,
    taking: bool,
    replaced: bool,
    last_seq: u64,
    unacknowledged: u64,
    forms: HashSet<String>,
    captures: HashSet<String>,
    shown: bool,
}

/// A JSON object of the script.
type Object = serde_json::Map<String, serde_json::Value>;

fn flag(object: &Object, name: &str) -> bool {
    object
        .get(name)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

fn text<'a>(object: &'a Object, name: &str) -> Option<&'a str> {
    object.get(name).and_then(serde_json::Value::as_str)
}

impl Channel {
    /// Whether a frame of the document has an edited form.
    pub(super) fn edited(&self) -> bool {
        !self.forms.is_empty()
    }

    /// Whether the main frame committed a document, which the box query reads.
    pub(super) fn shown(&self) -> bool {
        self.shown
    }

    /// Whether a frame of the document captures the camera or the microphone.
    pub(super) fn captured(&self) -> bool {
        !self.captures.is_empty()
    }

    /// The effects of the JSON text that the script posted through the binding; the error names a post that is not one of the script.
    pub(super) fn received(&mut self, payload: &str) -> Result<Vec<Effect>, String> {
        let value: serde_json::Value = serde_json::from_str(payload)
            .map_err(|e| format!("a post of the region script is not JSON: {e}"))?;
        let object = value
            .as_object()
            .ok_or_else(|| "a post of the region script is not an object".to_string())?;
        match text(object, "kind") {
            Some("message") => Self::message(object),
            Some("page") => Ok(self.page(object)),
            Some("scroll") => {
                let x = object.get("x").and_then(serde_json::Value::as_f64);
                let y = object.get("y").and_then(serde_json::Value::as_f64);
                match (x, y) {
                    (Some(x), Some(y)) => Ok(vec![Effect::Scroll(x, y)]),
                    _ => Err("a scroll post without its position".into()),
                }
            }
            Some("form") => {
                let frame = text(object, "frame");
                let edited = object.get("edited").and_then(serde_json::Value::as_bool);
                let (Some(frame), Some(edited)) = (frame, edited) else {
                    return Err("form message without frame or flag".into());
                };
                if edited {
                    self.forms.insert(frame.to_string());
                } else {
                    self.forms.remove(frame);
                }
                Ok(Vec::new())
            }
            Some("capture") => {
                let frame = text(object, "frame");
                let on = object.get("capture").and_then(serde_json::Value::as_bool);
                let (Some(frame), Some(on)) = (frame, on) else {
                    return Err("capture message without frame or flag".into());
                };
                if on {
                    self.captures.insert(frame.to_string());
                } else {
                    self.captures.remove(frame);
                }
                Ok(Vec::new())
            }
            Some("click") => Ok(vec![Effect::Event(r#"{"type":"click"}"#.into())]),
            _ => Err(format!(
                "a post of the region script of an unknown kind: {payload}"
            )),
        }
    }

    /// `{message}` carries the JSON text of a value of the page, and `{error}` the reason that the value is not plain JSON.
    fn message(object: &Object) -> Result<Vec<Effect>, String> {
        if let Some(message) = text(object, "message") {
            serde_json::from_str::<serde_json::de::IgnoredAny>(message)
                .map_err(|e| format!("a message of the region script is not JSON: {e}"))?;
            return Ok(vec![Effect::Message(format!(r#"{{"message":{message}}}"#))]);
        }
        let reason = text(object, "error").unwrap_or("the message has no data");
        Ok(vec![Effect::Message(
            serde_json::json!({ "error": reason }).to_string(),
        )])
    }

    /// The page messages: the script is ready, the element tree changed, entries of the request stream, the link under the pointer.
    fn page(&mut self, object: &Object) -> Vec<Effect> {
        let mut effects = Vec::new();
        if flag(object, "ready") {
            self.ready = true;
            effects.push(Effect::Evaluate(Call::Stream("elements", self.elements)));
            effects.push(Effect::Evaluate(Call::Stream("requests", self.requests)));
        }
        if flag(object, "changed") {
            self.dirty = true;
            effects.extend(self.take_snapshot());
        }
        if let Some(requests) = text(object, "requests")
            && self.requests
        {
            effects.push(Effect::Stream("requests", requests.to_string()));
        }
        if let Some(link) = text(object, "link") {
            effects.push(Effect::Link(link.to_string()));
        }
        effects
    }

    /// Takes a snapshot of the element tree when the stream is on, the tree changed and no snapshot is unacknowledged, so the walk runs
    /// once per acknowledged snapshot and not once per change.
    fn take_snapshot(&mut self) -> Option<Effect> {
        if !self.ready || !self.elements || !self.dirty || self.unacknowledged != 0 || self.taking {
            return None;
        }
        self.taking = true;
        self.dirty = false;
        Some(Effect::Evaluate(Call::Snapshot(self.last_seq + 1)))
    }

    /// The snapshot seq arrived as the JSON text of the script, or failed. A snapshot of a document that a new document replaced meanwhile,
    /// or of a stream that turned off, is dropped, and a change of the new document that came while it was taken takes its own snapshot.
    /// The error is the failure of the snapshot.
    pub(super) fn snapshot_taken(
        &mut self,
        seq: u64,
        result: Result<String, String>,
    ) -> Result<Vec<Effect>, String> {
        self.taking = false;
        if !self.elements || !self.ready || self.replaced {
            self.replaced = false;
            return Ok(self.take_snapshot().into_iter().collect());
        }
        let message = result.map_err(|failure| format!("elements snapshot: {failure}"))?;
        self.last_seq = seq;
        self.unacknowledged = seq;
        Ok(vec![Effect::Stream("elements", message)])
    }

    /// A new document replaced the earlier one: each stream that is on sends reset, an unacknowledged snapshot is dropped, the script of
    /// the new document asks for its streams again when it is ready, and every form and capture flag is cleared.
    pub(super) fn committed(&mut self) -> Vec<Effect> {
        self.forms.clear();
        self.captures.clear();
        self.shown = true;
        self.replaced = self.taking;
        self.ready = false;
        self.dirty = false;
        self.unacknowledged = 0;
        let reset = r#"{"type":"reset"}"#;
        let mut effects = Vec::new();
        if self.elements {
            effects.push(Effect::Stream("elements", reset.into()));
        }
        if self.requests {
            effects.push(Effect::Stream("requests", reset.into()));
        }
        effects
    }

    /// Turns the stream on or off; none for another stream.
    pub(super) fn switch(&mut self, stream: &str, on: bool) -> Option<Vec<Effect>> {
        let name = match stream {
            "elements" => {
                if self.elements == on {
                    return Some(Vec::new());
                }
                self.elements = on;
                self.dirty = false;
                self.unacknowledged = 0;
                "elements"
            }
            "requests" => {
                if self.requests == on {
                    return Some(Vec::new());
                }
                self.requests = on;
                "requests"
            }
            _ => return None,
        };
        // Before the script is ready there is nothing to tell; its ready message applies the streams.
        Some(if self.ready {
            vec![Effect::Evaluate(Call::Stream(name, on))]
        } else {
            Vec::new()
        })
    }

    /// Acknowledges the element snapshot seq. An acknowledgement of a snapshot sent before a reset releases nothing; one of a seq that was
    /// never sent is the error.
    pub(super) fn acknowledge(&mut self, seq: u64) -> Result<Vec<Effect>, String> {
        if seq == 0 || seq > self.last_seq {
            return Err(format!("the elements snapshot {seq} is not sent"));
        }
        if seq != self.unacknowledged {
            return Ok(Vec::new());
        }
        self.unacknowledged = 0;
        Ok(self.take_snapshot().into_iter().collect())
    }
}

/// Whether address is a `soksak` address of plugin, the only document to which the host posts.
pub(super) fn plugin_document(address: &str, plugin: &str) -> bool {
    let Some((scheme, rest)) = address.split_once("://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    scheme.eq_ignore_ascii_case("soksak") && !plugin.is_empty() && host == plugin
}

/// The script of a post: the page world parses the JSON text, so the host converts no value.
pub(super) fn post_script(json: &str) -> Result<String, String> {
    serde_json::from_str::<serde_json::de::IgnoredAny>(json)
        .map_err(|e| format!("document post: the value is not JSON: {e}"))?;
    let text = serde_json::Value::String(json.to_string()).to_string();
    Ok(format!(
        "window.postMessage(JSON.parse({text}), location.origin);"
    ))
}

/// The calls of the DevTools protocol that make the world of a session before its documents load: the runtime events, the binding of the
/// world, the script of the region in the world, the capture script in the world of the page, and the attachment of the frames of other processes (only frames, so no worker waits),
/// which wait until their session made the same world. A session of such a frame then runs (`Runtime.runIfWaitingForDebugger`).
pub(super) fn world_calls(frame_session: bool) -> Vec<(&'static str, String)> {
    let mut calls = vec![
        ("Runtime.enable", "{}".to_string()),
        (
            "Runtime.addBinding",
            serde_json::json!({ "name": BINDING, "executionContextName": WORLD }).to_string(),
        ),
        (
            "Page.addScriptToEvaluateOnNewDocument",
            serde_json::json!({ "source": SCRIPT, "worldName": WORLD }).to_string(),
        ),
        (
            "Page.addScriptToEvaluateOnNewDocument",
            serde_json::json!({ "source": CAPTURE_SCRIPT }).to_string(),
        ),
        (
            "Target.setAutoAttach",
            serde_json::json!({
                "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true,
                "filter": [{ "type": "iframe", "exclude": false }],
            })
            .to_string(),
        ),
    ];
    if frame_session {
        calls.push(("Runtime.runIfWaitingForDebugger", "{}".to_string()));
    }
    calls
}

/// The execution context of the world in the main frame, in which the calls of the host run: the id of the main frame from
/// `Page.getFrameTree`, and the context that `Runtime.executionContextCreated` named for the world in that frame, until
/// `Runtime.executionContextDestroyed` or `Runtime.executionContextsCleared` ends it.
#[derive(Debug, Default)]
pub(super) struct WorldContext {
    frame: Option<String>,
    context: Option<i64>,
}

impl WorldContext {
    /// The context of the world in the main frame, none before it exists.
    pub(super) fn context(&self) -> Option<i64> {
        self.context
    }

    /// The result of `Page.getFrameTree`, which names the main frame.
    pub(super) fn frame_tree(&mut self, result: &str) -> Result<(), String> {
        let value: serde_json::Value =
            serde_json::from_str(result).map_err(|e| format!("frame tree: {e}"))?;
        let frame = value["frameTree"]["frame"]["id"]
            .as_str()
            .ok_or_else(|| "frame tree: no main frame id".to_string())?;
        self.frame = Some(frame.to_string());
        Ok(())
    }

    /// An event of the runtime of the main session, with its parameters as JSON.
    pub(super) fn event(&mut self, name: &str, parameters: &str) -> Result<(), String> {
        let value: serde_json::Value =
            serde_json::from_str(parameters).map_err(|e| format!("{name}: {e}"))?;
        match name {
            "Runtime.executionContextCreated" => {
                let context = &value["context"];
                let id = context["id"].as_i64();
                let world = context["name"].as_str() == Some(WORLD);
                let frame = context["auxData"]["frameId"].as_str();
                if let Some(id) = id
                    && world
                    && frame.is_some()
                    && frame == self.frame.as_deref()
                {
                    self.context = Some(id);
                }
            }
            "Runtime.executionContextDestroyed" => {
                if value["executionContextId"].as_i64() == self.context {
                    self.context = None;
                }
            }
            "Runtime.executionContextsCleared" => self.context = None,
            _ => {}
        }
        Ok(())
    }
}

/// The parameters of `Runtime.evaluate` of call in context: the value comes back as JSON.
pub(super) fn evaluation(call: Call, context: i64) -> String {
    serde_json::json!({ "expression": call.expression(), "contextId": context, "returnByValue": true })
        .to_string()
}

/// The value of the result of `Runtime.evaluate` as a string, or the error of its exception.
/// The failure of an evaluation whose value is not a text.
const NOT_TEXT: &str = "the result is not a JSON text";

pub(super) fn evaluated_text(result: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(result).map_err(|e| format!("evaluation result: {e}"))?;
    if let Some(details) = value.get("exceptionDetails") {
        let text = details["exception"]["description"]
            .as_str()
            .or_else(|| details["text"].as_str())
            .unwrap_or("the script threw");
        return Err(text.to_string());
    }
    value["result"]["value"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| NOT_TEXT.to_string())
}

/// The receivers of a region: the messages of a plugin document, the streams and the events.
#[derive(Default)]
pub(super) struct Receivers {
    pub(super) message: RefCell<Option<Box<dyn Fn(String) + Send>>>,
    pub(super) stream: RefCell<Option<Box<dyn Fn(String) + Send>>>,
    pub(super) event: RefCell<Option<Box<dyn Fn(String) + Send>>>,
}

/// Hands text to the receiver in slot, when one is set.
fn deliver(slot: &RefCell<Option<Box<dyn Fn(String) + Send>>>, text: String) {
    if let Some(receive) = slot.borrow().as_ref() {
        receive(text);
    }
}

/// Runs effects of the channel of document in their order. The channel is not borrowed here, so a receiver may call into the region.
pub(super) fn apply(document: Handle, effects: Vec<Effect>) {
    for effect in effects {
        let Ok(region) = region_of(document, "document channel") else {
            return;
        };
        match effect {
            Effect::Stream(name, message) => deliver(
                &region.receivers.stream,
                format!(r#"{{"stream":"{name}","message":{message}}}"#),
            ),
            Effect::Message(json) => deliver(&region.receivers.message, json),
            Effect::Event(json) => deliver(&region.receivers.event, json),
            Effect::Scroll(x, y) => report(document, |state| state.scrolled(x, y)),
            Effect::Link(link) => report(document, |state| state.pointed(&link)),
            Effect::Evaluate(call) => {
                if let Err(failure) = evaluate(document, &region, call) {
                    log_error("document stream", failure);
                }
            }
        }
    }
}

/// Changes the channel of document and runs the effects of the change.
pub(super) fn change(document: Handle, change: impl FnOnce(&mut Channel) -> Vec<Effect>) {
    let Ok(region) = region_of(document, "document channel") else {
        return;
    };
    let effects = change(&mut region.channel.borrow_mut());
    apply(document, effects);
}

/// Calls method of the DevTools protocol in the session (the main session when empty) of core; done receives the result as JSON.
fn call_protocol(
    core: &ICoreWebView2,
    session: &str,
    method: &str,
    parameters: &str,
    done: impl FnOnce(Result<String, String>) + 'static,
) -> Result<(), String> {
    let done = RefCell::new(Some(done));
    let what = method.to_string();
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, value| {
            // WebView2 completes a call once; a second completion finds no function.
            if let Some(done) = done.borrow_mut().take() {
                done(result.map(|()| value).map_err(|e| error(&what, e)));
            }
            Ok(())
        }));
    let name = HSTRING::from(method);
    let text = HSTRING::from(parameters);
    let called = if session.is_empty() {
        unsafe {
            core.CallDevToolsProtocolMethod(PCWSTR(name.as_ptr()), PCWSTR(text.as_ptr()), &handler)
        }
    } else {
        let id = HSTRING::from(session);
        unsafe {
            core.cast::<ICoreWebView2_11>().and_then(|core| {
                core.CallDevToolsProtocolMethodForSession(
                    PCWSTR(id.as_ptr()),
                    PCWSTR(name.as_ptr()),
                    PCWSTR(text.as_ptr()),
                    &handler,
                )
            })
        }
    };
    called.map_err(|e| error(method, e))
}

/// Logs the failure of a call of the world.
fn logged(result: Result<String, String>) {
    if let Err(failure) = result {
        log_error("document script", failure);
    }
}

/// Makes the world of a session: the calls of `world_calls` in their order, which one session runs in the order of their sending; then
/// runs after the last one.
fn open_session(
    core: &ICoreWebView2,
    session: &str,
    then: impl FnOnce() + 'static,
) -> Result<(), String> {
    let mut calls = world_calls(!session.is_empty());
    let last = calls.pop();
    for (method, parameters) in calls {
        call_protocol(core, session, method, &parameters, logged)?;
    }
    if let Some((method, parameters)) = last {
        call_protocol(core, session, method, &parameters, move |result| {
            logged(result);
            then();
        })?;
    }
    Ok(())
}

/// Reads a text of an event of the DevTools protocol.
fn event_text(
    read: impl FnOnce(*mut PWSTR) -> ::windows::core::Result<()>,
) -> ::windows::core::Result<String> {
    let mut text = PWSTR::null();
    read(&mut text)?;
    Ok(take_pwstr(text))
}

/// The parameters and the session of an event of the DevTools protocol; the session of the main target is empty.
fn event_of(
    args: &ICoreWebView2DevToolsProtocolEventReceivedEventArgs,
) -> ::windows::core::Result<(String, String)> {
    let parameters = event_text(|text| unsafe { args.ParameterObjectAsJson(text) })?;
    let session = match args.cast::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs2>() {
        Ok(args) => event_text(|text| unsafe { args.SessionId(text) })?,
        // default: a runtime without the session of an event delivers only the events of the main target.
        Err(_) => String::new(),
    };
    Ok((parameters, session))
}

/// Subscribes document to the events of the DevTools protocol of core that its world needs. The close of the controller ends them.
fn subscribe(document: Handle, core: &ICoreWebView2) -> Result<(), String> {
    let events: [(&'static str, fn(Handle, &ICoreWebView2, &str, &str, &str)); 5] = [
        ("Runtime.bindingCalled", bound),
        ("Runtime.executionContextCreated", context_changed),
        ("Runtime.executionContextDestroyed", context_changed),
        ("Runtime.executionContextsCleared", context_changed),
        ("Target.attachedToTarget", attached),
    ];
    for (name, handle) in events {
        let receiver = unsafe { core.GetDevToolsProtocolEventReceiver(&HSTRING::from(name)) }
            .map_err(|e| error(name, e))?;
        let handler =
            DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |sender, args| {
                if let (Some(sender), Some(args)) = (sender, args) {
                    let (parameters, session) = event_of(&args)?;
                    handle(document, &sender, name, &parameters, &session);
                }
                Ok(())
            }));
        let mut token = 0i64;
        unsafe { receiver.add_DevToolsProtocolEventReceived(&handler, &mut token) }
            .map_err(|e| error(name, e))?;
    }
    Ok(())
}

/// A post of the script through the binding of the world, from any session.
fn bound(document: Handle, _core: &ICoreWebView2, _name: &str, parameters: &str, _session: &str) {
    let value: serde_json::Value = match serde_json::from_str(parameters) {
        Ok(value) => value,
        Err(failure) => return log_error("document script", format!("binding call: {failure}")),
    };
    if value["name"].as_str() != Some(BINDING) {
        return;
    }
    let Some(payload) = value["payload"].as_str() else {
        return log_error("document script", "binding call without payload");
    };
    let Ok(region) = region_of(document, "document script") else {
        return;
    };
    let received = region.channel.borrow_mut().received(payload);
    match received {
        Ok(effects) => apply(document, effects),
        Err(failure) => log_error("document script", failure),
    }
}

/// A change of the execution contexts of the main session.
fn context_changed(
    document: Handle,
    _core: &ICoreWebView2,
    name: &str,
    parameters: &str,
    session: &str,
) {
    if !session.is_empty() {
        return;
    }
    let Ok(region) = region_of(document, "document script") else {
        return;
    };
    let changed = region.world.borrow_mut().event(name, parameters);
    if let Err(failure) = changed {
        log_error("document script", failure);
    }
}

/// A frame of another process attached in its own session, which waits until the session made its world.
fn attached(_document: Handle, core: &ICoreWebView2, _name: &str, parameters: &str, _parent: &str) {
    let value: serde_json::Value = match serde_json::from_str(parameters) {
        Ok(value) => value,
        Err(failure) => return log_error("document script", format!("attached target: {failure}")),
    };
    let Some(session) = value["sessionId"].as_str() else {
        return log_error("document script", "attached target without session");
    };
    if let Err(failure) = open_session(core, session, || {}) {
        log_error("document script", failure);
    }
}

/// Opens the world of the region of document in core before it loads: the events, the main frame, and the world of the main session;
/// then runs after the world exists.
pub(super) fn open_world(
    document: Handle,
    core: &ICoreWebView2,
    then: impl FnOnce() + 'static,
) -> Result<(), String> {
    subscribe(document, core)?;
    call_protocol(core, "", "Page.getFrameTree", "{}", move |result| {
        let Ok(region) = region_of(document, "document script") else {
            return;
        };
        let named = result.and_then(|tree| region.world.borrow_mut().frame_tree(&tree));
        if let Err(failure) = named {
            log_error("document script", failure);
        }
    })?;
    open_session(core, "", then)
}

/// Runs call in the world of the main frame of the region of document. A snapshot without that world fails at once, so the channel
/// takes the next one.
fn evaluate(document: Handle, region: &Region, call: Call) -> Result<(), String> {
    let context = region.world.borrow().context();
    let core = core_of(region)?;
    let (Some(context), Some(core)) = (context, core) else {
        if let Call::Snapshot(seq) = call {
            snapshot(
                document,
                seq,
                Err("the script world of the main frame does not exist".into()),
            );
        }
        return Ok(());
    };
    call_protocol(
        &core,
        "",
        "Runtime.evaluate",
        &evaluation(call, context),
        move |result| {
            let text = result.and_then(|value| evaluated_text(&value));
            match call {
                Call::Snapshot(seq) => snapshot(document, seq, text),
                Call::Stream(name, on) => {
                    // A stream call returns null, which is no text; only its failure counts.
                    if let Err(failure) = result_failure(text) {
                        log_error(
                            "document stream",
                            format!("{name} {}: {failure}", if on { "on" } else { "off" }),
                        );
                    }
                }
            }
        },
    )
}

/// The failure of a call that returns no value: a value that is not a text is its success.
fn result_failure(text: Result<String, String>) -> Result<(), String> {
    match text {
        Ok(_) => Ok(()),
        Err(failure) if failure == "the result is not a JSON text" => Ok(()),
        Err(failure) => Err(failure),
    }
}

/// The snapshot seq arrived as text, or failed.
fn snapshot(document: Handle, seq: u64, text: Result<String, String>) {
    let Ok(region) = region_of(document, "document stream") else {
        return;
    };
    let taken = region.channel.borrow_mut().snapshot_taken(seq, text);
    match taken {
        Ok(effects) => apply(document, effects),
        Err(failure) => log_error("document stream", failure),
    }
}

/// Sets the receiver of the messages of a plugin document of document.
pub fn set_document_message(
    document: Handle,
    message: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    let region = region_of(document, "the message receiver")?;
    *region.receivers.message.borrow_mut() = Some(message);
    Ok(())
}

/// Sets the receiver of the streams of document.
pub fn set_document_stream(
    document: Handle,
    stream: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    let region = region_of(document, "the stream receiver")?;
    *region.receivers.stream.borrow_mut() = Some(stream);
    Ok(())
}

/// Sets the receiver of the events of document.
pub fn set_document_event(
    document: Handle,
    event: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    let region = region_of(document, "the event receiver")?;
    *region.receivers.event.borrow_mut() = Some(event);
    Ok(())
}

/// Turns the stream "elements" or "requests" of document on or off; false for another stream or a closed region.
pub fn set_document_stream_on(document: Handle, stream: &str, on: bool) -> Result<bool, String> {
    let Ok(region) = region_of(document, "the stream switch") else {
        return Ok(false);
    };
    let switched = region.channel.borrow_mut().switch(stream, on);
    match switched {
        Some(effects) => {
            apply(document, effects);
            Ok(true)
        }
        None => Ok(false),
    }
}

/// Acknowledges the element snapshot seq of document; false for a seq that was not sent or a closed region.
pub fn ack_document_stream(document: Handle, seq: u64) -> Result<bool, String> {
    let Ok(region) = region_of(document, "the stream acknowledgement") else {
        return Ok(false);
    };
    let acknowledged = region.channel.borrow_mut().acknowledge(seq);
    match acknowledged {
        Ok(effects) => {
            apply(document, effects);
            Ok(true)
        }
        Err(failure) => {
            let url = region.state.borrow().url().to_string();
            log_error("document stream", format!("{failure} of {url}"));
            Ok(false)
        }
    }
}

/// Posts the JSON value json to the plugin document of document, false when its current document is none.
pub fn post_document(document: Handle, json: &str) -> Result<bool, String> {
    let region = region_of(document, "the post")?;
    let url = region.state.borrow().url().to_string();
    if !plugin_document(&url, &region.plugin) {
        return Ok(false);
    }
    let Some(core) = core_of(&region)? else {
        return Ok(false);
    };
    let script = post_script(json)?;
    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |result, _| {
        if let Err(failure) = result {
            apply(
                document,
                vec![Effect::Message(
                    serde_json::json!({ "error": format!("post failed: {failure}") }).to_string(),
                )],
            );
        }
        Ok(())
    }));
    unsafe { core.ExecuteScript(&HSTRING::from(script), &handler) }
        .map_err(|e| error("document post", e))?;
    Ok(true)
}

/// The reply of the query of the memory saver: whether the web view plays audible sound, whether a frame captures, and whether a frame
/// holds a form flag.
pub(super) fn query_reply(media: bool, channel: &Channel) -> String {
    format!(
        r#"{{"media":{media},"capture":{},"form":{}}}"#,
        channel.captured(),
        channel.edited()
    )
}

/// Whether core plays audible sound and is not muted (`ICoreWebView2_8`).
fn playing(core: &ICoreWebView2) -> Result<bool, String> {
    let core = core
        .cast::<ICoreWebView2_8>()
        .map_err(|e| error("document audio", e))?;
    let mut audio = BOOL::default();
    let mut muted = BOOL::default();
    unsafe { core.IsDocumentPlayingAudio(&mut audio) }.map_err(|e| error("document audio", e))?;
    unsafe { core.IsMuted(&mut muted) }.map_err(|e| error("document audio", e))?;
    Ok(audio.as_bool() && !muted.as_bool())
}

/// Answers the query of the memory saver of document with `{media, capture, form}`, or `{error}` for a closed region or a web view that
/// does not answer.
pub fn query_document(
    document: Handle,
    reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    let Ok(region) = region_of(document, "document query") else {
        reply(r#"{"error":"the document region is closed"}"#.into());
        return Ok(());
    };
    let media = core_of(&region).and_then(|core| core.map_or(Ok(false), |core| playing(&core)));
    match media {
        Ok(media) => reply(query_reply(media, &region.channel.borrow())),
        Err(failure) => reply(serde_json::json!({ "error": failure }).to_string()),
    }
    Ok(())
}

/// The parameters of `Runtime.evaluate` of the box query in the context of the world of the main frame: the box script with selector and
/// properties as JSON literals, so the plugin passes no code.
pub(super) fn boxes_evaluation(selector: &str, properties: &str, context: i64) -> String {
    let literal = |text: &str| serde_json::Value::from(text).to_string();
    let expression = format!(
        "(() => {{ const selector = {}; const properties = {}; {BOXES_SCRIPT} }})()",
        literal(selector),
        literal(properties)
    );
    serde_json::json!({ "expression": expression, "contextId": context, "returnByValue": true })
        .to_string()
}

/// The reply of an error.
fn error_reply(failure: &str) -> String {
    serde_json::json!({ "error": failure }).to_string()
}

/// Measures the elements of the main frame of document that match selector with the named CSS properties; reply receives the JSON text
/// of the box script, or `{error}`.
pub fn box_document(
    document: Handle,
    selector: &str,
    properties: &str,
    reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    let Ok(region) = region_of(document, "document boxes") else {
        reply(error_reply("the document region is closed"));
        return Ok(());
    };
    if selector.is_empty() {
        reply(error_reply("selector must not be empty"));
        return Ok(());
    }
    let context = region.world.borrow().context();
    let shown = region.channel.borrow().shown();
    let core = match core_of(&region) {
        Ok(core) => core,
        Err(failure) => {
            reply(error_reply(&failure));
            return Ok(());
        }
    };
    let (Some(context), Some(core), true) = (context, core, shown) else {
        reply(error_reply("the document region shows no page"));
        return Ok(());
    };
    let reply = RefCell::new(Some(reply));
    let answer = move |text: String| {
        if let Some(reply) = reply.borrow_mut().take() {
            reply(text);
        }
    };
    let answer = std::rc::Rc::new(answer);
    let done = answer.clone();
    let called = call_protocol(
        &core,
        "",
        "Runtime.evaluate",
        &boxes_evaluation(selector, properties, context),
        move |result| {
            done(match result.and_then(|text| evaluated_text(&text)) {
                Ok(text) => text,
                Err(failure) if failure == NOT_TEXT => {
                    error_reply("box query returned a value that is not JSON text")
                }
                Err(failure) => error_reply(&failure),
            });
        },
    );
    if let Err(failure) = called {
        answer(error_reply(&failure));
    }
    Ok(())
}
