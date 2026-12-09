//! The sidecar channel.
//!
//! The configuration files staged with the frontend decide the available sidecars. For each plugin in the plugins of
//! environment.json, the host reads the sidecars of modules/<plugin>/plugin.json, and for each sidecar it reads
//! the executable and protocol of modules/<sidecar>/sidecar.json. The executable is in the directory of the
//! application executable under the name basename(executable). A sidecar is identified by its name.
//!
//! Starts a declared sidecar at its first use and relays one-line JSON messages between surface pages and the sidecar.
//! The message body is not interpreted. The format is defined in docs/spec/sidecars.md.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvError, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

#[path = "process_identity.rs"]
mod process_identity;
pub use process_identity::ProcessSurfaceError;
use process_identity::{ProcessQueries, end_process_queries, process_answer};

use crate::application_log::{log_error, log_failure};
use crate::buffer_bounds::{HELD_LINES, PendingLines, record_buffer_drop};
use crate::event_log::Level;
use crate::event_record::emit_host;
use crate::framework::Window;
use crate::message_body::{Members, MessageBody, decode_members};
use crate::platform::{ImageSupplier, OutputPipe, PersistentStream, TransferImage, current};
use crate::sidecar_reply::{RequestLedger, error_of_body, record_stopped_requests};
use crate::windows::{emit_window, window_data};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Value, json};

/// The event value that passes a message sent by a sidecar to the page.
#[derive(Clone, Serialize)]
pub struct Message {
    /// The sidecar that sent the message.
    pub sidecar: String,
    /// The id of the surface that receives the message.
    pub surface: String,
    /// The message body, not interpreted.
    pub body: Box<RawValue>,
    /// The correlation identifiers of the requests that this message answers (docs/spec/sidecars.md#messages).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cids: Vec<String>,
}

/// The event value that reports a sidecar failure to the page (docs/spec/sidecars.md#failure).
#[derive(Clone, Debug, Serialize)]
pub struct Failure {
    /// The sidecar that failed.
    pub sidecar: String,
    /// The id of the surface that sent a request to the failed process.
    pub surface: String,
    /// The cause of the failure.
    pub reason: String,
}

/// The message kinds of the outbox channel of a sidecar.
enum Outgoing {
    /// One line to send to the sidecar.
    Line(QueuedLine),
    /// A signal to close the stdin of the sidecar.
    Close,
}

/// The interface that sends responses to a sidecar.
pub trait ResponseSender: Send {
    /// Sends the response JSON to the sidecar. The image name is used as the key.
    fn send(&self, surface: &str, image: &str, body: &RawValue) -> Result<(), ResponseError>;
}

/// The result of routing a sidecar body to its current surface owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageEnvelopeDecision {
    /// The body is not an image envelope and remains a sidecar message.
    NotImage,
    /// The image envelope was handled by the owning window.
    Handled,
    /// The sidecar reader resolved the owner before its window was retired.
    OwnerRetired,
}

/// The error of a response to a sidecar. `Ended` states that the process of the sidecar is not running, so nothing
/// receives the response; `Failed` is any other failure. The text is the same in both hosts.
#[derive(Debug, Clone, PartialEq)]
pub enum ResponseError {
    Ended(String),
    Failed(String),
}

impl std::fmt::Display for ResponseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResponseError::Ended(text) | ResponseError::Failed(text) => formatter.write_str(text),
        }
    }
}

/// The window that owns a sidecar session and supplies its background project root.
pub trait Owner: Clone + Send + 'static {
    /// The value that distinguishes the owning window.
    fn key(&self) -> String;
    /// The project directory that is sent as the root of sidecar requests.
    fn root(&self) -> Result<String, String>;
    /// Passes a message that the sidecar sent to the page of the window.
    fn deliver(&self, message: Message);
    /// Passes a sidecar failure to the page of the window.
    fn deliver_failure(&self, failure: Failure);
    /// Decides and handles an image envelope for the current window lifecycle.
    fn decide_image_envelope(
        &self,
        _sidecar_name: &str,
        _surface: &str,
        _body: &MessageBody<'_>,
        _response_sender: &dyn ResponseSender,
    ) -> ImageEnvelopeDecision {
        ImageEnvelopeDecision::NotImage
    }
    /// Consumes a supplier acknowledgement, the member `image.detached` of a message body, for a native image detach
    /// request.
    fn image_detach_ack(
        &self,
        _sidecar: &str,
        _surface: &str,
        _detached: &RawValue,
    ) -> Result<(), String> {
        Err("no image detach acknowledgement handler is registered".to_string())
    }
    /// Called when the connection of a persistent sidecar is established again after it was lost (V5-106). The window
    /// must send the image configure of that sidecar again, because the configure state that the previous connection
    /// confirmed died with the connection. There is no default implementation: an owner that owns no image has nothing
    /// to send again.
    fn sidecar_reconnected(&self, _sidecar: &str) {}
}

#[derive(Serialize)]
struct Request<'a> {
    surface: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<&'a str>,
    /// True for a grant request, whose root is the granted folder (docs/spec/sidecars.md#requests).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    grant: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    closed: bool,
    /// The correlation identifiers of the inputs that the request continues (docs/spec/sidecars.md#messages).
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    cids: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<&'a RawValue>,
}

struct Event {
    surface: String,
    body: Box<RawValue>,
    /// The correlation identifiers of the requests that this message answers (docs/spec/sidecars.md#messages).
    cids: Vec<String>,
}

/// The answer of the sidecar to closed. error is the reason why it could not close (docs/spec/sidecars.md#messages).
struct CloseAnswer {
    surface: String,
    closed: bool,
    error: Option<String>,
}

/// Decodes the member `name` of the members of a line as `T`, or `None` when the line has no such member. A member of another type
/// is the reason of a violation.
fn member<T: serde::de::DeserializeOwned>(
    members: &Members<'_>,
    name: &str,
) -> Result<Option<T>, String> {
    members
        .get(name)
        .map(|raw| {
            serde_json::from_str(raw.get())
                .map_err(|error| format!("invalid message: {name}: {error}"))
        })
        .transpose()
}

/// The message of a surface that the members of a line hold: the surface, the body and the correlation identifiers.
fn event_of(members: &Members<'_>) -> Result<Event, String> {
    let surface = member::<String>(members, "surface")?
        .ok_or_else(|| "invalid message: surface is missing".to_string())?;
    let body = members
        .get("body")
        .map(|body| (*body).to_owned())
        .ok_or_else(|| "invalid message: body is missing".to_string())?;
    // default: a message without cids answers no identified request (docs/spec/sidecars.md#messages).
    let cids = member::<Vec<String>>(members, "cids")?.unwrap_or_default();
    Ok(Event {
        surface,
        body,
        cids,
    })
}

/// The surfaces for which the host sent closed and the sidecar has not answered yet (host.sidecars).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClosingSurface {
    /// The sidecar that received closed.
    pub sidecar: String,
    /// The id of the closed surface.
    pub surface: String,
}

/// A notification that is called outside the lock after closing changed.
type ClosingChanged = Arc<dyn Fn() + Send + Sync>;
/// Tells whether a window of the name is open.
type WindowOpen = Arc<dyn Fn(&str) -> bool + Send + Sync>;

type StatusChanged<O> = Arc<dyn Fn(&State<O>) + Send + Sync>;

/// One atomic value of the application-wide host.sidecars status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SidecarStatus {
    pub closing: Vec<ClosingSurface>,
    pub outdated: Vec<OutdatedSidecar>,
}

fn publish_status<O>(state: &State<O>) {
    if let Some(changed) = &state.status_changed {
        changed(state);
    }
}

fn status_locked<O>(core: &Core<O>, state: &State<O>) -> SidecarStatus {
    let declarations = core
        .declarations
        .read()
        // default: the declarations remain readable after poison; the panic hook reports the cause.
        .unwrap_or_else(PoisonError::into_inner);
    let closing = state
        .closing
        .iter()
        .flat_map(|(sidecar, surfaces)| {
            surfaces.keys().map(move |surface| ClosingSurface {
                sidecar: sidecar.clone(),
                surface: surface.clone(),
            })
        })
        .collect();
    let mut outdated: Vec<_> = state
        .running
        .iter()
        .filter_map(|(name, process)| {
            let connection = process.persistent.as_ref()?;
            let installed = declarations.installed(name);
            if installed.is_some() && connection.version == installed {
                return None;
            }
            let surfaces = session_surfaces_of(state, name, process);
            Some(OutdatedSidecar {
                sidecar: name.clone(),
                running: connection.version.clone(),
                installed,
                sessions: surfaces.len(),
                surfaces: surfaces.into_iter().collect(),
            })
        })
        .collect();
    outdated.sort_by(|left, right| left.sidecar.cmp(&right.sidecar));
    SidecarStatus { closing, outdated }
}

/// The sessions of the service process of the sidecar name: the open surfaces of the application that have sent to it, and each
/// surface of the layouts of a plugin that listed it while the process ran, which may hold a session that an earlier application
/// left.
/// The surfaces that the sessions of the service of process count, each once, sorted (docs/spec/persistent-services.md#updates).
fn session_surfaces_of<O>(state: &State<O>, name: &str, process: &Process) -> BTreeSet<String> {
    let mut surfaces: BTreeSet<String> = process
        .surfaces
        .iter()
        .filter(|surface| state.owners.contains_key(*surface))
        .cloned()
        .collect();
    surfaces.extend(
        state
            .layout
            .iter()
            .flatten()
            .filter(|(surface, plugin)| {
                process.plugins.contains(plugin)
                    && !(process.surfaces.contains(*surface) && state.owners.contains_key(*surface))
            })
            .map(|(surface, _)| surface.clone()),
    );
    // A service surface whose sessions the service listed holds sessions that this process may not have sent to.
    if let Some(roots) = state.service_roots.get(name) {
        surfaces.extend(roots.keys().cloned());
    }
    surfaces
}

fn sessions_of<O>(state: &State<O>, name: &str, process: &Process) -> usize {
    session_surfaces_of(state, name, process).len()
}

/// Handles line of the process `pid` when it is an answer to closed. It returns Ok(false) when it is not an answer,
/// Ok(true) when it was handled, and the reason when the protocol was violated. The reason why it could not close is
/// written to the log.
fn close_answer<O: Owner>(
    state: &Arc<Mutex<State<O>>>,
    sidecar: &str,
    pid: u32,
    members: &Members<'_>,
) -> Result<bool, String> {
    // A closed member that is null is no answer, as a line without it.
    let Some(closed) = member::<Option<bool>>(members, "closed")?.flatten() else {
        return Ok(false);
    };
    let answer = CloseAnswer {
        surface: member::<String>(members, "surface")?
            .ok_or_else(|| "invalid message: surface is missing".to_string())?,
        closed,
        error: member::<Option<String>>(members, "error")?.flatten(),
    };
    if !answer.closed {
        return Err("invalid message: closed is not true".to_string());
    }
    let (pending, stopped, changed) = {
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the
        // call amends; the panic hook records the panic.
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        let pending = state
            .closing
            .get_mut(sidecar)
            .is_some_and(|surfaces| take(surfaces, &answer.surface));
        let stopped = !pending
            && state
                .stopping
                .get_mut(&pid)
                .is_some_and(|stopping| take(&mut stopping.closing, &answer.surface));
        if state
            .closing
            .get(sidecar)
            .is_some_and(|surfaces| surfaces.is_empty())
        {
            state.closing.remove(sidecar);
        }
        // The failure is written before the status change, so a reader of the log after that status finds it.
        if let Some(error) = answer.error.as_ref().filter(|_| pending || stopped) {
            log_error(
                &format!("sidecar {sidecar}"),
                format!("close {}: {error}", answer.surface),
            );
        }
        if pending {
            publish_status(&state);
        }
        (pending, stopped, state.closing_changed.clone())
    };
    if !pending && !stopped {
        return Err(format!("unexpected close answer for {}", answer.surface));
    }
    if !pending {
        return Ok(true);
    }
    if let Some(changed) = changed {
        changed();
    }
    Ok(true)
}

/// Lowers the count of key in counts by one and returns true when it did; a key whose count reaches 0 is removed.
fn take(counts: &mut std::collections::BTreeMap<String, usize>, key: &str) -> bool {
    let Some(count) = counts.get_mut(key) else {
        return false;
    };
    *count -= 1;
    if *count == 0 {
        counts.remove(key);
    }
    true
}

/// Moves the surfaces and the unanswered closes of the standard input and output sidecar name that stops into
/// stopping, by which its reader judges the output while it stops. The caller removes it from the running list.
/// Returns whether closing changed.
fn detach_stdio<O>(state: &mut State<O>, name: &str) -> bool {
    let process = &state.running[name];
    let surfaces = process.surfaces.iter().cloned().collect();
    // default: a standard-I/O process without a child has no reader to judge its output, and no pid is 0.
    let pid = process.child.as_ref().map_or(0, Child::id);
    let closing = state
        .closing
        .get(name)
        .cloned()
        // default: without an entry in closing the sidecar has no unanswered close, so none is moved.
        .unwrap_or_default();
    state.stopping.insert(
        pid,
        Stopping {
            surfaces,
            closing,
            violated: false,
        },
    );
    forget_closing(state, name)
}

/// Whether process is a persistent service whose version differs from the installed version of the sidecar name. A
/// service that sent no version is of an earlier version.
fn is_outdated<O>(core: &Core<O>, name: &str, process: &Process) -> bool {
    process.persistent.as_ref().is_some_and(|connection| {
        let installed = core.installed(name);
        installed.is_none() || connection.version != installed
    })
}

/// Why the owner of a persistent service could not be closed, and whether the transport is still closed after it.
struct CloseFailure {
    text: String,
    send_close: bool,
}

/// The quit stop: the processes that a second quit ends and whether the stop ended (docs/spec/hosts.md#process-lifecycle).
#[derive(Default)]
struct QuitStop {
    targets: Mutex<Vec<QuitTarget>>,
    ended: AtomicBool,
}

/// A standard-I/O process of a stop that a second quit ends with the force-kill signal to the process group whose leader is
/// pid, and whether its stop ended; killed marks the exit as the quit itself. The stop ends the connection of each
/// persistent service at once, so the second quit ends no connection.
struct QuitTarget {
    name: String,
    done: Arc<AtomicBool>,
    pid: u32,
    exit: Arc<ProcessExit>,
    killed: Arc<AtomicBool>,
}

/// Sets done when the thread of the stop of a process ends, also when it panics.
struct DoneGuard(Arc<AtomicBool>);

impl Drop for DoneGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// The second quit: force-kills the process group of each standard-I/O sidecar of the quit stop that has not exited, which
/// ends the waits of the stop (docs/spec/hosts.md#process-lifecycle).
fn kill_quit_stop(quit: &QuitStop) {
    let targets = quit
        .targets
        .lock()
        // default: a lock that a panicking thread poisoned still holds the targets, which are only read; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    for target in targets.iter() {
        if target.done.load(Ordering::Acquire) {
            continue;
        }
        let place = format!("sidecar {}", target.name);
        target.killed.store(true, Ordering::Release);
        crate::application_log::log_info(
            &place,
            format!("the second quit kills process {}", target.pid),
        );
        if let Err(error) = target
            .exit
            .signal_group(|| current().and_then(|platform| platform.end_process_group(target.pid)))
        {
            log_error(&place, format!("second quit: {error}"));
        }
    }
}

/// What a replacement waits on for room in the queue of the connection: the stop of the sidecars ends the wait by
/// shutting the socket down, as the end of the connection does.
struct RoomWait<'a> {
    socket: &'a PersistentSocket,
    stop: &'a crate::platform::StopSignal,
    name: &'a str,
}

/// Closes the owner of a persistent service and tells it to shut down, once for the connection: a caller that finds
/// the close done or running by another caller waits for it and returns `Ok(false)`, and the caller that does it
/// returns `Ok(true)`. A failed close is not done, so the next caller tries again. The close of a replacement waits for
/// room in the queue (docs/spec/persistent-services.md#updates).
#[allow(clippy::too_many_arguments)]
fn close_persistent_owner(
    outbox: &SyncSender<Outgoing>,
    close_waiters: &ReplyWaiters,
    shutdown_waiters: &ReplyWaiters,
    connected: &AtomicBool,
    owner_closed: &Mutex<bool>,
    prefix: &str,
    room: &RoomWait<'_>,
    clock: &Clock,
) -> Result<bool, CloseFailure> {
    // default: a lock that a panicking thread poisoned still holds the close state of the owner,
    // which the call amends; the panic hook records the panic.
    let mut closed = owner_closed.lock().unwrap_or_else(PoisonError::into_inner);
    if *closed {
        return Ok(false);
    }
    send_close_owner_and_shutdown(
        outbox,
        close_waiters,
        shutdown_waiters,
        connected,
        prefix,
        room,
        clock,
    )?;
    *closed = true;
    Ok(true)
}

/// Registers the waiter of a request of a persistent connection, unless the connection is already lost. The read thread
/// clears `connected` under the lock of the waiters before it fails them, so a waiter registered after the loss is failed
/// here with `lost` and does not wait for an answer that does not come.
fn register_waiter(
    waiters: &ReplyWaiters,
    connected: &AtomicBool,
    request: String,
    tx: SyncSender<Result<(), String>>,
    lost: &str,
) -> Result<(), String> {
    let mut waiters = waiters
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waiters of the requests, which the call
        // amends; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    if !connected.load(Ordering::Acquire) {
        return Err(lost.to_string());
    }
    waiters.insert(request, tx);
    Ok(())
}

/// Removes the waiter of a request that was not sent.
fn remove_waiter(waiters: &ReplyWaiters, request: &str) {
    waiters
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waiters of the requests, which the call
        // amends; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .remove(request);
}

/// Ends the transport of a persistent service without waiting for room in its queue: the Close signal goes through the
/// queue when it has room, and a full queue ends the connection at once by shutting the socket down, which ends the
/// writer and the reader and fails each waiting request (docs/spec/persistent-services.md#closing-and-recovery).
fn end_transport(outbox: &SyncSender<Outgoing>, socket: &PersistentSocket, name: &str) {
    match outbox.try_send(Outgoing::Close) {
        Ok(()) | Err(TrySendError::Disconnected(_)) => {}
        Err(TrySendError::Full(_)) => {
            let socket = socket
                .lock()
                // default: a lock that a panicking thread poisoned still holds the socket, which is only shut down; the
                // panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            match socket.shutdown() {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {}
                Err(error) => log_error(
                    &format!("sidecar {name}"),
                    format!("close persistent transport: {error}"),
                ),
            }
        }
    }
}

/// Queues the close-owner or shutdown line of operation of a replacement, which waits for room until the connection ends
/// or the sidecars stop, which shuts the socket down; either ends the writer, which drops the queue and ends the wait
/// (docs/spec/persistent-services.md#updates). A closed queue fails with `disconnected_close` as the
/// close of the transport.
fn queue_close(
    outbox: &SyncSender<Outgoing>,
    bytes: Vec<u8>,
    room: &RoomWait<'_>,
    operation: &str,
    disconnected_close: bool,
    clock: &Clock,
) -> Result<(), CloseFailure> {
    let line = match outbox.try_send(Outgoing::Line(QueuedLine::new(bytes, clock()))) {
        Ok(()) => return Ok(()),
        Err(TrySendError::Disconnected(_)) => {
            return Err(CloseFailure {
                text: format!("send {operation}: sending on a closed channel"),
                send_close: disconnected_close,
            });
        }
        Err(TrySendError::Full(line)) => line,
    };
    let socket = Arc::clone(room.socket);
    let name = room.name.to_string();
    let watch = room.stop.watch(move || {
        let socket = socket
            .lock()
            // default: a lock that a panicking thread poisoned still holds the socket, which is only shut down; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        // A connection that ended already has nothing to shut down.
        match socket.shutdown() {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {}
            Err(error) => log_error(&format!("sidecar {name}"), format!("replace stop: {error}")),
        }
    });
    if watch.is_none() {
        return Err(CloseFailure {
            text: "sidecars are stopped".to_string(),
            send_close: true,
        });
    }
    let sent = outbox.send(line);
    drop(watch);
    match sent {
        Ok(()) => Ok(()),
        Err(_) if room.stop.stopped() => Err(CloseFailure {
            text: "sidecars are stopped".to_string(),
            send_close: true,
        }),
        Err(_) => Err(CloseFailure {
            text: format!("{operation}: the connection ended before the queue had room"),
            send_close: true,
        }),
    }
}

/// Sends close-owner and shutdown through the outbox of a persistent service and waits for each answer, which the answer
/// or the end of the connection ends (docs/spec/persistent-services.md#closing-and-recovery). The ids of the requests
/// start with `prefix`.
fn send_close_owner_and_shutdown(
    outbox: &SyncSender<Outgoing>,
    close_waiters: &ReplyWaiters,
    shutdown_waiters: &ReplyWaiters,
    connected: &AtomicBool,
    prefix: &str,
    room: &RoomWait<'_>,
    clock: &Clock,
) -> Result<(), CloseFailure> {
    let request = format!("{prefix}-close");
    let line = serde_json::json!({"operation": "close-owner", "request": request});
    let mut bytes = crate::json_write::write_json(&line).map_err(|error| CloseFailure {
        text: format!("close-owner serialization: {error}"),
        send_close: false,
    })?;
    bytes.push(b'\n');
    let (tx, rx) = sync_channel(1);
    register_waiter(
        close_waiters,
        connected,
        request.clone(),
        tx,
        "persistent service disconnected before close-owner ack",
    )
    .map_err(|text| CloseFailure {
        text: format!("close owner: {text}"),
        send_close: true,
    })?;
    if let Err(failure) = queue_close(outbox, bytes, room, "close-owner", false, clock) {
        remove_waiter(close_waiters, &request);
        return Err(failure);
    }
    // The read thread answers the waiter or fails it when the connection ends.
    match rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            return Err(CloseFailure {
                text: format!("close owner: {error}"),
                send_close: true,
            });
        }
        Err(error) => {
            return Err(CloseFailure {
                text: format!("close owner wait: {error}"),
                send_close: true,
            });
        }
    }
    let shutdown_request = format!("{prefix}-shutdown");
    let shutdown_line = serde_json::json!({"operation": "shutdown", "request": shutdown_request});
    let mut shutdown_bytes = crate::json_write::write_json(&shutdown_line)
        .expect("shutdown request serialization cannot fail");
    shutdown_bytes.push(b'\n');
    let (shutdown_tx, shutdown_rx) = sync_channel(1);
    register_waiter(
        shutdown_waiters,
        connected,
        shutdown_request.clone(),
        shutdown_tx,
        "persistent service disconnected before shutdown ack",
    )
    .map_err(|text| CloseFailure {
        text: format!("shutdown: {text}"),
        send_close: true,
    })?;
    if let Err(failure) = queue_close(outbox, shutdown_bytes, room, "shutdown", true, clock) {
        remove_waiter(shutdown_waiters, &shutdown_request);
        return Err(failure);
    }
    match shutdown_rx.recv() {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(CloseFailure {
            text: format!("shutdown: {error}"),
            send_close: true,
        }),
        Err(error) => Err(CloseFailure {
            text: format!("shutdown wait: {error}"),
            send_close: true,
        }),
    }
}

fn forget_closing<O>(state: &mut State<O>, sidecar: &str) -> bool {
    state.closing.remove(sidecar).is_some()
}

// Publishes after the complete mutation, independently of UI subscription.
fn closing_notification<O>(state: &State<O>, changed: bool) -> Option<ClosingChanged> {
    if !changed {
        return None;
    }
    publish_status(state);
    state.closing_changed.clone()
}

/// The result of one read of a line of a sidecar.
#[derive(Debug, PartialEq, Eq)]
pub enum MessageLine {
    /// A line with its line feed, a message.
    Complete,
    /// The output ended before a byte of a line.
    End,
    /// The output ended in a line of this many bytes without a line feed: the process ended while it wrote the line, so
    /// the line is not a message and the end of the output is the end of the connection (docs/spec/sidecars.md#messages).
    Unfinished(usize),
    /// The part of a line before its line feed exceeds the limit; nothing more is buffered.
    TooLong,
}

/// Reads one line of a sidecar into `line`, at most `limit` bytes and a line feed.
pub fn read_message_line(
    reader: &mut impl BufRead,
    limit: usize,
    line: &mut Vec<u8>,
) -> std::io::Result<MessageLine> {
    line.clear();
    let read = reader.take(limit as u64 + 1).read_until(b'\n', line)?;
    Ok(if read == 0 {
        MessageLine::End
    } else if line.last() == Some(&b'\n') {
        MessageLine::Complete
    } else if read > limit {
        MessageLine::TooLong
    } else {
        MessageLine::Unfinished(read)
    })
}

/// The bytes that a receive of [`ReceivedLines`] asks for at most.
const RECEIVE_SIZE: usize = 64 << 10;

/// The lines of a persistent connection with the transfer images that came with them. A supplier sends a transfer image with the
/// bytes of the line of its image envelope in one message, and a receive of a Unix domain stream socket ends with the bytes of a
/// message that carries descriptors, so an image belongs to the line that holds the last byte of the receive that brought it
/// (docs/spec/native-surfaces.md#image-frames-on-linux). The reader keeps the bytes after a line for the next line, so no byte
/// and no image of the connection is lost between the hello answer and the messages.
pub struct ReceivedLines {
    stream: Box<dyn PersistentStream>,
    /// The bytes received and not yet given as a line.
    pending: Vec<u8>,
    /// Each received transfer image with the index in `pending` of the last byte of the receive that brought it.
    images: std::collections::VecDeque<(usize, TransferImage)>,
}

impl ReceivedLines {
    pub fn new(stream: Box<dyn PersistentStream>) -> Self {
        ReceivedLines {
            stream,
            pending: Vec::new(),
            images: std::collections::VecDeque::new(),
        }
    }

    /// Reads one line into `line`, at most `limit` bytes and a line feed, and returns the transfer image that came with a
    /// complete line. A line that came with more than one transfer image, and a receive of no byte that brought an image, fail
    /// with `InvalidData`; the images of such a line and of an unfinished line are closed.
    pub fn read_line(
        &mut self,
        limit: usize,
        line: &mut Vec<u8>,
    ) -> std::io::Result<(MessageLine, Option<TransferImage>)> {
        line.clear();
        let mut searched = 0;
        loop {
            if let Some(end) = self.pending[searched..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map(|index| searched + index)
            {
                if end > limit {
                    return Ok((MessageLine::TooLong, None));
                }
                line.extend(self.pending.drain(..=end));
                let mut image = None;
                while self.images.front().is_some_and(|(last, _)| *last <= end) {
                    if let Some((_, received)) = self.images.pop_front()
                        && image.replace(received).is_some()
                    {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "a line of the service came with more than one transfer image",
                        ));
                    }
                }
                for (last, _) in &mut self.images {
                    *last -= end + 1;
                }
                return Ok((MessageLine::Complete, image));
            }
            if self.pending.len() > limit {
                return Ok((MessageLine::TooLong, None));
            }
            searched = self.pending.len();
            let start = self.pending.len();
            self.pending.resize(start + RECEIVE_SIZE, 0);
            let received = self.stream.receive(&mut self.pending[start..]);
            let read = match &received {
                Ok((read, _)) => *read,
                Err(_) => 0,
            };
            self.pending.truncate(start + read);
            let (read, image) = match received {
                Ok(received) => received,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            if read == 0 {
                if image.is_some() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "a transfer image of the service came without a byte of a line",
                    ));
                }
                return Ok((
                    if start == 0 {
                        MessageLine::End
                    } else {
                        MessageLine::Unfinished(start)
                    },
                    None,
                ));
            }
            if let Some(image) = image {
                self.images.push_back((start + read - 1, image));
            }
        }
    }
}

/// The transfer image of a line until an image envelope takes it. A line that is not an image envelope carries no transfer image
/// (docs/spec/native-surfaces.md#image-frames-on-linux), so an image that no envelope took is closed with an error.
struct UnclaimedImage<'a> {
    sidecar: &'a str,
    image: Option<TransferImage>,
}

impl Drop for UnclaimedImage<'_> {
    fn drop(&mut self) {
        if self.image.take().is_some() {
            log_error(
                &format!("sidecar {}", self.sidecar),
                "a transfer image came with a line that is not an image envelope; it is closed",
            );
        }
    }
}

