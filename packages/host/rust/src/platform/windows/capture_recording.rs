//! The recordings of the diagnostics on Windows (docs/spec/endpoint.md, diagnostics.capture.start and diagnostics.capture.stop;
//! docs/spec/diagnostics.md): a series of stills of the prepared window, each requested at its planned time, as the native library
//! of macOS and Linux records them (capture.m, capture.c).
//!
//! Still n is planned at the request of still 0 plus n·gap. A thread of the plan waits for the planned time of the next still and
//! requests it on a thread of its own, whether or not the stills before it completed: the plan is a time that the caller set, and no
//! event of the system marks it, so the thread waits for that time with a timed wait. Each still reads the windows of the recording
//! (still_windows) and the newest frame of each through its capture source (capture.rs), which the desktop window manager delivers
//! each time it composes the window; a source stays open from the first still that takes its window until the recording ends. The
//! frames are encoded on the thread of their still and written by one writer thread in their order of arrival.
//!
//! The times of a recording are nanoseconds of the capture clock, the clock of monotonic_ns (QueryUnbiasedInterruptTimePrecise),
//! written in the fields of the raw mach ticks of the macOS recording with the timebase 1/1, as the recordings of Linux write the
//! nanoseconds of CLOCK_MONOTONIC. display-link.json holds the state unavailable and no observation.
//!
//! The recording of a new window holds the next show of a window that is not shown (show_windows.rs); the start of its recording
//! shows the window on the UI thread and waits until the window is on the screen, which WinEvents of the window announce, before it
//! requests still 0.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, OBJID_WINDOW,
    WINEVENT_OUTOFCONTEXT,
};
use serde_json::json;

use super::capture::{CaptureDevice, WindowSource, display_profile, still_windows, take_layers};
use super::capture_frame::{
    Outcome, STAGE_WRITE_COMPLETE, STAGE_WRITE_START, STAGE_WRITER_COMPLETE, STAGE_WRITER_ENQUEUED,
    STAGE_WRITER_START, StillImage, StillRow, compose_still, display_link_json, encode_frame,
    planned_time, profile_name, recording_counts, still_plan, stills_jsonl, tick_text,
};
use super::events::monotonic_ns;
use super::show_windows::{hold_next_show, release_held_show, show_now};
use super::ui_thread::{on_ui_thread, post};
use super::window::{exists, on_screen, scale};
use crate::event_log::Level;
use crate::event_record::emit_native;
use crate::json_write::Finite;
use crate::platform::Handle;

/// The upper limit of the bytes of the encoded frames that wait for the writer, and of the stills in flight from their request until
/// their frame is encoded (docs/spec/diagnostics.md).
const CAPTURE_PENDING_BYTES: usize = 128 << 20;
const CAPTURE_IN_FLIGHT: usize = 8;

/// Locks a mutex of the recordings.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // default: a poisoned lock still holds the state that the panicking thread left, which the reader judges.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The state of a recording that its stills change, guarded by the mutex of the recording.
struct RecordingState {
    start: u64,
    rows: Vec<StillRow>,
    next: usize,
    outcomes: usize,
    in_flight: usize,
    written: i32,
    closed: bool,
    requests_done: bool,
    first_settled: bool,
    stop_armed: bool,
    stop_reached: bool,
    stop_after: u64,
    profiles: HashSet<String>,
}

/// One encoded frame that waits for the writer.
struct EncodedFrame {
    index: usize,
    data: Vec<u8>,
}

/// One recording.
struct Recording {
    session: String,
    directory: PathBuf,
    window: Handle,
    display: bool,
    gap: Finite,
    planned: usize,
    device: Arc<CaptureDevice>,
    state: Mutex<RecordingState>,
    /// Announces each change of the state; the plan waits on it for the planned time of the next still.
    changed: Condvar,
    /// Set when the requests close; a wait of a still for a first frame reads it without the state.
    ended: AtomicBool,
    sources: Mutex<HashMap<Handle, Arc<WindowSource>>>,
    frames: Mutex<Option<mpsc::Sender<EncodedFrame>>>,
    writer: Mutex<Option<JoinHandle<()>>>,
    plan: Mutex<Option<JoinHandle<()>>>,
}

/// The state of the recordings, of the hold of a new window and of the waits of the capture calls. A recording locks its state before
/// this state, never after.
struct Recorder {
    current: Option<Arc<Recording>>,
    prepared: Option<(Handle, bool)>,
    sessions: u64,
    /// The error of the recordings since the start of the last one.
    errors: Vec<String>,
    missed: i32,
    late: i32,
    longest: f64,
    ends: BTreeMap<u64, String>,
    /// The tokens of the stills that wait for their frames, whose ends the return of a later call keeps (capture.rs).
    stills: BTreeSet<u64>,
    pending: usize,
    hold_set: bool,
    held_shown: bool,
    held: Handle,
}

