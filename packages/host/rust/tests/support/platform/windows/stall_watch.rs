//! The scenarios of tests/stall_watch_test.rs on Windows: the task window of the UI thread, which is the main thread of the child
//! process, and the held main thread of the child, and the records that the watch stores for the scenario. The heartbeat of the
//! platform posts a message to the task window, and the dispatch of that message by the message loop of the thread is its answer
//! (src/platform/windows/stall_sample.rs). Windows reports the start of the wait of a message loop to no other thread, so the watch
//! sends its heartbeat also while the loop waits, and the loop answers it at once (docs/spec/logging.md#catalog, stalls).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use soksak_host::event_log::EventLog;
use soksak_host::event_record::{emit_host, use_host_event_log};
use soksak_host::platform;
use soksak_host::stall_watch::{StallWatchOptions, start_stall_watch};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    TranslateMessage,
};

use crate::main_thread::{self, MainTest};
use crate::{folder, records};

/// The environment variable that names the scenario that a child process runs.
const SCENARIO: &str = "SOKSAK_STALL_SCENARIO";
/// The environment variable that names the configuration folder of the scenario.
const CONFIG: &str = "SOKSAK_STALL_CONFIG";
/// Dispatches each message of the calling thread that waits, the heartbeat of the watch to the task window included.
fn dispatch() {
    let mut message = MSG::default();
    // SAFETY: message receives each message of the thread, which the loop dispatches to its window.
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
        let _translated = unsafe { TranslateMessage(&message) };
        // SAFETY: the message came from PeekMessageW of this thread.
        unsafe { DispatchMessageW(&message) };
    }
}

/// Runs the message loop of the calling thread, which must be the main thread, for `duration`: the loop waits for a message of the
/// thread while it has none, and dispatches each message. The run is timed, because what it shows is that no stall is recorded while
/// the loop waits, an absence that no event signals.
fn pump(duration: Duration) -> Result<(), String> {
    let end = Instant::now() + duration;
    while let Some(rest) = end.checked_duration_since(Instant::now()) {
        let wait = u32::try_from(rest.as_millis())
            .map_err(|_| format!("the run of the message loop of {duration:?} is too long"))?;
        // SAFETY: the wait returns at the next message of the thread or after the rest of the time.
        unsafe { MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT) };
        dispatch();
    }
    Ok(())
}

/// The names of the records that the watch stored, and a notice of each record: the condition variable for a thread that holds the
/// main thread, and the event for the message loop, which waits for it beside the messages of the thread.
struct Names {
    stored: Mutex<Vec<String>>,
    changed: Condvar,
    noticed: OwnedEvent,
}

/// An auto-reset event, which the drop closes.
struct OwnedEvent(HANDLE);

// SAFETY: an event handle is valid on every thread of the process until it is closed.
unsafe impl Send for OwnedEvent {}
// SAFETY: SetEvent and the waits on the handle may run on several threads at once.
unsafe impl Sync for OwnedEvent {}

impl Drop for OwnedEvent {
    fn drop(&mut self) {
        // default: a close that fails leaves only a handle that the process ends with.
        // SAFETY: the handle is the event that CreateEventW made, and nothing uses it after the drop.
        let _closed = unsafe { CloseHandle(self.0) };
    }
}

impl Names {
    fn counted(stored: &[String], name: &str) -> usize {
        stored.iter().filter(|stored| *stored == name).count()
    }
}

/// The watch of a scenario with the real platform and the real event log, and the count of the records that the watch stored,
/// which the scenario waits for.
struct Run {
    log: Arc<EventLog>,
    stop: Option<Box<dyn FnOnce() + Send>>,
    names: Arc<Names>,
}

impl Run {
    /// Starts the task window of the main thread, the event log of the configuration folder with every level stored and the
    /// watch of the main thread with the heartbeat of the platform.
    fn start(config: &Path) -> Result<Run, String> {
        let system = platform::current()?;
        // The first work that the main thread queues starts the task window on the main thread, which the heartbeat posts to.
        system.enqueue_ui(Box::new(|| {}))?;
        let log = records::start_writer(config);
        // SAFETY: the event has no name and no security attributes.
        let noticed = unsafe { CreateEventW(None, false, false, None) }
            .map_err(|e| format!("the event of the records: {e}"))?;
        let names = Arc::new(Names {
            stored: Mutex::new(Vec::new()),
            changed: Condvar::new(),
            noticed: OwnedEvent(noticed),
        });
        let emitted = Arc::clone(&names);
        let stop = start_stall_watch(StallWatchOptions {
            heartbeat: Box::new(move || {
                let (now, answered) = system.stall_heartbeat()?;
                Ok((Duration::from_nanos(now), Duration::from_nanos(answered)))
            }),
            await_awake: Box::new(move || system.stall_await_awake()),
            schedule: Box::new(move || system.stall_schedule()),
            sample: Arc::new(move |path| system.sample_threads(path)),
            moment: None,
            folder: config.join("logs"),
            emit_host: Arc::new(move |level, name, fields| {
                emit_host(level, name, fields);
                emitted.stored.lock().unwrap().push(name.to_string());
                emitted.changed.notify_all();
                // default: a set that fails leaves the message loop waiting, which the limit of the runner ends.
                // SAFETY: the event lives as long as the names.
                let _set = unsafe { SetEvent(emitted.noticed.0) };
            }),
            stop_waits: None,
        });
        Ok(Run {
            log,
            stop: Some(Box::new(stop)),
            names,
        })
    }