/// Closes the transfer image of an image envelope that presented no frame, such as a malformed envelope or one for a surface
/// that no window owns, and records it. A frame that was answered took its image.
fn close_unpresented(sidecar: &str, surface: &str, body: &MessageBody<'_>) {
    if body.take_transfer_image().is_some() {
        crate::application_log::log_info(
            &format!("sidecar {sidecar}"),
            format!(
                "the transfer image of a message for surface {surface} presented no frame; it is closed"
            ),
        );
    }
}

/// Records the line that a sidecar did not finish before its output ended.
fn log_unfinished_line(sidecar: &str, bytes: usize) {
    crate::application_log::log_info(
        &format!("sidecar {sidecar}"),
        format!(
            "the output ended in a line of {bytes} bytes without a line break, which is not a message"
        ),
    );
}

/// Returns whether the host sent `closed` for surface to sidecar and the sidecar has not answered it yet, also for a close that
/// a stop moved out of closing (the process pid).
fn close_pending<O>(state: &State<O>, sidecar: &str, pid: Option<u32>, surface: &str) -> bool {
    state
        .closing
        .get(sidecar)
        .is_some_and(|surfaces| surfaces.contains_key(surface))
        || pid.is_some_and(|pid| {
            state
                .stopping
                .get(&pid)
                .is_some_and(|stopping| stopping.closing.contains_key(surface))
        })
}

/// Records a sidecar message that is dropped because no window owns it, together with its body. A message that the sidecar sent
/// before its answer to the `closed` of the surface is the race that the protocol allows, so it is recorded at info; a message
/// without an owner after that answer, or without a close, is recorded at warn (docs/spec/sidecars.md#messages). A dropped
/// transfer image is answered `closed`, so the sidecar releases the frame and does not match a later answer of a reopened
/// surface of the same id to it (docs/spec/native-surfaces.md#image-regions).
fn drop_message(
    sender: &dyn ResponseSender,
    sidecar: &str,
    surface: &str,
    body: &str,
    close_pending: bool,
) {
    if close_pending {
        crate::application_log::log_info(
            &format!("sidecar {sidecar}"),
            format!(
                "message for surface {surface} discarded: the sidecar sent it before its answer to closed: {body}"
            ),
        );
    } else {
        crate::application_log::log_warn(
            &format!("sidecar {sidecar}"),
            format!("message for surface {surface} dropped: no window owns the surface: {body}"),
        );
    }
    let Some((name, answer)) = closed_image_answer(body) else {
        return;
    };
    match sender.send(surface, &name, &answer) {
        Ok(()) => {}
        // The frames of a sidecar end with its process, so an ended sidecar needs no answer.
        Err(ResponseError::Ended(error)) => crate::application_log::log_info(
            &format!("sidecar {sidecar}"),
            format!("closed image answer of surface {surface} not sent: {error}"),
        ),
        Err(ResponseError::Failed(error)) => crate::application_log::log_error(
            &format!("sidecar {sidecar}"),
            format!("closed image answer of surface {surface}: {error}"),
        ),
    }
}

/// The answer `{image:{error:"closed",name,generation,raster,sequence}}` to a transfer image of a closed surface, with
/// the image name, or `None` when the body is not a transfer image.
pub fn closed_image_answer(body: &str) -> Option<(String, Box<RawValue>)> {
    #[derive(Deserialize)]
    struct Image {
        name: String,
        generation: u64,
        raster: u64,
        sequence: u64,
        token: serde_json::Value,
    }
    #[derive(Deserialize)]
    struct Envelope {
        image: Image,
    }
    // silent: a body that is not a transfer image is another message of the sidecar, which receives no closed answer.
    let image = serde_json::from_str::<Envelope>(body).ok()?.image;
    if image.name.is_empty() || image.token.is_null() {
        return None;
    }
    let answer = serde_json::json!({"image": {
        "error": "closed", "name": image.name, "generation": image.generation,
        "raster": image.raster, "sequence": image.sequence}});
    // silent: a JSON value always serializes, so the error is never set.
    let answer = RawValue::from_string(answer.to_string()).ok()?;
    Some((image.name, answer))
}

/// The root that an answer of the host for surface carries: the root of the last request of the surface to the running
/// process of sidecar, as a request carries it, also after the close of the surface. A surface that the process never
/// received has the root of its window session, or the empty root when it has none (docs/spec/sidecars.md#messages).
fn answer_root<'a, O: Owner>(state: &'a State<O>, sidecar: &str, surface: &str) -> &'a str {
    state
        .running
        .get(sidecar)
        .and_then(|process| process.roots.get(surface))
        .or_else(|| state.roots.get(surface))
        .map_or("", String::as_str)
}

/// The error of a reply that the bound of the pending replies refused.
fn refused_reply(sidecar: &str, limit: &str, surface: &str) -> String {
    format!(
        "sidecar {sidecar}: the pending replies reached {limit}, so a reply of surface {surface} is dropped"
    )
}

/// The response sender of the read thread. It sends responses to the outbox channel of the sidecar.
/// When the channel is full, the response is buffered in State.pending_replies.
struct ReadThreadResponseSender<O: Owner> {
    sidecar_name: String,
    tx: SyncSender<Outgoing>,
    state: Arc<Mutex<State<O>>>,
}

impl<O: Owner> ResponseSender for ReadThreadResponseSender<O> {
    fn send(&self, surface: &str, image: &str, body: &RawValue) -> Result<(), ResponseError> {
        #[derive(Serialize)]
        struct Response<'a> {
            surface: &'a str,
            root: &'a str,
            body: &'a RawValue,
        }

        // The send and the hold are one step under the state lock, so the writer that finds the queue empty finds the held
        // response.
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the response buffer amends;
        // the panic hook records the panic.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let response = Response {
            surface,
            root: answer_root(&state, &self.sidecar_name, surface),
            body,
        };
        let mut line = crate::json_write::write_json(&response)
            .map_err(|e| ResponseError::Failed(format!("response serialization: {e}")))?;
        line.push(b'\n');
        let queued = (state.clock)();
        match self
            .tx
            .try_send(Outgoing::Line(QueuedLine::new(line.clone(), queued)))
        {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                // When the channel is full, immutable responses are kept in the order of sending.
                let key = format!("{}:{}:{}", surface, image, body.get());
                let size = line.len();
                if let Err(limit) = state
                    .pending_replies
                    .entry(self.sidecar_name.clone())
                    .or_default()
                    .add(line, queued)
                {
                    record_buffer_drop(
                        &format!("sidecar {} pending replies", self.sidecar_name),
                        size,
                        &limit,
                    );
                    return Err(ResponseError::Failed(refused_reply(
                        &self.sidecar_name,
                        &limit,
                        surface,
                    )));
                }
                crate::application_log::log_info(
                    &format!("sidecar {}", self.sidecar_name),
                    format!("response queue full, buffering {key}"),
                );
                Ok(())
            }
            Err(TrySendError::Disconnected(_)) => Err(ResponseError::Ended(format!(
                "sidecar {} response channel is disconnected",
                self.sidecar_name
            ))),
        }
    }
}

/// Records the answer of the service that arrived after the request that waited for it ended. A failed answer was not
/// reported by that request, so it is an error line.
fn late_reply(sidecar: &str, operation: &str, result: Result<(), String>) {
    match result {
        Ok(()) => crate::application_log::log_info(
            &format!("sidecar {sidecar}"),
            format!("the {operation} reply arrived after its request ended"),
        ),
        Err(error) => log_error(
            &format!("sidecar {sidecar}"),
            format!("{operation}: {error}"),
        ),
    }
}

/// Closes the connection when the write thread of a persistent connection ends. If the service closed the connection
/// first, the socket is already not connected (ENOTCONN) and the read thread records that loss as a connection loss, so
/// that case is an observation.
fn shut_down_writer(name: &str, writer: &mut dyn PersistentStream) {
    match writer.shutdown() {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {
            crate::application_log::log_info(
                &format!("sidecar {name}"),
                "the connection closed before its writer shut down",
            )
        }
        Err(error) => log_error(
            &format!("sidecar {name}"),
            format!("writer shutdown: {error}"),
        ),
    }
}

/// The size in bytes of the line that a writer is writing, 0 between lines; each change wakes the waits of `wait_above`.
#[derive(Default)]
struct LineWrite {
    size: Mutex<usize>,
    changed: Condvar,
}

impl LineWrite {
    fn set(&self, size: usize) {
        // default: a lock that a panicking thread poisoned still holds the size, which the call replaces; the panic hook
        // records the panic.
        *self.size.lock().unwrap_or_else(PoisonError::into_inner) = size;
        self.changed.notify_all();
    }

    /// Returns once the size passes `above`.
    fn wait_above(&self, above: usize) {
        // default: a lock that a panicking thread poisoned still holds the size, which is only read; the panic hook records
        // the panic.
        let mut size = self.size.lock().unwrap_or_else(PoisonError::into_inner);
        while *size <= above {
            size = self
                .changed
                .wait(size)
                // default: a wait whose lock a panicking thread poisoned still holds the size, which is only read; the panic
                // hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

fn write_line(
    stdin: &mut ChildStdin,
    name: &str,
    line: &QueuedLine,
    writing: &LineWrite,
    terminated: &AtomicBool,
    clock: &Clock,
) -> bool {
    let started = clock();
    writing.set(line.bytes.len());
    let written = stdin.write_all(&line.bytes);
    writing.set(0);
    if let Err(e) = written {
        if terminated.load(Ordering::Acquire) {
            crate::application_log::log_info(
                &format!("sidecar {name}"),
                "the stop ended the process before a line was written",
            );
            return false;
        }
        log_error(&format!("sidecar {name}"), format!("write: {e}"));
        return false;
    }
    record_write_wait(name, line, started, clock());
    true
}

fn write_socket_line(
    stream: &mut dyn PersistentStream,
    name: &str,
    line: &QueuedLine,
    writing: &LineWrite,
    clock: &Clock,
) -> bool {
    let started = clock();
    writing.set(line.bytes.len());
    let written = stream.write_all(&line.bytes).and_then(|_| stream.flush());
    writing.set(0);
    if let Err(error) = written {
        log_error(&format!("sidecar {name}"), format!("write: {error}"));
        return false;
    }
    let ended = clock();
    record_write_wait(name, line, started, ended);
    true
}

/// A line for a sidecar with the moment it was queued or held, on the clock of the sidecars, and its place in the order that
/// the host accepted the lines of its sidecars.
pub(crate) struct QueuedLine {
    pub(crate) bytes: Vec<u8>,
    queued: Instant,
    pub(crate) order: u64,
}

/// The order of the lines that the host accepts for its sidecars.
static LINE_ORDER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl QueuedLine {
    /// Stamps `bytes` with the moment `queued`, at which it enters the write queue of a sidecar, and with its place in the
    /// order of acceptance.
    pub(crate) fn new(bytes: Vec<u8>, queued: Instant) -> QueuedLine {
        QueuedLine {
            bytes,
            queued,
            order: LINE_ORDER.fetch_add(1, Ordering::SeqCst) + 1,
        }
    }
}

/// The waits of a line for a sidecar that the writer records (docs/spec/logging.md#entrances): a second in the queue or
/// 10 ms in the write.
const WRITE_QUEUED_LIMIT: Duration = Duration::from_secs(1);
const WRITE_BLOCKED_LIMIT: Duration = Duration::from_millis(10);

/// Stores the event `host.sidecar.write_wait` when `line` waited `WRITE_QUEUED_LIMIT` or more between its queueing and the
/// start of its write, or when the write from `started` to `ended` took `WRITE_BLOCKED_LIMIT` or more.
fn record_write_wait(name: &str, line: &QueuedLine, started: Instant, ended: Instant) {
    let queued = started.duration_since(line.queued);
    let written = ended.duration_since(started);
    if queued < WRITE_QUEUED_LIMIT && written < WRITE_BLOCKED_LIMIT {
        return;
    }
    emit_host(
        Level::Info,
        "host.sidecar.write_wait",
        serde_json::json!({"name": name, "bytes": line.bytes.len(), "queued_us": queued.as_micros() as u64, "write_us": written.as_micros() as u64}),
    );
}

/// The held returns and closes of `name` that the host accepted before the line of `order`, in the order of acceptance, taken
/// out of the state.
fn take_held<O>(state: &mut State<O>, name: &str, order: u64) -> Vec<QueuedLine> {
    let take = |lists: &mut HashMap<String, PendingLines>| {
        let Some(held) = lists.get_mut(name) else {
            // default: a sidecar without held items has none to write.
            return Vec::new();
        };
        let taken = held.take_before(order);
        if held.is_empty() {
            lists.remove(name);
        }
        taken
    };
    let replies = take(&mut state.pending_replies);
    let closes = take(&mut state.pending_closes);
    let mut lines = Vec::with_capacity(replies.len() + closes.len());
    let mut replies = replies.into_iter().peekable();
    let mut closes = closes.into_iter().peekable();
    loop {
        let reply_first = match (replies.peek(), closes.peek()) {
            (Some(reply), Some(close)) => reply.order < close.order,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        lines.extend(if reply_first {
            replies.next()
        } else {
            closes.next()
        });
    }
    lines
}

/// The held items of `name` that the host accepted before the line of `order`. A sender raises `HELD_LINES` before it orders
/// a held line, so a line ordered after a held line finds the count above zero and the held line in the state.
fn held_before<O>(state: &Mutex<State<O>>, name: &str, order: u64) -> Vec<QueuedLine> {
    if HELD_LINES.load(Ordering::SeqCst) == 0 {
        return Vec::new();
    }
    take_held(
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the writer amends; the
        // panic hook records the panic.
        &mut state.lock().unwrap_or_else(PoisonError::into_inner),
        name,
        order,
    )
}

/// Every held item of `name`, in the order of acceptance.
fn take_all_held<O>(state: &Mutex<State<O>>, name: &str) -> Vec<QueuedLine> {
    take_held(
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the writer amends; the
        // panic hook records the panic.
        &mut state.lock().unwrap_or_else(PoisonError::into_inner),
        name,
        u64::MAX,
    )
}

/// What a writer writes after it found its queue empty.
enum AfterQueue {
    /// A line that entered the queue after the writer found it empty.
    Line(QueuedLine),
    /// The held items, which go out before the writer waits for the queue.
    Held(Vec<QueuedLine>),
    /// The held items of a queue that ended. They are the last lines that the writer writes.
    End(Vec<QueuedLine>),
}

/// Takes the held items of `name` only while its queue holds no line, under the state lock. A sender queues or holds a
/// return or a close under the same lock, so an item held because the queue was full is in the state whenever the writer
/// finds the queue empty: a line still in the queue comes back as `AfterQueue::Line`, and the held items go out before the
/// writer waits for the queue.
fn after_queue<O>(state: &Mutex<State<O>>, name: &str, queue: &Receiver<Outgoing>) -> AfterQueue {
    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the writer amends; the panic
    // hook records the panic.
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    match queue.try_recv() {
        Ok(Outgoing::Line(line)) => AfterQueue::Line(line),
        Ok(Outgoing::Close) | Err(TryRecvError::Disconnected) => {
            AfterQueue::End(take_held(&mut state, name, u64::MAX))
        }
        Err(TryRecvError::Empty) => AfterQueue::Held(take_held(&mut state, name, u64::MAX)),
    }
}

/// How the writer of a sidecar ended.
enum WriterEnd {
    /// A write failed.
    Failed,
    /// The queue ended by Close or by its disconnection. `written` tells whether the held items that remained were written,
    /// and `waiting` whether the writer was waiting for the queue when it ended.
    Ended { written: bool, waiting: bool },
}

fn write_all(lines: &[QueuedLine], write: &mut impl FnMut(&QueuedLine) -> bool) -> bool {
    lines.iter().all(write)
}

/// Writes the line of the queue after the held items that the host accepted before it.
fn write_queued<O>(
    state: &Mutex<State<O>>,
    name: &str,
    line: &QueuedLine,
    write: &mut impl FnMut(&QueuedLine) -> bool,
) -> bool {
    write_all(&held_before(state, name, line.order), write) && write(line)
}

/// Writes the lines of the sidecar `name` with `write` in the order that the host accepted them, until the queue ends or a
/// write fails (docs/spec/host-contract.md, flush.buffer.written-in-the-order-of-sending). A line of the queue goes out after
/// the held items accepted before it; when the queue is empty, the held items go out before the writer waits for the queue;
/// when the queue ends, the held items are the last lines.
fn write_in_order<O>(
    state: &Mutex<State<O>>,
    name: &str,
    queue: &Receiver<Outgoing>,
    mut write: impl FnMut(&QueuedLine) -> bool,
) -> WriterEnd {
    loop {
        // 1. Writes the lines of the queue without blocking.
        loop {
            match queue.try_recv() {
                Ok(Outgoing::Line(line)) => {
                    if !write_queued(state, name, &line, &mut write) {
                        return WriterEnd::Failed;
                    }
                }
                Ok(Outgoing::Close) | Err(TryRecvError::Disconnected) => {
                    return WriterEnd::Ended {
                        written: write_all(&take_all_held(state, name), &mut write),
                        waiting: false,
                    };
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        // 2. When the queue is empty, writes the held items, or first the line that entered the queue since.
        match after_queue(state, name, queue) {
            AfterQueue::Line(line) => {
                if !write_queued(state, name, &line, &mut write) {
                    return WriterEnd::Failed;
                }
                continue;
            }
            AfterQueue::Held(held) => {
                if !write_all(&held, &mut write) {
                    return WriterEnd::Failed;
                }
            }
            AfterQueue::End(held) => {
                return WriterEnd::Ended {
                    written: write_all(&held, &mut write),
                    waiting: false,
                };
            }
        }
        // 3. Waits for the next line of the queue.
        match queue.recv() {
            Ok(Outgoing::Line(line)) => {
                if !write_queued(state, name, &line, &mut write) {
                    return WriterEnd::Failed;
                }
            }
            Ok(Outgoing::Close) | Err(RecvError) => {
                return WriterEnd::Ended {
                    written: write_all(&take_all_held(state, name), &mut write),
                    waiting: true,
                };
            }
        }
    }
}

/// The failure of a retain whose connection ended before its answer (docs/spec/persistent-services.md#service-transport).
const CONNECTION_ENDED: &str = "the service connection ended before the answer";
static RETAIN_REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static SESSIONS_REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The maximum number of bytes of one sidecar message line before the line feed (docs/spec/sidecars.md#messages). It
/// holds a schema snapshot of several MB with a margin of more than ten times, and it limits the memory held for one
/// message to this size.
const MESSAGE_LIMIT: usize = 64 << 20;

/// The code of the error of a reply that states a failure without a code of its own (docs/spec/logging.md#result-form).
const INTERNAL_CODE: i64 = -32603;

/// The write or read thread to start after the registration.
type Thread = Box<dyn FnOnce() + Send>;

/// A started sidecar and its threads.
struct Started {
    process: Process,
    threads: Vec<Thread>,
}

/// The exit of the process of a standard-I/O sidecar, which orders the end of its process group before its reap
/// (docs/spec/sidecars.md#declaration-and-startup). The exit wait reads the exit without reaping it and then ends the group;
/// the process is reaped only after that end. So until the end of the group its leader is a process of the host that no
/// one reaped, and its pid names its group in every signal and no other process. After the end of the group no process of
/// the group runs, and a signal has nothing to end.
struct ProcessExit {
    state: Mutex<ExitState>,
    group_ended: Condvar,
}

#[derive(Default)]
struct ExitState {
    group_ended: bool,
}

impl ProcessExit {
    fn new() -> ProcessExit {
        ProcessExit {
            state: Mutex::new(ExitState::default()),
            group_ended: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ExitState> {
        self.state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the exit state, which the call amends; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends a signal to the process group through `signal` while the group has not ended; after its end nothing of it
    /// runs, so nothing is sent.
    fn signal_group(&self, signal: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        let state = self.lock();
        if state.group_ended {
            return Ok(());
        }
        signal()
    }

    /// The end of the process group through `end`, which the exit wait runs after the exit of the process and before
    /// its reap. It lets the reap go on also when the end fails.
    fn end_group(&self, end: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        let mut state = self.lock();
        let ended = end();
        state.group_ended = true;
        self.group_ended.notify_all();
        ended
    }

    /// Reaps `child` after the exit wait ended its process group. The exit of the process ends the wait; no time limit
    /// ends it.
    fn reap(&self, child: &mut Child) -> std::io::Result<std::process::ExitStatus> {
        let mut state = self.lock();
        while !state.group_ended {
            state = self
                .group_ended
                .wait(state)
                // default: a lock that a panicking thread poisoned still holds the exit state, which the call reads; the
                // panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
        }
        child.wait()
    }
}

struct Process {
    child: Option<Child>,
    /// The exit of the process of a standard-I/O sidecar; None for a persistent connection, which has no child.
    exit: Option<Arc<ProcessExit>>,
    outbox: SyncSender<Outgoing>, // channel with capacity 256
    /// The size in bytes of the line that the writer is writing, and 0 between lines.
    writing: Arc<LineWrite>,
    persistent: Option<PersistentConnection>,
    /// The plugins that listed the sidecar in dependencies while this process ran, so a layout surface of a plugin that was
    /// removed or disabled still counts as a session of the service (docs/spec/persistent-services.md#updates).
    plugins: Vec<String>,
    /// The surfaces that sent a request to this process. They are the surfaces to which a failure is reported.
    surfaces: HashSet<String>,
    /// The root that the last request of each surface in surfaces carried. An answer of the host to this process carries it,
    /// also after the close of the surface, since the sidecar finds a session by root and surface
    /// (docs/spec/sidecars.md#messages).
    roots: HashMap<String, String>,
    /// Sessions closed after native-view removal, whose later messages are discarded while a persistent owner remains.
    closed_surfaces: HashSet<String>,
    /// The surfaces that sent a grant request to this process. A grant request keeps no session, so such a surface is not in
    /// surfaces and gets no closed message; its replies go to the window in grant_owners (docs/spec/sidecars.md#folder-grant).
    grant_surfaces: HashSet<String>,
    /// Ends when the read thread of a standard-I/O process has read the output to its end and judged it, so the stop
    /// reads the record of that judgment after it (docs/spec/sidecars.md#declaration-and-startup), and when the reader of a
    /// persistent connection has handled the end of the connection, so the stop ends after it.
    read_ended: Option<Receiver<()>>,
    /// True once the stop sent the terminate signal to the process group: a line that the writer could not write after
    /// it is a line that the stop ended, not a failure.
    terminated: Arc<AtomicBool>,
}

type RetainWaiters = Arc<Mutex<HashMap<String, SyncSender<Result<usize, String>>>>>;
/// The answered requests that wait for a reply, by sidecar and surface.
type Answers = Arc<Mutex<HashMap<(String, String), Vec<AnswerEntry>>>>;
static ANSWER_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// One answered request: the correlation identifiers that its reply names, and the sender that ends its wait.
struct AnswerEntry {
    id: u64,
    cids: Vec<String>,
    sender: SyncSender<Result<Box<RawValue>, String>>,
}
/// The owned sessions of a sessions answer, or the failure of the query, by request.
type SessionsWaiters = Arc<Mutex<HashMap<String, SyncSender<Result<Vec<OwnedSession>, String>>>>>;
/// The clock of the sidecars.
type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// The clock of the sidecars of `state`.
fn clock_of<O>(state: &Mutex<State<O>>) -> Clock {
    Arc::clone(
        &state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call reads; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .clock,
    )
}
/// A second handle of the socket of a persistent connection, which ends the connection when its queue is full.
type PersistentSocket = Arc<Mutex<Box<dyn PersistentStream>>>;

/// The socket of a persistent connection of a test that holds no connection: it reads nothing, takes each write and shuts
/// down without an error.
#[cfg(test)]
pub(crate) fn unconnected_socket() -> PersistentSocket {
    struct Unconnected;
    impl std::io::Read for Unconnected {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Ok(0)
        }
    }
    impl std::io::Write for Unconnected {
        fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
            Ok(buffer.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl PersistentStream for Unconnected {
        fn try_clone(&self) -> Result<Box<dyn PersistentStream>, String> {
            Ok(Box::new(Unconnected))
        }
        fn shutdown(&self) -> std::io::Result<()> {
            Ok(())
        }
    }
    Arc::new(Mutex::new(Box::new(Unconnected)))
}
/// Receives the result of the service for every close and shutdown request.
type ReplyWaiters = Arc<Mutex<HashMap<String, SyncSender<Result<(), String>>>>>;
/// The handles of the connection of a recorded replacement: the outbox, the waiters of close-owner and shutdown,
/// whether the connection runs, whether its owner closed, and the socket.
type ReplaceHandles = (
    SyncSender<Outgoing>,
    ReplyWaiters,
    ReplyWaiters,
    Arc<AtomicBool>,
    Arc<Mutex<bool>>,
    PersistentSocket,
);

/// A check hook called with the name of a persistent service that retain has started.
type RetainHook = Box<dyn Fn(&str) + Send + Sync>;

struct PersistentConnection {
    /// The version that the service sent in its hello reply, or `None` when the reply had none.
    version: Option<String>,
    close_waiters: ReplyWaiters,
    /// Receives the number of sessions that the service closed, or an error, for every retain request.
    retain_waiters: RetainWaiters,
    sessions_waiters: SessionsWaiters,
    shutdown_waiters: ReplyWaiters,
    /// Whether the owner of this connection was closed and the service was told to shut down. The close of a
    /// replacement and the close of a stop run once between them.
    owner_closed: Arc<Mutex<bool>>,
    connected: Arc<AtomicBool>,
    /// Ends the connection when its queue is full.
    socket: PersistentSocket,
    /// The process of the service endpoint that this connection reached.
    service_pid: u32,
}

/// The result of an attach to a sidecar without a live persistent service.
const NO_LIVE_SERVICE: &str = "no live service";

/// The versions of a persistent service that is being replaced.
struct Replacement {
    running: Option<String>,
    /// None when the sidecar is not declared: the replacement ends the service and starts nothing.
    installed: Option<String>,
    /// The process of the service endpoint, which ends before the installed service starts.
    pid: u32,
}

struct State<O> {
    running: HashMap<String, Process>,
    /// The sidecars that are starting. A start is done outside the lock and announced with Core::started when it ends.
    starting: HashSet<String>,
    /// For each sidecar, the surfaces whose closed was sent and not answered, with the number of those closes. A
    /// surface closed again before the answer receives one answer per close.
    closing: std::collections::BTreeMap<String, std::collections::BTreeMap<String, usize>>,
    /// A notification that is called outside the lock after closing changed. The host announces host.sidecars.
    closing_changed: Option<ClosingChanged>,
    /// Enqueues an immutable status while the state lock orders mutations.
    status_changed: Option<StatusChanged<O>>,
    owners: HashMap<String, O>,
    /// The window of each surface that sent a grant request, which receives the replies of its grant requests. The close of the
    /// window removes it (docs/spec/sidecars.md#folder-grant).
    grant_owners: HashMap<String, O>,
    /// The plugin of each surface of the last complete list of the project layouts, and None before the first list. A
    /// session stays recoverable while a layout holds its surface, also when the surface has not sent in this process.
    layout: Option<HashMap<String, String>>,
    // The project directory at the time a surface is first sent. A sidecar finds a session by root and surface, so even
    // after the project of the window changed, requests and closes of an already opened surface are sent with this
    // root.
    roots: HashMap<String, String>,
    /// For each persistent sidecar, the roots under which its sessions answer listed a session of each service surface of an
    /// open window, so a retain keeps a session that a service opened before this process, whose root this process did not
    /// send (docs/spec/persistent-services.md#owned-sessions).
    service_roots: HashMap<String, BTreeMap<String, BTreeSet<String>>>,
    /// Tells whether a window of a name is open; the host sets it. A retain keeps the sessions of the services of the open
    /// windows (docs/spec/plugins.md#services). None holds no window open.
    window_open: Option<WindowOpen>,
    /// The persistent sidecars that each layout surface sent to, including while the native view is absent or a
    /// service is disconnected; a connection notice reaches only those surfaces.
    persistent_surfaces: HashMap<String, HashSet<String>>,
    stopped: bool,
    /// The stop that the quit runs before the application exits, None before it begins.
    quit_stop: Option<Arc<QuitStop>>,
    // pending_replies: buffers the immutable image responses of each sidecar in the order of sending.
    // pending_closes: buffers the close messages of the surfaces of each sidecar (surface → close message).
    pending_replies: HashMap<String, PendingLines>,
    pending_closes: HashMap<String, PendingLines>,
    // Persistent sidecars whose connection was lost and whose owning surfaces were not notified yet (V5-106). The start
    // that announces the loss consumes this record. The first start has no notification.
    unannounced_loss: std::collections::HashSet<String>,
    /// The persistent services that `replace` closes, with the running and the installed version, which the
    /// reconnection after the close writes to the log.
    replacing: HashMap<String, Replacement>,
    /// True while a plugin operation runs. No persistent service starts then, so the comparison of the operation with the
    /// live services holds until it writes installed.json (docs/spec/persistent-services.md#updates); its end notifies
    /// `started`.
    operation: bool,
    /// For the process of each stopping standard-I/O sidecar, the record that its read thread writes until the end of the
    /// output (docs/spec/sidecars.md#messages). A stop outside the quit returns before the exit, so a new process of the
    /// same sidecar may run beside the stopping one, and the record is found by the process.
    stopping: HashMap<u32, Stopping>,
    /// The requests with correlation identifiers that wait for a reply (sidecar_reply.rs).
    requests: RequestLedger,
    /// The clock of the restart limit of the sidecars of either transport (docs/spec/sidecars.md#failure) and of the waits of
    /// their lines in the write queue and the write (docs/spec/logging.md#entrances). A check injects it.
    clock: Clock,
    /// The restart-limit record of each sidecar that has a counted failure.
    restarts: HashMap<String, RestartRecord>,
    /// The exact image detach requests waiting for supplier acknowledgements.
    image_detaches: HashMap<String, ImageDetachWaiter>,
    /// The process queries that wait for their answers (docs/spec/sidecars.md#process-identity).
    process_queries: ProcessQueries,
}

/// The record of a stopping standard-I/O sidecar. The read thread reads the output to its end even after stop emptied
/// the list of running sidecars.
#[derive(Default)]
struct Stopping {
    /// The surfaces that sent a request to this process. While stopping, the messages of those surfaces are not a
    /// violation.
    surfaces: HashSet<String>,
    /// The closes, with their number, that stop moved out of closing. The sidecar answers them on its way out, so
    /// such an answer is not a violation.
    closing: std::collections::BTreeMap<String, usize>,
    /// Reading stopped because the protocol was violated while stopping. An end that the closed pipe caused is not
    /// reported.
    violated: bool,
}

/// The part of the sidecar channel that threads share. When the read thread detects a lost connection, it must start
/// again through the same start path (V5-106), so the configuration and the state needed for the start are kept here.
struct Core<O> {
    /// The declared sidecars. An installation adds declarations while running, so they are locked separately from
    /// state.
    /// The answered requests that wait for their reply, by sidecar and surface (docs/spec/persistent-services.md#owned-session-messages).
    answers: Answers,
    declarations: RwLock<Declarations>,
    config_directory: PathBuf,
    state: Arc<Mutex<State<O>>>,
    /// Announces every end of a start. The requests and stop of the same sidecar wait for it.
    started: Condvar,
    /// Stops with the sidecars and ends the waits that no time limit ends: the endpoint line of a new service, the hello
    /// and the replacement (docs/spec/sidecars.md#declaration-and-startup).
    stop_signal: crate::platform::StopSignal,
    /// Called with the name of each persistent service after retain has started it and before retain reads the sessions to
    /// keep. A check injects a session here.
    retain_sending: Option<RetainHook>,
    /// The image presents of the sidecars that wait for the main thread, which the stop refuses.
    presents: crate::images::Presents,
    /// The base of the environment of every sidecar, which the host sets to the environment of the login shell. A channel without
    /// it, which only tests create, starts its sidecars in the environment of the test process.
    environment: RwLock<Option<EnvironmentSource>>,
}

/// Returns the base of the environment of a sidecar, waiting for its read (docs/spec/sidecars.md#processes-of-a-surface).
pub type EnvironmentSource =
    Box<dyn Fn() -> Result<std::collections::BTreeMap<String, String>, String> + Send + Sync>;

struct ImageDetachWaiter {
    sidecar: String,
    surface: String,
    name: String,
    generation: u64,
    result: SyncSender<image_detach::DetachOutcome>,
}

/// A sidecar that uses the executable of a declared sidecar, whether it is persistent, and the basename of the
/// persistent executable.
#[derive(Default)]
struct Declarations {
    /// The sidecar and the path of its executable.
    declared: HashMap<String, PathBuf>,
    display_names: HashMap<String, String>,
    /// The version that installed.json records for each declared sidecar.
    versions: HashMap<String, String>,
    persistent: HashMap<String, bool>,
    /// The sidecars whose sidecar.json declares processes: they start processes for surfaces and answer process queries
    /// (docs/spec/sidecars.md#process-identity).
    processes: HashSet<String>,
    /// The sidecars whose sidecar.json declares grant true: they serve folder grant requests, which carry the granted folder as
    /// root and the grant member (docs/spec/sidecars.md#folder-grant).
    grants: HashSet<String>,
    basenames: HashMap<String, String>,
    /// The plugins that list each declared sidecar in dependencies.
    dependents: HashMap<String, Vec<String>>,
    /// The installed sidecars that are not declared because their declaration cannot be read or checked, with the error.
    refused: HashMap<String, String>,
}

impl Declarations {
    /// The version that installed.json records for the declared sidecar name, or None when it is not declared.
    fn installed(&self, name: &str) -> Option<String> {
        self.declared
            .contains_key(name)
            .then(|| self.versions.get(name).cloned().unwrap_or_default()) // default: installed.json records a version for each declared sidecar
    }
}

impl<O> Core<O> {
    /// The base of the environment of a sidecar after its read, or None for a channel without a source.
    fn environment_base(
        &self,
    ) -> Result<Option<std::collections::BTreeMap<String, String>>, String> {
        let source = self
            .environment
            .read()
            .map_err(|error| format!("environment source: {error}"))?;
        source.as_ref().map(|source| source()).transpose()
    }

    /// The version that installed.json records for the declared sidecar name, or None when it is not declared.
    fn installed(&self, name: &str) -> Option<String> {
        self.declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
            // read; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .installed(name)
    }

    /// The executable and the persistence of the declared sidecar name.
    fn declaration(&self, name: &str) -> Option<(PathBuf, bool)> {
        let declarations = self
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
            // read; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let program = declarations.declared.get(name)?.clone();
        Some((program, declarations.persistent[name]))
    }

    /// The error of a request for the sidecar name that is not declared: the error of its refused declaration, or that
    /// no plugin declares it.
    fn undeclared(&self, name: &str) -> String {
        let declarations = self
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
            // read; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        match declarations.refused.get(name) {
            Some(error) => format!("sidecar {name}: {error}"),
            None => format!("sidecar {name} is not declared by any plugin"),
        }
    }
}

fn valid_sidecar_display_name(value: &str) -> bool {
    let Some(component) = value.strip_prefix("soksak://sidecar/") else {
        return false;
    };
    let mut bytes = component.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z'))
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Manages the sidecar processes and the surface-owning windows of one application.
pub struct Sidecars<O: Owner> {
    core: Arc<Core<O>>,
}

/// The facts of a sidecar.json that passed its check.
struct CheckedDeclaration {
    program: PathBuf,
    display_name: String,
    persistent: bool,
    processes: bool,
    grant: bool,
    basename: String,
}

/// Keeps a member that is present, including a null value, as Some (serde reads a null into Option as None).
fn present_member<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    <serde_json::Value as serde::Deserialize>::deserialize(deserializer).map(Some)
}

/// One surface of the list of what the project layouts hold: the surface, the project root that opened it and the plugin of
/// the tab or the section. Only a plugin that lists a sidecar opens a session in its service.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct RetainedSurface {
    pub surface: String,
    pub root: String,
    pub plugin: String,
}

/// One installed sidecar. data is the content of its sidecar.json and folder is the folder that holds it.
#[derive(Clone, Debug)]
pub struct SidecarDeclaration {
    pub name: String,
    pub folder: PathBuf,
    pub data: Vec<u8>,
    /// The error that kept the installation from reading the sidecar, such as a missing sidecar.json; a declaration with
    /// an error is refused with it, and its folder, data and version are empty.
    pub error: Option<String>,
    /// The version that installed.json records for the sidecar.
    pub version: String,
    /// The ids of the plugins whose plugin.json lists the sidecar in dependencies (docs/spec/sidecars.md#failure).
    pub dependents: Vec<String>,
}

/// A persistent sidecar whose running service has another version than the installed one
/// The call sidecarSend {sidecar, surface, body, cids, answer} of the main page; the argument decoder checks its form.
#[derive(Deserialize)]
pub struct SidecarSendRequest {
    pub sidecar: String,
    pub surface: String,
    pub body: Box<RawValue>,
    #[serde(default)]
    pub cids: Vec<String>,
    #[serde(default)]
    pub answer: bool,
}

impl SidecarSendRequest {
    /// Refuses a cids entry that a line cannot hold, and, for an answered send, an empty cids list.
    pub fn check(self) -> Result<Self, String> {
        if self.answer && self.cids.is_empty() {
            return Err("sidecarSend answer requires cids".to_string());
        }
        check_cids(&self.cids)?;
        Ok(self)
    }
}

/// Refuses a correlation identifier that a line cannot hold, and names it.
fn check_cids(cids: &[String]) -> Result<(), String> {
    match cids.iter().find(|cid| !crate::event_log::valid_cid(cid)) {
        Some(bad) => Err(format!(
            "sidecarSend cids are refused: {bad} is empty or holds a quote, a backslash or a control character"
        )),
        None => Ok(()),
    }
}

/// The wait of an answered send for the reply whose correlation identifiers equal the request's.
pub struct AnswerWaiter {
    receiver: Receiver<Result<Box<RawValue>, String>>,
    answers: Answers,
    key: (String, String),
    id: u64,
}

impl AnswerWaiter {
    /// Returns the body of the reply, or the error of a reply whose body has the member error. A connection that ends
    /// before the reply rejects the wait with the connection error; the wait has no time limit.
    pub fn wait(self) -> Result<Box<RawValue>, String> {
        self.receiver
            .recv()
            // default: a closed reply channel means that the connection ended, which the wait reports as its error.
            .unwrap_or_else(|_| Err(CONNECTION_ENDED.to_string()))
    }
}

impl Drop for AnswerWaiter {
    fn drop(&mut self) {
        let mut answers = self
            .answers
            .lock()
            // default: a lock that a panicking thread poisoned still holds the answered requests, which the drop removes
            // from; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(entries) = answers.get_mut(&self.key) {
            entries.retain(|entry| entry.id != self.id);
            if entries.is_empty() {
                answers.remove(&self.key);
            }
        }
    }
}

/// Resolves the answered request that waits for the reply of surface whose correlation identifiers equal cids.
fn resolve_answer(
    answers: &Answers,
    sidecar: &str,
    surface: &str,
    cids: &[String],
    body: &RawValue,
) {
    let entry = {
        let mut answers = answers
            .lock()
            // default: a lock that a panicking thread poisoned still holds the answered requests, which the reader amends; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let key = (sidecar.to_string(), surface.to_string());
        let entries = answers.get_mut(&key);
        let position = entries
            .as_ref()
            .and_then(|entries| entries.iter().position(|entry| entry.cids == cids));
        let entry = match (entries, position) {
            (Some(entries), Some(position)) => Some(entries.remove(position)),
            _ => None,
        };
        if answers.get(&key).is_some_and(Vec::is_empty) {
            answers.remove(&key);
        }
        entry
    };
    let Some(entry) = entry else {
        return;
    };
    let result = match crate::sidecar_reply::error_of_body(&MessageBody::read(body.get())) {
        Some(error) => Err(error),
        None => Ok(body.to_owned()),
    };
    if entry.sender.send(result).is_err() {
        crate::application_log::log_info(
            &format!("sidecar {sidecar}"),
            "the sidecarSend reply arrived after its request ended",
        );
    }
}

/// An owned session that a persistent service holds for the authenticated client, as its `sessions` answer lists it
/// (docs/spec/persistent-services.md#owned-sessions). `size` holds the points and the backing scale of the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OwnedSession {
    pub session: String,
    pub surface: String,
    pub root: String,
    pub creation: String,
    pub size: OwnedSize,
    /// The plugin that opened the session.
    pub plugin: String,
    /// The last program state that the program of the session reported, `idle`, `working` or `blocked`, or None while it
    /// reported none.
    pub program: Option<String>,
    /// The parameters of the open request that the service stores with the session: an object, or null.
    pub params: Value,
    /// The input `{steer, sendNow?}` that the open request declared, which the service lists with the session; None for an entry
    /// without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<Value>,
    /// Whether the open request deferred the session, so that it stays held until its start.
    pub deferred: bool,
    /// Whether the process of the session has started.
    pub started: bool,
}

/// The size of an owned session: the width and height of its card in points, and the backing scale of the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OwnedSize {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

impl OwnedSession {
    /// Reads one entry of a `sessions` answer, and names the first member that is not a non-empty string, an object of
    /// positive numbers as `size`, a program state or null as `program`, an object or null as `params`, an input
    /// `{steer, sendNow?}` of non-empty texts as `input` when the entry has one, or a boolean as `deferred` and `started`.
    fn from_value(value: &Value) -> Result<OwnedSession, String> {
        let text = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("sessions {name} is not a non-empty string"))
        };
        let flag = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("sessions {name} is not a boolean"))
        };
        let size = value
            .get("size")
            .and_then(Value::as_object)
            .ok_or_else(|| "sessions size is not an object".to_string())?;
        let number = |name: &str| {
            size.get(name)
                .and_then(Value::as_f64)
                .filter(|number| *number > 0.0)
                .ok_or_else(|| format!("sessions size.{name} is not a positive number"))
        };
        Ok(OwnedSession {
            session: text("session")?,
            surface: text("surface")?,
            root: text("root")?,
            creation: text("creation")?,
            size: OwnedSize {
                width: number("width")?,
                height: number("height")?,
                scale: number("scale")?,
            },
            plugin: text("plugin")?,
            program: match value.get("program") {
                Some(Value::Null) => None,
                Some(Value::String(state))
                    if ["idle", "working", "blocked"].contains(&state.as_str()) =>
                {
                    Some(state.clone())
                }
                _ => {
                    return Err(
                        "sessions program is not idle, working, blocked or null".to_string()
                    );
                }
            },
            params: match value.get("params") {
                Some(params @ (Value::Object(_) | Value::Null)) => params.clone(),
                _ => {
                    return Err("sessions params is not an object or null".to_string());
                }
            },
            input: match value.get("input") {
                None => None,
                Some(input) if session_input(input) => Some(input.clone()),
                Some(_) => {
                    return Err(
                        "sessions input is not {steer, sendNow?} with non-empty texts".to_string(),
                    );
                }
            },
            deferred: flag("deferred")?,
            started: flag("started")?,
        })
    }
}

/// session_input tells whether value is the input of an owned session: an object of `steer` and an optional `sendNow`, each a
/// non-empty string, and no other member (docs/spec/persistent-services.md#owned-sessions).
fn session_input(value: &Value) -> bool {
    value.as_object().is_some_and(|members| {
        members.contains_key("steer")
            && members.iter().all(|(name, text)| {
                (name == "steer" || name == "sendNow")
                    && text.as_str().is_some_and(|text| !text.is_empty())
            })
    })
}

/// The call sidecarSessions {sidecar} of the main page; the argument decoder checks its form.
#[derive(Deserialize)]
pub struct SidecarSessionsRequest {
    pub sidecar: String,
}

impl SidecarSessionsRequest {
    /// Refuses an empty sidecar.
    pub fn check(self) -> Result<Self, String> {
        if self.sidecar.is_empty() {
            return Err("sidecarSessions requires a non-empty sidecar".to_string());
        }
        Ok(self)
    }
}

/// (docs/spec/persistent-services.md#updates). `running` is `None` when the service sent no version; `sessions` counts
/// the open surfaces of the application that have sent to the service, and `surfaces` lists those surfaces, sorted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OutdatedSidecar {
    pub sidecar: String,
    pub running: Option<String>,
    /// None when the sidecar is no longer declared.
    pub installed: Option<String>,
    pub sessions: usize,
    pub surfaces: Vec<String>,
}

/// The folder of the host executable, where the application bundle holds sok, which the environment of every sidecar puts
/// first on PATH (docs/spec/sidecars.md#processes-of-a-surface).
pub fn sok_folder() -> Result<PathBuf, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("host executable: {error}"))?;
    executable
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("host executable {} has no folder", executable.display()))
}