static RECORDER: Mutex<Recorder> = Mutex::new(Recorder {
    current: None,
    prepared: None,
    sessions: 0,
    errors: Vec::new(),
    missed: 0,
    late: 0,
    longest: 0.0,
    ends: BTreeMap::new(),
    stills: BTreeSet::new(),
    pending: 0,
    hold_set: false,
    held_shown: false,
    held: 0,
});

/// Announces each change of the hold of a new window and each end of a wait.
static CHANGED: Condvar = Condvar::new();

fn recorder() -> MutexGuard<'static, Recorder> {
    lock(&RECORDER)
}

/// The time of the capture clock in nanoseconds, the clock of monotonic_ns; its read fails only before Windows 10, which the capture
/// does not run on, and a failed read is recorded and gives 0, a time that was not read.
fn capture_now() -> u64 {
    match monotonic_ns() {
        Ok(now) => now,
        Err(failure) => {
            capture_error("capture", &failure);
            0
        }
    }
}

/// Records message as an error of the application, the error record `native capture`.
fn capture_error(place: &str, message: &str) {
    emit_native(
        Level::Error,
        "native.record.error",
        json!({"where": place, "text": message}),
    );
}

/// Appends message to the error of the recordings and records it.
fn set_capture_error(message: &str) {
    recorder().errors.push(message.to_string());
    capture_error("capture", message);
}

/// Forgets the ends of token and of every earlier token when the call of token returns: the host gives every call a new, larger
/// token, so an end that comes after its call returned changes no later call. A still that waits keeps its end, because a still runs
/// beside a recording and forgets its own end when it returns (forget_still_end).
fn forget_ends(recorder: &mut Recorder, token: u64) {
    let Recorder { ends, stills, .. } = recorder;
    ends.retain(|each, _| *each > token || stills.contains(each));
}

/// Keeps the end of the still of token until the still returns (forget_still_end).
pub(super) fn keep_still_end(token: u64) {
    recorder().stills.insert(token);
}

/// Forgets the end of the still of token when the still returns.
pub(super) fn forget_still_end(token: u64) {
    let mut recorder = recorder();
    recorder.stills.remove(&token);
    recorder.ends.remove(&token);
}

/// Forgets the end of token once its operation returned, also when the operation never reached this file, so no end of a returned
/// operation stays.
pub fn forget_finished_end(token: u64) {
    recorder().ends.remove(&token);
}

/// The error of a wait that the end of its token ended, `<missing> before <end>`, which it records.
fn ended_wait(missing: &str, end: &str) -> String {
    let message = format!("{missing} before {end}");
    capture_error("capture wait", &message);
    message
}

/// The end of the wait of token, if one came.
pub(super) fn end_of(token: u64) -> Option<String> {
    recorder().ends.get(&token).cloned()
}

/// Records the event native.capture.lifecycle of r with the still index.
fn emit_lifecycle(
    r: &Recording,
    phase: &str,
    level: Level,
    index: Option<usize>,
    reason: Option<&str>,
) {
    let state = lock(&r.state);
    let (planned, requested, completed) = match index {
        Some(index) => (
            tick_text(planned_time(state.start, r.gap.get(), index)),
            tick_text(state.rows[index].requested),
            tick_text(state.rows[index].completed),
        ),
        None => (json!(null), json!(null), json!(null)),
    };
    let fields = json!({
        "session": r.session, "phase": phase, "windowNumber": r.window, "display": r.display, "gap": r.gap,
        "plannedStills": r.planned, "index": index, "plannedMachTicks": planned, "requestedMachTicks": requested,
        "completedMachTicks": completed, "machTimebaseNumerator": 1, "machTimebaseDenominator": 1,
        "written": state.written, "settled": state.outcomes,
        // The windows of a still are read at its request, so no read is ever skipped.
        "skippedWindowReads": 0, "reason": reason,
    });
    drop(state);
    emit_native(level, "native.capture.lifecycle", fields);
}

/// Settles still index: its outcome and its error. The first settled still 0 ends the wait of the start, and the stop waits until
/// every requested still settled. A lost still is a fact of the recording, not an error record of the application.
fn settle_still(r: &Recording, index: usize, failure: Option<String>) {
    {
        let mut state = lock(&r.state);
        let row = &mut state.rows[index];
        match &failure {
            Some(text) => {
                row.outcome = Outcome::Failed;
                row.failure = Some(text.clone());
            }
            None => row.outcome = Outcome::Written,
        }
        if failure.is_none() {
            state.written += 1;
        }
        state.outcomes += 1;
        if index == 0 {
            state.first_settled = true;
        }
        if let Some(text) = &failure {
            recorder().errors.push(format!("still {index}: {text}"));
        }
        r.changed.notify_all();
    }
    match failure {
        Some(text) => emit_lifecycle(r, "still-failed", Level::Warn, Some(index), Some(&text)),
        None if index == 0 => emit_lifecycle(r, "first-still", Level::Debug, Some(0), None),
        None => {}
    }
}