    /// The names of the records that the watch stored, in order.
    fn joined(&self) -> String {
        self.names.stored.lock().unwrap().join(",")
    }

    /// Holds the main thread, so that it runs no message loop, until the watch stored `count` records of `name`.
    fn hold_until(&self, name: &str, count: usize) -> Result<(), String> {
        let mut stored = self.names.stored.lock().unwrap();
        while Names::counted(&stored, name) < count {
            stored = self.names.changed.wait(stored).unwrap();
        }
        Ok(())
    }

    /// Runs the message loop until the watch stored `count` records of `name`.
    fn pump_until(&self, name: &str, count: usize) -> Result<(), String> {
        while Names::counted(&self.names.stored.lock().unwrap(), name) < count {
            // SAFETY: the wait returns at the next record of the watch or at the next message of the thread.
            unsafe {
                MsgWaitForMultipleObjects(
                    Some(&[self.names.noticed.0]),
                    false,
                    INFINITE,
                    QS_ALLINPUT,
                )
            };
            dispatch();
        }
        Ok(())
    }

    /// Stops the watch, which waits for its running sample, and ends the event log, which stores what the watch stored.
    fn finish(mut self) -> Result<(), String> {
        if let Some(stop) = self.stop.take() {
            stop();
        }
        use_host_event_log(None);
        self.log.flush()?;
        self.log.close();
        Ok(())
    }
}

/// Runs the message loop, which waits for messages, and holds the main thread from a time on: the watch records the stall and
/// its sample, and when the main thread runs the message loop again, the end of the stall.
fn blocked(config: &Path) -> Result<(), String> {
    let run = Run::start(config)?;
    // The loop waits for 2 s, longer than a stall, and dispatches each heartbeat when it arrives, so the wait is no stall.
    pump(Duration::from_secs(2))?;
    if !run.joined().is_empty() {
        return Err(format!(
            "the watch stored {:?} for a main thread that ran its message loop",
            run.joined()
        ));
    }
    // The thread is held from here: the heartbeat of the watch is late by a second and the sample of that stall ends.
    run.hold_until("host.stall.sampled", 1)?;
    // The main thread dispatches again, which is the end of the stall.
    run.pump_until("host.stall.resumed", 1)?;
    run.finish()
}

/// Runs the scenario of a child process on the main thread.
fn run_scenario(name: &str) -> Result<(), String> {
    let config = std::env::var_os(CONFIG).map(PathBuf::from).ok_or_else(|| {
        format!("the stall scenario {name:?} has no configuration folder in {CONFIG}")
    })?;
    match name {
        "blocked" => blocked(&config),
        _ => Err(format!("unknown stall scenario {name:?}")),
    }
}

/// A record of the watch in the event log.
struct Record {
    name: String,
    level: String,
    fields: Value,
}

impl Record {
    /// A field of the record, which the event log stores as a number.
    fn milliseconds(&self, key: &str) -> Result<u64, String> {
        self.fields[key].as_u64().ok_or_else(|| {
            format!(
                "{} field {key} is {}, want a number",
                self.name, self.fields[key]
            )
        })
    }

    /// Requires the late_ms of a stall found by a heartbeat that is one second or more late, at most one beat and the scheduling
    /// of a loaded system after the threshold. The exact values are the cases of the table test of the step.
    fn require_late(&self) -> Result<(), String> {
        let late = self.milliseconds("late_ms")?;
        if !(1000..2000).contains(&late) {
            return Err(format!(
                "late_ms {late} of a main thread that did not turn, want 1000 up to 2000"
            ));
        }
        Ok(())
    }

    /// Requires the watch_late_ms of a watch that wakes on time, which is less than a beat.
    fn require_watch_on_time(&self) -> Result<(), String> {
        let late = self.milliseconds("watch_late_ms")?;
        if late >= 250 {
            return Err(format!(
                "watch_late_ms {late}, want a watch that wakes on time"
            ));
        }
        Ok(())
    }

