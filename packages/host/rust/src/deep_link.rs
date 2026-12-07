//! Parses deep links and runs them as declared commands (docs/spec/native-host.md#deep-links).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::framework::{AppHandle, Manager};
use serde_json::{Map, Value, json};

use crate::application_log::log_error;
use crate::endpoint::{self, Service};
use crate::exposure::Host;

/// The URL scheme of deep links.
pub const SCHEME: &str = "soksak";

/// The maximum number of characters of a deep link URL.
const MAX_LENGTH: usize = 8192;

const INVALID_PERCENT: &str = "invalid percent-encoding";

/// A parsed deep link: the declared command `<owner>.<command>` and its string parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepLink {
    pub owner: String,
    pub command: String,
    pub params: BTreeMap<String, String>,
}

impl DeepLink {
    /// The declared command name of the link.
    pub fn name(&self) -> String {
        format!("{}.{}", self.owner, self.command)
    }
}

/// Parses the URL value of a deep link. An error text is the reason of the refusal.
pub fn parse_deep_link(value: &str) -> Result<DeepLink, String> {
    if value.chars().count() > MAX_LENGTH {
        return Err(format!("URL is longer than {MAX_LENGTH} characters"));
    }
    let parsed = url::Url::parse(value).map_err(|_| "URL does not parse".to_string())?;
    if parsed.scheme() != SCHEME {
        return Err(format!("scheme {:?} is not soksak", parsed.scheme()));
    }
    let Some(owner) = parsed.host_str().filter(|owner| !owner.is_empty()) else {
        return Err("owner is missing".to_string());
    };
    let Some(command) = parsed
        .path()
        .strip_prefix('/')
        .filter(|command| !command.is_empty())
    else {
        return Err("command is missing".to_string());
    };
    if command.contains('/') {
        return Err("command has more than one segment".to_string());
    }
    Ok(DeepLink {
        owner: owner.to_string(),
        command: command.to_string(),
        params: match parsed.query() {
            Some(query) => parse_params(query)?,
            None => BTreeMap::new(),
        },
    })
}

/// Splits the raw query into its parameters. An empty segment is skipped. A name that is empty or repeats is refused.
fn parse_params(raw: &str) -> Result<BTreeMap<String, String>, String> {
    let mut params = BTreeMap::new();
    for segment in raw.split('&').filter(|segment| !segment.is_empty()) {
        // A segment without `=` is a name with an empty value, as in the query of a form.
        let (raw_name, raw_value) = match segment.split_once('=') {
            Some(pair) => pair,
            None => (segment, ""),
        };
        let name = decode_component(raw_name)?;
        if name.is_empty() {
            return Err("parameter name is empty".to_string());
        }
        if params.contains_key(&name) {
            return Err(format!("parameter {name} is repeated"));
        }
        let value = decode_component(raw_value)?;
        params.insert(name, value);
    }
    Ok(params)
}

/// Decodes a query name or value: `+` is a space and each percent sign is followed by two hexadecimal digits. The
/// decoded text must be valid UTF-8.
fn decode_component(raw: &str) -> Result<String, String> {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' => {
                let high = bytes.get(index + 1).copied().and_then(hex_value);
                let low = bytes.get(index + 2).copied().and_then(hex_value);
                match (high, low) {
                    (Some(high), Some(low)) => decoded.push(high << 4 | low),
                    _ => return Err(INVALID_PERCENT.to_string()),
                }
                index += 2;
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8(decoded).map_err(|_| INVALID_PERCENT.to_string())
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// The one ordered handoff of the deep links of an application. It holds the links that arrive before the first window is
/// ready, and one routine of the queue runs the links one at a time in arrival order once it is ready.
pub struct DeepLinkQueue {
    state: Mutex<QueueState>,
}

struct QueueState {
    pending: VecDeque<String>,
    draining: bool,
    ready: bool,
}

impl DeepLinkQueue {
    /// Creates a queue that holds every link until it is ready.
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(QueueState {
                pending: VecDeque::new(),
                draining: false,
                ready: false,
            }),
        }
    }

    /// Adds the value to the queue in arrival order and returns without waiting for a link to run. Once the queue is ready,
    /// the routine of the queue runs it after the links that arrived before it; `run` runs the links when this call starts
    /// that routine.
    pub fn keep(self: &Arc<Self>, value: String, run: impl Fn(&str) + Send + 'static) {
        let mut state = self.lock();
        state.pending.push_back(value);
        if state.ready {
            self.start_drain(&mut state, run);
        }
    }

    /// Marks the queue ready and starts the run of the held links in arrival order with `run`. It returns without waiting for
    /// a link to run. A call after the first one does nothing.
    pub fn ready(self: &Arc<Self>, run: impl Fn(&str) + Send + 'static) {
        let mut state = self.lock();
        if state.ready {
            return;
        }
        state.ready = true;
        self.start_drain(&mut state, run);
    }

    fn lock(&self) -> MutexGuard<'_, QueueState> {
        self.state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the deep link queue, which the call amends; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts the routine of the queue when the queue holds a link and runs no routine.
    fn start_drain(self: &Arc<Self>, state: &mut QueueState, run: impl Fn(&str) + Send + 'static) {
        if state.draining || state.pending.is_empty() {
            return;
        }
        state.draining = true;
        let queue = Arc::clone(self);
        crate::routine::spawn_named("deep-link", move || queue.drain(run));
    }

    /// Runs the held links one at a time in arrival order and ends when the queue holds no link.
    fn drain(&self, run: impl Fn(&str)) {
        loop {
            let value = {
                let mut state = self.lock();
                match state.pending.pop_front() {
                    Some(value) => value,
                    None => {
                        state.draining = false;
                        return;
                    }
                }
            };
            run(&value);
        }
    }
}