/// Records the time of a processing stage of still index.
fn set_stage(r: &Recording, index: usize, stage: usize, at: u64) {
    lock(&r.state).rows[index].stages[stage] = at;
}

/// The failure of a still that finds the encoded frames that wait for the writer at their limit.
fn pending_failure() -> String {
    format!("capture pending writer capacity exceeded ({CAPTURE_PENDING_BYTES} bytes)")
}

impl Recording {
    /// The capture sources of windows, opened on first use; the source of the recorded window ends the recording when the window
    /// closes.
    fn sources_of(self: &Arc<Self>, windows: &[Handle]) -> Result<Vec<Arc<WindowSource>>, String> {
        let mut recorded = None;
        let taken = {
            let mut sources = lock(&self.sources);
            let mut taken = Vec::with_capacity(windows.len());
            for window in windows {
                let source = match sources.get(window) {
                    Some(source) => source.clone(),
                    None => {
                        let source = Arc::new(WindowSource::open(&self.device, *window)?);
                        sources.insert(*window, source.clone());
                        if *window == self.window {
                            recorded = Some(source.clone());
                        }
                        source
                    }
                };
                taken.push(source);
            }
            taken
        };
        // A window that closed already calls the function at once, and the end of the recording wakes the sources under their lock,
        // so the function is given after the lock of the sources is released.
        if let Some(source) = recorded {
            let recording = self.clone();
            source.when_closed(Box::new(move || recorded_window_closed(&recording)));
        }
        Ok(taken)
    }

    /// Makes the waits of the stills for a first frame read the end of the recording.
    fn wake_sources(&self) {
        for source in lock(&self.sources).values() {
            source.wake();
        }
    }

    /// The end of the waits of the stills for a first frame: the close of the requests.
    fn end_of_wait(&self) -> Option<String> {
        self.ended
            .load(Ordering::SeqCst)
            .then(|| "the stop of the recording".to_string())
    }

    /// Writes the ICC profile of the display of the recorded window into the recording folder once and returns its name.
    fn profile_file(&self) -> Result<String, String> {
        let profile = display_profile(self.window)?;
        let name = profile_name(&profile);
        if lock(&self.state).profiles.contains(&name) {
            return Ok(name);
        }
        std::fs::write(self.directory.join(&name), &profile)
            .map_err(|e| format!("the colour profile {name} could not be written: {e}"))?;
        lock(&self.state).profiles.insert(name.clone());
        Ok(name)
    }
}

/// Ends the recording when its window closed: the stills not yet requested fail with the close, which is also the error of the
/// recording.
fn recorded_window_closed(r: &Arc<Recording>) {
    let closed = format!("the recorded window {} closed", r.window);
    // The error is set before the requests close: closing them can end the wait of a stop, which reads whether the recording has an
    // error to decide whether the plan ended before its time.
    set_capture_error(&closed);
    close_requests(r, &mut lock(&r.state), Some(&closed));
    r.wake_sources();
}

/// Takes still index on its thread: it reads the request time right before it reads the windows and the completion time right after
/// their pixels are drawn into one picture, and records both with the windows that the still took.
fn take_still(r: &Arc<Recording>, index: usize) {
    let requested = capture_now();
    let taken = still_windows(r.window, r.display);
    let windows = taken
        .as_ref()
        .map(|(windows, _)| windows.clone())
        // default: a still whose windows could not be read took no window, and its error is the failure of the still.
        .unwrap_or_default();
    let still = taken.and_then(|(windows, area)| {
        let sources = r.sources_of(&windows)?;
        let refs: Vec<&WindowSource> = sources.iter().map(Arc::as_ref).collect();
        let layers = take_layers(&refs, &|| r.end_of_wait())?;
        Ok(compose_still(&area, &layers))
    });
    let completed = capture_now();
    {
        let mut state = lock(&r.state);
        let row = &mut state.rows[index];
        row.requested = requested;
        row.windows = Some(windows);
        if still.is_ok() {
            row.completed = completed;
        }
        if state.stop_armed && !state.stop_reached && requested >= state.stop_after {
            state.stop_reached = true;
        }
        r.changed.notify_all();
    }
    match still {
        Ok(still) => process_still(r, index, &still, requested, completed),
        Err(failure) => settle_still(r, index, Some(failure)),
    }
    lock(&r.state).in_flight -= 1;
    r.changed.notify_all();
}