    /// Requires the record of a sample that ended without an error and wrote its file.
    fn require_sample(&self) -> Result<(), String> {
        let path = self.fields["path"].as_str().unwrap_or_default();
        if !path.contains("stall-host-") {
            return Err(format!(
                "the sample path is {path:?}, want a stall-host file"
            ));
        }
        if let Some(failure) = self.fields.get("error") {
            return Err(format!("the sample reports {failure}"));
        }
        // The sample of the platform takes ten snapshots over one second.
        let sampled = self.milliseconds("sample_ms")?;
        if sampled < 900 {
            return Err(format!(
                "sample_ms {sampled} of a sample of one second, want 900 or more"
            ));
        }
        std::fs::metadata(path).map_err(|error| format!("the sample file: {error}"))?;
        Ok(())
    }
}

/// Requires the names of the records that the scenario stored.
fn require_names(records: &[Record], want: &str, meaning: &str) -> Result<(), String> {
    let got = records
        .iter()
        .map(|record| record.name.as_str())
        .collect::<Vec<_>>()
        .join(",");
    if got != want {
        return Err(format!("events {got:?}, want {meaning}"));
    }
    Ok(())
}

/// Requires the level of each record: the stall and its dump are warnings, which the policy stores through the gate exception of
/// passes_every_gate, and the end of the stall is info.
fn require_levels(records: &[Record]) -> Result<(), String> {
    for record in records {
        let want = if record.name == "host.stall.resumed" {
            "info"
        } else {
            "warn"
        };
        if record.level != want {
            return Err(format!("{} at {}, want {want}", record.name, record.level));
        }
    }
    Ok(())
}

/// Runs the scenario in a child process of this test binary with the configuration folder `config`, which the caller keeps until
/// it has judged the files of the records, and returns the records of the watch in the event log of that folder.
fn records_of(config: &folder::Folder, scenario: &str) -> Result<Vec<Record>, String> {
    let output = Command::new(std::env::current_exe().map_err(|error| error.to_string())?)
        .env(SCENARIO, scenario)
        .env(CONFIG, config.path())
        .output()
        .map_err(|error| format!("start the child {scenario}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "child {scenario} ended with {:?}, output {:?}, error output {:?}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let events = records::read_events(&records::event_log_path(config.path()));
    Ok(events
        .into_iter()
        .filter(|event| {
            event["event"]
                .as_str()
                .is_some_and(|name| name.starts_with("host.stall"))
        })
        .map(|event| Record {
            name: event["event"].as_str().unwrap_or_default().to_string(),
            level: event["level"].as_str().unwrap_or_default().to_string(),
            fields: event["fields"].clone(),
        })
        .collect())
}

// A message loop that waits for 2 s stores nothing, a main thread that the child then holds is a stall with its sample, and the
// next dispatch of the loop ends it.
// contract: host.stall.recorded-without-a-check, host.stall.watch-late-separates-blocked-main, host.stall.carries-priority, host.stall.resumed-carries-cpu
fn a_blocked_main_thread_is_recorded_with_its_stacks_and_its_end() -> Result<(), String> {
    let config = folder::Folder::new();
    let records = records_of(&config, "blocked")?;
    require_names(
        &records,
        "host.stall,host.stall.sampled,host.stall.resumed",
        "the stall, its sample and its end",
    )?;
    records[0].require_late()?;
    // The watch wakes on every beat while the main thread is blocked, so its own wake is not late by a beat.
    records[0].require_watch_on_time()?;
    // The real platform reads the schedule of the process: the stall carries its priority and the end its CPU time.
    if !records[0].fields["priority"].is_number() {
        return Err(format!(
            "the stall carries no priority: {}",
            records[0].fields
        ));
    }
    records[2].milliseconds("cpu_ms")?;
    records[1].require_sample()?;
    let (stalled, late) = (
        records[2].milliseconds("stalled_ms")?,
        records[0].milliseconds("late_ms")?,
    );
    if stalled < late {
        return Err(format!(
            "stalled_ms {stalled} is shorter than late_ms {late} of the same stall"
        ));
    }
    require_levels(&records)
}

const TESTS: &[MainTest] = &[(
    "a_blocked_main_thread_is_recorded_with_its_stacks_and_its_end",
    a_blocked_main_thread_is_recorded_with_its_stacks_and_its_end,
)];

/// Runs the scenario that the environment names, as a child process does, or the tests of this target.
pub fn main() {
    if let Some(name) = std::env::var_os(SCENARIO) {
        if let Err(error) = run_scenario(&name.to_string_lossy()) {
            println!("{error}");
            std::process::exit(2);
        }
        std::process::exit(0);
    }
    main_thread::run(TESTS);
}