/// Sets the environment of a sidecar: base, the environment of the login shell, with SOKSAK_CONFIG_DIR set to the configuration
/// directory, whatever value base holds, and with the folder of the host executable, where the
/// application bundle holds sok, first on PATH and in no other entry (docs/spec/sidecars.md#processes-of-a-surface). Without a base,
/// which only a channel of a test has, the sidecar starts in the environment of the test process.
fn sidecar_environment(
    command: &mut Command,
    config_directory: &Path,
    base: Option<std::collections::BTreeMap<String, String>>,
) -> Result<(), String> {
    let folder = sok_folder()?;
    let folder = folder.as_path();
    let inherited = match base {
        Some(base) => {
            command.env_clear().envs(&base);
            // silent: a login shell without PATH has no folder to keep after the folder of sok.
            base.get("PATH").cloned().unwrap_or_default().into()
        }
        // silent: a test process without PATH has no folder to keep after the folder of sok.
        None => std::env::var_os("PATH").unwrap_or_default(),
    };
    let folders = std::iter::once(folder.to_path_buf())
        .chain(std::env::split_paths(&inherited).filter(|entry| entry != folder));
    let path = std::env::join_paths(folders).map_err(|error| format!("sidecar PATH: {error}"))?;
    command
        .env(soksak_sok::CONFIG_DIR_VARIABLE, config_directory)
        .env("PATH", path);
    Ok(())
}

#[cfg(feature = "diagnostics")]
impl<O: Owner> Sidecars<O> {
    /// Returns the sidecar sessions of the surfaces that owner owns, ordered by sidecar and surface. A surface that sent
    /// a request to a running sidecar is one session of that sidecar.
    pub fn sessions(&self, owner: &O) -> Vec<crate::object_counts::SidecarSession> {
        let key = owner.key();
        let state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let mut sessions: Vec<crate::object_counts::SidecarSession> = state
            .running
            .iter()
            .flat_map(|(name, process)| process.surfaces.iter().map(move |surface| (name, surface)))
            .filter(|(_, surface)| {
                state
                    .owners
                    .get(surface.as_str())
                    .is_some_and(|current| current.key() == key)
            })
            .map(|(name, surface)| crate::object_counts::SidecarSession {
                sidecar: name.clone(),
                surface: surface.clone(),
            })
            .collect();
        sessions.sort();
        sessions
    }

    /// Returns the number of sidecar requests with correlation identifiers that wait for a reply and whose surface owner
    /// owns.
    pub fn pending_count(&self, owner: &O) -> usize {
        let key = owner.key();
        let state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        state
            .requests
            .surfaces()
            .into_iter()
            .filter(|surface| {
                state
                    .owners
                    .get(surface.as_str())
                    .is_some_and(|current| current.key() == key)
            })
            .count()
    }
}

/// The body of a request to a sidecar and the correlation identifiers of the inputs it belongs to.
pub(crate) struct Payload<'a> {
    pub(crate) body: &'a RawValue,
    pub(crate) cids: &'a [String],
}

/// What admits a request: the authority of the view that sends it, if any, and whether it is a folder grant request.
struct Admission<'a, 'b> {
    authority: Option<&'a crate::documents::ViewSidecarAuthority<'b>>,
    grant: bool,
}

impl<O: Owner> Sidecars<O> {
    /// Returns the canonical configuration directory of the sidecar channel, which the installed plugins of the window are read from.
    pub fn config_directory(&self) -> PathBuf {
        self.core.config_directory.clone()
    }

    /// Returns the complete environment of a program run: the environment that a sidecar process gets, as name and value pairs
    /// (docs/spec/native-surfaces.md#program-runs). The overlay comes from sidecar_environment, the same function that sets the
    /// environment of a sidecar, so the two never differ.
    pub fn program_environment(
        &self,
    ) -> Result<Vec<(std::ffi::OsString, std::ffi::OsString)>, String> {
        let base = self.core.environment_base()?;
        let mut overlay = Command::new("sok");
        sidecar_environment(&mut overlay, &self.core.config_directory, base.clone())?;
        let mut environment: std::collections::BTreeMap<std::ffi::OsString, std::ffi::OsString> =
            match base {
                Some(base) => base
                    .into_iter()
                    .map(|(name, value)| (name.into(), value.into()))
                    .collect(),
                None => std::env::vars_os().collect(),
            };
        for (name, value) in overlay.get_envs() {
            match value {
                Some(value) => {
                    environment.insert(name.to_os_string(), value.to_os_string());
                }
                None => {
                    environment.remove(name);
                }
            }
        }
        Ok(environment.into_iter().collect())
    }

    /// Sets the base of the environment of every sidecar that starts after the call (docs/spec/sidecars.md#processes-of-a-surface).
    pub fn set_environment(&self, source: EnvironmentSource) -> Result<(), String> {
        *self
            .core
            .environment
            .write()
            .map_err(|error| format!("environment source: {error}"))? = Some(source);
        Ok(())
    }

    /// Creates the channel with the declared sidecars. The executable is the executable path inside each folder.
    /// Creates the sidecar channel with the canonical application configuration directory.
    pub fn new(
        declarations: &[SidecarDeclaration],
        config_directory: PathBuf,
    ) -> Result<Self, String> {
        let config_directory =
            dunce::canonicalize(config_directory).map_err(|e| format!("config directory: {e}"))?;
        let sidecars = Self {
            core: Arc::new(Core {
                declarations: RwLock::new(Declarations::default()),
                answers: Arc::default(),
                config_directory,
                state: Arc::new(Mutex::new(State {
                    running: HashMap::new(),
                    starting: HashSet::new(),
                    closing: std::collections::BTreeMap::new(),
                    closing_changed: None,
                    status_changed: None,
                    owners: HashMap::new(),
                    grant_owners: HashMap::new(),
                    layout: None,
                    roots: HashMap::new(),
                    service_roots: HashMap::new(),
                    window_open: None,
                    persistent_surfaces: HashMap::new(),
                    stopped: false,
                    quit_stop: None,
                    pending_replies: HashMap::new(),
                    pending_closes: HashMap::new(),
                    unannounced_loss: std::collections::HashSet::new(),
                    replacing: HashMap::new(),
                    operation: false,
                    stopping: HashMap::new(),
                    requests: RequestLedger::default(),
                    clock: Arc::new(Instant::now),
                    restarts: HashMap::new(),
                    image_detaches: HashMap::new(),
                    process_queries: ProcessQueries::default(),
                })),
                started: Condvar::new(),
                stop_signal: crate::platform::StopSignal::new(),
                retain_sending: None,
                presents: crate::images::Presents::default(),
                environment: RwLock::new(None),
            }),
        };
        sidecars.declare(declarations)?;
        Ok(sidecars)
    }