/// Encodes the picture of still index after its completion and hands its frame to the writer, with the colour profile of its display
/// in the recording folder.
fn process_still(r: &Recording, index: usize, still: &StillImage, requested: u64, completed: u64) {
    let started = capture_now();
    // A still that waited for the writer would move the requests after it, so a still that finds the writer at its limit fails.
    if recorder().pending >= CAPTURE_PENDING_BYTES {
        return settle_still(r, index, Some(pending_failure()));
    }
    let encoded = r.profile_file().and_then(|name| {
        let scale = scale(HWND(r.window as *mut c_void))?;
        let data = encode_frame(still, scale, requested, completed)
            .map_err(|e| format!("the frame was not written: {e}"));
        Ok((name, data))
    });
    let (name, data) = match encoded {
        Ok(encoded) => encoded,
        Err(failure) => return settle_still(r, index, Some(failure)),
    };
    set_stage(r, index, STAGE_WRITE_START, started);
    set_stage(r, index, STAGE_WRITE_COMPLETE, capture_now());
    let data = match data {
        Ok(data) => data,
        Err(failure) => return settle_still(r, index, Some(failure)),
    };
    {
        let mut recorder = recorder();
        if recorder.pending + data.len() > CAPTURE_PENDING_BYTES {
            drop(recorder);
            return settle_still(r, index, Some(pending_failure()));
        }
        recorder.pending += data.len();
    }
    lock(&r.state).rows[index].profile = Some(name);
    set_stage(r, index, STAGE_WRITER_ENQUEUED, capture_now());
    let bytes = data.len();
    let sent = lock(&r.frames)
        .as_ref()
        .map(|frames| frames.send(EncodedFrame { index, data }));
    if !matches!(sent, Some(Ok(()))) {
        recorder().pending -= bytes;
        settle_still(
            r,
            index,
            Some("the frame was not written: the writer ended".to_string()),
        );
    }
}

/// The writer: it writes each encoded frame first to a .partial file, which it renames when whole, and gives its bytes back to the
/// limit of the writer.
fn write_frames(r: &Recording, frames: &mpsc::Receiver<EncodedFrame>) {
    while let Ok(frame) = frames.recv() {
        set_stage(r, frame.index, STAGE_WRITER_START, capture_now());
        let path = r.directory.join(format!("frame-{:04}.bgra", frame.index));
        let partial = path.with_extension("bgra.partial");
        let mut written = std::fs::write(&partial, &frame.data)
            .and_then(|()| std::fs::rename(&partial, &path))
            .map_err(|e| e.to_string());
        if let Err(failure) = &written
            && let Err(removed) = std::fs::remove_file(&partial)
            && removed.kind() != std::io::ErrorKind::NotFound
        {
            written = Err(format!("{failure}; {removed}"));
        }
        recorder().pending -= frame.data.len();
        set_stage(r, frame.index, STAGE_WRITER_COMPLETE, capture_now());
        settle_still(
            r,
            frame.index,
            written
                .err()
                .map(|failure| format!("the frame was not written: {failure}")),
        );
    }
}

/// Requests every still whose planned time has come: on a thread of its own, or, when CAPTURE_IN_FLIGHT stills are in flight, it
/// fails at once with no window, so the requests after it keep their planned times. It returns the stills that failed so, which the
/// caller settles after it releases the state.
fn request_due_stills(r: &Arc<Recording>, state: &mut RecordingState, now: u64) -> Vec<usize> {
    let mut refused = Vec::new();
    while !state.closed
        && state.next < r.planned
        && planned_time(state.start, r.gap.get(), state.next) <= now
    {
        let index = state.next;
        state.next += 1;
        if state.in_flight < CAPTURE_IN_FLIGHT {
            state.in_flight += 1;
            let recording = r.clone();
            crate::routine::spawn_named("capture-still", move || take_still(&recording, index));
            continue;
        }
        state.rows[index].requested = now;
        state.rows[index].windows = Some(Vec::new());
        refused.push(index);
    }
    if state.next >= r.planned {
        state.requests_done = true;
    }
    refused
}

/// Settles the stills that found CAPTURE_IN_FLIGHT stills in flight.
fn settle_refused(r: &Recording, refused: Vec<usize>) {
    for index in refused {
        settle_still(
            r,
            index,
            Some(format!(
                "capture in-flight capacity exceeded ({CAPTURE_IN_FLIGHT} stills)"
            )),
        );
    }
}

/// Closes the requests of r: no later still is requested, and the stills not requested fail with failure when it is given. Wake
/// the sources after it.
fn close_requests(r: &Recording, state: &mut RecordingState, failure: Option<&str>) {
    state.closed = true;
    state.requests_done = true;
    r.ended.store(true, Ordering::SeqCst);
    if let Some(failure) = failure {
        for row in &mut state.rows[state.next..] {
            row.outcome = Outcome::Failed;
            row.failure = Some(failure.to_string());
        }
    }
    r.changed.notify_all();
}

/// The thread of the plan: it waits for the planned time of the next still and requests the stills that are due, until the requests
/// close.
fn request_stills(r: &Arc<Recording>) {
    let mut state = lock(&r.state);
    while !state.closed && state.next < r.planned {
        let (due, now) = (
            planned_time(state.start, r.gap.get(), state.next),
            capture_now(),
        );
        if now < due {
            state = r
                .changed
                // timer clock capture plan: each still is planned at a fixed instant of the clock after the start, which no event of
                // the system marks; the close and a new request end the wait through the condition.
                .wait_timeout(state, Duration::from_nanos(due - now))
                // default: a poisoned lock still holds the state that the panicking thread left, which the plan reads.
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            continue;
        }
        let refused = request_due_stills(r, &mut state, now);
        drop(state);
        settle_refused(r, refused);
        state = lock(&r.state);
    }
}

