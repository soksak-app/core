//! The policy file and the gate of the producers of the host (docs/spec/logging.md#classes-and-policy).
//!
//! The policy, the gate and the counts of what the gate refused belong to the shared writer (`soksak_sok::log_policy`). The host adds
//! the policy file: it writes `<config-dir>/log-policy.json` from the setting `diagnostics.log`, watches the file through the file
//! system events of the platform, gives the policy to the native library, and asks the gate of its writer in the producers.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use serde_json::{Value, json};
use soksak_sok::log_policy::SCHEMA;
pub use soksak_sok::log_policy::{Class, Gate, LogPolicy};

use crate::event_log::{EventLog, Level};

/// The gate of the writer of the host, which the producers of the host ask.
static ACTIVE: RwLock<Option<Arc<Gate>>> = RwLock::new(None);

/// Makes the gate of `log` the gate of the producers of the host; `None` removes it, and every gate is open again.
pub(crate) fn use_gate(log: Option<&EventLog>) {
    // default: a lock that a panicking thread poisoned still holds a consistent gate, and the writer must be able to replace it.
    *ACTIVE.write().unwrap_or_else(PoisonError::into_inner) = log.map(EventLog::gate_handle);
}

/// `gate` on the writer of the host. Without a writer every event waits in the start buffer, so every gate is open.
pub fn gate_event(class: Class, level: Level) -> bool {
    // default: a lock that a panicking thread poisoned still holds a consistent gate, and the producers must be able to ask it.
    match &*ACTIVE.read().unwrap_or_else(PoisonError::into_inner) {
        Some(gate) => gate.pass(class, level),
        None => true,
    }
}

/// `enabled` on the writer of the host: whether an event of the class and the level is stored, without a count. A producer that
/// keeps what it measured until it knows the level of the event asks it first, and asks `gate_event` when it builds the event.
pub fn event_enabled(class: Class, level: Level) -> bool {
    // default: a lock that a panicking thread poisoned still holds a consistent gate, and the producers must be able to ask it.
    match &*ACTIVE.read().unwrap_or_else(PoisonError::into_inner) {
        Some(gate) => gate.enabled(class, level),
        None => true,
    }
}

/// The stored level of each class under the gate of the writer of the host, `{<class>: <level>}` with `off` for a class that stores no
/// level; the start value `levels` of a view (docs/spec/native-surfaces.md#view-surfaces). Without a writer every gate is open, so
/// every class stores `trace`.
pub fn stored_levels() -> serde_json::Map<String, Value> {
    levels_from(event_enabled)
}

/// The least severe stored level of each class, which `enabled` answers for each class and level.
pub(crate) fn levels_from(
    enabled: impl Fn(Class, Level) -> bool,
) -> serde_json::Map<String, Value> {
    const LEVELS: [Level; 5] = [
        Level::Trace,
        Level::Debug,
        Level::Info,
        Level::Warn,
        Level::Error,
    ];
    Class::ALL
        .iter()
        .map(|class| {
            let stored = LEVELS
                .iter()
                .find(|level| enabled(*class, **level))
                .map_or("off", |level| level.name());
            (class.as_str().to_string(), json!(stored))
        })
        .collect()
}

/// Writes the policy file as a new file renamed over the path, so a watcher never reads half a policy.
pub fn write_log_policy(path: &Path, policy: &LogPolicy) -> Result<(), String> {
    use std::io::Write;
    let mut options = crate::platform::current()?.private_file_options();
    let directory = path
        .parent()
        .ok_or_else(|| format!("{} has no folder", path.display()))?;
    let temporary = directory.join(format!(".log-policy-{}", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        options.create(true).truncate(true).write(true);
        let mut file = options.open(&temporary)?;
        file.write_all(policy.to_json().as_bytes())?;
        file.sync_all()?;
        soksak_sok::platform::replace_file(&temporary, path)
    })();
    result.map_err(|error| {
        let removed = std::fs::remove_file(&temporary);
        match removed {
            Err(second) if second.kind() != std::io::ErrorKind::NotFound => {
                format!(
                    "{}: {error}; {}: {second}",
                    path.display(),
                    temporary.display()
                )
            }
            _ => format!("{}: {error}", path.display()),
        }
    })
}