    /// Declares the installed sidecars (docs/spec/installation.md#applying-a-change). The running process of a
    /// standard input and output sidecar whose executable changed or that is no longer declared stops by the stop
    /// rules, so the next send starts the new executable. A persistent service uses the new executable from its next
    /// start. An invalid declaration fails without a change.
    pub fn declare(&self, declarations: &[SidecarDeclaration]) -> Result<(), String> {
        let (processes, closing_changed) = {
            let mut state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which the declaration
                // amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            let before = status_locked(&self.core, &state);
            let changed = self.replace_declarations(declarations);
            {
                let current = self
                    .core
                    .declarations
                    .read()
                    // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
                    // read; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                for (name, process) in state.running.iter_mut() {
                    for plugin in current.dependents.get(name).into_iter().flatten() {
                        if !process.plugins.contains(plugin) {
                            process.plugins.push(plugin.clone());
                        }
                    }
                }
            }
            let declaration_changed = before != status_locked(&self.core, &state);
            let declaration_notification = closing_notification(&state, declaration_changed);
            // A sidecar that is starting registers when its start ends, so the start is awaited before the running
            // list is read.
            while changed.iter().any(|name| state.starting.contains(name)) {
                state = self
                    .core
                    .started
                    .wait(state)
                    // default: a wait that a poisoned lock ends still returns the guard of the sidecar state, which the
                    // call amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
            }
            let mut closing_changed = false;
            let mut processes = Vec::new();
            for name in &changed {
                if !state
                    .running
                    .get(name)
                    .is_some_and(|process| process.persistent.is_none())
                {
                    continue;
                }
                closing_changed |= detach_stdio(&mut state, name);
                let process = state.running.remove(name).expect("checked above");
                processes.push((name.clone(), process));
            }
            let closing_changed =
                closing_notification(&state, closing_changed).or(declaration_notification);
            (processes, closing_changed)
        };
        if let Some(changed) = closing_changed {
            changed();
        }
        self.stop_processes(processes, false, None);
        Ok(())
    }

    /// Checks the sidecar.json of one installed sidecar against the declarations read before it, whose persistent
    /// executables hold basenames. The error names the path of the sidecar.json.
    fn check_declaration(
        &self,
        item: &SidecarDeclaration,
        basenames: &HashMap<String, String>,
    ) -> Result<CheckedDeclaration, String> {
        #[derive(Deserialize)]
        struct Sidecar {
            executable: String,
            #[serde(rename = "displayName")]
            display_name: Option<serde_json::Value>,
            protocol: u64,
            #[serde(default)]
            transport: Option<String>,
            #[serde(default)]
            processes: Option<bool>,
            // Kept as a value when present, so that a null grant member is refused rather than read as absent.
            #[serde(default, deserialize_with = "present_member")]
            grant: Option<serde_json::Value>,
            #[serde(rename = "hostReadOperations", default)]
            host_read_operations: Option<serde_json::Value>,
        }
        let path = item.folder.join("sidecar.json").display().to_string();
        let sidecar: Sidecar =
            serde_json::from_slice(&item.data).map_err(|e| format!("{path}: {e}"))?;
        // The member was read by the removed plugin host, so a declaration that still carries it is of an earlier form.
        if sidecar.host_read_operations.is_some() {
            return Err(format!("{path}: hostReadOperations is removed"));
        }
        if sidecar.protocol != 1 {
            return Err(format!(
                "{path}: protocol {} is not supported",
                sidecar.protocol
            ));
        }
        let display_name = sidecar
            .display_name
            .ok_or_else(|| format!("{path}: displayName is required"))?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| {
                format!(
                    "{path}: displayName must be soksak://sidecar/ followed by one lowercase identifier"
                )
            })?;
        if !valid_sidecar_display_name(&display_name) {
            return Err(format!(
                "{path}: displayName must be soksak://sidecar/ followed by one lowercase identifier"
            ));
        }
        if sidecar.processes == Some(false) {
            return Err(format!("{path}: processes must be true when it is present"));
        }
        // A sidecar that serves folder grant requests declares grant true (docs/spec/sidecars.md#folder-grant).
        if sidecar
            .grant
            .as_ref()
            .is_some_and(|value| *value != serde_json::Value::Bool(true))
        {
            return Err(format!("{path}: grant must be true when it is present"));
        }
        let persistent = match sidecar.transport.as_deref() {
            None => false,
            Some("persistent") => true,
            Some(value) => return Err(format!("{path}: transport {value} is not supported")),
        };
        let executable = Path::new(&sidecar.executable);
        let inside = executable
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        let file = executable.file_name().filter(|_| inside).ok_or_else(|| {
            format!(
                "{path}: executable {} is not a path inside the package",
                sidecar.executable
            )
        })?;
        // The path names the program without the extension of Windows (docs/spec/sidecars.md#executable-file).
        soksak_sok::check_declared_executable("executable", &sidecar.executable)
            .map_err(|error| format!("{path}: {error}"))?;
        let basename = file.to_string_lossy().into_owned();
        if persistent && let Some(other) = basenames.get(&basename) {
            return Err(format!(
                "{path}: executable basename {basename} is already used by {other}"
            ));
        }
        Ok(CheckedDeclaration {
            program: item.folder.join(executable),
            display_name,
            persistent,
            processes: sidecar.processes.is_some(),
            grant: sidecar.grant.is_some(),
            basename,
        })
    }

    /// Replaces the declarations with declarations and returns the declared sidecars whose executable changed or that
    /// are no longer declared. A sidecar whose declaration cannot be read or checked is refused and not declared.
    fn replace_declarations(&self, declarations: &[SidecarDeclaration]) -> Vec<String> {
        let mut next = Declarations::default();
        for item in declarations {
            let name = item.name.clone();
            // A declaration that cannot be read or checked refuses that sidecar alone, so the other installed sidecars
            // and the host start (docs/spec/sidecars.md#declaration-and-startup).
            let checked = match &item.error {
                Some(error) => Err(error.clone()),
                None => self.check_declaration(item, &next.basenames),
            };
            match checked {
                Ok(checked) => {
                    if checked.persistent {
                        next.basenames.insert(checked.basename, name.clone());
                    }
                    next.declared.insert(name.clone(), checked.program);
                    next.display_names
                        .insert(name.clone(), checked.display_name);
                    next.versions.insert(name.clone(), item.version.clone());
                    next.persistent.insert(name.clone(), checked.persistent);
                    if checked.processes {
                        next.processes.insert(name.clone());
                    }
                    if checked.grant {
                        next.grants.insert(name.clone());
                    }
                    next.dependents.insert(name, item.dependents.clone());
                }
                Err(error) => {
                    crate::application_log::log_error(
                        "sidecar declaration",
                        format!("sidecar {name}: {error}"),
                    );
                    next.refused.insert(name, error);
                }
            }
        }
        let mut current = self
            .core
            .declarations
            .write()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which the
            // declaration replaces; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let changed = current
            .declared
            .iter()
            .filter(|(name, program)| {
                next.declared.get(*name) != Some(*program)
                    || next.display_names.get(*name) != current.display_names.get(*name)
            })
            .map(|(name, _)| name.clone())
            .collect();
        *current = next;
        changed
    }

    /// Sets the hook that retain calls after it starts a persistent service and before it reads the sessions to keep.
    /// Call it only right after creation, before another reference exists.
    pub fn with_retain_sending(mut self, hook: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Arc::get_mut(&mut self.core)
            .expect("the retain hook is set before the sidecars are shared")
            .retain_sending = Some(Box::new(hook));
        self
    }

    /// Called when the host creates a surface of plugin. It clears the restart limit of each stopped sidecar that the
    /// plugin lists in dependencies, so the next request starts the sidecar (docs/spec/sidecars.md#failure).
    pub fn surface_opened(&self, plugin: &str, surface: &str) {
        self.clear_dependency_stops(plugin, "surface", surface);
    }

    /// Called when the person enables plugin. It clears the restart limit of each stopped sidecar that the plugin lists in
    /// dependencies (docs/spec/sidecars.md#failure).
    pub fn plugin_enabled(&self, plugin: &str) {
        self.clear_dependency_stops(plugin, "plugin", plugin);
    }

    /// Clears the restart limit of each stopped sidecar that plugin lists in dependencies, and writes the trace with the field
    /// origin, which names the surface or the plugin of the clear.
    fn clear_dependency_stops(&self, plugin: &str, origin: &str, value: &str) {
        let mut state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let cleared: Vec<String> = {
            let declarations = self
                .core
                .declarations
                .read()
                // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
                // read; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            state
                .restarts
                .iter()
                .filter(|(name, record)| {
                    record.stopped
                        && declarations
                            .dependents
                            .get(*name)
                            .is_some_and(|plugins| plugins.iter().any(|item| item == plugin))
                })
                .map(|(name, _)| name.clone())
                .collect()
        };
        for name in cleared {
            state.restarts.remove(&name);
            let mut fields = serde_json::Map::new();
            fields.insert("sidecar".to_string(), name.into());
            fields.insert(origin.to_string(), value.into());
            emit_host(
                Level::Debug,
                "host.trace.sidecar.restart-reset",
                serde_json::Value::Object(fields),
            );
        }
    }

    /// Changes the clock of the restart limit of the sidecars of either transport (docs/spec/sidecars.md#failure). A check
    /// injects a clock that it moves; the default is the monotonic clock. Call it only right after creation, before another
    /// reference exists.
    pub fn with_clock(self, clock: impl Fn() -> Instant + Send + Sync + 'static) -> Self {
        let clock: Clock = Arc::new(clock);
        self.core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the clock change
            // amends; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .clock = clock;
        self
    }

    /// Passes body that came from the surface surface of the window owner to the sidecar name. It is serialized outside
    /// the mutex and sent over a non-blocking channel, so a slow sidecar does not block other sends.
    pub fn send(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        body: &RawValue,
    ) -> Result<(), String> {
        self.send_with_cids(owner, name, surface, body, &[])
    }

    /// Sends a page request that continues the inputs named by `cids`; the request line carries them as the field `cids`,
    /// and no field when `cids` is empty.
    pub fn send_with_cids(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        body: &RawValue,
        cids: &[String],
    ) -> Result<(), String> {
        let current = owner.root()?;
        self.send_at_root(owner, name, surface, &current, body, cids)
    }

    /// Sends a request whose reply the caller waits for, and returns the wait (docs/spec/persistent-services.md#owned-session-messages).
    /// The request needs correlation identifiers, a persistent sidecar, and no waiting request of the same surface and sidecar
    /// with the same identifiers.
    pub fn send_with_answer(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        body: &RawValue,
        cids: &[String],
    ) -> Result<AnswerWaiter, String> {
        self.send_answered(name, surface, cids, || {
            self.send_from_page(owner, name, surface, body, cids)
        })
    }

    /// Registers an answered request, then runs `send`, which queues the request line; the wait is returned when the
    /// registration and the queueing succeed. The caller's `send` holds the admission of its window (docs/spec/persistent-services.md#owned-session-messages).
    pub(crate) fn send_answered(
        &self,
        name: &str,
        surface: &str,
        cids: &[String],
        send: impl FnOnce() -> Result<(), String>,
    ) -> Result<AnswerWaiter, String> {
        if cids.is_empty() {
            return Err("sidecarSend answer requires cids".to_string());
        }
        check_cids(cids)?;
        let persistent = self
            .core
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .persistent
            .get(name)
            .copied()
            .ok_or_else(|| format!("sidecar {name} is not declared"))?;
        if !persistent {
            return Err("sidecarSend answer requires a persistent sidecar".to_string());
        }
        let (sender, receiver) = sync_channel(1);
        let id = ANSWER_IDS.fetch_add(1, Ordering::Relaxed);
        let key = (name.to_string(), surface.to_string());
        {
            let mut answers = self
                .core
                .answers
                .lock()
                // default: a lock that a panicking thread poisoned still holds the answered requests, which the send amends; the
                // panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            let entries = answers.entry(key.clone()).or_default();
            if entries.iter().any(|entry| entry.cids == cids) {
                return Err(format!(
                    "sidecarSend answer cids already wait for surface {surface}"
                ));
            }
            entries.push(AnswerEntry {
                id,
                cids: cids.to_vec(),
                sender,
            });
        }
        // The waiter removes its entry when the send fails, because the drop of the waiter runs on the error path.
        let waiter = AnswerWaiter {
            receiver,
            answers: Arc::clone(&self.core.answers),
            key,
            id,
        };
        send()?;
        Ok(waiter)
    }

    /// Answers the call sidecarSessions {sidecar}: the owned sessions of the persistent service, as `{sessions}`
    /// (docs/spec/persistent-services.md#owned-session-messages).
    pub fn sessions_of(
        &self,
        request: SidecarSessionsRequest,
    ) -> Result<serde_json::Value, String> {
        let request = request.check()?;
        let sessions = self.service_sessions(&request.sidecar)?;
        self.record_service_roots(&request.sidecar, &sessions);
        Ok(serde_json::json!({ "sessions": sessions }))
    }

    /// Sends a request of a page. A page outlives the close of its project for a moment, and its request then starts no
    /// session: a session has the root of its project.
    pub fn send_from_page(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        body: &RawValue,
        cids: &[String],
    ) -> Result<(), String> {
        let current = owner.root()?;
        let known = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the surface roots, which are only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .roots
            .contains_key(surface);
        if !known && current.is_empty() {
            return Err(format!(
                "mounted surface {surface} has no committed project"
            ));
        }
        self.send_at_root(owner, name, surface, &current, body, cids)
    }

    /// Sends a page request of a caller that states the project root of a surface that has no session yet: the session of the
    /// surface keeps the root that it started with, and `root` starts the session of a surface that has none.
    pub fn send_at_root(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        root: &str,
        body: &RawValue,
        cids: &[String],
    ) -> Result<(), String> {
        let root = {
            let state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the surface roots, which are only read; the
                // panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            state
                .roots
                .get(surface)
                .cloned()
                // default: a surface with no recorded directory starts from the root that the caller states.
                .unwrap_or_else(|| root.to_string())
        };

        self.send_with_authority(
            owner,
            name,
            surface,
            root,
            Payload { body, cids },
            Admission {
                authority: None,
                grant: false,
            },
        )
    }

    pub(crate) fn send_from_window(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        body: &RawValue,
        cids: &[String],
        authority: &crate::documents::ViewSidecarAuthority<'_>,
    ) -> Result<(), String> {
        let root = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the surface roots, which are only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .roots
            .get(surface)
            .cloned()
            // default: a surface with no recorded directory starts from the current project root of the window.
            .unwrap_or_else(|| authority.root.clone());
        if root.is_empty() {
            return Err(format!(
                "mounted surface {surface} has no committed project"
            ));
        }
        self.send_with_authority(
            owner,
            name,
            surface,
            root,
            Payload { body, cids },
            Admission {
                authority: Some(authority),
                grant: false,
            },
        )
    }

    pub(crate) fn send_from_view(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        body: &RawValue,
        cids: &[String],
        authority: &crate::documents::ViewSidecarAuthority<'_>,
    ) -> Result<(), String> {
        self.send_with_authority(
            owner,
            name,
            surface,
            authority.root.clone(),
            Payload { body, cids },
            Admission {
                authority: Some(authority),
                grant: false,
            },
        )
    }

    /// Sends a grant request whose folder the caller resolved (docs/spec/sidecars.md#requests). The request is sessionless.
    pub fn send_grant_at_root(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        folder: &str,
        body: &RawValue,
        cids: &[String],
    ) -> Result<(), String> {
        self.send_with_authority(
            owner,
            name,
            surface,
            folder.to_string(),
            Payload { body, cids },
            Admission {
                authority: None,
                grant: true,
            },
        )
    }

    /// Sends a grant request of a view at the folder that the caller resolved, admitted like send_from_view.
    pub(crate) fn send_grant_from_view(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        folder: &str,
        payload: Payload<'_>,
        authority: &crate::documents::ViewSidecarAuthority<'_>,
    ) -> Result<(), String> {
        self.send_with_authority(
            owner,
            name,
            surface,
            folder.to_string(),
            payload,
            Admission {
                authority: Some(authority),
                grant: true,
            },
        )
    }

    fn send_with_authority(
        &self,
        owner: &O,
        name: &str,
        surface: &str,
        root: String,
        payload: Payload<'_>,
        admission: Admission<'_, '_>,
    ) -> Result<(), String> {
        let Payload { body, cids } = payload;
        let Admission { authority, grant } = admission;
        // The JSON serialization is done outside the mutex.
        let mut line = crate::json_write::write_json(&Request {
            surface,
            root: Some(&root),
            grant,
            closed: false,
            cids,
            body: Some(body),
        })
        .map_err(|e| e.to_string())?;
        line.push(b'\n');
        trace_message("sidecar.send", name, surface, body);

        let mut state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the send reads and
            // amends; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        if state.stopped {
            return Err("sidecars are stopped".into());
        }
        if self.core.declaration(name).is_none() {
            return Err(self.core.undeclared(name));
        }
        if grant
            && !self
                .core
                .declarations
                .read()
                // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which this read only reads.
                .unwrap_or_else(PoisonError::into_inner)
                .grants
                .contains(name)
        {
            return Err(format!(
                "sidecar {name}: does not serve folder grant requests"
            ));
        }
        if let Some(other) = state.owners.get(surface)
            && other.key() != owner.key()
        {
            return Err(format!("surface {surface} belongs to another window"));
        }
        let disconnected = state
            .running
            .get(name)
            .and_then(|process| process.persistent.as_ref())
            .is_some_and(|connection| !connection.connected.load(Ordering::Acquire));
        if disconnected {
            state.running.remove(name);
            crate::application_log::log_info(
                &format!("sidecar {name}"),
                "discarding disconnected persistent connection",
            );
        }
        // A refusal by the restart limit is reported to the owner after the unlock: as the failure event of a standard
        // input and output sidecar, and as the connection notice of a persistent service (docs/spec/sidecars.md#failure).
        if restart_refused(&mut state, name, surface) {
            drop(state);
            let persistent = self
                .core
                .declaration(name)
                .is_some_and(|(_, persistent)| persistent);
            if !persistent {
                owner.deliver_failure(Failure {
                    sidecar: name.to_string(),
                    surface: surface.to_string(),
                    reason: "restart limit".to_string(),
                });
            } else {
                match connection_notice(&Err(RESTART_LIMIT_REASON.to_string())) {
                    Ok(body) => owner.deliver(Message {
                        sidecar: name.to_string(),
                        surface: surface.to_string(),
                        body,
                        cids: Vec::new(),
                    }),
                    Err(error) => log_error(
                        &format!("sidecar {name}"),
                        format!("connection notice serialization: {error}"),
                    ),
                }
            }
            return Err(format!("sidecar {name}: restart limit"));
        }
        // The first start, for which no loss was announced, has no notification. When the start consumes the record of
        // an earlier connection loss, this call sends the connection notification (V5-106). If the start fails, the
        // error of this send conveys that failure to the caller.
        let (mut state, started) = Core::ensure(&self.core, state, name, None, false)?;
        let lease = authority.map(|authority| authority.lease()).transpose()?;
        let restarted = started && state.unannounced_loss.remove(name);
        // The lock was released during the start, so the owner of the surface is checked again.
        if let Some(other) = state.owners.get(surface)
            && other.key() != owner.key()
        {
            return Err(format!("surface {surface} belongs to another window"));
        }
        if !grant
            && state
                .roots
                .get(surface)
                .is_some_and(|existing| existing != &root)
        {
            return Err(format!(
                "sidecar {name}: surface {surface} mounted project differs from its retained session"
            ));
        }
        let owner_added = !state.owners.contains_key(surface);
        let queued = (state.clock)();
        let process = state.running.get_mut(name).expect("started above");
        // New ownership or a service start changes the outdated session count. The status is enqueued under the
        // state lock, and UI invalidation runs after unlock.
        let outdated_changed = (started || !process.surfaces.contains(surface) || owner_added)
            && is_outdated(&self.core, name, process);

        // It sends to the channel without blocking. When the channel is full, it returns an "is not keeping up" error.
        let delivered = process
            .outbox
            .try_send(Outgoing::Line(QueuedLine::new(line, queued)))
            .map_err(|_| format!("sidecar {name} is not keeping up"));
        // A grant request is sessionless: it records no surface, owner, root or persistent surface, so no close message follows it.
        if delivered.is_ok() && !grant {
            process.closed_surfaces.remove(surface);
            process.surfaces.insert(surface.to_string());
            process.roots.insert(surface.to_string(), root.clone());
            let persistent = process.persistent.is_some();
            state.owners.insert(surface.to_string(), owner.clone());
            if !root.is_empty() {
                state
                    .roots
                    .entry(surface.to_string())
                    .or_insert_with(|| root.clone());
            }
            if persistent {
                state
                    .persistent_surfaces
                    .entry(surface.to_string())
                    .or_default()
                    .insert(name.to_string());
            }
        }
        if delivered.is_ok() && grant {
            state
                .running
                .get_mut(name)
                .expect("started above")
                .grant_surfaces
                .insert(surface.to_string());
            state
                .grant_owners
                .insert(surface.to_string(), owner.clone());
        }
        if delivered.is_ok() && !cids.is_empty() {
            for _ in 0..state
                .requests
                .add(name, surface, cids, crate::event_log::monotonic_ns())
            {
                crate::buffer_bounds::record_buffer_drop(
                    "sidecar reply ledger",
                    0,
                    &format!("{} requests", crate::sidecar_reply::PENDING_REQUEST_LIMIT),
                );
            }
        }
        drop(lease);
        if outdated_changed {
            publish_status(&state);
        }
        let changed = state.closing_changed.clone();
        drop(state);
        // The request is recorded once it is queued for the sidecar, so a request that was refused is not recorded.
        if delivered.is_ok() && !cids.is_empty() {
            crate::event_record::emit_host_cids(
                crate::event_log::Level::Info,
                "host.sidecar.request",
                cids,
                serde_json::json!({"name": name, "surface": surface, "bytes": body.get().len()}),
            );
        }
        if restarted {
            // The notification runs on a thread of its own, as the notification of a revival runs on the reader of the
            // connection: the caller of a send can hold a lock that the reconstruction of the owner takes again, as the window
            // holds the order of the drawing states while it sends one of them (composition::send_image_drawing_of), and a
            // notification on the thread of that caller would wait for its own lock.
            let core = Arc::clone(&self.core);
            let name = name.to_string();
            crate::routine::spawn_named("sidecar-reconnected", move || {
                notify_connection(&core, &name, Ok(()));
            });
        }
        if let (true, Some(changed)) = (outdated_changed, changed) {
            changed();
        }
        delivered
    }

    /// Reports whether the plugin lists the sidecar in its dependencies (docs/spec/plugins.md, manifest).
    pub fn depends_on(&self, plugin: &str, name: &str) -> bool {
        self.core
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .dependents
            .get(name)
            .is_some_and(|plugins| plugins.iter().any(|current| current == plugin))
    }

    pub fn retain(&self, owner: &O, alive: &dyn Fn(&str) -> bool) -> Result<(), String> {
        self.close_owned(owner, &|surface| !alive(surface))
    }

    /// Closes the surfaces of a closed window. A window close keeps the sessions of its layout surfaces in a persistent
    /// service, which the restored owner reattaches, and closes the sessions in the sidecars on standard input and output
    /// (docs/spec/persistent-services.md#closing-and-recovery).
    pub fn window_closed(&self, owner: &O) -> Result<(), String> {
        self.close_owned_mode(owner, &|_| true, true)
    }

    /// Removes native views while keeping sessions that belong to persistent sidecars.
    pub fn native_views_removed(&self, owner: &O, removed: &HashSet<String>) -> Result<(), String> {
        self.close_owned_mode(owner, &|surface| removed.contains(surface), true)
    }

    /// Closes the surfaces that owner holds and for which selected returns true, with the close of each running sidecar
    /// (docs/spec/sidecars.md#messages).
    pub fn close_owned(&self, owner: &O, selected: &dyn Fn(&str) -> bool) -> Result<(), String> {
        self.close_owned_mode(owner, selected, false)
    }

    fn close_owned_mode(
        &self,
        owner: &O,
        selected: &dyn Fn(&str) -> bool,
        native_view: bool,
    ) -> Result<(), String> {
        self.close_owned_observed(owner, selected, native_view, || {})
    }

    /// Exposes the queued-close boundary for controlled answer interleavings.
    fn close_owned_observed(
        &self,
        owner: &O,
        selected: &dyn Fn(&str) -> bool,
        native_view: bool,
        queued: impl FnOnce(),
    ) -> Result<(), String> {
        let mut state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let key = owner.key();
        // A grant request keeps no session, so its surface gets no closed message; its replies have no window after the close.
        let granted: Vec<String> = state
            .grant_owners
            .iter()
            .filter(|(surface, current)| current.key() == key && selected(surface))
            .map(|(surface, _)| surface.clone())
            .collect();
        for surface in &granted {
            state.grant_owners.remove(surface);
            for process in state.running.values_mut() {
                process.grant_surfaces.remove(surface);
            }
        }
        let gone: Vec<String> = state
            .owners
            .iter()
            .filter(|(surface, current)| current.key() == key && selected(surface))
            .map(|(surface, _)| surface.clone())
            .collect();

        let mut closed_any = false;
        for surface in gone {
            let keep_persistent = native_view
                && state
                    .persistent_surfaces
                    .get(&surface)
                    .is_some_and(|sidecars| !sidecars.is_empty());
            let root = if keep_persistent {
                state.roots.get(&surface).cloned()
            } else {
                state.owners.remove(&surface);
                state.persistent_surfaces.remove(&surface);
                // The session of the surface ends, which ends its pending image detaches.
                image_detach::release_image_detaches(&mut state.image_detaches, true, |waiter| {
                    waiter.surface == surface
                });
                state.roots.remove(&surface)
            };

            let mut line = crate::json_write::write_json(&Request {
                surface: &surface,
                root: root.as_deref(),
                grant: false,
                closed: true,
                cids: &[],
                body: None,
            })
            .map_err(|e| e.to_string())?;
            line.push(b'\n');

            // Only the sidecars that received a request for the surface hold it, so only they are told it closed.
            let names: Vec<String> = state
                .running
                .iter()
                .filter(|(_, process)| {
                    process.surfaces.contains(&surface)
                        && !(keep_persistent && process.persistent.is_some())
                })
                .map(|(name, _)| name.clone())
                .collect();
            if keep_persistent {
                for name in &names {
                    if let Some(process) = state.running.get_mut(name) {
                        process.closed_surfaces.insert(surface.clone());
                    }
                }
            }
            for name in &names {
                *state
                    .closing
                    .entry(name.clone())
                    .or_default()
                    .entry(surface.clone())
                    .or_default() += 1;
                closed_any = true;
            }
            let queued = (state.clock)();
            // First collects the processes to which a channel send will be tried (to avoid a borrow conflict).
            let processes: Vec<(String, Result<(), TrySendError<Outgoing>>)> = names
                .iter()
                .filter_map(|name| state.running.get(name).map(|process| (name, process)))
                .map(|(name, process)| {
                    let result = process
                        .outbox
                        .try_send(Outgoing::Line(QueuedLine::new(line.clone(), queued)));
                    (name.clone(), result)
                })
                .collect();

            // Only the items for which the queue is full are buffered in order. An item whose connection is lost
            // reports a failure.
            for (name, result) in processes {
                if let Err(error) = result {
                    if matches!(error, TrySendError::Full(_)) {
                        if let Err(limit) = state
                            .pending_closes
                            .entry(name.clone())
                            .or_default()
                            .add(line.clone(), queued)
                        {
                            // The close is not sent, so no reply to it comes: the surface is not waited for. The sidecar
                            // keeps its session until it ends.
                            record_buffer_drop(
                                &format!("sidecar {name} pending closes"),
                                line.len(),
                                &limit,
                            );
                            if let Some(waiting) = state.closing.get_mut(&name)
                                && let Some(count) = waiting.get_mut(&surface)
                            {
                                *count -= 1;
                                if *count == 0 {
                                    waiting.remove(&surface);
                                }
                            }
                            continue;
                        }
                        crate::application_log::log_info(
                            &format!("sidecar {name}"),
                            format!("close {surface}: outbox full, buffered"),
                        );
                    } else {
                        log_error(
                            &format!("sidecar {name}"),
                            format!("close {surface}: the outbox is disconnected"),
                        );
                    }
                }
            }
        }
        if closed_any {
            publish_status(&state);
        }
        let changed = state.closing_changed.clone();
        drop(state);
        queued();
        if let (true, Some(changed)) = (closed_any, changed) {
            changed();
        }
        self.replace_idle();
        Ok(())
    }

    /// The persistent sidecars whose running service has another version than the installed one, sorted by sidecar
    /// (host.sidecars, docs/spec/persistent-services.md#updates).
    pub fn outdated(&self) -> Vec<OutdatedSidecar> {
        self.status().outdated
    }

    /// Returns closing and outdated from one state and declaration observation.
    pub fn status(&self) -> SidecarStatus {
        let state = self
            .core
            .state
            .lock()
            // default: the state remains readable after poison; the panic hook reports the cause.
            .unwrap_or_else(PoisonError::into_inner);
        status_locked(&self.core, &state)
    }

    /// Installs an ordered status consumer. It must only enqueue and must not read sidecar state.
    pub fn on_status_changed(&self, changed: impl Fn(SidecarStatus) + Send + Sync + 'static) {
        let core = Arc::downgrade(&self.core);
        self.core
            .state
            .lock()
            // default: installing a consumer preserves the recovered state; the panic hook reports the cause.
            .unwrap_or_else(PoisonError::into_inner)
            .status_changed = Some(Arc::new(move |state| {
            if let Some(core) = core.upgrade() {
                changed(status_locked(&core, state));
            }
        }));
    }

    /// Replaces the persistent service of the sidecar `name`, whose `hello` version differs from the installed
    /// version: it sends close-owner and shutdown and closes the transport, and the reconnection that follows starts
    /// the installed executable through the creation path and notifies the surfaces that sent to the sidecar
    /// (docs/spec/persistent-services.md#updates). A sidecar without a running service of another version is refused.
    pub fn replace(&self, name: &str) -> Result<(), String> {
        let handles = {
            let mut state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which the replacement
                // amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            self.reserve_replacement(&mut state, name)?
        };
        self.run_replacement(name, handles)
    }

    /// The sidecars whose replacement is recorded, sorted by name. A call that replaces records each replacement that
    /// it decides before it returns.
    pub fn replacing(&self) -> Vec<String> {
        let state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let mut names: Vec<String> = state.replacing.keys().cloned().collect();
        names.sort();
        names
    }

    /// Holds every start of a persistent service until end_plugin_operation, so no service starts between the comparison of
    /// a plugin operation with the live services and its write (docs/spec/persistent-services.md#updates). A send that needs
    /// a service waits for the end of the operation.
    pub fn begin_plugin_operation(&self) {
        self.core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .operation = true;
    }

    /// Lets the starts that begin_plugin_operation holds run.
    pub fn end_plugin_operation(&self) {
        self.core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .operation = false;
        self.core.started.notify_all();
    }

    /// The version that the live service of each declared persistent sidecar runs: the hello version of its connection,
    /// which an attach creates for a live service that this host has not connected; the attach starts no executable. None is
    /// a service that sent no version (docs/spec/persistent-services.md#updates).
    pub fn running_services(&self) -> Result<soksak_sok::service_hold::Services, String> {
        let mut names: Vec<String> = {
            let declarations = self
                .core
                .declarations
                .read()
                // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
                // read; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            declarations
                .persistent
                .iter()
                .filter(|(_, persistent)| **persistent)
                .map(|(name, _)| name.clone())
                .collect()
        };
        names.sort();
        let mut services = soksak_sok::service_hold::Services::new();
        for name in names {
            let state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which the attach amends;
                // the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            match Core::ensure(&self.core, state, &name, None, true) {
                Ok((state, _)) => {
                    let version = state.running[&name]
                        .persistent
                        .as_ref()
                        .and_then(|connection| connection.version.clone());
                    services.insert(name, version);
                }
                Err(error) if error == NO_LIVE_SERVICE => {}
                Err(error) => return Err(error),
            }
        }
        Ok(services)
    }

    /// The running version and the sessions count of the service of each sidecar of held, and whether a connected service
    /// still holds the operation. The count is None before the first list of the layouts.
    pub fn held_services(
        &self,
        held: &soksak_sok::service_hold::Held,
    ) -> (Vec<soksak_sok::plugins::HeldService>, bool) {
        let state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let mut holds = false;
        let services = held
            .sidecars
            .iter()
            .map(|sidecar| {
                let mut service = soksak_sok::plugins::HeldService {
                    sidecar: sidecar.sidecar.clone(),
                    planned: sidecar.planned.clone(),
                    running: sidecar.running.clone(),
                    sessions: None,
                };
                if let Some(process) = state.running.get(&sidecar.sidecar)
                    && let Some(connection) = process.persistent.as_ref()
                {
                    service.running = connection.version.clone();
                    holds |= service.running.as_ref() != Some(&sidecar.planned);
                    if state.layout.is_some() {
                        service.sessions = Some(sessions_of(&state, &sidecar.sidecar, process));
                    }
                }
                service
            })
            .collect();
        (services, holds)
    }

    /// Ends each service that holds the plugin operation held, as a replacement ends a service: close-owner, shutdown, the
    /// close of the connection and the wait for the exit of its process. The reconnection that follows starts the installed
    /// executable after the plugin operation (docs/spec/persistent-services.md#updates). Before the first list of the layouts
    /// the sessions of a service are not known, and it ends nothing.
    pub fn end_services(&self, held: &soksak_sok::service_hold::Held) -> Result<(), String> {
        let known = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .layout
            .is_some();
        if !known {
            let first = held
                .sidecars
                .first()
                .map(|sidecar| sidecar.sidecar.as_str())
                // default: a held operation names at least one sidecar.
                .unwrap_or_default();
            return Err(format!(
                "plugin {}: the sessions of sidecar {first} are not known",
                held.plugin
            ));
        }
        for sidecar in &held.sidecars {
            let name = sidecar.sidecar.as_str();
            let reserved = {
                let mut state = self
                    .core
                    .state
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends;
                    // the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                if state.stopped {
                    return Err("sidecars are stopped".to_string());
                }
                if !state.running.contains_key(name) {
                    continue;
                }
                self.reserve(&mut state, name, false)?
            };
            let (handles, running, pid) = reserved;
            self.run_replacement(name, handles)?;
            if !current()?.wait_service_process_end(pid, &self.core.stop_signal)? {
                return Err("sidecars are stopped".to_string());
            }
            crate::application_log::log_info(
                &format!("sidecar {name}"),
                format!(
                    "service {} ended for plugin {} {}",
                    // default: a service that sent no version has none to name.
                    running.as_deref().unwrap_or("none"),
                    held.plugin,
                    held.version
                ),
            );
        }
        Ok(())
    }

    /// Records the replacement of the persistent service of the sidecar name, which a replacement that is already
    /// recorded or a service that is not outdated refuses, and returns the handles of its connection. The caller holds
    /// the state lock.
    fn reserve_replacement(
        &self,
        state: &mut State<O>,
        name: &str,
    ) -> Result<ReplaceHandles, String> {
        self.reserve(state, name, true)
            .map(|(handles, _, _)| handles)
    }

    /// Records the replacement of the persistent service of the sidecar name and returns the handles of its connection, its
    /// running version and the process of its endpoint. A recorded replacement refuses it, and with outdated a service that is
    /// not outdated does too. The caller holds the state lock.
    fn reserve(
        &self,
        state: &mut State<O>,
        name: &str,
        outdated: bool,
    ) -> Result<(ReplaceHandles, Option<String>, u32), String> {
        let refused = || {
            format!("sidecar {name}: no running service of another version than the installed one")
        };
        if state.stopped {
            return Err(refused());
        }
        let process = state.running.get(name).ok_or_else(refused)?;
        if outdated && !is_outdated(&self.core, name, process) {
            return Err(refused());
        }
        let Some(connection) = process.persistent.as_ref() else {
            return Err(refused());
        };
        let handles = (
            process.outbox.clone(),
            Arc::clone(&connection.close_waiters),
            Arc::clone(&connection.shutdown_waiters),
            Arc::clone(&connection.connected),
            Arc::clone(&connection.owner_closed),
            Arc::clone(&connection.socket),
        );
        let running = connection.version.clone();
        let service_pid = connection.service_pid;
        if state.replacing.contains_key(name) {
            return Err(format!("sidecar {name}: a replacement is running"));
        }
        state.replacing.insert(
            name.to_string(),
            Replacement {
                running: running.clone(),
                installed: self.core.installed(name),
                pid: service_pid,
            },
        );
        Ok((handles, running, service_pid))
    }

    /// Closes the owner of the recorded replacement of name and its connection; a failed close drops the record.
    fn run_replacement(&self, name: &str, handles: ReplaceHandles) -> Result<(), String> {
        let (outbox, close_waiters, shutdown_waiters, connected, owner_closed, socket) = handles;
        static REPLACEMENTS: AtomicU64 = AtomicU64::new(0);
        let prefix = format!(
            "{}-replace-{}",
            std::process::id(),
            REPLACEMENTS.fetch_add(1, Ordering::Relaxed)
        );
        let room = RoomWait {
            socket: &socket,
            stop: &self.core.stop_signal,
            name,
        };
        let clock = clock_of(&self.core.state);
        let closed = close_persistent_owner(
            &outbox,
            &close_waiters,
            &shutdown_waiters,
            &connected,
            &owner_closed,
            &prefix,
            &room,
            &clock,
        );
        // The caller that did not close the owner leaves the transport to the one that did.
        let send_close = match &closed {
            Ok(done) => *done,
            Err(failure) => failure.send_close,
        };
        let failure = closed.err();
        if send_close {
            end_transport(&outbox, &socket, name);
        }
        match failure {
            None => Ok(()),
            Some(failure) => {
                self.core
                    .state
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call
                    // amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner)
                    .replacing
                    .remove(name);
                Err(format!("sidecar {name}: replace: {}", failure.text))
            }
        }
    }

    /// Replaces each outdated service that no open surface of this application and no project layout holds. Before the
    /// first list of the layouts the host does not know what they hold, so it replaces nothing.
    fn replace_idle(&self)
    where
        O: 'static,
    {
        for item in self.outdated() {
            let reserved = {
                let mut state = self
                    .core
                    .state
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call
                    // amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                let busy = state.replacing.contains_key(&item.sidecar);
                if item.sessions != 0 || busy || state.layout.is_none() {
                    continue;
                }
                self.reserve_replacement(&mut state, &item.sidecar)
            };
            let handles = match reserved {
                Ok(handles) => handles,
                Err(error) => {
                    log_error("replace", error);
                    continue;
                }
            };
            let core = Arc::clone(&self.core);
            crate::routine::spawn_named("sidecar-replace", move || {
                let sidecars = Sidecars { core };
                if let Err(error) = sidecars.run_replacement(&item.sidecar, handles) {
                    log_error("replace", error);
                }
            });
        }
    }

    /// Returns the surfaces for which closed was sent and no answer was received, in the order of sidecar and surface
    /// (host.sidecars).
    pub fn closing(&self) -> Vec<ClosingSurface> {
        let state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        state
            .closing
            .iter()
            .flat_map(|(sidecar, surfaces)| {
                surfaces.keys().map(move |surface| ClosingSurface {
                    sidecar: sidecar.clone(),
                    surface: surface.clone(),
                })
            })
            .collect()
    }

    /// Sets the test of whether a window of a name is open, which a retain reads outside the lock to keep the sessions of the
    /// services of the open windows (docs/spec/plugins.md#services).
    pub fn on_window_open(&self, open: impl Fn(&str) -> bool + Send + Sync + 'static) {
        self.core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .window_open = Some(Arc::new(open));
    }

    /// The open test of the service surfaces: true for a surface `service/<window>/<plugin>` whose window is open. It reads
    /// the window test of the host outside the lock and asks it once per window.
    fn open_services(&self) -> impl FnMut(&str) -> bool + use<O> {
        let open = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the window test, which is only read; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .window_open
            .clone();
        let mut known: HashMap<String, bool> = HashMap::new();
        move |surface: &str| {
            let (Some(window), Some(open)) = (service_window(surface), open.as_ref()) else {
                return false;
            };
            *known
                .entry(window.to_string())
                .or_insert_with(|| open(window))
        }
    }

    /// The service surfaces of open windows among the surfaces that sent, the owners and the surfaces that a sessions answer
    /// listed.
    fn live_services(&self) -> HashSet<String> {
        let candidates: BTreeSet<String> = {
            let state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the records, which are only read; the panic
                // hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            state
                .roots
                .keys()
                .chain(state.owners.keys())
                .chain(state.service_roots.values().flat_map(BTreeMap::keys))
                .cloned()
                .collect()
        };
        let mut open = self.open_services();
        candidates
            .into_iter()
            .filter(|surface| open(surface))
            .collect()
    }

    /// Records the root of each session that the sessions answer of sidecar lists for a service surface of an open window,
    /// so the retains keep that session under its root (docs/spec/persistent-services.md#owned-sessions).
    fn record_service_roots(&self, sidecar: &str, sessions: &[OwnedSession]) {
        let mut open = self.open_services();
        let held: Vec<(String, String)> = sessions
            .iter()
            .filter(|session| open(&session.surface))
            .map(|session| (session.surface.clone(), session.root.clone()))
            .collect();
        if held.is_empty() {
            return;
        }
        let mut state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the records, which the call amends; the panic hook
            // records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        let roots = state.service_roots.entry(sidecar.to_string()).or_default();
        for (surface, root) in held {
            roots.entry(surface).or_default().insert(root);
        }
    }

    /// Sets the notification to call outside the lock when closing changes.
    pub fn on_closing_changed(&self, changed: impl Fn() + Send + Sync + 'static) {
        self.core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .closing_changed = Some(Arc::new(changed));
    }

    /// Closes the sessions of this application in each persistent service that are not in surfaces (surface, root), and
    /// returns the number of closed sessions (docs/spec/persistent-services.md). It removes previously known omitted layout
    /// surfaces before starting a service; a session newly accepted while preparing the retain request is included in that
    /// request. When no service is running and there is no endpoint, there is no session, so it is skipped.
    pub fn retain_sessions(&self, surfaces: &[RetainedSurface]) -> Result<usize, String>
    where
        O: 'static,
    {
        if surfaces
            .iter()
            .any(|item| item.surface.is_empty() || item.root.is_empty() || item.plugin.is_empty())
        {
            return Err("retain surface entry is invalid".to_string());
        }
        let listed: HashMap<&str, &str> = surfaces
            .iter()
            .map(|item| (item.surface.as_str(), item.plugin.as_str()))
            .collect();
        // The services of the open windows are in no layout and are kept beside it (docs/spec/plugins.md#services).
        let services = self.live_services();
        let changed = {
            let mut state = self
                .core
                .state
                .lock()
                // default: this reconciliation removes stale entries from the ownership maps; repeating each removal is
                // safe, and the panic hook records the poison cause.
                .unwrap_or_else(PoisonError::into_inner);
            retain_layout_owners(&self.core, &mut state, &listed, &services)
        };
        if let Some(changed) = changed {
            changed();
        }
        let mut total = 0;
        let mut names: Vec<String> = self
            .core
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
            // read; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .persistent
            .iter()
            .filter(|(_, persistent)| **persistent)
            .map(|(name, _)| name.clone())
            .collect();
        names.sort();
        for name in names {
            let request = format!(
                "retain-{}-{}",
                std::process::id(),
                RETAIN_REQUESTS.fetch_add(1, Ordering::Relaxed)
            );
            let (waiter, answer) = sync_channel(1);
            {
                let mut state = self
                    .core
                    .state
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the start reads
                    // and amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                if state.stopped {
                    return Err("sidecars are stopped".into());
                }
                if !state.running.contains_key(&name) {
                    let (program, _) = self
                        .core
                        .declaration(&name)
                        .ok_or_else(|| format!("sidecar {name} is not declared"))?;
                    let basename = program
                        .file_name()
                        .and_then(|value| value.to_str())
                        .ok_or_else(|| {
                            format!("sidecar {name}: executable has no valid basename")
                        })?;
                    let endpoint = self
                        .core
                        .config_directory
                        .join("services")
                        .join(basename)
                        .join("endpoint.json");
                    match std::fs::metadata(&endpoint) {
                        Ok(_) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(error) => {
                            return Err(format!("sidecar {name}: read endpoint: {error}"));
                        }
                    }
                    state = Core::ensure(&self.core, state, &name, None, false)?.0;
                }
            }
            // The hook runs after the service started and before the sessions to keep are read, so a session first sent during
            // the start is kept.
            if let Some(hook) = &self.core.retain_sending {
                hook(&name);
            }
            {
                let state = self
                    .core
                    .state
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the retain reads and
                    // amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                if state.stopped {
                    return Err("sidecars are stopped".into());
                }
                let mut keep: Vec<serde_json::Value> = surfaces
                    .iter()
                    .map(|item| serde_json::json!({"surface": item.surface, "root": item.root}))
                    .collect();
                keep.extend(
                    state
                        .roots
                        .iter()
                        .filter(|&(surface, _)| !listed.contains_key(surface.as_str()))
                        .map(
                            |(surface, root)| serde_json::json!({"surface": surface, "root": root}),
                        ),
                );
                // A session that a service of an open window opened under another root, before this process or before a
                // project change of a page that started again, is kept under the root that the sessions answer listed.
                if let Some(roots) = state.service_roots.get(&name) {
                    for (surface, held) in roots {
                        for root in held {
                            if services.contains(surface) && state.roots.get(surface) != Some(root)
                            {
                                keep.push(serde_json::json!({"surface": surface, "root": root}));
                            }
                        }
                    }
                }
                let process = state
                    .running
                    .get(&name)
                    .ok_or_else(|| format!("sidecar {name} is not running"))?;
                let connection = process
                    .persistent
                    .as_ref()
                    .ok_or_else(|| format!("sidecar {name} is not a persistent service"))?;
                {
                    let mut waiters = connection
                        .retain_waiters
                        .lock()
                        // default: a lock that a panicking thread poisoned still holds the waiters of the retain replies,
                        // which the call amends; the panic hook records the panic.
                        .unwrap_or_else(PoisonError::into_inner);
                    // The read thread clears `connected` under this lock before it fails the waiters, so a retain of a
                    // connection that ended fails here and does not wait.
                    if !connection.connected.load(Ordering::Acquire) {
                        return Err(format!("sidecar {name}: retain: {CONNECTION_ENDED}"));
                    }
                    waiters.insert(request.clone(), waiter);
                }
                let mut line = crate::json_write::write_json(&serde_json::json!({
                    "operation": "retain",
                    "request": request,
                    "surfaces": keep,
                }))
                .map_err(|e| e.to_string())?;
                line.push(b'\n');
                if process
                    .outbox
                    .try_send(Outgoing::Line(QueuedLine::new(line, (state.clock)())))
                    .is_err()
                {
                    connection
                        .retain_waiters
                        .lock()
                        // default: a lock that a panicking thread poisoned still holds the waiters of the retain
                        // replies, which the call amends; the panic hook records the panic.
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&request);
                    return Err(format!("sidecar {name} is not keeping up"));
                }
            }
            // The retain ends by its answer or by the end of its connection, which fails each waiting retain; no time
            // limit ends it (docs/spec/persistent-services.md#service-transport).
            total += answer
                .recv()
                .map_err(|_| format!("sidecar {name}: retain: {CONNECTION_ENDED}"))?
                .map_err(|error| format!("sidecar {name}: retain: {error}"))?;
        }
        // The list may leave an outdated service without a surface.
        self.replace_idle();
        Ok(total)
    }

    /// Returns the owned sessions that the persistent service `sidecar` holds for this application
    /// (docs/spec/persistent-services.md#owned-sessions). The query starts the service when its endpoint exists; without an
    /// endpoint there is no session, so the query returns none without starting a process.
    /// Closes the connection of the host to the persistent service of the sidecar as a lost connection ends it: the reader of the
    /// connection ends it and revives it as after any lost connection (docs/spec/persistent-services.md#service-transport).
    pub fn disconnect(&self, sidecar: &str) -> Result<(), String> {
        let persistent = self
            .core
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only read; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .persistent
            .get(sidecar)
            .copied()
            .ok_or_else(|| format!("sidecar {sidecar} is not declared"))?;
        if !persistent {
            return Err(format!("sidecar {sidecar} is not a persistent service"));
        }
        let socket = {
            let state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the panic
                // hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            state
                .running
                .get(sidecar)
                .and_then(|process| process.persistent.as_ref())
                .filter(|connection| connection.connected.load(Ordering::SeqCst))
                .map(|connection| connection.socket.clone())
                .ok_or_else(|| format!("sidecar {sidecar} has no connection"))?
        };
        let socket = socket
            .lock()
            // default: a lock that a panicking thread poisoned still holds the socket, which is only shut down; the panic hook
            // records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        socket
            .shutdown()
            .map_err(|error| format!("sidecar {sidecar}: disconnect: {error}"))
    }

    pub fn service_sessions(&self, sidecar: &str) -> Result<Vec<OwnedSession>, String>
    where
        O: 'static,
    {
        let request = format!(
            "sessions-{}-{}",
            std::process::id(),
            SESSIONS_REQUESTS.fetch_add(1, Ordering::Relaxed)
        );
        let (waiter, answer) = sync_channel(1);
        {
            let mut state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which the start reads and
                // amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            if state.stopped {
                return Err("sidecars are stopped".into());
            }
            if !state.running.contains_key(sidecar) {
                let persistent = self
                    .core
                    .declarations
                    .read()
                    // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only
                    // read; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner)
                    .persistent
                    .get(sidecar)
                    .copied()
                    .ok_or_else(|| format!("sidecar {sidecar} is not declared"))?;
                if !persistent {
                    return Err(format!("sidecar {sidecar} is not a persistent service"));
                }
                let (program, _) = self
                    .core
                    .declaration(sidecar)
                    .ok_or_else(|| format!("sidecar {sidecar} is not declared"))?;
                let basename = program
                    .file_name()
                    .and_then(|value| value.to_str())
                    .ok_or_else(|| {
                        format!("sidecar {sidecar}: executable has no valid basename")
                    })?;
                let endpoint = self
                    .core
                    .config_directory
                    .join("services")
                    .join(basename)
                    .join("endpoint.json");
                match std::fs::metadata(&endpoint) {
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        return Ok(Vec::new());
                    }
                    Err(error) => {
                        return Err(format!("sidecar {sidecar}: read endpoint: {error}"));
                    }
                }
                state = Core::ensure(&self.core, state, sidecar, None, false)?.0;
            }
            let process = state
                .running
                .get(sidecar)
                .ok_or_else(|| format!("sidecar {sidecar} is not running"))?;
            let connection = process
                .persistent
                .as_ref()
                .ok_or_else(|| format!("sidecar {sidecar} is not a persistent service"))?;
            {
                let mut waiters = connection
                    .sessions_waiters
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the waiters of the sessions replies, which
                    // the query amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                // The read thread clears `connected` under this lock before it fails the waiters, so a query of a connection
                // that ended fails here and does not wait.
                if !connection.connected.load(Ordering::Acquire) {
                    return Err(CONNECTION_ENDED.to_string());
                }
                waiters.insert(request.clone(), waiter);
            }
            let mut line = crate::json_write::write_json(
                &json!({"operation": "sessions", "request": request}),
            )
            .map_err(|error| error.to_string())?;
            line.push(b'\n');
            if process
                .outbox
                .try_send(Outgoing::Line(QueuedLine::new(line, (state.clock)())))
                .is_err()
            {
                connection
                    .sessions_waiters
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the waiters of the sessions replies, which
                    // the query amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&request);
                return Err(format!("sidecar {sidecar} is not keeping up"));
            }
        }
        // The query ends by its answer or by the end of its connection, which fails each waiting query; no time limit ends
        // it (docs/spec/persistent-services.md#service-transport).
        // A failed answer rejects the query with the error of the service, unchanged.
        answer.recv().map_err(|_| CONNECTION_ENDED.to_string())?
    }

    /// Returns once the writer of the running sidecar `name` writes a line larger than `above` bytes. A check uses it to know
    /// that the writer is inside the write of a line that the pipe of the sidecar cannot take, so it takes no more lines from
    /// the queue; a writer that never writes such a line leaves the check to the limit of its runner.
    pub fn await_writing(&self, name: &str, above: usize) -> Result<(), String> {
        let writing = {
            let state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
                // panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            let process = state
                .running
                .get(name)
                .ok_or_else(|| format!("sidecar {name} is not running"))?;
            Arc::clone(&process.writing)
        };
        writing.wait_above(above);
        Ok(())
    }

    /// Whether a plugin declares the sidecar `name`; a sidecar that no plugin declares any more ended with the removal of
    /// its plugin.
    pub fn declared(&self, name: &str) -> bool {
        self.core.declaration(name).is_some()
    }

    /// Passes a response (such as an image return) to the sidecar. It has the same role as ResponseSender. When the
    /// channel is full, the response is buffered for each surface:image and the write thread sends it.
    pub fn send_response(
        &self,
        name: &str,
        surface: &str,
        image: &str,
        body: &RawValue,
    ) -> Result<(), ResponseError> {
        #[derive(Serialize)]
        struct Response<'a> {
            surface: &'a str,
            root: &'a str,
            body: &'a RawValue,
        }

        let mut state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the response
            // amends; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        if state.stopped {
            return Err(ResponseError::Failed("sidecars are stopped".into()));
        }
        let process = state
            .running
            .get(name)
            .ok_or_else(|| ResponseError::Ended(format!("sidecar {name} is not running")))?;
        let root = answer_root(&state, name, surface);
        let response = Response {
            surface,
            root,
            body,
        };
        let mut line = crate::json_write::write_json(&response).map_err(|e| {
            ResponseError::Failed(format!("sidecar {name}: response serialize: {e}"))
        })?;
        line.push(b'\n');

        let queued = (state.clock)();
        // It sends to the channel without blocking. When the channel is full, it buffers.
        match process
            .outbox
            .try_send(Outgoing::Line(QueuedLine::new(line.clone(), queued)))
        {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                // The channel is full, so immutable responses are kept in the order of sending.
                let key = format!("{}:{}:{}", surface, image, body.get());
                let size = line.len();
                if let Err(limit) = state
                    .pending_replies
                    .entry(name.to_string())
                    .or_default()
                    .add(line, queued)
                {
                    record_buffer_drop(&format!("sidecar {name} pending replies"), size, &limit);
                    return Err(ResponseError::Failed(refused_reply(name, &limit, surface)));
                }
                crate::application_log::log_info(
                    &format!("sidecar {name}"),
                    format!("response queue full, buffering {key}"),
                );
                Ok(())
            }
            Err(TrySendError::Disconnected(_)) => Err(ResponseError::Ended(format!(
                "sidecar {name} response channel is disconnected"
            ))),
        }
    }

    /// Terminates all sidecars, the stop of the exit. It ends the waits of the starts and of the replacements, sends the
    /// Close signal to the channel of each standard-I/O sidecar, so that the write thread ends and closes stdin, sends
    /// SIGTERM to its process group and waits for its exit, which no time limit ends, and ends the connection of each
    /// persistent service without close-owner and shutdown, so the service keeps its sessions for the application that
    /// starts next (docs/spec/sidecars.md#declaration-and-startup, docs/spec/persistent-services.md#service-transport).
    pub fn stop(&self) {
        let processes = self.stop_running();
        self.stop_processes(processes, true, None);
        self.await_starts();
    }

    /// Waits for the end of each start that began before the stop, such as the revival of a lost persistent connection on a
    /// reader thread: such a start registers nothing and stops the process that it started on its own thread, so the stop
    /// returns after that process stopped. It writes `sidecar <name>: the stop waits for its start` for each start
    /// (docs/spec/sidecars.md#declaration-and-startup).
    fn await_starts(&self) {
        let mut state = self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner);
        for name in &state.starting {
            crate::application_log::log_info(
                &format!("sidecar {name}"),
                "the stop waits for its start",
            );
        }
        while !state.starting.is_empty() {
            state = self
                .core
                .started
                .wait(state)
                // default: a wait that a poisoned lock ends still returns the guard of the sidecar state, which is only
                // read; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The image presents of these sidecars that wait for the main thread.
    pub(crate) fn presents(&self) -> &crate::images::Presents {
        &self.core.presents
    }

    /// The stop of the sidecars that the quit runs before the application exits, which answers whether the application
    /// exits now (docs/spec/hosts.md#process-lifecycle). The first call begins the stop and answers true only when nothing
    /// is left to wait for; otherwise `ended` runs on a thread of its own when the last process exited and the connection
    /// of each persistent service ended, and the caller asks for the quit again. A call while the stop runs is a second
    /// quit: it force-kills the process group of each standard-I/O sidecar that has not exited and answers false. A call
    /// after the end answers true.
    pub fn quit_stop(&self, ended: impl FnOnce() + Send + 'static) -> bool {
        let (quit, begun) = {
            let mut state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call
                // amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            match &state.quit_stop {
                Some(quit) => (Arc::clone(quit), true),
                None => {
                    let quit = Arc::new(QuitStop::default());
                    state.quit_stop = Some(Arc::clone(&quit));
                    (quit, false)
                }
            }
        };
        if begun {
            if quit.ended.load(Ordering::Acquire) {
                return true;
            }
            kill_quit_stop(&quit);
            return false;
        }
        let processes = self.stop_running();
        let starting = !self
            .core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .starting
            .is_empty();
        if processes.is_empty() && !starting {
            quit.ended.store(true, Ordering::Release);
            return true;
        }
        // The quit stop ends after the exit of each process that it stops and after the end of each start that began before it
        // (docs/spec/sidecars.md#declaration-and-startup).
        let quit_end = Arc::clone(&quit);
        let sidecars = Sidecars {
            core: Arc::clone(&self.core),
        };
        let finish = move || {
            sidecars.await_starts();
            quit_end.ended.store(true, Ordering::Release);
            ended();
        };
        if processes.is_empty() {
            crate::routine::spawn_named("sidecar-quit-starts", finish);
            return false;
        }
        let targets = self.stop_processes(processes, true, Some(Box::new(finish)));
        *quit
            .targets
            .lock()
            // default: a lock that a panicking thread poisoned still holds the targets, which the call replaces whole;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner) = targets;
        false
    }

    /// Whether the quit stop ended, after which the application exits.
    pub fn quit_stop_ended(&self) -> bool {
        self.core
            .state
            .lock()
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .quit_stop
            .as_ref()
            .is_some_and(|quit| quit.ended.load(Ordering::Acquire))
    }

    /// Marks the sidecars stopped, ends the waits of the starts and takes the running sidecars out of the running list, and
    /// returns them for the stop of their processes.
    fn stop_running(&self) -> Vec<(String, Process)> {
        // The stop refuses each image present that waits for the main thread, which may be the thread that runs this stop, so
        // no read thread of a sidecar waits for it (docs/spec/sidecars.md#declaration-and-startup).
        self.core.presents.refuse();
        let (processes, changed): (Vec<(String, Process)>, Option<ClosingChanged>) = {
            let mut state = self
                .core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which the stop
                // amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            state.stopped = true;
            // The stop ends the waits that no time limit ends: a start waits for the endpoint line and the hello, and a
            // replacement for the end of the replaced process. A start that waits for the end of a plugin operation ends too.
            self.core.stop_signal.stop();
            self.core.started.notify_all();
            // The host stops before the pending image detaches are acknowledged.
            image_detach::release_image_detaches(&mut state.image_detaches, false, |_| true);
            // A start that ends after this registers nothing and stops its own process, and the stop of the exit waits for it
            // (docs/spec/sidecars.md#declaration-and-startup).
            // A standard-I/O sidecar ends, so it does not answer a close. A persistent service answers a close that was
            // sent before the stop earlier than the close-owner response, so that surface is kept until the answer or
            // the end of the connection (docs/spec/sidecars.md#messages).
            let before = status_locked(&self.core, &state);
            let stdio: Vec<String> = state
                .running
                .iter()
                .filter(|(_, process)| process.persistent.is_none())
                .map(|(name, _)| name.clone())
                .collect();
            let mut changed = false;
            for name in stdio {
                changed |= detach_stdio(&mut state, &name);
            }
            let processes = state.running.drain().collect();
            let changed = closing_notification(
                &state,
                changed || before != status_locked(&self.core, &state),
            );
            (processes, changed)
        };
        if let Some(changed) = changed {
            changed();
        }
        processes
    }

    /// Stops processes, which are out of the running list, by the stop rules (docs/spec/sidecars.md#declaration-and-startup).
    /// A persistent service loses its connection and gets no close-owner and no shutdown, so it keeps its sessions
    /// (docs/spec/persistent-services.md#service-transport). The stop of the quit waits until each process ends
    /// and records each process that it waits for; any other stop returns at once, and each process is reaped and its end
    /// written when it exits. With `ended` the stop of the quit returns at once too, and `ended` runs on a thread of its
    /// own after the last of those waits. The answer is what a second quit ends of each process.
    fn stop_processes(
        &self,
        processes: Vec<(String, Process)>,
        quit: bool,
        ended: Option<Box<dyn FnOnce() + Send>>,
    ) -> Vec<QuitTarget> {
        let mut handles = Vec::new();
        let mut targets = Vec::new();
        for (name, process) in processes {
            let state = Arc::clone(&self.core.state);
            let done = Arc::new(AtomicBool::new(false));
            let done_guard = DoneGuard(Arc::clone(&done));
            if process.child.is_none() {
                let handle = crate::routine::spawn_named("sidecar-close", move || {
                    let _done = done_guard;
                    if let Some(persistent) = process.persistent {
                        end_transport(&process.outbox, &persistent.socket, &name);
                    }
                    // The stop ends after the reader handled the end of the connection: it removes the service from the
                    // sampled processes and records host.sidecar.disconnect before it drops its sender.
                    if let Some(read_ended) = process.read_ended {
                        match read_ended.recv() {
                            // The reader sends nothing and drops the sender, which ends this receive.
                            Ok(()) | Err(RecvError) => {}
                        }
                    }
                });
                handles.push(handle);
                continue;
            }
            // Sends the Close signal. When the write thread receives it, it writes the held lines, leaves the blocking
            // loop and closes stdin.
            match process.outbox.try_send(Outgoing::Close) {
                Ok(()) => {}
                Err(TrySendError::Full(close)) => {
                    // The channel is full: a blocking send is tried on a separate thread. This thread does not
                    // block stop().
                    let tx = process.outbox.clone();
                    let close_name = name.clone();
                    crate::routine::spawn_named("sidecar-close-send", move || {
                        if let Err(e) = tx.send(close) {
                            log_error(&format!("sidecar {close_name}"), format!("send close: {e}"));
                        }
                    });
                }
                Err(TrySendError::Disconnected(_)) => {
                    // The channel is closed. The write thread has already ended, so nothing is sent.
                }
            }
            let Process {
                child,
                exit,
                read_ended,
                terminated,
                ..
            } = process;
            let (Some(mut child), Some(exit)) = (child, exit) else {
                continue;
            };
            let pid = child.id();
            terminated.store(true, Ordering::Release);
            let killed = Arc::new(AtomicBool::new(false));
            targets.push(QuitTarget {
                name: name.clone(),
                done,
                pid,
                exit: Arc::clone(&exit),
                killed: Arc::clone(&killed),
            });
            // The stop terminates the process group, so a sidecar that ignores the end of its input ends, and so do the
            // processes that it started in its group.
            match exit.signal_group(|| {
                current().and_then(|platform| platform.terminate_process_group(pid))
            }) {
                Ok(()) => {}
                Err(error) => log_error(&format!("sidecar {name}"), format!("terminate: {error}")),
            }
            if quit {
                crate::application_log::log_info(
                    &format!("sidecar {name}"),
                    format!("the quit waits for the exit of process {pid}"),
                );
            }
            let handle = crate::routine::spawn_named("sidecar-close", move || {
                let _done = done_guard;
                // The exit of the process ends the wait; no time limit ends it.
                let waited = exit.reap(&mut child);
                // The read thread reads the output to its end and judges it; the stop reads that judgment after it.
                if let Some(read_ended) = read_ended {
                    match read_ended.recv() {
                        // The read thread sends nothing and drops the sender when it ends, which ends this receive.
                        Ok(()) | Err(RecvError) => {}
                    }
                }
                // The record of the stop of this process, which the read thread wrote: the report of the end omits an end
                // that the pipe closed after a violation caused (docs/spec/sidecars.md#declaration-and-startup).
                let violated = state
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call
                    // amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner)
                    .stopping
                    .remove(&pid)
                    .is_some_and(|stopping| stopping.violated);
                // The stop ends the process, so the sampler stops reading it here.
                crate::performance::process_remove(pid);
                match waited {
                    Ok(status) => {
                        crate::event_record::emit_host(
                            crate::event_log::Level::Info,
                            "host.sidecar.exit",
                            serde_json::json!({"name": name, "pid": pid, "status": exit_text(status), "stopping": true}),
                        );
                        // The exit by the terminate signal of the stop is the stop itself.
                        let terminated = current()
                            .map(|platform| platform.exited_by_termination(status))
                            // default: without a platform the end is reported, so a failure is not hidden.
                            .unwrap_or(false);
                        // The exit by the force-kill signal of a second quit is the quit itself.
                        let killed = killed.load(Ordering::Acquire);
                        if !status.success() && !terminated && !violated && !killed {
                            log_error(
                                &format!("sidecar {name}"),
                                format!("exited while stopping: {}", exit_text(status)),
                            );
                        }
                    }
                    Err(e) => {
                        // A wait() error. The process has already ended or has already been waited for.
                        log_error(&format!("sidecar {name}"), format!("wait: {e}"));
                    }
                }
            });
            handles.push(handle);
        }
        let join = move || {
            for handle in handles {
                if let Err(e) = handle.join() {
                    log_error("sidecar stop", format!("thread join: {e:?}"));
                }
            }
        };
        match ended {
            Some(ended) => {
                crate::routine::spawn_named("sidecar-quit-stop", move || {
                    join();
                    ended();
                });
            }
            // The quit waits until all threads complete.
            None if quit => join(),
            None => {}
        }
        targets
    }
}