/// Ends the recording: every still whose planned time has come is requested, no later still is requested, every requested still
/// settles, the sources end, the records are written, and the counts of the recording become those of capture_missed, capture_late
/// and capture_longest_gap.
fn finish_recording(r: &Arc<Recording>) -> i32 {
    let refused = {
        let mut state = lock(&r.state);
        let refused = request_due_stills(r, &mut state, capture_now());
        close_requests(r, &mut state, None);
        refused
    };
    settle_refused(r, refused);
    r.wake_sources();
    if let Some(plan) = lock(&r.plan).take()
        && plan.join().is_err()
    {
        set_capture_error("the thread of the plan of the recording panicked");
    }
    {
        let mut state = lock(&r.state);
        while state.outcomes < state.next || state.in_flight > 0 {
            state = r
                .changed
                .wait(state)
                // default: a poisoned lock still holds the state that the panicking thread left, which the wait reads.
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
    drop(lock(&r.frames).take());
    if let Some(writer) = lock(&r.writer).take()
        && writer.join().is_err()
    {
        set_capture_error("the writer of the recording panicked");
    }
    let sources: Vec<Arc<WindowSource>> =
        lock(&r.sources).drain().map(|(_, source)| source).collect();
    for source in sources {
        match Arc::try_unwrap(source) {
            Ok(mut source) => {
                if let Err(failure) = source.release() {
                    set_capture_error(&failure);
                }
            }
            Err(source) => set_capture_error(&format!(
                "the capture of window {} is still held after the recording",
                source.window
            )),
        }
    }
    let (rows, start) = {
        let state = lock(&r.state);
        (state.rows.clone(), state.start)
    };
    match stills_jsonl(&rows, start, r.gap.get()) {
        Ok(data) => {
            if let Err(e) = std::fs::write(r.directory.join("stills.jsonl"), data) {
                set_capture_error(&format!("stills.jsonl could not be written: {e}"));
            }
        }
        Err(failure) => set_capture_error(&failure),
    }
    if let Err(e) = std::fs::write(r.directory.join("display-link.json"), display_link_json()) {
        set_capture_error(&format!(
            "capture display-link trace could not be written: {e}"
        ));
    }
    let (missed, late, longest) = recording_counts(&rows, start, r.gap.get());
    let written = lock(&r.state).written;
    let reason = {
        let mut recorder = recorder();
        recorder.missed = missed;
        recorder.late = late;
        recorder.longest = longest;
        recorder.errors.join("; ")
    };
    // A recording with an error ends at warn: a failure that is not a lost still was recorded as an error where it happened.
    if reason.is_empty() {
        emit_lifecycle(r, "end", Level::Debug, None, None);
    } else {
        emit_lifecycle(r, "end", Level::Warn, None, Some(&reason));
    }
    {
        let mut recorder = recorder();
        if recorder
            .current
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, r))
        {
            recorder.current = None;
        }
    }
    emit_native(
        Level::Info,
        "native.record.info",
        json!({"where": "capture", "text": format!(
            "{written} of {} planned stills written, {missed} missed, {late} late, longest gap {longest:.1}ms",
            r.planned
        )}),
    );
    written
}

/// Prepares the recording of the window with the handle window_number, or with display of the windows of this process on its
/// monitor. A failed open leaves no prepared window; the held window is off the screen until the start shows it.
pub fn open(window_number: isize, display: bool) -> Result<(), String> {
    let window = window_number as Handle;
    let held = {
        let mut recorder = recorder();
        if recorder.current.is_some() {
            return Err("capture open failed: capture is already running".to_string());
        }
        recorder.prepared = None;
        recorder.held_shown && recorder.held == window
    };
    if display || !held {
        still_windows(window, display).map_err(|e| format!("capture open failed: {e}"))?;
    }
    recorder().prepared = Some((window, display));
    Ok(())
}

/// Ends a start that failed before its recording began: its token is forgotten and its error returned.
fn refuse_start(token: u64, failure: String) -> Result<(), String> {
    forget_ends(&mut recorder(), token);
    Err(failure)
}

/// Starts the recording of the prepared window in directory and returns once still 0 is written. A held window goes on the screen
/// first, and still 0 takes it once it is on the screen.
pub fn start(
    directory: &str,
    gap: f64,
    seconds: f64,
    frames: i32,
    token: u64,
) -> Result<(), String> {
    begin(directory, gap, seconds, frames, token).map_err(|e| format!("capture start failed: {e}"))
}

