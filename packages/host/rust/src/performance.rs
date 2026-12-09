//! The switch and the sampler of the performance trace (docs/spec/performance-trace.md). The process holds the switch; an
//! observation is an event of the event log while the switch is on. The page turns it on and off with the call `performance`.

use crate::platform;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

static ON: AtomicBool = AtomicBool::new(false);
/// Orders the requests of the page to switch the trace.
static SWITCHING: Mutex<()> = Mutex::new(());
/// Held by each test that switches the trace or reads what the trace stored. The switch belongs to the process, so a test
/// that switches it while another test runs would change what the other test stores.
#[cfg(test)]
static TEST_SWITCH: Mutex<()> = Mutex::new(());

#[cfg(test)]
thread_local! {
    /// Whether this thread holds `TEST_SWITCH`. A switch of the trace asks it, so a test that does not hold the lock fails on its
    /// first call instead of on the rare run that overlaps another test.
    static HOLDS_TEST_SWITCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The hold of a lib test on the switch of the trace, while the value lives.
#[cfg(test)]
pub(crate) struct TestSwitch(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

#[cfg(test)]
pub(crate) fn test_switch() -> TestSwitch {
    // default: a test that panicked while it held the switch leaves the lock poisoned; the next test still takes the switch,
    // which holds no data, and the panic fails the earlier test.
    let switch = TEST_SWITCH.lock().unwrap_or_else(PoisonError::into_inner);
    HOLDS_TEST_SWITCH.set(true);
    TestSwitch(switch)
}

#[cfg(test)]
impl Drop for TestSwitch {
    fn drop(&mut self) {
        HOLDS_TEST_SWITCH.set(false);
    }
}

/// Fails a test whose thread switches the trace or the sampler without holding `test_switch`.
#[cfg(test)]
fn require_test_switch() {
    assert!(
        HOLDS_TEST_SWITCH.get(),
        "a test switches the trace or the sampler only while it holds test_switch"
    );
}

/// The performance trace of a lib test, turned on while the value lives; the value holds `test_switch`. The switch controls
/// the `host.trace` events (docs/spec/performance-trace.md#the-switch), so a test that reads them turns it on.
#[cfg(test)]
pub(crate) struct TestTrace(#[allow(dead_code)] TestSwitch);

#[cfg(test)]
pub(crate) fn test_trace() -> TestTrace {
    let switch = test_switch();
    command(json!({"action": "on"})).unwrap();
    TestTrace(switch)
}

#[cfg(test)]
impl Drop for TestTrace {
    fn drop(&mut self) {
        if let Err(error) = command(json!({"action": "off"})) {
            eprintln!("turning off the performance trace after the test failed: {error}");
        }
    }
}

/// Whether the trace of this process is on.
pub fn enabled() -> bool {
    ON.load(Ordering::Acquire)
}

/// Builds and stores an observation only while the trace is on, as an event of the event log (`host.trace.<event>`,
/// `host.sampler.<event>`), and reports an error. The measured operation goes on.
pub fn observe(layer: &str, fields: impl FnOnce() -> Value) {
    observe_checked(layer, || Ok(fields()));
}

/// Like [`observe`], for fields that take a number through `Finite::at` of json_write.rs: a number JSON cannot carry refuses the
/// observation with its path, which enters the application log, and the measured operation goes on.
pub fn observe_checked(layer: &str, fields: impl FnOnce() -> Result<Value, String>) {
    if !enabled() {
        return;
    }
    // The observation is of the class call at the level debug: a policy that does not store it builds no fields.
    if !crate::log_policy::gate_event(
        crate::log_policy::Class::Call,
        crate::event_log::Level::Debug,
    ) {
        return;
    }
    if let Err(error) = fields().and_then(|fields| crate::event_record::emit_trace(layer, fields)) {
        crate::application_log::log_error("performance trace", error);
    }
}

/// Runs the switch requests of the page in the order they arrive. The events of the page travel through the call `log`
/// (event_relay.rs), not through this call. Turning the trace on stores the event `host.trace.on` and starts the sampler;
/// turning it off stores `host.trace.off` before the switch goes off.
pub fn command(request: Value) -> Result<Value, String> {
    #[cfg(test)]
    require_test_switch();
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .ok_or("action must be on or off")?;
    if !["on", "off"].contains(&action) {
        return Err(format!("action must be on or off, not {action}"));
    }
    // default: a lock that a panicking thread poisoned still holds nothing, and the switch of the trace is an atomic
    // store beside it; the panic hook records the panic.
    let _switching = SWITCHING.lock().unwrap_or_else(PoisonError::into_inner);
    match action {
        "on" => {
            if !ON.swap(true, Ordering::AcqRel) {
                observe("host", || json!({"event": "on"}));
                crate::routine::count_work(true);
                start_sampler();
            }
        }
        "off" => {
            if enabled() {
                observe("host", || json!({"event": "off"}));
                ON.store(false, Ordering::Release);
                end_sampler();
                crate::routine::count_work(false);
            }
        }
        _ => unreachable!("validated performance action"),
    }
    Ok(Value::Null)
}

/// Converts at to ISO-8601 (milliseconds). A time before the epoch cannot be written in this format, so it is an error.
pub fn timestamp(at: SystemTime) -> Result<String, String> {
    let since = at
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("clock is before the Unix epoch: {error}"))?;
    let millis_total = since.as_millis();
    let days = (millis_total / 86_400_000) as i64;
    let millis_day = (millis_total % 86_400_000) as u32;
    let (year, month, day) = civil_from_days(days);
    Ok(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        millis_day / 3_600_000,
        (millis_day % 3_600_000) / 60_000,
        (millis_day % 60_000) / 1_000,
        millis_day % 1_000
    ))
}

/// Converts the number of days into year, month and day (civil_from_days by Howard Hinnant).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// The sampler stores the resident size of the host every 5 seconds while the trace is on. It ends with the switch: turning
/// the trace off waits until the thread returned, and turning it on again starts a new one. A message on `stop` brings a new
/// interval to the wait of the thread, and the end of the channel stops it.
struct Sampler {
    stop: std::sync::mpsc::Sender<()>,
    thread: std::thread::JoinHandle<()>,
}

static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

/// The time between two samples of the sampler (docs/spec/performance-trace.md).
const SAMPLER_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

/// The time between two samples, in nanoseconds; zero is `SAMPLER_INTERVAL`.
static INTERVAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The observer of the samples of the sampler.
pub type SampleObserver = Box<dyn Fn() + Send>;

/// The samples that the sampler stored since it started, and the observer that hears each of them.
struct SampleWatch {
    samples: u64,
    observer: Option<SampleObserver>,
}

static SAMPLE_WATCH: Mutex<SampleWatch> = Mutex::new(SampleWatch {
    samples: 0,
    observer: None,
});

/// Sets the time between two samples of the sampler, and zero takes the 5 seconds of the trace again. A sampler that waits
/// starts its wait again with the new time and takes no sample for the change. A check sets the time as its input instead of
/// waiting for it to pass.
pub fn set_sampler_interval(interval: std::time::Duration) {
    INTERVAL.store(
        // default: a time beyond the nanoseconds that a u64 holds (585 years) waits the longest time that the count holds.
        u64::try_from(interval.as_nanos()).unwrap_or(u64::MAX),
        Ordering::SeqCst,
    );
    if let Some(sampler) = SAMPLER
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sampler, which the change only reads; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        && sampler.stop.send(()).is_err()
    {
        // The thread of a sampler that ended holds no wait any more; the end of the switch joins it.
        crate::application_log::log_info(
            "performance trace",
            "the sampler ended before its interval changed",
        );
    }
}

/// Sets the observer that the sampler calls after each sample it stored. A sampler that stored a sample since it started calls
/// it at once. It runs on the thread of the sampler or of the caller, so it must not wait. A check of what the sampler does
/// not do between two samples starts from this event.
pub fn set_on_sample(observer: Option<SampleObserver>) {
    // default: a lock that a panicking thread poisoned still holds the count and the observer, which the call replaces; the
    // panic hook records the panic.
    let mut watch = SAMPLE_WATCH.lock().unwrap_or_else(PoisonError::into_inner);
    if watch.samples > 0
        && let Some(observer) = &observer
    {
        observer();
    }
    watch.observer = observer;
}

/// Counts a sample of the sampler and tells the observer.
fn sampled() {
    // default: a lock that a panicking thread poisoned still holds the count and the observer; the panic hook records the
    // panic.
    let mut watch = SAMPLE_WATCH.lock().unwrap_or_else(PoisonError::into_inner);
    watch.samples += 1;
    if let Some(observer) = &watch.observer {
        observer();
    }
}

/// The time between two samples.
fn sampler_interval() -> std::time::Duration {
    match INTERVAL.load(Ordering::SeqCst) {
        0 => SAMPLER_INTERVAL,
        nanos => std::time::Duration::from_nanos(nanos),
    }
}

fn start_sampler() {
    #[cfg(test)]
    require_test_switch();
    // default: a lock that a panicking thread poisoned still holds the sampler, which the start amends; the panic hook
    // records the panic.
    let mut sampler = SAMPLER.lock().unwrap_or_else(PoisonError::into_inner);
    if sampler.is_some() {
        return;
    }
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    SAMPLE_WATCH
        .lock()
        // default: a lock that a panicking thread poisoned still holds the count, which the start sets again; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .samples = 0;
    // default: a lock that a panicking thread poisoned still holds the last moment, which the start replaces; the panic hook
    // records the panic.
    *WORK_SINCE.lock().unwrap_or_else(PoisonError::into_inner) = Some(process_times());
    let thread = std::thread::Builder::new()
        .name("performance-sampler".into())
        .spawn(move || {
            loop {
                sample();
                sampled();
                // The timeout is the interval of the samples; a message starts the wait again with a new interval, and the
                // end of the channel stops the thread.
                loop {
                    // timer clock performance sample: the sampler measures the process over each interval, so elapsed time is its
                    // input, and each interval ends with its sample.
                    match stopped.recv_timeout(sampler_interval()) {
                        Ok(()) => continue,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        })
        .expect("the thread of the sampler");
    *sampler = Some(Sampler { stop, thread });
}

fn end_sampler() {
    #[cfg(test)]
    require_test_switch();
    let Some(sampler) = SAMPLER
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sampler, which the end takes; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    else {
        return;
    };
    // Dropping the sender ends the channel, which stops the thread at its next wait.
    drop(sampler.stop);
    if sampler.thread.join().is_err() {
        crate::application_log::log_error("performance trace", "the sampler ended with a panic");
    }
}

/// The process registry: every sidecar process the host started or connected to, by pid, with the role and the name that
/// make a memory reading attribute itself. A process leaves the registry when it ends or its connection ends.
static PROCESSES: Mutex<BTreeMap<u32, (String, String)>> = Mutex::new(BTreeMap::new());

/// Names a process for the sampler and stores the event `process` with its role, name and pid, so the samples attribute
/// themselves. Naming a pid again replaces its role and name.
pub fn process_add(role: &str, name: &str, pid: u32) {
    PROCESSES
        .lock()
        // default: a lock that a panicking thread poisoned still holds the process registry, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .insert(pid, (role.to_string(), name.to_string()));
    observe(
        "host",
        || json!({"event": "process", "role": role, "name": name, "pid": pid}),
    );
}

/// Removes a process from the registry; a pid that is not named is ignored because both the end of a process and the end of
/// its connection remove it.
pub fn process_remove(pid: u32) {
    PROCESSES
        .lock()
        // default: a lock that a panicking thread poisoned still holds the process registry, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&pid);
}

/// The processes of one window that the sampler reads: the WebContent process of its page, and the WebContent process of each
/// document web view with the surface and the document of that web view. A process is 0 before it starts.
pub struct WindowProcesses {
    /// The WebContent process of the main page, None for a window without a main page.
    pub page: Option<u32>,
    pub documents: Vec<DocumentProcess>,
}

/// The WebContent process of one document web view of a window: a document region or the page of a view surface, named by
/// its surface and its document.
#[derive(Debug, Eq, PartialEq)]
pub struct DocumentProcess {
    pub surface: String,
    pub document: String,
    pub process: u32,
}

/// Reads the processes of a window. The sampler calls it on its own thread, not on the main thread.
pub type WindowReader = Arc<dyn Fn() -> Result<WindowProcesses, String> + Send + Sync>;

/// The window registry of the sampler: every open window by label, with the reader of its processes.
static WINDOWS: Mutex<BTreeMap<String, WindowReader>> = Mutex::new(BTreeMap::new());

/// Names a window for the sampler, which reads its processes at each sample. Naming a window again replaces its reader.
pub fn window_add(window: &str, read: WindowReader) {
    WINDOWS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the window registry, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .insert(window.to_string(), read);
}

/// Removes a window from the registry when it closes; a label that is not registered is ignored.
pub fn window_remove(window: &str) {
    WINDOWS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the window registry, which the call amends; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .remove(window);
}

/// The moment and the processor time of the process at the last sample of the work of the routines.
static WORK_SINCE: Mutex<Option<(std::time::Instant, std::time::Duration)>> = Mutex::new(None);

/// The moment and the processor time (user and system) that the process used until it.
fn process_times() -> (std::time::Instant, std::time::Duration) {
    let at = std::time::Instant::now();
    match platform::current().and_then(|current| current.processor_time()) {
        Ok(time) => (at, time),
        Err(error) => {
            crate::application_log::log_error(
                "performance trace",
                format!("processor time: {error}"),
            );
            (at, std::time::Duration::ZERO)
        }
    }
}

/// Stores the event `host.sampler.routines`: the wall time and the processor time of the process since the last sample and the
/// work of each named routine in it (docs/spec/performance-trace.md), so the processor time of the process is attributed to its
/// routines through the event log.
fn sample_work() {
    // default: a lock that a panicking thread poisoned still holds the last moment, which the sample replaces; the panic hook
    // records the panic.
    let mut since = WORK_SINCE.lock().unwrap_or_else(PoisonError::into_inner);
    let now = process_times();
    // default: a sample before the first start of the sampler, which a check takes, measures from itself.
    let (at, cpu) = since.replace(now).unwrap_or(now);
    let totals = crate::routine::take_work();
    drop(since);
    observe("sampler", || {
        let routines: Vec<Value> = totals
            .iter()
            .map(|item| json!({"name": item.name, "wakes": item.wakes, "micros": item.micros, "bytes": item.bytes}))
            .collect();
        json!({
            "event": "routines",
            "wall_us": now.0.duration_since(at).as_micros() as i64,
            "cpu_us": now.1.saturating_sub(cpu).as_micros() as i64,
            "routines": routines,
        })
    });
}

/// Stores the work of the routines (`host.sampler.routines`) and the resident size of the host and of every registered process, each
/// as one event `host.sampler.memory`. A process whose size cannot be read is stored with its error.
pub fn sample() {
    sample_work();
    observe("sampler", || memory_record(std::process::id()));
    let named: Vec<(u32, (String, String))> = PROCESSES
        .lock()
        // default: a lock that a panicking thread poisoned still holds the process registry, which the sample reads;
        // the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|(pid, process)| (*pid, process.clone()))
        .collect();
    for (pid, (role, name)) in named {
        observe("sampler", || {
            process_memory(json!({"role": role, "name": name}), pid)
        });
    }
    let windows: Vec<(String, WindowReader)> = WINDOWS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the window registry, which the sample reads; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|(window, read)| (window.clone(), read.clone()))
        .collect();
    for (window, read) in windows {
        match read() {
            Ok(processes) => {
                // A window without a main page has no page process to read.
                if let Some(page) = processes.page {
                    observe("sampler", || {
                        process_memory(json!({"role": "page", "window": window}), page)
                    });
                }
                for document in processes.documents {
                    observe("sampler", || {
                        process_memory(
                            json!({"role": "document", "window": window, "surface": document.surface, "document": document.document}),
                            document.process,
                        )
                    });
                }
            }
            Err(error) => observe(
                "sampler",
                || json!({"event":"memory", "role":"page", "window":window, "error":error}),
            ),
        }
    }
}

/// Adds the memory of pid to the record: rss_kb, footprint_kb and the parts of the footprint, or error when a reading fails. Pid 0 is a web view whose
/// WebContent process has not started, so no process can be read for it and its error says so.
fn process_memory(mut record: Value, pid: u32) -> Value {
    record["event"] = json!("memory");
    record["pid"] = json!(pid);
    if pid == 0 {
        record["error"] = json!(format!("the web process has not started (pid {pid})"));
        return record;
    }
    match footprint(pid) {
        Ok(footprint) => {
            record["rss_kb"] = json!(footprint.resident);
            add_footprint(&mut record, &footprint);
        }
        Err(error) => record["error"] = json!(error),
    }
    record
}

/// The physical footprint of pid with its parts, read through the registered platform implementation.
fn footprint(pid: u32) -> Result<platform::ProcessFootprint, String> {
    platform::current()?.process_footprint(pid)
}

/// Adds footprint_kb and the parts of the footprint to the record (docs/spec/performance-trace.md).
fn add_footprint(record: &mut Value, footprint: &platform::ProcessFootprint) {
    record["footprint_kb"] = json!(footprint.total);
    record["internal_kb"] = json!(footprint.internal);
    record["compressed_kb"] = json!(footprint.compressed);
    record["purgeable_kb"] = json!(footprint.purgeable);
    record["graphics_kb"] = json!(footprint.graphics);
    record["media_kb"] = json!(footprint.media);
    record["network_kb"] = json!(footprint.network);
    record["neural_kb"] = json!(footprint.neural);
}

/// Stores a phase of the life of a surface (`created`, `placed`, `destroyed`) as the event `surface` of the trace. A
/// placement adds the frame `[x, y, w, h]` the host gave the native view and whether the view is visible.
pub fn surface(phase: &str, surface: &str, placement: Option<([f64; 4], bool, Option<f64>)>) {
    observe("host", || surface_record(phase, surface, placement));
}

/// The event `surface` of a phase of the life of a surface. A placement adds the frame the host gave the native view,
/// whether the view is visible, and for a visible view the backing scale whose device pixels the host fitted the frame to. A
/// placement with a number that JSON cannot carry has, in place of its frame and scale, the member `error` with the refusal that
/// names the member.
pub(crate) fn surface_record(
    phase: &str,
    surface: &str,
    placement: Option<([f64; 4], bool, Option<f64>)>,
) -> Value {
    let mut record = json!({"event": "surface", "phase": phase, "surface": surface});
    if let Some((frame, visible, scale)) = placement {
        match placement_members(frame, scale) {
            Ok(members) => {
                for (name, value) in members {
                    // The record keeps its order x, y, w, h, visible, scale.
                    if name == "scale" {
                        record["visible"] = json!(visible);
                    }
                    record[name] = value;
                }
            }
            Err(refusal) => record["error"] = json!(refusal),
        }
        record["visible"] = json!(visible);
    }
    record
}

/// The members x, y, w, h and, for a scale, scale of a placement, or the refusal of the first that JSON cannot carry.
fn placement_members(
    [x, y, w, h]: [f64; 4],
    scale: Option<f64>,
) -> Result<Vec<(&'static str, Value)>, String> {
    let mut members = Vec::new();
    for (name, value) in [("x", x), ("y", y), ("w", w), ("h", h)] {
        members.push((name, crate::json_write::json_number(name, value)?));
    }
    if let Some(scale) = scale {
        members.push(("scale", crate::json_write::json_number("scale", scale)?));
    }
    Ok(members)
}

/// Whether the sampler of the trace runs.
pub fn sampler_running() -> bool {
    SAMPLER
        .lock()
        // default: a lock that a panicking thread poisoned still holds the sampler, which is only read; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

/// The memory event of pid that the sampler records. When the read fails, it records the error instead of the size.
pub fn memory_record(pid: u32) -> Value {
    match footprint(pid) {
        Ok(footprint) => {
            let mut record = json!({"event":"memory", "rss_host_kb":footprint.resident});
            add_footprint(&mut record, &footprint);
            record
        }
        Err(error) => json!({"event":"memory", "error":error}),
    }
}

#[cfg(test)]
#[path = "performance_lock_test.rs"]
mod lock_test;