/// What the start of a new persistent service receives first: the endpoint line that it read, or the stop.
enum EndpointRead {
    Line(std::io::Result<String>),
    Stop,
}

/// Reads the endpoint file at `path` and its modification time through one descriptor, so the time is the time of the
/// content that it read (docs/spec/persistent-services.md#endpoint-publisher).
fn read_endpoint_file(path: &Path) -> std::io::Result<(Vec<u8>, std::time::SystemTime)> {
    let mut file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok((bytes, file.metadata()?.modified()?))
}

/// The end of the wait for the endpoint line of a new service.
enum EndpointLine {
    /// The first line that the service printed, empty when its output ended before a byte.
    Line(String),
    /// The stop ended the wait. It ended and reaped the service, and the text is the failure of that cleanup.
    Stopped(Option<String>),
}

/// Reads the first line that a newly started service prints to stdout. The line, the end of the output or the stop ends
/// the wait, and no time limit ends it; the stop ends the process group of the service, which leads its own session, and
/// reaps it (docs/spec/persistent-services.md#service-transport). The error is the failure of the read.
fn service_endpoint_line(
    name: &str,
    child: &mut Child,
    stdout: std::process::ChildStdout,
    stop: &crate::platform::StopSignal,
) -> Result<EndpointLine, String> {
    // At most the line and the stop arrive, so neither send waits.
    let (sender, receiver) = sync_channel(2);
    let reader = sender.clone();
    let reader_name = name.to_string();
    crate::routine::spawn_named("sidecar-read-line", move || {
        let mut line = String::new();
        let read = BufReader::new(stdout).read_line(&mut line).map(|_| line);
        if reader.send(EndpointRead::Line(read)).is_err() {
            crate::application_log::log_info(
                &format!("sidecar {reader_name}"),
                "the service output ended after its start ended",
            );
        }
    });
    let stop_name = name.to_string();
    let watch = stop.watch(move || {
        // The receiver outlives the watch, and the channel has room for the line and the stop, so the send neither waits
        // nor fails while the watch is registered.
        if sender.send(EndpointRead::Stop).is_err() {
            crate::application_log::log_info(
                &format!("sidecar {stop_name}"),
                "the stop arrived after the start ended",
            );
        }
    });
    if watch.is_some() {
        match receiver.recv() {
            Ok(EndpointRead::Line(read)) => {
                return read.map(EndpointLine::Line).map_err(|e| e.to_string());
            }
            Ok(EndpointRead::Stop) => {}
            Err(_) => return Err("the endpoint read ended without a result".to_string()),
        }
    }
    drop(watch);
    let pid = child.id();
    if let Err(error) = current().and_then(|platform| platform.terminate_process_group(pid)) {
        return Ok(EndpointLine::Stopped(Some(format!(
            "ending the service failed: {error}"
        ))));
    }
    if let Err(error) = child.wait() {
        return Ok(EndpointLine::Stopped(Some(format!(
            "reaping the service failed: {error}"
        ))));
    }
    // The exit closed stdout, which also ends the read thread.
    loop {
        match receiver.recv() {
            Ok(EndpointRead::Line(_)) | Err(_) => break,
            Ok(EndpointRead::Stop) => {}
        }
    }
    Ok(EndpointLine::Stopped(None))
}