fn begin(directory: &str, gap: f64, seconds: f64, frames: i32, token: u64) -> Result<(), String> {
    let (prepared, held) = {
        let mut recorder = recorder();
        if recorder.current.is_some() {
            return Err("capture is already running".to_string());
        }
        recorder.errors.clear();
        let prepared = recorder.prepared;
        let held = prepared.is_some_and(|(window, display)| {
            !display && recorder.held_shown && recorder.held == window
        });
        (prepared, held)
    };
    let planned = match still_plan(gap, seconds, frames) {
        Ok(planned) => planned,
        Err(failure) => return refuse_start(token, failure),
    };
    // The gap enters here; one JSON cannot carry refuses the start with its path.
    let gap = match Finite::at("gap", gap) {
        Ok(gap) => gap,
        Err(failure) => return refuse_start(token, failure),
    };
    let Some((window, display)) = prepared else {
        return refuse_start(token, "capture has no prepared window".to_string());
    };
    if held && on_ui_thread() {
        return refuse_start(
            token,
            "a recording of a new window is started off the UI thread, because the show of the window waits for a step of the UI thread"
                .to_string(),
        );
    }
    let device = match CaptureDevice::new() {
        Ok(device) => Arc::new(device),
        Err(failure) => return refuse_start(token, failure),
    };
    let shown = if held {
        show_held_window(window)
    } else {
        Ok(())
    };
    let (sender, receiver) = mpsc::channel();
    let r = {
        let mut recorder = recorder();
        if recorder.current.is_some() {
            drop(recorder);
            return refuse_start(token, "capture is already running".to_string());
        }
        recorder.sessions += 1;
        let r = Arc::new(Recording {
            session: format!("capture-{}", recorder.sessions),
            directory: PathBuf::from(directory),
            window,
            display,
            gap,
            planned,
            device,
            state: Mutex::new(RecordingState {
                start: 0,
                rows: vec![StillRow::default(); planned],
                next: 0,
                outcomes: 0,
                in_flight: 0,
                written: 0,
                closed: false,
                requests_done: false,
                first_settled: false,
                stop_armed: false,
                stop_reached: false,
                stop_after: 0,
                profiles: HashSet::new(),
            }),
            changed: Condvar::new(),
            ended: AtomicBool::new(false),
            sources: Mutex::new(HashMap::new()),
            frames: Mutex::new(Some(sender)),
            writer: Mutex::new(None),
            plan: Mutex::new(None),
        });
        recorder.current = Some(r.clone());
        r
    };
    emit_lifecycle(&r, "start", Level::Debug, None, None);
    let writer = r.clone();
    *lock(&r.writer) = Some(crate::routine::spawn_named("capture-writer", move || {
        write_frames(&writer, &receiver)
    }));
    // The plan starts at the request of still 0; the thread of the plan requests stills 1 and later at their planned times whether or
    // not still 0 has completed.
    {
        let mut state = lock(&r.state);
        state.start = capture_now();
        state.next = 1;
        state.in_flight = 1;
        state.requests_done = planned == 1;
    }
    if planned > 1 {
        let plan = r.clone();
        *lock(&r.plan) = Some(crate::routine::spawn_named("capture-plan", move || {
            request_stills(&plan)
        }));
    }
    match shown {
        Ok(()) => {
            let first = r.clone();
            crate::routine::spawn_named("capture-still", move || take_still(&first, 0));
        }
        Err(failure) => {
            {
                let mut state = lock(&r.state);
                state.in_flight -= 1;
                state.rows[0].requested = state.start;
                state.rows[0].windows = Some(Vec::new());
            }
            settle_still(&r, 0, Some(failure));
        }
    }
    let failure = {
        let mut state = lock(&r.state);
        let mut end = None;
        while !state.first_settled {
            end = end_of(token);
            if end.is_some() {
                break;
            }
            state = r
                .changed
                .wait(state)
                // default: a poisoned lock still holds the state that the panicking thread left, which the wait reads.
                .unwrap_or_else(PoisonError::into_inner);
        }
        let failure = match end {
            Some(end) if !state.first_settled => {
                let message = ended_wait("the first still was not written", &end);
                recorder().errors.push(message.clone());
                Some(message)
            }
            _ if state.rows[0].outcome != Outcome::Written => state.rows[0].failure.clone(),
            _ => None,
        };
        forget_ends(&mut recorder(), token);
        failure
    };
    match failure {
        None => Ok(()),
        Some(failure) => {
            finish_recording(&r);
            Err(failure)
        }
    }
}

/// Stops the recording and returns the number of written frames. With after above 0 it waits until a still requested at or after
/// after (ms) completed, the plan ended without one, or the recording ended. The error of the recording fails the stop, which has
/// ended the recording all the same.
pub fn stop(after: f64, token: u64) -> Result<i32, String> {
    end(after, token).map_err(|e| format!("capture stop failed: {e}"))
}