impl Default for DeepLinkQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// The deep link queue of the application, which the first call adds to the state of the application.
fn queue(app: &AppHandle) -> Arc<DeepLinkQueue> {
    app.manage(Arc::new(DeepLinkQueue::new()));
    Arc::clone(&app.state::<Arc<DeepLinkQueue>>())
}

/// Hands the deep link value to the queue of the application, which runs it once the first window is ready. It returns without
/// waiting for the link to run, so the framework calls it for each link in arrival order. A refusal is written once as the
/// error host deep link.
pub fn open(app: &AppHandle, value: String) {
    let links = app.clone();
    queue(app).keep(value, move |link| run_logged(&links, link));
}

/// Receives the deep links of later starts of the program before the host opens the configuration directory, whose lock the
/// running process holds: where the system starts a new process for each address, a later start with an address delivers it
/// to the running process of the application identifier, writes an `info` record and ends with status 0, a later start without
/// one runs without deep links, and the first start receives them and opens the deep link of its own start argument
/// (docs/spec/native-host.md#deep-links). Call it on the main thread, whose message loop the framework runs.
pub fn receive_later_starts(app: &AppHandle) -> Result<(), String> {
    let id = soksak_sok::identity::identity();
    let launch = crate::launch_deep_link();
    let opened = app.clone();
    let start = crate::platform::current()?.receive_deep_links(
        id,
        SCHEME,
        launch,
        Box::new(move |url| open(&opened, url)),
    )?;
    match start {
        crate::platform::DeepLinkStart::Delivered => {
            crate::application_log::log_info(
                "deep link",
                format!("the running process of {id} received the deep link of this start"),
            );
            std::process::exit(0);
        }
        crate::platform::DeepLinkStart::Elsewhere => crate::application_log::log_info(
            "deep link",
            format!("another process of {id} receives the deep links"),
        ),
        crate::platform::DeepLinkStart::Received => {
            if let Some(url) = launch {
                open(app, url.to_string());
            }
        }
    }
    Ok(())
}

/// Starts the run of the links that arrived before the first window was ready. The host calls it when the first window is
/// ready.
pub fn ready(app: &AppHandle) {
    let links = app.clone();
    queue(app).ready(move |link| run_logged(&links, link));
}

fn run_logged(app: &AppHandle, value: &str) {
    if let Err(reason) = run(app, value) {
        log_error("deep link", format!("{value}: {reason}"));
    }
}

/// Runs the link as the declared command of the key window, or of the first window when none is key.
fn run(app: &AppHandle, value: &str) -> Result<(), String> {
    let link = parse_deep_link(value)?;
    let service = Host(app.clone());
    let listed = service.windows().map_err(|failure| failure.message)?;
    let entries = listed
        .as_array()
        .ok_or_else(|| "window list is not an array".to_string())?;
    let chosen = entries
        .iter()
        .find(|entry| entry["key"] == Value::Bool(true))
        .or_else(|| entries.first())
        .ok_or_else(|| "no window is open".to_string())?;
    let window = chosen["window"]
        .as_str()
        .ok_or_else(|| "window identifier is not a string".to_string())?;
    let mut arguments = Map::new();
    arguments.insert("name".to_string(), json!(link.name()));
    arguments.insert("params".to_string(), json!(link.params));
    endpoint::name(&arguments).map_err(|failure| failure.message)?;
    // A link that the application is asked to open comes from outside every surface (docs/spec/exposure.md#the-caller-of-a-command).
    arguments.insert("caller".to_string(), json!({"kind": "outside"}));
    service
        .call(window, "command.run", arguments, None)
        .map_err(|failure| failure.message)?;
    Ok(())
}

#[cfg(test)]
#[path = "deep_link_lock_test.rs"]
mod lock_test;

#[cfg(test)]
#[path = "deep_link_order_test.rs"]
mod order_test;