impl<O: Owner> Core<O> {
    /// Checks the running sidecar and, if there is none, starts and registers it. It is called while holding state and
    /// returns while holding it. The start waits for the process to start and for the connection and authentication of
    /// a persistent service, so it is done with the lock released. Meanwhile requests of other sidecars do not wait,
    /// and requests of the same sidecar wait for that start to end. The second value is whether this call started it.
    /// lost is the revival of a lost persistent connection that runs this start, None for a send or a retain. While the
    /// restart limit stops the sidecar, it starts nothing (docs/spec/persistent-services.md#service-transport). attach connects
    /// only to a live persistent service: it starts no executable, which the error NO_LIVE_SERVICE reports, and neither the
    /// restart limit nor a running plugin operation holds it. Any other start of a persistent service waits for the end of a
    /// running plugin operation.
    fn ensure<'a>(
        core: &'a Arc<Self>,
        mut state: MutexGuard<'a, State<O>>,
        name: &str,
        lost: Option<&Revival>,
        attach: bool,
    ) -> Result<(MutexGuard<'a, State<O>>, bool), String> {
        let mut waited = false;
        loop {
            if state.running.contains_key(name) {
                return Ok((state, false));
            }
            if state.stopped {
                return Err("sidecars are stopped".into());
            }
            if state.operation
                && !attach
                && core
                    .declaration(name)
                    .is_some_and(|(_, persistent)| persistent)
            {
                if !waited {
                    waited = true;
                    crate::application_log::log_info(
                        &format!("sidecar {name}"),
                        "the start waits for the end of the plugin operation",
                    );
                }
                state = core
                    .started
                    .wait(state)
                    // default: a wait that a poisoned lock ends still returns the guard of the sidecar state, which the
                    // start amends; the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            if !state.starting.contains(name) {
                break;
            }
            state = core
                .started
                .wait(state)
                // default: a wait that a poisoned lock ends still returns the guard of the sidecar state, which the
                // start amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
        }
        if !attach && restart_stopped(&state, name) {
            return Err(format!("sidecar {name}: restart limit"));
        }
        state.starting.insert(name.to_string());
        drop(state);
        let started = Self::start(core, name, lost, attach);
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the start amends; the
        // panic hook records the panic.
        let mut state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Started {
            mut process,
            threads,
        } = match started {
            Ok(started) => started,
            Err(error) => {
                state.starting.remove(name);
                core.started.notify_all();
                return Err(error);
            }
        };
        process.plugins = core
            .declarations
            .read()
            // default: a lock that a panicking thread poisoned still holds the sidecar declarations, which are only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .dependents
            .get(name)
            .cloned()
            // default: a sidecar that no plugin lists in dependencies has no plugins whose layout surfaces count as its sessions.
            .unwrap_or_default();
        state.running.insert(name.to_string(), process);
        for thread in threads {
            crate::routine::spawn_named("sidecar-transport", thread);
        }
        // The stop emptied the list of running sidecars without waiting for this start, so a start that ends after the
        // stop takes its own process out of the list again and stops it by the stop rules on this thread
        // (docs/spec/sidecars.md#declaration-and-startup).
        if state.stopped {
            let changed =
                state.running[name].persistent.is_none() && detach_stdio(&mut state, name);
            let changed = closing_notification(&state, changed);
            let process = state
                .running
                .remove(name)
                .expect("the start registered its process under the held lock");
            drop(state);
            if let Some(changed) = changed {
                changed();
            }
            let sidecars = Sidecars {
                core: Arc::clone(core),
            };
            // The stop of the quit waits for each exit, and this thread waits for the exit of its own process.
            sidecars.stop_processes(vec![(name.to_string(), process)], true, None);
            // The start ends after the stop of its own process, so the stop of the exit, which waits for the starts that began
            // before it, returns after that stop (docs/spec/sidecars.md#declaration-and-startup).
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which the start amends; the
            // panic hook records the panic.
            let mut state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.starting.remove(name);
            core.started.notify_all();
            return Err("sidecars are stopped".into());
        }
        state.starting.remove(name);
        core.started.notify_all();
        Ok((state, true))
    }

    /// Starts a sidecar. A persistent declaration attaches to the service, and otherwise it is started as a child
    /// process of the window. The write and read threads are returned so that they are started after the registration.
    /// lost is the revival that runs the start of a persistent service, or None, and attach connects only to a live
    /// persistent service.
    fn start(
        core: &Arc<Self>,
        name: &str,
        lost: Option<&Revival>,
        attach: bool,
    ) -> Result<Started, String> {
        let (program, persistent) = core
            .declaration(name)
            .ok_or_else(|| core.undeclared(name))?;
        // default: a sidecar that did not declare persistent runs for each window.
        if persistent {
            return Self::start_persistent(core, name, &program, lost, attach);
        }
        if attach {
            return Err(NO_LIVE_SERVICE.to_string());
        }
        let mut threads: Vec<Thread> = Vec::new();
        // The file of the declared path is the file of the system (docs/spec/sidecars.md#executable-file).
        let mut command = Command::new(soksak_sok::platform::current()?.program_file(&program));
        // The host has the folder `logs` of its configuration directory, where a sidecar writes its event file
        // (docs/spec/sidecars.md#log).
        command
            .arg("--log-dir")
            .arg(core.config_directory.join("logs"));
        sidecar_environment(
            &mut command,
            &core.config_directory,
            core.environment_base()
                .map_err(|error| format!("sidecar {name}: {error}"))?,
        )
        .map_err(|error| format!("sidecar {name}: {error}"))?;
        let platform = current()?;
        // The sidecar leads a process group of its own, which the host ends when the sidecar exits
        // (docs/spec/sidecars.md#declaration-and-startup).
        platform
            .new_process_group(&mut command)
            .map_err(|e| format!("sidecar {name}: {e}"))?;
        let spawned_at = Instant::now();
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("sidecar {name}: {}: {e}", program.display()))?;
        if let Err(error) = platform.join_process_group(&child) {
            // The join ended the process that it could not place, which the wait reaps.
            if let Err(wait) = child.wait() {
                log_error(&format!("sidecar {name}"), format!("wait: {wait}"));
            }
            return Err(format!("sidecar {name}: {error}"));
        }
        let pid = child.id();
        let outputs = (|| -> Result<_, String> {
            let stdout = child.stdout.take().ok_or("sidecar stdout is missing")?;
            let stderr = child.stderr.take().ok_or("sidecar stderr is missing")?;
            let (stdout, end_stdout) = platform.exit_output(OutputPipe::Stdout(stdout))?;
            let (stderr, end_stderr) = platform.exit_output(OutputPipe::Stderr(stderr))?;
            // The process supplies the transfer images of its image envelopes
            // (docs/spec/native-surfaces.md#image-frames-on-windows).
            let supplier = platform.child_image_supplier(pid)?;
            Ok((stdout, end_stdout, stderr, end_stderr, supplier))
        })();
        let (stdout, end_stdout, stderr, end_stderr, supplier) = match outputs {
            Ok(outputs) => outputs,
            Err(error) => {
                log_failure(&format!("sidecar {name}"), platform.end_process_group(pid));
                if let Err(wait) = child.wait() {
                    log_error(&format!("sidecar {name}"), format!("wait: {wait}"));
                }
                return Err(format!("sidecar {name}: {error}"));
            }
        };
        // The end of the sidecar is the exit of its process, which the operating system reports: the host then ends its
        // process group and the reads of both outputs (docs/spec/sidecars.md#declaration-and-startup).
        let exit_name = name.to_string();
        let exit = Arc::new(ProcessExit::new());
        let process_exit = Arc::clone(&exit);
        crate::routine::spawn_named("sidecar-wait", move || {
            log_failure(
                &format!("sidecar {exit_name}"),
                platform.wait_process_exit(pid),
            );
            log_failure(
                &format!("sidecar {exit_name}"),
                process_exit.end_group(|| platform.end_process_group(pid)),
            );
            end_stdout();
            end_stderr();
        });
        // The host reads the standard error line by line and writes each line as a record (docs/spec/sidecars.md#log).
        let place = name.to_string();
        let stderr_thread = crate::routine::spawn_named("sidecar-stderr", move || {
            write_stderr_records(stderr, &place)
        });
        crate::event_record::emit_host(
            crate::event_log::Level::Info,
            "host.sidecar.start",
            serde_json::json!({"name": name, "pid": child.id()}),
        );
        crate::performance::process_add("sidecar", name, child.id());
        let mut stdin = child.stdin.take().ok_or("sidecar stdin is missing")?;

        // Creates a synchronous channel with capacity 256.
        let (tx, rx) = sync_channel::<Outgoing>(256);

        // The write thread writes the lines of the outbox channel and the held items to stdin in the order that the host
        // accepted them (write_in_order). When the channel ends, it writes the held items that remain before it closes stdin.
        let write_name = name.to_string();
        let state_clone = Arc::clone(&core.state);
        let writing = Arc::new(LineWrite::default());
        let write_writing = Arc::clone(&writing);
        let terminated = Arc::new(AtomicBool::new(false));
        let write_terminated = Arc::clone(&terminated);

        threads.push(Box::new(move || {
            let clock = clock_of(&state_clone);
            // The end of the writer closes stdin when it drops it.
            write_in_order(&state_clone, &write_name, &rx, |line| {
                write_line(
                    &mut stdin,
                    &write_name,
                    line,
                    &write_writing,
                    &write_terminated,
                    &clock,
                )
            });
        }));

        // The read thread reads from stdout and passes events, and handles a failure when the output ends or the
        // protocol is violated.
        let state = Arc::clone(&core.state);
        let sidecar = name.to_string();
        let tx_clone = tx.clone();
        let (read_end, read_ended) = sync_channel::<()>(0);
        let supplier = supplier.map(Arc::new);
        threads.push(Box::new(move || {
            let mut ready = Some(ReadyClock {
                spawned: spawned_at,
                pid,
            });
            let mut reader = BufReader::new(stdout);
            let violation = relay(
                &mut reader,
                &state,
                &sidecar,
                pid,
                supplier.as_ref(),
                &tx_clone,
                &mut ready,
            );
            end_process_queries(&state, &sidecar, pid);
            // The read end is closed so that a process that is still writing is not blocked in a write.
            drop(reader);
            drop(tx_clone);
            fail(&state, &sidecar, pid, violation, stderr_thread);
            // The stop that waits for the judgment of the output receives the end of the channel.
            drop(read_end);
        }));

        Ok(Started {
            process: Process {
                child: Some(child),
                exit: Some(exit),
                outbox: tx,
                writing,
                persistent: None,
                plugins: Vec::new(),
                surfaces: HashSet::new(),
                roots: HashMap::new(),
                closed_surfaces: HashSet::new(),
                grant_surfaces: HashSet::new(),
                read_ended: Some(read_ended),
                terminated,
            },
            threads,
        })
    }

    /// Counts a start failure of the creation path of the persistent service name for the restart limit and returns its
    /// text. lost is the revival that runs the start, or None.
    fn service_start_failure(
        core: &Arc<Self>,
        name: &str,
        lost: Option<&Revival>,
        text: String,
    ) -> String {
        // default: a lock that a panicking thread poisoned still holds the restart-limit records, which the count amends;
        // the panic hook records the panic.
        let mut state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
        count_service_failure(&mut state, name, lost);
        text
    }

    /// Connects to the persistent service name, and starts it when no live service has an endpoint. lost is the revival
    /// that runs it, or None: a revival that finds no live service counts the end of the service process before it
    /// spawns, and the restart limit can stop it there (docs/spec/persistent-services.md#service-transport).
    fn start_persistent(
        core: &Arc<Self>,
        name: &str,
        program: &Path,
        lost: Option<&Revival>,
        attach: bool,
    ) -> Result<Started, String> {
        #[derive(Deserialize)]
        struct Endpoint {
            protocol: u64,
            pid: u32,
            socket: String,
            token: String,
        }

        let config = &core.config_directory;
        let basename = program
            .file_name()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty() && *value != "." && *value != "..")
            .ok_or_else(|| format!("sidecar {name}: executable has no valid basename"))?;
        let service_dir = config.join("services").join(basename);
        current()?
            .create_private_directories(&service_dir)
            .map_err(|e| format!("sidecar {name}: create service directory: {e}"))?;
        current()?
            .secure_service_directory(&service_dir)
            .map_err(|e| format!("sidecar {name}: service directory permissions: {e}"))?;
        let endpoint_path = service_dir.join("endpoint.json");

        let mut child = None;
        let mut spawn_clock = None;
        let endpoint: Endpoint = match read_endpoint_file(&endpoint_path) {
            Ok((bytes, published)) => {
                let endpoint: Endpoint = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("sidecar {name}: invalid endpoint: {e}"))?;
                // The endpoint names the service only while its pid is the process that published it
                // (docs/spec/persistent-services.md#endpoint-publisher).
                if !soksak_sok::platform::current()?
                    .service_process_exists(endpoint.pid, published)?
                {
                    std::fs::remove_file(&endpoint_path)
                        .map_err(|e| format!("sidecar {name}: remove stale endpoint: {e}"))?;
                    // It re-enters the only creation path. A stale endpoint is an explicit crash recovery case and not
                    // a fallback transport.
                    return Self::start_persistent(core, name, program, lost, attach);
                }
                endpoint
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if attach {
                    return Err(NO_LIVE_SERVICE.to_string());
                }
                if lost.is_some() {
                    // default: a lock that a panicking thread poisoned still holds the restart-limit records, which the
                    // count amends; the panic hook records the panic.
                    let mut state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
                    if count_service_failure(&mut state, name, lost) {
                        return Err(RESTART_LIMIT_REASON.to_string());
                    }
                }
                // The service outlives this host, so it writes to its own log file and not to the standard error of the
                // host (docs/spec/hosts.md#application-log). There is no endpoint, so no service writes to that file.
                let service_log = crate::application_log::open_log(
                    &crate::application_log::service_log_path(config, basename),
                )
                .map_err(|error| format!("sidecar {name}: service log: {error}"))?;
                let mut command =
                    Command::new(soksak_sok::platform::current()?.program_file(program));
                sidecar_environment(
                    &mut command,
                    config,
                    core.environment_base()
                        .map_err(|error| format!("sidecar {name}: {error}"))?,
                )
                .map_err(|error| format!("sidecar {name}: {error}"))?;
                command
                    .arg("--service-dir")
                    .arg(&service_dir)
                    .arg("--log-dir")
                    .arg(config.join("logs"))
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::from(service_log));
                // A persistent service belongs to the configuration directory and not to the lifetime of this
                // application process. A new session is started so that the service does not end together with the
                // application when the application terminates abnormally.
                current()?
                    .new_session(&mut command)
                    .map_err(|e| format!("sidecar {name}: new session: {e}"))?;
                let spawned_at = Instant::now();
                let mut spawned = command
                    .spawn()
                    .map_err(|e| format!("sidecar {name}: {}: {e}", program.display()))?;
                let stdout = spawned
                    .stdout
                    .take()
                    .ok_or("persistent service stdout is missing")?;
                let line =
                    match service_endpoint_line(name, &mut spawned, stdout, &core.stop_signal) {
                        Ok(EndpointLine::Line(line)) => line,
                        Ok(EndpointLine::Stopped(None)) => {
                            return Err("sidecars are stopped".to_string());
                        }
                        Ok(EndpointLine::Stopped(Some(error))) => {
                            return Err(format!("sidecars are stopped; sidecar {name}: {error}"));
                        }
                        Err(error) => {
                            return Err(format!("sidecar {name}: service startup: {error}"));
                        }
                    };
                if line.is_empty() {
                    return Err(Self::service_start_failure(
                        core,
                        name,
                        lost,
                        format!("sidecar {name}: service exited before endpoint"),
                    ));
                }
                let endpoint: Endpoint = serde_json::from_str(&line)
                    .map_err(|e| format!("sidecar {name}: service endpoint: {e}"))?;
                spawn_clock = Some(ReadyClock {
                    spawned: spawned_at,
                    pid: endpoint.pid,
                });
                child = Some(spawned);
                endpoint
            }
            Err(error) => {
                return Err(format!("sidecar {name}: read endpoint: {error}"));
            }
        };
        if endpoint.protocol != 1 {
            return Err(format!(
                "sidecar {name}: service protocol {} is not supported",
                endpoint.protocol
            ));
        }
        if endpoint.socket.is_empty() || endpoint.token.is_empty() || endpoint.pid == 0 {
            return Err(format!("sidecar {name}: service endpoint is incomplete"));
        }
        let mut stream = current()?
            .connect_service(&endpoint.socket)
            .map_err(|e| format!("sidecar {name}: connect authenticated service: {e}"))?;
        let hello = serde_json::json!({
            "operation": "hello",
            "protocol": 1,
            "token": endpoint.token.clone(),
            "client": core.config_directory.to_string_lossy(),
        });
        let mut line = crate::json_write::write_json(&hello).map_err(|e| e.to_string())?;
        line.push(b'\n');
        stream
            .write_all(&line)
            .map_err(|e| format!("sidecar {name}: hello: {e}"))?;
        stream
            .flush()
            .map_err(|e| format!("sidecar {name}: hello flush: {e}"))?;
        let response_stream = stream.try_clone().map_err(|e| e.to_string())?;
        let mut response_reader = ReceivedLines::new(response_stream);
        // The hello answer ends by the answer, by the end of the connection, or by the stop, which shuts the connection
        // down; no time limit ends it (docs/spec/persistent-services.md#service-transport).
        let stopped = Arc::new(AtomicBool::new(false));
        let waker = stream.try_clone().map_err(|e| e.to_string())?;
        let stopping = Arc::clone(&stopped);
        let hello_name = name.to_string();
        let watch = core.stop_signal.watch(move || {
            stopping.store(true, Ordering::Release);
            // The read below returns the end of the connection, and the stop is the failure of the start; a connection
            // that ended already has nothing to shut down.
            match waker.shutdown() {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {}
                Err(error) => log_error(
                    &format!("sidecar {hello_name}"),
                    format!("hello stop: {error}"),
                ),
            }
        });
        if watch.is_none() {
            return Err("sidecars are stopped".to_string());
        }
        let mut response = Vec::new();
        let read = response_reader.read_line(MESSAGE_LIMIT, &mut response);
        drop(watch);
        if stopped.load(Ordering::Acquire) {
            return Err("sidecars are stopped".to_string());
        }
        let read = match read {
            Ok((line, None)) => Ok(line),
            Ok((_, Some(_))) => Err("the hello answer came with a transfer image".to_string()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = &read {
            log_error(&format!("sidecar {name}"), format!("hello read: {error}"));
        }
        if !matches!(read, Ok(MessageLine::Complete)) {
            return Err(Self::service_start_failure(
                core,
                name,
                lost,
                format!("sidecar {name}: the service connection ended before the hello answer"),
            ));
        }
        let response: serde_json::Value = serde_json::from_slice(&response)
            .map_err(|e| format!("sidecar {name}: hello response: {e}"))?;
        if response.get("operation").and_then(|v| v.as_str()) != Some("hello") {
            return Err(format!(
                "sidecar {name}: authentication handshake failed: invalid hello response"
            ));
        }
        if response.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            let reason = response
                .get("error")
                .and_then(|v| v.as_str())
                // default: when the sidecar error has no text, the same failure is reported with a generic text.
                .unwrap_or("invalid hello response");
            return Err(format!(
                "sidecar {name}: authentication handshake failed: {reason}"
            ));
        }
        if response.get("protocol").and_then(|v| v.as_u64()) != Some(1) {
            return Err(format!(
                "sidecar {name}: service protocol mismatch in hello response"
            ));
        }
        // A service that sends no version is of an earlier version (docs/spec/persistent-services.md#updates).
        let version = response
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        // A connection whose hello version differs from installed.json writes the event host.sidecar.outdated, and a service that
        // sends no version differs too (docs/spec/persistent-services.md#updates). The start runs without the state lock.
        if let Some(installed) = core.installed(name)
            && version.as_deref() != Some(installed.as_str())
        {
            crate::event_record::emit_host(
                crate::event_log::Level::Warn,
                "host.sidecar.outdated",
                serde_json::json!({"name": name, "running": version, "installed": installed}),
            );
        }

        // The service supplies the transfer images of its image envelopes
        // (docs/spec/native-surfaces.md#image-frames-on-windows).
        let reader_supplier = stream
            .image_supplier()
            .map_err(|e| format!("sidecar {name}: {e}"))?
            .map(Arc::new);
        let reader_lines = response_reader;
        let (tx, rx) = sync_channel::<Outgoing>(256);
        let mut threads: Vec<Thread> = Vec::new();
        let close_waiters: ReplyWaiters = Arc::new(Mutex::new(HashMap::new()));
        let shutdown_waiters: ReplyWaiters = Arc::new(Mutex::new(HashMap::new()));
        let retain_waiters: RetainWaiters = Arc::new(Mutex::new(HashMap::new()));
        let sessions_waiters: SessionsWaiters = Arc::new(Mutex::new(HashMap::new()));
        let connected = Arc::new(AtomicBool::new(true));
        let write_name = name.to_string();
        let write_state = Arc::clone(&core.state);
        let writing = Arc::new(LineWrite::default());
        let write_writing = Arc::clone(&writing);
        let socket: PersistentSocket = Arc::new(Mutex::new(
            stream
                .try_clone()
                .map_err(|e| format!("sidecar {name}: {e}"))?,
        ));
        let writer = stream;
        let writer_connected = Arc::clone(&connected);
        threads.push(Box::new(move || {
            struct ConnectionGuard(Arc<AtomicBool>);
            impl Drop for ConnectionGuard {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::Release);
                }
            }
            let _connection_guard = ConnectionGuard(writer_connected);
            let mut writer = writer;
            let clock = clock_of(&write_state);
            let end = write_in_order(&write_state, &write_name, &rx, |line| {
                write_socket_line(&mut *writer, &write_name, line, &write_writing, &clock)
            });
            if let WriterEnd::Ended { written, waiting } = end {
                if !written {
                    log_error(
                        &format!("sidecar {write_name}"),
                        if waiting {
                            "the pending lines were not written before disconnect"
                        } else {
                            "the pending lines were not written before close"
                        },
                    );
                }
                shut_down_writer(&write_name, &mut *writer);
            }
        }));

        let state = Arc::clone(&core.state);
        let reader_core = Arc::clone(core);
        let sidecar = name.to_string();
        let waiters = Arc::clone(&close_waiters);
        let shutdown_waiters_for_reader = Arc::clone(&shutdown_waiters);
        let retain_waiters_for_reader = Arc::clone(&retain_waiters);
        let sessions_waiters_for_reader = Arc::clone(&sessions_waiters);
        let answers_for_reader = Arc::clone(&core.answers);
        let tx_clone = tx.clone();
        let reader_service_pid = endpoint.pid;
        let mut reader_ready = spawn_clock;
        let reader_connected = Arc::clone(&connected);
        // The reader drops this sender after it handled the end of the connection, which ends the wait of the stop.
        let (read_end, read_ended) = sync_channel::<()>(0);
        threads.push(Box::new(move || {
            struct ConnectionGuard(Arc<AtomicBool>);
            impl Drop for ConnectionGuard {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::Release);
                }
            }
            let _connection_guard = ConnectionGuard(Arc::clone(&reader_connected));
            let mut reader = reader_lines;
            // None when the connection ends, and the reason when the service violates the protocol.
            // (docs/spec/persistent-services.md#service-transport).
            // How the connection ended when no protocol violation ended it (docs/spec/events.json, host.sidecar.disconnect).
            let mut end = String::from("eof");
            let violation = (|| -> Option<String> {
                let mut line = Vec::new();
                loop {
                    let image = match reader.read_line(MESSAGE_LIMIT, &mut line) {
                        Ok((MessageLine::Complete, image)) => {
                            record_ready(&mut reader_ready, &sidecar);
                            image
                        }
                        Ok((MessageLine::End, _)) => return None,
                        Ok((MessageLine::Unfinished(bytes), _)) => {
                            log_unfinished_line(&sidecar, bytes);
                            end = String::from("unfinished line");
                            return None;
                        }
                        Ok((MessageLine::TooLong, _)) => {
                            return Some(format!("message exceeds {MESSAGE_LIMIT} bytes"));
                        }
                        // A line with more than one transfer image violates the transport (docs/spec/native-surfaces.md).
                        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                            return Some(error.to_string());
                        }
                        Err(error) => {
                            log_error(
                                &format!("sidecar {sidecar}"),
                                format!("persistent read: {error}"),
                            );
                            end = format!("read error: {error}");
                            return None;
                        }
                    };
                    // A transfer image that no image envelope takes is closed with the error of its line.
                    let mut image = UnclaimedImage {
                        sidecar: &sidecar,
                        image,
                    };
                    // The handling of the line is one wake of the routine `service-messages`, which also counts as the routine of
                    // its kind; a line that violates the protocol has no kind (docs/spec/performance-trace.md).
                    let mut wake = crate::routine::Wake::start("service-messages", line.len());
                    let members = match decode_members(&line) {
                        Ok(members) => members,
                        Err(error) => return Some(format!("invalid message: {error}")),
                    };
                    let operation = match members
                        .get("operation")
                        .map(|raw| serde_json::from_str::<String>(raw.get()))
                    {
                        None => None,
                        Some(Ok(operation)) => Some(operation),
                        Some(Err(_)) => {
                            return Some("invalid message: operation: not a string".to_string());
                        }
                    };
                    if let Some(
                        operation @ ("retained" | "closed-owner" | "shutdown" | "sessions"),
                    ) = operation.as_deref()
                    {
                        let reply = match reply_of(operation, &members) {
                            Ok(reply) => reply,
                            Err(reason) => return Some(reason),
                        };
                        let request = reply.request;
                        match operation {
                            "retained" => {
                                if let Some(sender) = retain_waiters_for_reader
                                    .lock()
                                    // default: a lock that a panicking thread poisoned still holds the waiters of the
                                    // retain replies, which the reader amends; the panic hook records the panic.
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .remove(&request)
                                {
                                    let result = match reply.result {
                                        Ok(()) => Ok(reply.closed),
                                        Err(error) => Err(error),
                                    };
                                    if let Err(std::sync::mpsc::SendError(result)) =
                                        sender.send(result)
                                    {
                                        late_reply(&sidecar, "retain", result.map(|_| ()));
                                    }
                                }
                            }
                            "sessions" => {
                                // A reply whose sessions are invalid fails its query; the connection stays for the others.
                                let result = match reply.result {
                                    Ok(()) => owned_sessions(&members),
                                    Err(error) => Err(error),
                                };
                                if let Some(sender) = sessions_waiters_for_reader
                                    .lock()
                                    // default: a lock that a panicking thread poisoned still holds the waiters of the sessions
                                    // replies, which the reader amends; the panic hook records the panic.
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .remove(&request)
                                    && let Err(std::sync::mpsc::SendError(result)) =
                                        sender.send(result)
                                {
                                    late_reply(&sidecar, "sessions", result.map(|_| ()));
                                }
                            }
                            "closed-owner" => {
                                if let Some(sender) = waiters
                                    .lock()
                                    // default: a lock that a panicking thread poisoned still holds the waiters of
                                    // the close-owner replies, which the reader amends; the panic hook records the
                                    // panic.
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .remove(&request)
                                    && let Err(std::sync::mpsc::SendError(result)) =
                                        sender.send(reply.result)
                                {
                                    late_reply(&sidecar, "close-owner", result);
                                }
                            }
                            _ => {
                                if let Some(sender) = shutdown_waiters_for_reader
                                    .lock()
                                    // default: a lock that a panicking thread poisoned still holds the waiters of the
                                    // shutdown replies, which the reader amends; the panic hook records the panic.
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .remove(&request)
                                    && let Err(std::sync::mpsc::SendError(result)) =
                                        sender.send(reply.result)
                                {
                                    late_reply(&sidecar, "shutdown", result);
                                }
                            }
                        }
                        wake.count_as("service-messages.reply");
                        continue;
                    }
                    match process_answer(&state, &sidecar, reader_service_pid, &members) {
                        Ok(true) => {
                            wake.count_as("service-messages.process");
                            continue;
                        }
                        Ok(false) => {}
                        Err(violation) => return Some(violation),
                    }
                    match close_answer(&state, &sidecar, reader_service_pid, &members) {
                        Ok(true) => {
                            wake.count_as("service-messages.closed");
                            continue;
                        }
                        Ok(false) => {}
                        Err(violation) => return Some(violation),
                    }
                    let event = match event_of(&members) {
                        Ok(event) => event,
                        Err(violation) => return Some(violation),
                    };
                    let body = MessageBody::read(event.body.get());
                    if body.image.is_some()
                        && let Some(received) = image.image.take()
                    {
                        body.give_transfer_image(received);
                    }
                    if body.image.is_some()
                        && let Some(supplier) = &reader_supplier
                    {
                        body.give_image_supplier(Arc::clone(supplier));
                    }
                    record_reply(&state, &sidecar, &event, &body);
                    let (owner, pending) = {
                        // default: a lock that a panicking thread poisoned still holds the owner record, which is only
                        // read; the panic hook records the panic.
                        let state = state.lock().unwrap_or_else(PoisonError::into_inner);
                        (
                            state.owners.get(&event.surface).cloned(),
                            close_pending(&state, &sidecar, None, &event.surface),
                        )
                    };
                    if let Some(owner) = owner {
                        let response_sender = ReadThreadResponseSender {
                            sidecar_name: sidecar.clone(),
                            tx: tx_clone.clone(),
                            state: Arc::clone(&state),
                        };
                        if receive_sidecar_message(
                            || {
                                trace_message(
                                    "sidecar.receive",
                                    &sidecar,
                                    &event.surface,
                                    &event.body,
                                )
                            },
                            || {
                                try_handle_image_envelope(
                                    &owner,
                                    &sidecar,
                                    &event.surface,
                                    &body,
                                    &response_sender,
                                )
                            },
                        ) {
                            close_unpresented(&sidecar, &event.surface, &body);
                            wake.count_as("service-messages.image");
                            continue;
                        }
                        if !event.cids.is_empty() {
                            resolve_answer(
                                &answers_for_reader,
                                &sidecar,
                                &event.surface,
                                &event.cids,
                                &event.body,
                            );
                        }
                        close_unpresented(&sidecar, &event.surface, &body);
                        owner.deliver(Message {
                            sidecar: sidecar.clone(),
                            surface: event.surface,
                            body: event.body,
                            cids: event.cids,
                        });
                        wake.count_as("service-messages.message");
                    } else {
                        let response_sender = ReadThreadResponseSender {
                            sidecar_name: sidecar.clone(),
                            tx: tx_clone.clone(),
                            state: Arc::clone(&state),
                        };
                        drop_message(
                            &response_sender,
                            &sidecar,
                            &event.surface,
                            event.body.get(),
                            pending,
                        );
                        close_unpresented(&sidecar, &event.surface, &body);
                        wake.count_as("service-messages.dropped");
                    }
                }
            })();
            // A violation ends the connection as a violation, whatever the reader saw.
            let end = if violation.is_some() {
                String::from("violation")
            } else {
                end
            };
            let was_current;
            let stopping;
            let waiting;
            let stop;
            let owned;
            let changed;
            let mut stopped_requests = Vec::new();
            {
                // default: a lock that a panicking thread poisoned still holds the state of the sidecars, which the disconnect updates in
                // full; the panic hook records the panic.
                let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
                stopping = state.stopped;
                // The requests that wait for this connection when it ends (docs/spec/diagnostics.md, host.sidecar.disconnect).
                waiting = state.requests.waiting(&sidecar);
                if stopping {
                    stopped_requests = state.requests.failed(&sidecar);
                }
                // A connection that ends for a protocol violation while the host is not stopping is a failure of the
                // service, which the restart limit counts here; the service keeps running
                // (docs/spec/persistent-services.md#service-transport).
                stop = violation.is_some() && !stopping && count_failure(&mut state, &sidecar);
                (was_current, owned, changed) = persistent_connection_ended(
                    &reader_core,
                    &mut state,
                    &sidecar,
                    &reader_connected,
                    violation.is_some(),
                );
            }
            if let Some(changed) = changed {
                changed();
            }
            record_stopped_requests(&sidecar, stopped_requests);
            crate::event_record::emit_host(
                crate::event_log::Level::Info,
                "host.sidecar.disconnect",
                disconnect_fields(
                    &sidecar,
                    reader_service_pid,
                    stopping,
                    // default: a disconnect without a violation records an empty violation text.
                    &violation.clone().unwrap_or_default(),
                    &end,
                    waiting,
                ),
            );
            crate::performance::process_remove(reader_service_pid);
            end_process_queries(&state, &sidecar, reader_service_pid);
            // The service is out of the sampled processes and its disconnect is recorded, so the stop that waits ends.
            drop(read_end);
            let close_error =
                Err("persistent service disconnected before close-owner ack".to_string());
            let error = Err("persistent service disconnected before shutdown ack".to_string());
            // The flag is cleared under the waiter locks: a request registers its waiter under one of these locks only
            // while the flag is set, so every registered waiter is failed here.
            let mut close_waiters = waiters
                .lock()
                // default: a lock that a panicking thread poisoned still holds the waiters of the close-owner replies,
                // which the reader amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            let mut shutdown_waiters = shutdown_waiters_for_reader
                .lock()
                // default: a lock that a panicking thread poisoned still holds the waiters of the shutdown replies,
                // which the reader amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            let mut retain_waiters = retain_waiters_for_reader
                .lock()
                // default: a lock that a panicking thread poisoned still holds the waiters of the retain replies, which
                // the reader amends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            reader_connected.store(false, Ordering::Release);
            // A retain ends by its answer or by the end of its connection (docs/spec/persistent-services.md#service-transport).
            for (_, sender) in retain_waiters.drain() {
                if sender.send(Err(CONNECTION_ENDED.to_string())).is_err() {
                    crate::application_log::log_info(
                        &format!("sidecar {sidecar}"),
                        "the retain failure arrived after its request ended",
                    );
                }
            }
            drop(retain_waiters);
            let mut sessions_waiters = sessions_waiters_for_reader
                .lock()
                // default: a lock that a panicking thread poisoned still holds the waiters of the sessions replies, which
                // the reader ends; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            {
                let mut answers = answers_for_reader
                    .lock()
                    // default: a lock that a panicking thread poisoned still holds the answered requests, which the reader ends;
                    // the panic hook records the panic.
                    .unwrap_or_else(PoisonError::into_inner);
                let keys: Vec<(String, String)> = answers
                    .keys()
                    .filter(|(name, _)| *name == sidecar)
                    .cloned()
                    .collect();
                for key in keys {
                    // default: each key was read from this map under the same lock, so its removal finds its answers.
                    for entry in answers.remove(&key).unwrap_or_default() {
                        if entry
                            .sender
                            .send(Err(CONNECTION_ENDED.to_string()))
                            .is_err()
                        {
                            crate::application_log::log_info(
                                &format!("sidecar {sidecar}"),
                                "the sidecarSend failure arrived after its request ended",
                            );
                        }
                    }
                }
            }
            for (_, sender) in sessions_waiters.drain() {
                if sender.send(Err(CONNECTION_ENDED.to_string())).is_err() {
                    crate::application_log::log_info(
                        &format!("sidecar {sidecar}"),
                        "the sessions failure arrived after its request ended",
                    );
                }
            }
            drop(sessions_waiters);
            for (_, sender) in close_waiters.drain() {
                if sender.send(close_error.clone()).is_err() {
                    crate::application_log::log_info(
                        &format!("sidecar {sidecar}"),
                        "the close-owner failure arrived after its request ended",
                    );
                }
            }
            for (_, sender) in shutdown_waiters.drain() {
                if sender.send(error.clone()).is_err() {
                    crate::application_log::log_info(
                        &format!("sidecar {sidecar}"),
                        "the shutdown failure arrived after its request ended",
                    );
                }
            }
            if let Some(reason) = violation {
                // The service violated the protocol. The same message would end the next connection too, so it does not
                // connect again at once, and the next send connects again through the creation path
                // (docs/spec/persistent-services.md#service-transport).
                log_error(&format!("sidecar {sidecar}"), format!("failed: {reason}"));
                if stop {
                    report_restart_limit(&sidecar);
                }
                fail_requests(&state, &sidecar, &reason);
                for (surface, owner) in owned {
                    owner.deliver_failure(Failure {
                        sidecar: sidecar.clone(),
                        surface,
                        reason: reason.clone(),
                    });
                }
                return;
            }
            // The connection was lost. It connects again at once without waiting for the next send: if the service is
            // alive it attaches again, and if it died the cleanup of the stale endpoint in start_persistent spawns it
            // again (V5-106).
            if was_current {
                fail_requests(&state, &sidecar, "connection lost");
                revive_persistent(
                    &reader_core,
                    &sidecar,
                    &format!("end: {end}, waiting: {waiting}"),
                );
            }
        }));
        crate::event_record::emit_host(
            crate::event_log::Level::Info,
            "host.sidecar.connect",
            serde_json::json!({"name": name, "pid": endpoint.pid, "spawned": child.is_some()}),
        );
        crate::performance::process_add("sidecar", name, endpoint.pid);
        // The termination of the application must not wait for the bootstrap child or kill it.
        drop(child);
        Ok(Started {
            process: Process {
                child: None,
                exit: None,
                outbox: tx,
                writing,
                plugins: Vec::new(),
                surfaces: HashSet::new(),
                roots: HashMap::new(),
                closed_surfaces: HashSet::new(),
                grant_surfaces: HashSet::new(),
                read_ended: Some(read_ended),
                terminated: Arc::default(),
                persistent: Some(PersistentConnection {
                    version,
                    close_waiters,
                    retain_waiters,
                    sessions_waiters,
                    shutdown_waiters,
                    owner_closed: Arc::new(Mutex::new(false)),
                    connected,
                    socket,
                    service_pid: endpoint.pid,
                }),
            },
            threads,
        })
    }
}