fn end(after: f64, token: u64) -> Result<i32, String> {
    let current = {
        let mut recorder = recorder();
        let current = recorder.current.clone();
        if current.is_none() {
            recorder.errors.push("capture is not running".to_string());
            forget_ends(&mut recorder, token);
        }
        current
    };
    let Some(r) = current else {
        capture_error("capture", "capture is not running");
        return Err("capture is not running".to_string());
    };
    let reason = (after > 0.0).then(|| format!("after {after:.3} ms"));
    emit_lifecycle(&r, "stop", Level::Debug, None, reason.as_deref());
    if after > 0.0 {
        let after_time = (after * 1e6) as u64;
        let mut state = lock(&r.state);
        state.stop_after = after_time;
        state.stop_armed = true;
        state.stop_reached = state
            .rows
            .iter()
            .any(|row| row.completed != 0 && row.requested >= after_time);
        let mut wait_ended = None;
        let (reached, ended) = loop {
            let reached = state.stop_reached;
            let ended = state.requests_done && state.outcomes == state.next && state.in_flight == 0;
            if reached || ended {
                break (reached, ended);
            }
            if let Some(end) = end_of(token) {
                wait_ended = Some(end);
                break (false, false);
            }
            state = r
                .changed
                .wait(state)
                // default: a poisoned lock still holds the state that the panicking thread left, which the wait reads.
                .unwrap_or_else(PoisonError::into_inner);
        };
        let last = state
            .rows
            .iter()
            .filter(|row| row.requested != 0)
            .map(|row| row.requested)
            .next_back()
            // default: a recording whose stills were not requested ended at 0, a time that was not read.
            .unwrap_or(0);
        drop(state);
        let failed = !recorder().errors.is_empty();
        if let Some(end) = wait_ended {
            set_capture_error(&ended_wait(
                "no still was requested at the requested time",
                &end,
            ));
        } else if !reached && ended && !failed {
            set_capture_error(&format!(
                "the recording ended at {:.3} ms, before the requested time {after:.3} ms",
                last as f64 / 1e6
            ));
        }
    }
    forget_ends(&mut recorder(), token);
    let written = finish_recording(&r);
    let failure = recorder().errors.join("; ");
    if failure.is_empty() {
        Ok(written)
    } else {
        Err(failure)
    }
}

/// Ends the wait of the call of token with reason, from any thread.
pub fn end_wait(token: u64, reason: &str) {
    let reason = if reason.is_empty() {
        "its wait ended"
    } else {
        reason
    };
    let current = {
        let mut recorder = recorder();
        recorder.ends.insert(token, reason.to_string());
        CHANGED.notify_all();
        recorder.current.clone()
    };
    super::capture::wake_stills();
    if let Some(r) = current {
        {
            let _state = lock(&r.state);
            r.changed.notify_all();
        }
        r.wake_sources();
    }
}

/// Clears the state of the hold of this file, after the hold of the show ended.
fn forget_hold() {
    let mut recorder = recorder();
    recorder.hold_set = false;
    recorder.held_shown = false;
    recorder.held = 0;
    CHANGED.notify_all();
}

/// Holds the next show of a window that is not shown. It fails while a recording runs or a hold is set.
pub fn hold_new_window() -> Result<(), String> {
    let operation = "capture hold of a new window failed";
    {
        let mut recorder = recorder();
        if recorder.current.is_some() {
            return Err(format!("{operation}: capture is already running"));
        }
        // The failure of the wait that this hold begins is the error of the recordings, so the hold begins it without the failures
        // of earlier waits, as the start of a recording does.
        recorder.errors.clear();
        recorder.hold_set = true;
        recorder.held_shown = false;
        recorder.held = 0;
    }
    let held = hold_next_show(Box::new(|window| {
        let mut recorder = recorder();
        recorder.held = window;
        recorder.held_shown = true;
        CHANGED.notify_all();
    }));
    if !held {
        recorder().hold_set = false;
        return Err(format!(
            "{operation}: a new window is already held for a recording"
        ));
    }
    Ok(())
}

/// Waits until a show was held and returns the held window. The end of the wait of token ends the hold.
pub fn wait_new_window(token: u64) -> Result<isize, String> {
    let (result, held) = {
        let mut recorder = recorder();
        let result = if !recorder.hold_set {
            Err("no new window is held for a recording".to_string())
        } else {
            let mut end = None;
            while recorder.hold_set && !recorder.held_shown {
                end = recorder.ends.get(&token).cloned();
                if end.is_some() {
                    break;
                }
                recorder = CHANGED
                    .wait(recorder)
                    // default: a poisoned lock still holds the state that the panicking thread left, which the wait reads.
                    .unwrap_or_else(PoisonError::into_inner);
            }
            if recorder.held_shown {
                Ok(recorder.held as isize)
            } else if let Some(end) = end {
                Err(ended_wait("no new window was shown", &end))
            } else {
                Err("no new window was shown before the hold ended".to_string())
            }
        };
        let held = recorder.hold_set;
        forget_ends(&mut recorder, token);
        (result, held)
    };
    if let Err(failure) = &result {
        set_capture_error(failure);
        if held {
            release_new_window();
        }
    }
    result
}