/// The refusal of the member `cids` of the action `policy`, the same text in both hosts.
const POLICY_CIDS_REFUSAL: &str = "cids must be a non-empty list of identifiers that are not empty and hold no quote, backslash or control character";

/// The action `policy` of the call `log`: the page sends the policy of its setting `diagnostics.log` as `classes`, with the `cids` of
/// the settings change that brings it, and the host checks it with the rules of the file and writes the file, which every watcher
/// applies (docs/spec/logging.md#classes-and-policy). The writer stores the `cids` in the `log.policy` of that policy.
pub fn set_log_policy(log: &EventLog, request: &Value) -> Result<(), String> {
    let path = log
        .policy_path()
        .ok_or_else(|| "this event writer has no policy file".to_string())?;
    // default: an absent member `classes` is null, which the parse refuses as a member that is not an object.
    let text = json!({"schema": SCHEMA, "classes": request.get("classes").cloned().unwrap_or(Value::Null)})
        .to_string();
    let policy = LogPolicy::parse("the call log", text.as_bytes())?;
    let cids = match request.get("cids") {
        None => Vec::new(),
        Some(Value::Array(items)) if !items.is_empty() => items
            .iter()
            .map(|item| match item.as_str() {
                Some(cid) if crate::event_log::valid_cid(cid) => Ok(cid.to_string()),
                _ => Err(POLICY_CIDS_REFUSAL.to_string()),
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err(POLICY_CIDS_REFUSAL.into()),
    };
    // The cause is named before the file is written, so the load that the write notifies finds it.
    log.set_policy_cause(policy, cids);
    write_log_policy(path, &policy).inspect_err(|_| log.set_policy_cause(policy, Vec::new()))
}

/// The watch of the policy file; dropping it stops the watch.
pub struct LogPolicyWatch {
    stop: Option<Box<dyn FnOnce() + Send>>,
}

impl Drop for LogPolicyWatch {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
    }
}

/// The function that `start_log_policy` calls after each load with `default`, `file` or `error` and the detail: the error
/// text of a refused file, or the policy that is in force.
pub type PolicyApplied = Box<dyn Fn(&str, &str) + Send + Sync>;

/// The `applied` function of `start_log_policy` that sends every policy put in force (a load of the source `default` or `file`) as
/// the host event `log-policy` with `{classes}`; a document of a surface applies it to its own gate (docs/spec/logging.md#policy).
/// A refused file changes no policy and sends nothing.
pub fn log_policy_announcer(
    log: &Arc<EventLog>,
    emit: impl Fn(&str, Value) + Send + Sync + 'static,
) -> PolicyApplied {
    let log = Arc::clone(log);
    Box::new(move |source: &str, _detail: &str| {
        if source == "error" {
            return;
        }
        emit("log-policy", json!({"classes": log.policy().classes()}));
    })
}

/// Applies the policy file of the writer and watches the file: a creation, a write, a replacement or a removal puts the policy of the
/// file (or the default policy, when there is no file) in force. The watch is a file system event of the platform, and no timer reads
/// the file. A file that breaks the format is reported as an error record of the place `log policy` and the policy in force stays.
/// `applied`, when it is given, is called after each load with `default`, `file` or `error`.
pub fn start_log_policy(
    log: &Arc<EventLog>,
    applied: Option<PolicyApplied>,
) -> Result<LogPolicyWatch, String> {
    let path = log
        .policy_path()
        .ok_or_else(|| "the event writer has no policy file".to_string())?
        .to_path_buf();
    // What the previous load found; a notification that leaves it as it was is a repeat of one that led to a read.
    let last = Arc::new(Mutex::new(String::new()));
    let load = {
        let (log, path, last) = (Arc::clone(log), path.clone(), Arc::clone(&last));
        Arc::new(move || {
            // default: a lock that a panicking thread poisoned still holds the last state, which is only compared.
            let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
            let mut source = "file";
            let mut policy = LogPolicy::default();
            let mut failure = String::new();
            // silent: the size and the modification time around the read tell whether a write in place overlapped it; such a read
            // holds a part of the file, and the completion of the write gives the next notification (F1130).
            let stamp = |path: &std::path::Path| {
                // default: a file system that keeps no modification time compares the size alone.
                std::fs::metadata(path).map(|meta| (meta.len(), meta.modified().ok()))
            };
            let before = stamp(&path);
            let read = soksak_sok::platform::read_shared_file(&path);
            if let (Ok(before), Ok(after)) = (&before, &stamp(&path))
                && before != after
            {
                return;
            }
            match read {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => source = "default",
                Err(error) => {
                    source = "error";
                    failure = format!("{}: {error}", path.display());
                }
                // silent: an empty file is a file that a writer truncated and is writing; its completion is the next notification.
                Ok(data) if data.iter().all(u8::is_ascii_whitespace) => return,
                Ok(data) => match LogPolicy::parse(&path.display().to_string(), &data) {
                    Ok(parsed) => policy = parsed,
                    Err(error) => {
                        source = "error";
                        failure = error;
                    }
                },
            }
            let state = if failure.is_empty() {
                format!("{source}:{}", policy.to_json())
            } else {
                format!("{source}:{failure}")
            };
            if *last == state {
                return;
            }
            *last = state.clone();
            if failure.is_empty() {
                log.set_policy(policy, source);
                if let Err(error) = crate::platform::current()
                    .and_then(|system| system.set_native_event_policy(policy.native_levels()))
                {
                    crate::application_log::log_error("log policy", error);
                }
            } else {
                crate::application_log::log_error("log policy", failure);
            }
            if let Some(applied) = applied.as_ref() {
                // The detail is the error text of a refused file, or the policy that is in force.
                applied(source, &state[source.len() + 1..]);
            }
        })
    };
    // The watch is installed before the first load, so a change between the two is not missed.
    let notify = {
        let load = Arc::clone(&load);
        Arc::new(move || {
            let load = Arc::clone(&load);
            crate::routine::spawn_named("log-policy-load", move || load());
        })
    };
    let stop = watch_policy_file(&path, notify)?;
    load();
    Ok(LogPolicyWatch { stop: Some(stop) })
}

/// Calls `notify` after the file at `path` was created, written, replaced, renamed or removed. The file watch library watches the
/// file through its folder and answers after the system holds it, so a write in place right after the creation of the file
/// notifies too (docs/spec/file-watch.md). An error of the watch is reported as an error record of the place `log policy`. The
/// result stops the watch and returns after the last call of `notify`.
fn watch_policy_file(
    path: &std::path::Path,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> Result<Box<dyn FnOnce() + Send>, String> {
    // The watcher is held here and taken out by the stop, so a call of `notify` reads the held paths of a watcher that the stop has
    // not closed yet, and the stop closes it outside the lock.
    let held: Arc<Mutex<Option<soksak_watch::Watcher>>> = Arc::new(Mutex::new(None));
    #[cfg(feature = "diagnostics")]
    let observed = Arc::clone(&held);
    let watcher = soksak_watch::Watcher::new(
        move |_| {
            #[cfg(feature = "diagnostics")]
            {
                // default: a lock that a panicking thread poisoned still holds the watcher, which is only read; the panic hook
                // records the panic.
                let watcher = observed.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(watcher) = watcher.as_ref() {
                    match watcher.held() {
                        Ok(paths) => crate::log_policy_watch_hook::observe(&paths),
                        Err(error) => crate::application_log::log_error("log policy", error),
                    }
                }
            }
            notify();
        },
        |error| crate::application_log::log_error("log policy", error),
    )
    .map_err(|error| format!("watch {}: {error}", path.display()))?;
    watcher
        .watch(&[path.to_path_buf()], false)
        .map_err(|error| format!("watch {}: {error}", path.display()))?;
    // default: a lock that a panicking thread poisoned still holds the slot of the watcher, which is only set.
    *held.lock().unwrap_or_else(PoisonError::into_inner) = Some(watcher);
    let path = path.to_path_buf();
    Ok(Box::new(move || {
        // default: a lock that a panicking thread poisoned still holds the watcher, which is taken out to be closed.
        let watcher = held.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(watcher) = watcher
            && let Err(error) = watcher.close()
        {
            crate::application_log::log_error(
                "log policy",
                format!("watch {}: close: {error}", path.display()),
            );
        }
    }))
}

#[cfg(test)]
#[path = "log_policy_levels_test.rs"]
mod levels_tests;