/// Waits until the process of the service that `replace` closed has ended, so the installed service starts after it
/// (docs/spec/persistent-services.md#updates). No time limit ends the wait; a stop of the sidecars ends it and fails the
/// replacement: the error line names the sidecar, and the sidecar stays outdated.
fn await_replaced_service<O: Owner>(core: &Arc<Core<O>>, name: &str) {
    let replaced = {
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the panic
        // hook records the panic.
        let state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.replacing.get(name).map(|replaced| replaced.pid)
    };
    let Some(pid) = replaced else {
        return;
    };
    let failure = match current()
        .and_then(|platform| platform.wait_service_process_end(pid, &core.stop_signal))
    {
        Ok(true) => return,
        Ok(false) => "sidecars are stopped".to_string(),
        Err(error) => error,
    };
    log_error(&format!("sidecar {name}"), format!("replace: {failure}"));
    core.state
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .replacing
        .remove(name);
}

/// Ends the replacement of the service of a sidecar that is not declared: it starts no executable, tells the surfaces
/// that sent to the sidecar the error of a send to it, and returns true (docs/spec/persistent-services.md#updates). It
/// returns false for any other loss.
fn end_undeclared_replacement<O: Owner>(core: &Arc<Core<O>>, name: &str) -> bool {
    let replaced = {
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
        // panic hook records the panic.
        let mut state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state
            .replacing
            .get(name)
            .is_some_and(|replaced| replaced.installed.is_none())
        {
            return false;
        }
        let replaced = state.replacing.remove(name);
        publish_status(&state);
        replaced
    };
    let running = replaced
        .and_then(|replaced| replaced.running)
        .unwrap_or_else(|| "none".to_string()); // default: a service that sent no version has none to name
    crate::application_log::log_info(
        &format!("sidecar {name}"),
        format!("service {running} ended; the sidecar is not declared"),
    );
    notify_connection(core, name, Err(core.undeclared(name)));
    let changed = core
        .state
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .closing_changed
        .clone();
    if let Some(changed) = changed {
        changed();
    }
    true
}

/// Connects a lost persistent connection again and notifies the owning surfaces of the result (V5-106). It does nothing
/// when another path already started it again or the channel is terminating. It tries once for one connection loss: a
/// failure is reported as a notification, and the next send passes through the same path again. However, the first
/// attempt in which the connection is refused is evidence that the endpoint no longer listens (the socket is dead even
/// when a recycled pid passes kill(pid, 0)). Only in a restart that has a connection loss record, it discards the
/// endpoint and tries once more. The contract of the send path is unchanged: the live-unreachable report of a cold send
/// does not replace the endpoint.
fn revive_persistent<O: Owner>(core: &Arc<Core<O>>, name: &str, loss: &str) {
    await_replaced_service(core, name);
    if end_undeclared_replacement(core, name) {
        return;
    }
    // One disconnect counts at most one failure of the restart limit, whichever attempt below finds it.
    let lost = Revival::default();
    let mut outcome = revive_attempt(core, name, &lost);
    if let Err(reason) = &outcome
        && refused_connect(reason, name)
    {
        let program = core.declaration(name).map(|(program, _)| program);
        let endpoint = program
            .as_deref()
            .and_then(|program| program.file_name())
            .and_then(|value| value.to_str())
            .map(|basename| {
                core.config_directory
                    .join("services")
                    .join(basename)
                    .join("endpoint.json")
            });
        if let Some(endpoint) = endpoint
            && let Err(error) = std::fs::remove_file(&endpoint)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log_error(
                &format!("sidecar {name}"),
                format!("remove refused endpoint: {error}"),
            );
        }
        outcome = revive_attempt(core, name, &lost);
    }
    let replaced = core
        .state
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .replacing
        .remove(name);
    // No revival ran: another path started the sidecar again and announced it, the restart limit stops the sidecar, or
    // the sidecars stopped. That path wrote the connection notice, or none is due, so this one writes none.
    if matches!(outcome, Ok(false)) {
        return;
    }
    match (&outcome, replaced) {
        (Ok(true), Some(replaced)) => {
            // The replacement closed the connection on purpose and the installed service started: an expected state.
            let running = replaced.running.as_deref().unwrap_or("none"); // default: a service that sent no version has none to name
            crate::application_log::log_info(
                &format!("sidecar {name}"),
                format!(
                    "service {running} replaced by {}",
                    // A plugin operation that ended the service declared another version after the end, so the log names
                    // the version that the reconnection started.
                    // default: a replacement of an undeclared sidecar ends in end_undeclared_replacement and starts nothing.
                    core.installed(name).as_deref().unwrap_or("none")
                ),
            );
            let state = core
                .state
                .lock()
                // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read;
                // the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner);
            publish_status(&state);
            let changed = state.closing_changed.clone();
            drop(state);
            if let Some(changed) = changed {
                changed();
            }
        }
        _ => {
            if let Some((place, text)) = connection_loss_report(name, &outcome, loss) {
                log_error(&place, text);
            }
        }
    }
    notify_connection(core, name, outcome.map(|_| ()));
}

/// The window that the id of a service surface, `service/<window>/<plugin>`, names, and None for any other surface
/// (docs/spec/plugins.md#services).
fn service_window(surface: &str) -> Option<&str> {
    let mut parts = surface.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("service"), Some(window), Some(plugin), None)
            if !window.is_empty() && !plugin.is_empty() =>
        {
            Some(window)
        }
        _ => None,
    }
}

/// Removes the layout owners that the layout does not list. A service surface of an open window is in no layout and keeps
/// its records, and the recorded roots of a service surface whose window is not open are removed
/// (docs/spec/plugins.md#services).
fn retain_layout_owners<O>(
    core: &Core<O>,
    state: &mut State<O>,
    listed: &HashMap<&str, &str>,
    services: &HashSet<String>,
) -> Option<ClosingChanged> {
    let before = status_locked(core, state);
    state.layout = Some(
        listed
            .iter()
            .map(|(surface, plugin)| (surface.to_string(), plugin.to_string()))
            .collect(),
    );
    let stale: Vec<String> = state
        .roots
        .keys()
        .filter(|surface| !listed.contains_key(surface.as_str()) && !services.contains(*surface))
        .cloned()
        .collect();
    for surface in stale {
        state.roots.remove(&surface);
        state.owners.remove(&surface);
        state.persistent_surfaces.remove(&surface);
    }
    state
        .owners
        .retain(|surface, _| listed.contains_key(surface.as_str()) || services.contains(surface));
    for roots in state.service_roots.values_mut() {
        roots.retain(|surface, _| services.contains(surface));
    }
    state.service_roots.retain(|_, roots| !roots.is_empty());
    closing_notification(state, before != status_locked(core, state))
}

/// Retires a connection independently of socket I/O while the caller holds the state lock.
fn persistent_connection_ended<O: Owner>(
    core: &Core<O>,
    state: &mut State<O>,
    sidecar: &str,
    connected: &Arc<AtomicBool>,
    violated: bool,
) -> (bool, Vec<(String, O)>, Option<ClosingChanged>) {
    let mut was_current = false;
    let mut owned = Vec::new();
    let before = status_locked(core, state);
    let is_current = state
        .running
        .get(sidecar)
        .and_then(|process| process.persistent.as_ref())
        .is_some_and(|connection| Arc::ptr_eq(&connection.connected, connected));
    if is_current {
        if let Some(process) = state.running.remove(sidecar)
            && violated
        {
            owned = process
                .surfaces
                .iter()
                .filter_map(|surface| {
                    state
                        .owners
                        .get(surface)
                        .map(|owner| (surface.clone(), owner.clone()))
                })
                .collect();
        }
        state.unannounced_loss.insert(sidecar.to_string());
        forget_closing(state, sidecar);
        was_current = true;
    } else if state.stopped {
        // This connection was removed from the running list by stop. A close that was not answered is
        // finished by the service itself.
        forget_closing(state, sidecar);
    }
    let changed = closing_notification(state, before != status_locked(core, state));
    (was_current, owned, changed)
}

/// The fields of the host.sidecar.disconnect record of the end of a persistent service connection (docs/spec/events.json).
pub fn disconnect_fields(
    name: &str,
    pid: u32,
    stopping: bool,
    violation: &str,
    end: &str,
    waiting: usize,
) -> Value {
    json!({"name": name, "pid": pid, "stopping": stopping, "violation": violation, "end": end, "waiting": waiting})
}

/// The error line of a lost connection to a persistent service: the place and the text, or `None` when another path
/// had already reconnected and wrote it (docs/spec/diagnostics.md).
pub fn connection_loss_report(
    name: &str,
    outcome: &Result<bool, String>,
    loss: &str,
) -> Option<(String, String)> {
    let place = format!("sidecar {name}");
    match outcome {
        Ok(true) => Some((place, format!("connection lost; restarted ({loss})"))),
        Ok(false) => None,
        Err(reason) => Some((
            place,
            format!("connection lost; restart failed: {reason} ({loss})"),
        )),
    }
}

/// One restart of the disconnect lost. It is Ok(false) when another path already started it again or the restart limit
/// stops the sidecar, and Err when the start failed.
fn revive_attempt<O: Owner>(
    core: &Arc<Core<O>>,
    name: &str,
    lost: &Revival,
) -> Result<bool, String> {
    // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the panic
    // hook records the panic.
    let state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
    if state.stopped || state.running.contains_key(name) || restart_stopped(&state, name) {
        return Ok(false);
    }
    let (mut state, started) = Core::ensure(core, state, name, Some(lost), false)?;
    Ok(started && state.unannounced_loss.remove(name))
}

/// Whether it is the connection failure text of start_persistent. The text is built from the connect_service error of
/// this file.
fn refused_connect(reason: &str, name: &str) -> bool {
    reason.starts_with(&format!("sidecar {name}: connect authenticated service:"))
}

/// Notifies the surfaces that sent to the persistent sidecar name of its connection that was established again
/// (V5-106); a surface that sent only to other sidecars receives nothing
/// (docs/spec/persistent-services.md#service-transport). The window sends the image configure of that sidecar again
/// ([Owner::sidecar_reconnected]), and the surface receives the connection event and opens its session again. If the
/// start failed, it announces the connection loss and its reason.
fn notify_connection<O: Owner>(core: &Arc<Core<O>>, name: &str, outcome: Result<(), String>) {
    let surfaces: Vec<(String, O)> = {
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the panic
        // hook records the panic.
        let state = core.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .persistent_surfaces
            .iter()
            .filter(|(_, sidecars)| sidecars.contains(name))
            .filter_map(|(surface, _)| {
                state
                    .owners
                    .get(surface)
                    .map(|owner| (surface.clone(), owner.clone()))
            })
            .collect()
    };
    let body = match connection_notice(&outcome) {
        Ok(body) => body,
        Err(error) => {
            log_error(
                &format!("sidecar {name}"),
                format!("connection notice serialization: {error}"),
            );
            return;
        }
    };
    let mut reconfigured: Vec<String> = Vec::new();
    for (surface, owner) in surfaces {
        if outcome.is_ok() && !reconfigured.contains(&owner.key()) {
            reconfigured.push(owner.key());
            owner.sidecar_reconnected(name);
        }
        owner.deliver(Message {
            sidecar: name.to_string(),
            surface,
            body: body.clone(),
            cids: Vec::new(),
        });
    }
}