/// Ends the hold at once, from any thread: a held window goes on the screen in a step of the UI thread.
pub fn release_new_window() {
    let posted = post(Box::new(|| {
        let window = release_held_show();
        if window != 0 {
            show_now(window);
        }
        forget_hold();
    }));
    if let Err(failure) = posted {
        capture_error(
            "capture hold",
            &format!("the held window was not released: {failure}"),
        );
    }
}

/// The number of planned stills of the recording stopped last without a written frame.
pub fn missed() -> i32 {
    recorder().missed
}

/// The number of stills of the recording stopped last requested more than one gap after their planned time.
pub fn late() -> i32 {
    recorder().late
}

/// The longest interval (ms) between the request times of two consecutive written frames of the recording stopped last.
pub fn longest_gap() -> f64 {
    recorder().longest
}

/// The current time (ms) on the clock of the request and completion times of the stills, the clock of monotonic_ns.
pub fn clock() -> Result<f64, String> {
    monotonic_ns().map(|now| now as f64 / 1e6)
}

/// The events of this process that change whether a window is on the screen, as ranges of WinEvents: its destruction, its show and
/// its hide, the start and the end of its minimize, and its cloak and the end of its cloak.
const SHOWN_EVENTS: [(u32, u32); 3] = [
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
];

/// A wait of show_held_window, with its WinEvent hooks.
struct ShownWait {
    hooks: Vec<HWINEVENTHOOK>,
    done: mpsc::Sender<Result<(), String>>,
}

thread_local! {
    /// The waits of show_held_window, by window. Only the UI thread reads and changes them.
    static SHOWN_WAITS: RefCell<HashMap<Handle, ShownWait>> = RefCell::default();
}

/// Ends the wait of show_held_window for window with its result.
fn end_shown_wait(window: Handle, result: Result<(), String>) {
    let Some(wait) = SHOWN_WAITS.with(|waits| waits.borrow_mut().remove(&window)) else {
        return;
    };
    for hook in wait.hooks {
        if !unsafe { UnhookWinEvent(hook) }.as_bool() {
            capture_error(
                "capture hold",
                "a WinEvent hook of the held window was not removed",
            );
        }
    }
    answer_show(&wait.done, result);
}

/// Answers the wait of show_held_window; a wait that ended no longer reads its answer, which is recorded.
fn answer_show(done: &mpsc::Sender<Result<(), String>>, result: Result<(), String>) {
    if done.send(result).is_err() {
        capture_error(
            "capture hold",
            "the show of the held window ended after its wait",
        );
    }
}

unsafe extern "system" fn shown_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    let key = window.0 as Handle;
    let waited = SHOWN_WAITS.with(|waits| waits.borrow().contains_key(&key));
    if !waited || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    if event == EVENT_OBJECT_DESTROY {
        return end_shown_wait(
            key,
            Err(format!(
                "the held window {key} was destroyed before it was on the screen"
            )),
        );
    }
    match on_screen(window) {
        Ok(true) => end_shown_wait(key, Ok(())),
        Ok(false) => {}
        Err(failure) => end_shown_wait(key, Err(failure)),
    }
}

/// Shows the held window on the UI thread and returns once it is on the screen: the host may cloak a new window until its page is
/// drawn, so the show alone does not put it there.
fn show_held_window(window: Handle) -> Result<(), String> {
    let (done, shown) = mpsc::channel();
    post(Box::new(move || {
        let released = release_held_show();
        forget_hold();
        if released != window {
            return answer_show(
                &done,
                Err(format!("the held window {window} is no longer held")),
            );
        }
        let native = HWND(window as *mut c_void);
        if !exists(native) {
            return answer_show(
                &done,
                Err(format!(
                    "the held window {window} was destroyed before its recording"
                )),
            );
        }
        show_now(window);
        SHOWN_WAITS.with(|waits| {
            waits.borrow_mut().insert(
                window,
                ShownWait {
                    hooks: Vec::new(),
                    done,
                },
            )
        });
        for (first, last) in SHOWN_EVENTS {
            let hook = unsafe {
                SetWinEventHook(
                    first,
                    last,
                    None,
                    Some(shown_event),
                    GetCurrentProcessId(),
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            if hook.is_invalid() {
                let failure = ::windows::core::Error::from_thread();
                return end_shown_wait(
                    window,
                    Err(format!("SetWinEventHook({first:#x}..{last:#x}): {failure}")),
                );
            }
            SHOWN_WAITS.with(|waits| {
                if let Some(wait) = waits.borrow_mut().get_mut(&window) {
                    wait.hooks.push(hook);
                }
            });
        }
        match on_screen(native) {
            Ok(true) => end_shown_wait(window, Ok(())),
            Ok(false) => {}
            Err(failure) => end_shown_wait(window, Err(failure)),
        }
    }))?;
    shown
        .recv()
        .map_err(|_| format!("the show of the held window {window} ended without its answer"))?
}

#[cfg(test)]
#[path = "capture_recording_test.rs"]
mod tests;