/// The sidecar-message body of a persistent connection: connected, or not connected with the reason of the failure.
fn connection_notice(outcome: &Result<(), String>) -> Result<Box<RawValue>, serde_json::Error> {
    let value = match outcome {
        Ok(()) => serde_json::json!({"event": "connection", "connected": true}),
        Err(reason) => {
            serde_json::json!({"event": "connection", "connected": false, "reason": reason})
        }
    };
    RawValue::from_string(value.to_string())
}

/// One answer of a persistent connection (closed-owner, shutdown, retained).
struct Reply {
    request: String,
    result: Result<(), String>,
    closed: usize,
}

/// Reads the owned sessions of a `sessions` answer whose `ok` is true. A member that is invalid fails the query with its reason.
fn owned_sessions(members: &Members<'_>) -> Result<Vec<OwnedSession>, String> {
    let raw = members
        .get("sessions")
        .ok_or_else(|| "invalid message: sessions is missing".to_string())?;
    let entries: Vec<Value> = serde_json::from_str(raw.get())
        .map_err(|_| "invalid message: sessions is not an array".to_string())?;
    entries
        .iter()
        .map(|entry| {
            OwnedSession::from_value(entry).map_err(|error| format!("invalid message: {error}"))
        })
        .collect()
}

/// Checks the field types of an answer. If a type is wrong, it returns the reason to end the connection.
/// (docs/spec/persistent-services.md#service-transport).
fn reply_of(operation: &str, members: &Members<'_>) -> Result<Reply, String> {
    let text = |name: &str| {
        members
            .get(name)
            .map(|raw| serde_json::from_str::<String>(raw.get()))
    };
    let request = match text("request") {
        Some(Ok(request)) if !request.is_empty() => request,
        _ => {
            return Err(format!(
                "invalid message: {operation} request is not a non-empty string"
            ));
        }
    };
    let ok = match members
        .get("ok")
        .map(|raw| serde_json::from_str::<bool>(raw.get()))
    {
        Some(Ok(ok)) => ok,
        _ => return Err(format!("invalid message: {operation} ok is not a boolean")),
    };
    let reason = match text("error") {
        None => None,
        Some(Ok(reason)) => Some(reason),
        Some(Err(_)) => {
            return Err(format!(
                "invalid message: {operation} error is not a string"
            ));
        }
    };
    let closed = if operation == "retained" && ok {
        match members
            .get("closed")
            // default: a closed that is missing or not a count is the violation below.
            .and_then(|raw| serde_json::from_str::<u64>(raw.get()).ok())
        {
            Some(closed) => closed as usize,
            None => return Err("invalid message: retained closed is not a count".to_string()),
        }
    } else {
        0
    };
    let result = if ok {
        Ok(())
    } else {
        // default: when the service error has no text, the same failure is reported with the name of the operation.
        Err(reason.unwrap_or_else(|| format!("{operation} failed")))
    };
    Ok(Reply {
        request,
        result,
        closed,
    })
}

/// Passes the messages of the standard output to the owning window. It returns None when the output ends, and the
/// reason when the protocol is violated or the read fails. A line that exceeds MESSAGE_LIMIT bytes before its line feed
/// is not buffered any further and fails (docs/spec/sidecars.md#failure).
fn relay<O: Owner>(
    reader: &mut impl BufRead,
    state: &Arc<Mutex<State<O>>>,
    sidecar: &str,
    pid: u32,
    supplier: Option<&Arc<ImageSupplier>>,
    tx: &SyncSender<Outgoing>,
    ready: &mut Option<ReadyClock>,
) -> Option<String> {
    let mut line = Vec::new();
    loop {
        match read_message_line(reader, MESSAGE_LIMIT, &mut line) {
            Ok(MessageLine::Complete) => {}
            Ok(MessageLine::End) => return None,
            Ok(MessageLine::Unfinished(bytes)) => {
                log_unfinished_line(sidecar, bytes);
                return None;
            }
            Ok(MessageLine::TooLong) => {
                return Some(format!("message exceeds {MESSAGE_LIMIT} bytes"));
            }
            Err(error) => return Some(format!("read: {error}")),
        }
        record_ready(ready, sidecar);
        let members = match decode_members(&line) {
            Ok(members) => members,
            Err(error) => return Some(format!("invalid message: {error}")),
        };
        match process_answer(state, sidecar, pid, &members) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(violation) => return Some(violation),
        }
        match close_answer(state, sidecar, pid, &members) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(violation) => return Some(violation),
        }
        let event = match event_of(&members) {
            Ok(event) => event,
            Err(violation) => return Some(violation),
        };
        let body = MessageBody::read(event.body.get());
        if body.image.is_some()
            && let Some(supplier) = supplier
        {
            body.give_image_supplier(Arc::clone(supplier));
        }
        record_reply(state, sidecar, &event, &body);
        let (owner, addressed, pending) = {
            // default: a lock that a panicking thread poisoned still holds the sidecar state, which is only read; the
            // panic hook records the panic.
            let state = state.lock().unwrap_or_else(PoisonError::into_inner);
            let pending = close_pending(&state, sidecar, Some(pid), &event.surface);
            let granted = state
                .running
                .get(sidecar)
                .is_some_and(|process| process.grant_surfaces.contains(&event.surface));
            let addressed = state
                .running
                .get(sidecar)
                .is_some_and(|process| process.surfaces.contains(&event.surface))
                || granted
                || state
                    .stopping
                    .get(&pid)
                    .is_some_and(|stopping| stopping.surfaces.contains(&event.surface));
            let closed = state
                .running
                .get(sidecar)
                .is_some_and(|process| process.closed_surfaces.contains(&event.surface));
            (
                // A surface that sent only grant requests has no session, and its replies go to the window that sent them.
                if closed {
                    None
                } else {
                    state.owners.get(&event.surface).cloned().or_else(|| {
                        granted
                            .then(|| state.grant_owners.get(&event.surface).cloned())
                            .flatten()
                    })
                },
                addressed,
                pending,
            )
        };
        // A message for a surface that was never sent to this process is a protocol violation. A surface that was sent
        // to and has no owning window sent its message after it closed, so the message is discarded
        // (docs/spec/sidecars.md#messages).
        if !addressed {
            return Some(format!("unknown surface {}", event.surface));
        }
        let response_sender = ReadThreadResponseSender {
            sidecar_name: sidecar.to_string(),
            tx: tx.clone(),
            state: Arc::clone(state),
        };
        let Some(owner) = owner else {
            drop_message(
                &response_sender,
                sidecar,
                &event.surface,
                event.body.get(),
                pending,
            );
            continue;
        };
        // Checks and handles whether it is an image envelope.
        if receive_sidecar_message(
            || trace_message("sidecar.receive", sidecar, &event.surface, &event.body),
            || try_handle_image_envelope(&owner, sidecar, &event.surface, &body, &response_sender),
        ) {
            continue;
        }
        owner.deliver(Message {
            sidecar: sidecar.to_string(),
            surface: event.surface,
            body: event.body,
            cids: event.cids,
        });
    }
}

/// The spawn of a process that the host started, with its pid. The first message line that the process sends after the spawn is
/// written as the event `host.sidecar.first_output` (docs/spec/logging.md#entrances).
struct ReadyClock {
    spawned: Instant,
    pid: u32,
}

/// Writes `host.sidecar.first_output` with the time from the spawn to the first message line of the process in milliseconds, once for each spawn.
/// A process that the host did not spawn has no clock, so it writes nothing.
fn record_ready(clock: &mut Option<ReadyClock>, sidecar: &str) {
    let Some(clock) = clock.take() else {
        return;
    };
    emit_host(
        Level::Info,
        "host.sidecar.first_output",
        serde_json::json!({
            "name": sidecar,
            "pid": clock.pid,
            "ms": clock.spawned.elapsed().as_secs_f64() * 1000.0,
        }),
    );
}

/// Writes a request that the host sends to a sidecar, or a message that it receives, as a trace event with its whole
/// body (docs/spec/diagnostics.md). It writes nothing while the performance trace is off.
fn trace_message(event: &str, sidecar: &str, surface: &str, body: &RawValue) {
    crate::performance::observe("host", || {
        serde_json::json!({
            "event": event,
            "sidecar": sidecar,
            "surface": surface,
            // A raw value holds valid JSON, so it always converts.
            "body": crate::json_write::json_value(body).expect("a raw JSON value converts to a value"),
        })
    });
}

/// Writes the end of an ended sidecar as `exit status <code>` or `signal <number>`
/// (docs/spec/sidecars.md#declaration-and-startup). If the end cannot be read, the reason is written in the same place.
fn exit_text(status: std::process::ExitStatus) -> String {
    match crate::platform::current().and_then(|platform| platform.exit_status(status)) {
        Ok(text) => text,
        Err(error) => format!("exit status unreadable: {error}"),
    }
}

/// The sliding window and the number of counted failures of the restart limit of a sidecar of either transport
/// (docs/spec/sidecars.md#failure).
pub(crate) const RESTART_WINDOW: Duration = Duration::from_secs(300);
pub(crate) const RESTART_LIMIT: usize = 4;

/// The restart-limit record of one sidecar. `failures` are the times of the counted failures, oldest first. When the
/// limit stops the restarts, `stopped` is true.
#[derive(Default)]
pub(crate) struct RestartRecord {
    failures: Vec<Instant>,
    stopped: bool,
}

impl RestartRecord {
    /// Counts a failure at now among the failures within RESTART_WINDOW, which the record keeps. It returns true when
    /// this failure is the RESTART_LIMIT-th counted one, which stops the restarts.
    pub(crate) fn count(&mut self, now: Instant) -> bool {
        self.failures
            .retain(|at| now.duration_since(*at) <= RESTART_WINDOW);
        self.failures.push(now);
        if self.failures.len() < RESTART_LIMIT {
            return false;
        }
        self.stopped = true;
        true
    }
}

/// The reason of the connection notice of a persistent service whose restarts the restart limit stopped
/// (docs/spec/persistent-services.md#service-transport).
const RESTART_LIMIT_REASON: &str = "restart limit";

/// The revival of one lost persistent connection. `counted` is true once a failure of that disconnect is counted,
/// because one disconnect counts at most one failure (docs/spec/persistent-services.md#service-transport).
#[derive(Default)]
struct Revival {
    counted: std::cell::Cell<bool>,
}

/// Counts a failure of the sidecar at the time of the clock of the state, among the failures within RESTART_WINDOW. It
/// returns true when this failure is the RESTART_LIMIT-th counted one, which stops the restarts.
fn count_failure<O>(state: &mut State<O>, sidecar: &str) -> bool {
    let now = (state.clock)();
    state
        .restarts
        .entry(sidecar.to_string())
        .or_default()
        .count(now)
}

/// Writes the stop of the restarts of the sidecar by the restart limit to the log and as an event.
fn report_restart_limit(sidecar: &str) {
    log_error(
        &format!("sidecar {sidecar}"),
        format!(
            "restart limit: {RESTART_LIMIT} failures within {} s",
            RESTART_WINDOW.as_secs()
        ),
    );
    emit_host(
        Level::Error,
        "host.sidecar.restart-limit",
        serde_json::json!({"sidecar": sidecar}),
    );
}

/// Counts a failure of the persistent service while the host is neither stopping its sidecars nor replacing the
/// sidecar, and reports the stop when it is the RESTART_LIMIT-th one. lost is the revival of the disconnect that the
/// failure belongs to, None for a start that a send or a retain runs; a disconnect whose failure is already counted
/// counts nothing more. It returns true when the restarts are stopped by this failure.
fn count_service_failure<O>(state: &mut State<O>, sidecar: &str, lost: Option<&Revival>) -> bool {
    if state.stopped
        || state.replacing.contains_key(sidecar)
        || lost.is_some_and(|lost| lost.counted.get())
    {
        return false;
    }
    if let Some(lost) = lost {
        lost.counted.set(true);
    }
    if !count_failure(state, sidecar) {
        return false;
    }
    report_restart_limit(sidecar);
    true
}

/// Whether the restart limit stops the restarts of the sidecar.
fn restart_stopped<O>(state: &State<O>, sidecar: &str) -> bool {
    state
        .restarts
        .get(sidecar)
        .is_some_and(|record| record.stopped)
}

/// Applies the restart limit to a request from surface to the sidecar, which has no running process, and returns true
/// when the sidecar is stopped: the request is refused and logged, whichever surface sent it. Only surface_opened clears
/// the stop.
fn restart_refused<O>(state: &mut State<O>, sidecar: &str, surface: &str) -> bool {
    let stopped = restart_stopped(state, sidecar);
    if stopped {
        log_error(
            &format!("sidecar {sidecar}"),
            format!("restart limit: request for {surface} refused"),
        );
    }
    stopped
}

/// Handles a standard-I/O sidecar whose output ended or whose protocol was violated. While terminating, stop waits for
/// the process. Otherwise it removes the process from the running sidecars, ends it, and reports the failure to the
/// owning window of each surface that sent to that process. The protocol state after a failure is undefined, so the
/// process is ended.
fn fail<O: Owner>(
    state: &Arc<Mutex<State<O>>>,
    sidecar: &str,
    pid: u32,
    violation: Option<String>,
    stderr: std::thread::JoinHandle<()>,
) {
    // The last record of the standard error comes before the exit record, which this judgment or the stop writes
    // (docs/spec/sidecars.md#log). The standard error ends with the exit of the process, so the join follows the end of the
    // process: a sidecar that violated the protocol and still runs keeps it open until the host ends its process group.
    let join_stderr = || match stderr.join() {
        Ok(()) => {}
        // A panic of the reader of the standard error ends its records; the panic hook records the panic.
        Err(_panic) => {}
    };
    let (process, owned, changed, stop) = {
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
        // panic hook records the panic.
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        // A declaration change can stop this process and start a new one of the same name, so the pid tells whether
        // the running process is the process of this reader; otherwise this process is stopping.
        let current = state
            .running
            .get(sidecar)
            .and_then(|process| process.child.as_ref())
            .map(|child| child.id());
        if state.stopped || current != Some(pid) {
            // It is stopping. The violation is written to the log and no failure event is sent. stop decides the report
            // of the end. The requests that wait for a reply are recorded after the lock is released.
            let stopped_requests = state.requests.failed(sidecar);
            if let Some(violation) = violation {
                if let Some(stopping) = state.stopping.get_mut(&pid) {
                    stopping.violated = true;
                }
                log_error(
                    &format!("sidecar {sidecar}"),
                    format!("failed: {violation}"),
                );
            }
            drop(state);
            record_stopped_requests(sidecar, stopped_requests);
            // The stop ends the process and writes its exit record after this judgment.
            join_stderr();
            return;
        }
        let process = state.running.remove(sidecar).expect("checked by pid above");
        let changed = forget_closing(&mut state, sidecar);
        let stop = count_failure(&mut state, sidecar);
        let owned: Vec<(String, O)> = process
            .surfaces
            .iter()
            .filter_map(|surface| {
                state
                    .owners
                    .get(surface)
                    .map(|owner| (surface.clone(), owner.clone()))
            })
            .collect();
        let changed = closing_notification(&state, changed);
        (process, owned, changed, stop)
    };
    if let Some(changed) = changed {
        changed();
    }
    let Process {
        child,
        exit,
        outbox,
        ..
    } = process;
    let mut failures = Vec::new();
    let exit = match (child, exit) {
        (Some(mut child), Some(exit)) => {
            // The protocol state after a failure is undefined, so the process group of the sidecar ends.
            if let Err(error) =
                exit.signal_group(|| current().and_then(|platform| platform.end_process_group(pid)))
            {
                failures.push(format!("kill: {error}"));
            }
            match exit.reap(&mut child) {
                Ok(status) => exit_text(status),
                Err(error) => {
                    failures.push(format!("wait: {error}"));
                    "unknown exit status".to_string()
                }
            }
        }
        _ => "no child process".to_string(),
    };
    join_stderr();
    crate::event_record::emit_host(
        crate::event_log::Level::Info,
        "host.sidecar.exit",
        serde_json::json!({"name": sidecar, "pid": pid, "status": exit, "stopping": false}),
    );
    crate::performance::process_remove(pid);
    // The write thread writes the held items and ends when all senders are gone.
    drop(outbox);
    // default: when there is no protocol violation, the end of the output is the cause of the failure
    // (docs/spec/sidecars.md#failure).
    let mut reason = violation.unwrap_or_else(|| format!("output closed: {exit}"));
    for failure in failures {
        reason = format!("{reason}; {failure}");
    }
    log_error(&format!("sidecar {sidecar}"), format!("failed: {reason}"));
    if stop {
        report_restart_limit(sidecar);
    }
    fail_requests(state, sidecar, &reason);
    for (surface, owner) in owned {
        owner.deliver_failure(Failure {
            sidecar: sidecar.to_string(),
            surface,
            reason: reason.clone(),
        });
    }
}

/// Stores `host.sidecar.reply` for a message of the sidecar when it names the correlation identifiers of requests or its body
/// states an error (sidecar_reply.rs).
fn record_reply<O>(
    state: &Arc<Mutex<State<O>>>,
    sidecar: &str,
    event: &Event,
    body: &MessageBody<'_>,
) {
    let failure = error_of_body(body);
    if event.cids.is_empty() && failure.is_none() {
        return;
    }
    let mut cids: &[String] = &event.cids;
    if let Some(bad) = cids.iter().find(|cid| !crate::event_log::valid_cid(cid)) {
        log_error(
            &format!("sidecar {sidecar}"),
            format!(
                "the cids of a reply of surface {} are refused: {bad:?} is empty or holds a quote, a backslash or a control character",
                event.surface
            ),
        );
        cids = &[];
    }
    let elapsed = state
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .requests
        .take(cids, crate::event_log::monotonic_ns());
    let mut fields = serde_json::json!({
        "name": sidecar, "surface": event.surface, "bytes": event.body.get().len(), "ok": failure.is_none(),
    });
    if let Some(elapsed) = elapsed {
        fields["micros"] = (elapsed / 1000).into();
    }
    let mut level = crate::event_log::Level::Info;
    if let Some(failure) = failure {
        level = crate::event_log::Level::Warn;
        let (text, cut) = crate::bounds::cut_text(
            &format!("{INTERNAL_CODE}: {failure}"),
            crate::bounds::CALL_TEXT_BYTES,
        );
        fields["error"] = text.into();
        if cut {
            fields["truncated"] = true.into();
        }
    }
    if cids.is_empty() {
        crate::event_record::emit_host(level, "host.sidecar.reply", fields);
    } else {
        crate::event_record::emit_host_cids(level, "host.sidecar.reply", cids, fields);
    }
}

/// Stores `host.sidecar.reply` as a failure for each surface of the sidecar that has requests waiting, with their identifiers and
/// the reason that the failure of the sidecar gives the page.
fn fail_requests<O>(state: &Arc<Mutex<State<O>>>, sidecar: &str, reason: &str) {
    let mut state = state
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sidecar state, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    // The end of the supplier connection ends its pending image detaches.
    image_detach::release_image_detaches(&mut state.image_detaches, false, |waiter| {
        waiter.sidecar == sidecar
    });
    let surfaces = state.requests.failed(sidecar);
    drop(state);
    record_request_failures(sidecar, reason, surfaces);
}

/// Stores `host.sidecar.reply` as an error for each surface in surfaces, with the identifiers of its requests and the reason.
pub(crate) fn record_request_failures(
    sidecar: &str,
    reason: &str,
    surfaces: Vec<(String, Vec<String>)>,
) {
    let (text, cut) = crate::bounds::cut_text(
        &format!("{INTERNAL_CODE}: {reason}"),
        crate::bounds::CALL_TEXT_BYTES,
    );
    for (surface, cids) in surfaces {
        let mut fields = serde_json::json!({"name": sidecar, "surface": surface, "bytes": 0, "ok": false, "error": text});
        if cut {
            fields["truncated"] = true.into();
        }
        crate::event_record::emit_host_cids(
            crate::event_log::Level::Warn,
            "host.sidecar.reply",
            &cids,
            fields,
        );
    }
}

/// Checks whether the event is an image envelope and handles it. It returns true for an envelope.
fn try_handle_image_envelope<O: Owner>(
    owner: &O,
    sidecar_name: &str,
    surface: &str,
    body: &MessageBody<'_>,
    response_sender: &dyn ResponseSender,
) -> bool {
    // A body without the declared object path remains an ordinary sidecar message; its raw body continues through image
    // classification and page delivery.
    if let Some(detached) = body.image_member("detached") {
        if let Err(error) = owner.image_detach_ack(sidecar_name, surface, detached) {
            log_error(&format!("sidecar {sidecar_name}"), error);
        }
        return true;
    }
    // Checks whether it is an image envelope and requests the decision.
    match owner.decide_image_envelope(sidecar_name, surface, body, response_sender) {
        ImageEnvelopeDecision::NotImage => false,
        ImageEnvelopeDecision::Handled => true,
        ImageEnvelopeDecision::OwnerRetired => {
            drop_message(response_sender, sidecar_name, surface, body.raw, false);
            true
        }
    }
}

/// The window used by the sidecar channel. It is distinguished by the window label and uses the project directory of
/// the window as root.
pub type WindowSidecars = Sidecars<Window>;

impl<O: Owner + Send + Sync + 'static> Sidecars<O> {
    /// The plugin operations' view of these sidecars, which shares their state (docs/spec/persistent-services.md#updates).
    pub fn plugin_services(&self) -> Arc<dyn crate::plugins::PluginServices> {
        Arc::new(Sidecars {
            core: Arc::clone(&self.core),
        })
    }
}

impl<O: Owner + Send + Sync + 'static> crate::plugins::PluginServices for Sidecars<O> {
    fn begin_plugin_operation(&self) {
        Sidecars::begin_plugin_operation(self);
    }
    fn end_plugin_operation(&self) {
        Sidecars::end_plugin_operation(self);
    }
    fn running_services(&self) -> Result<soksak_sok::service_hold::Services, String> {
        Sidecars::running_services(self)
    }
    fn held_services(
        &self,
        held: &soksak_sok::service_hold::Held,
    ) -> (Vec<soksak_sok::plugins::HeldService>, bool) {
        Sidecars::held_services(self, held)
    }
    fn end_services(&self, held: &soksak_sok::service_hold::Held) -> Result<(), String> {
        Sidecars::end_services(self, held)
    }
}

/// Returns the performance trace event of an answer to a frame of the surface: the image name and the answer as the
/// sidecar receives it, whether the frame was consumed or refused.
pub fn frame_answer_event(
    surface: &str,
    image: &str,
    response: &serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "event": "image.frame",
        "surface": surface,
        "name": image,
        "response": response,
    })
}

impl Owner for Window {
    fn key(&self) -> String {
        self.label().to_string()
    }
    fn root(&self) -> Result<String, String> {
        let context = window_data(self)?;
        let root = context
            .root
            .lock()
            // default: a lock that a panicking thread poisoned still holds the root of the window, which is only read; the
            // panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Ok(root)
    }

    fn sidecar_reconnected(&self, sidecar: &str) {
        if let Err(error) = crate::composition::refresh_sidecar_rasters(self, sidecar) {
            log_error(
                &format!("sidecar {sidecar} reconnection reconfigure"),
                error,
            );
        }
    }
    fn deliver(&self, message: Message) {
        let routed = route_message(&window_data(self), &message, |targets| {
            if !targets.views.is_empty() {
                crate::documents::post_sidecar_message(self, &message, targets.views);
            }
            if targets.page {
                emit_window(self, "sidecar-message", message.clone())
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        });
        if let Err(error) = routed {
            log_error("sidecar-message", error);
        }
    }
    fn deliver_failure(&self, failure: Failure) {
        if let Err(error) = emit_window(self, "sidecar-failure", failure) {
            log_error("sidecar-failure", error);
        }
    }
    fn image_detach_ack(
        &self,
        sidecar_name: &str,
        surface: &str,
        detached: &RawValue,
    ) -> Result<(), String> {
        crate::framework::Manager::state::<WindowSidecars>(self).acknowledge_image_detach(
            sidecar_name,
            surface,
            detached,
        )
    }
    fn decide_image_envelope(
        &self,
        sidecar_name: &str,
        surface: &str,
        body: &MessageBody<'_>,
        response_sender: &dyn ResponseSender,
    ) -> ImageEnvelopeDecision {
        let Some(data) = crate::windows::window_data_if_registered(self) else {
            return ImageEnvelopeDecision::OwnerRetired;
        };
        let window = self.clone();
        let handled = crate::images::handle_envelope_with_recovery(
            body,
            sidecar_name,
            surface,
            &data.images,
            |work: Box<dyn Fn() -> Result<(), String> + Send>| {
                crate::images::present_on_ui(
                    work,
                    |work| crate::platform::current()?.enqueue_ui(work),
                    crate::framework::Manager::state::<WindowSidecars>(self).presents(),
                )
            },
            |image, response| {
                // Every answer to a frame, consumed or refused with its reason, is an image.frame event of the
                // performance trace, so a frame that the host does not present is visible in the timeline
                // (docs/spec/performance-trace.md).
                crate::performance::observe("host", || {
                    frame_answer_event(surface, image, &response)
                });
                let text = crate::json_write::write_json_string(&response)
                    .map_err(|e| ResponseError::Failed(e.to_string()))?;
                let body = RawValue::from_string(text)
                    .map_err(|e| ResponseError::Failed(e.to_string()))?;
                response_sender.send(surface, image, &body)
            },
            |reason| {
                if reason != "notFound" && reason != "staleRaster" {
                    return Ok(());
                }
                crate::composition::refresh_image_rasters(&window)
            },
            || crate::framework::Manager::state::<WindowSidecars>(self).declared(sidecar_name),
            || crate::exposure::window_changed(&window),
        );
        if handled {
            ImageEnvelopeDecision::Handled
        } else {
            ImageEnvelopeDecision::NotImage
        }
    }
}

/// Writes each line of the standard error of the sidecar `name` as a record of level `info`, layer `sidecar` and `name`
/// as the place. Bytes that are not UTF-8 are written as the replacement character, because a record is text. The
/// thread ends when the sidecar closes its standard error.
fn write_stderr_records(stderr: Box<dyn std::io::Read + Send>, name: &str) {
    use std::io::{BufRead, BufReader};
    let mut reader = BufReader::new(stderr);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                let text = text.trim_end_matches(['\n', '\r']);
                crate::application_log::log_record("info", "sidecar", name, text);
            }
            Err(error) => {
                crate::application_log::log_error(
                    &format!("sidecar {name}"),
                    format!("standard error: {error}"),
                );
                return;
            }
        }
    }
}

#[path = "image_detach.rs"]
pub mod image_detach;

/// Passes the targets of a sidecar message to post in the records of its window. A message that arrives after its
/// window closed has no document to reach, so nothing runs and no failure is reported.
fn route_message(
    records: &Result<Arc<crate::windows::WindowData>, String>,
    message: &Message,
    post: impl FnOnce(crate::sidecar_routes::Targets) -> Result<(), String>,
) -> Result<(), String> {
    crate::windows::with_open_window(records, |data| {
        post(
            data.sidecar_routes
                .targets(&message.sidecar, &message.surface),
        )
    })
}

#[cfg(test)]
#[path = "sidecar_grant_send_test.rs"]
mod grant_send_test;

#[cfg(test)]
#[path = "sidecars_route_test.rs"]
mod route_test;

#[cfg(test)]
#[path = "sidecars_lock_test.rs"]
mod lock_test;

#[cfg(test)]
#[path = "sidecars_stop_test.rs"]
mod stop_test;

#[cfg(test)]
#[path = "sidecars_environment_test.rs"]
mod environment_test;

#[cfg(test)]
#[path = "sidecars_session_retention_test.rs"]
pub(crate) mod session_retention_test;

/// Records a received body and returns whether native image dispatch consumes it.
pub fn receive_sidecar_message(trace: impl FnOnce(), handle_image: impl FnOnce() -> bool) -> bool {
    trace();
    handle_image()
}

#[cfg(test)]
#[path = "sidecars_sessions_test.rs"]
mod sidecars_sessions_test;
