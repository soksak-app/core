//! The record of a run of the tool (docs/spec/cli.md#event-log): the event file in the configuration folder that the command
//! targets holds the command with its result, and a panic with its stack.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::event_bounds::cut_text;
use crate::event_log::{EventLog, Level, Options as WriterOptions};
use crate::log_policy::apply_tool_policy;
use crate::replay::set_run_log;
use crate::routine::{PANIC_STATUS, Panic, guard, set_interrupt_recorder, set_recorder};
use crate::{Error, Options, command, config_dir_of};

/// The bound of the arguments and of the error text of a command event (docs/spec/logging.md#bounds).
pub(crate) const CALL_TEXT_BYTES: usize = 1024;

/// The layer and the role of the tool in the event contract, and the bounds of its writer (docs/spec/logging.md#bounds). A run
/// of the tool emits at most a handful of events (`log.open`, `sok.command`, `sok.panic`), so the file is not rotated.
const EVENT_LAYER: &str = "sok";
const EVENT_ROLE: &str = "sok";
const EVENT_QUEUE_EVENTS: usize = 1024;
const EVENT_QUEUE_BYTES: usize = 1 << 20;
const EVENT_BATCH_INTERVAL: Duration = Duration::from_millis(100);

/// The monotonic clock of the records (docs/spec/logging.md#event). A clock that cannot be read is a defect of the
/// platform: it is reported on the standard error (once, because every later event repeats it) and the event stores 0,
/// which the audit of the contract refuses.
fn monotonic_ns() -> u64 {
    static FAILURE: Once = Once::new();
    match crate::platform::current().and_then(|platform| platform.monotonic_nanos()) {
        Ok(nanos) => nanos,
        Err(error) => {
            FAILURE.call_once(|| {
                eprintln!("event writer: the monotonic clock cannot be read: {error}")
            });
            0
        }
    }
}

/// Starts the writer of the tool in `logs/sok-<boot>.jsonl` of the configuration folder `config`; the boot identifier is
/// the start time in Unix nanoseconds and the process identifier, so a sok that replaces itself through exec in the same second, with
/// the same process identifier, names another file.
pub fn start_tool_event_log(config: &Path) -> Result<EventLog, String> {
    // default: a clock before the epoch is a defect of the machine; the boot then starts at 0 and the audit refuses the lines.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let log = EventLog::start(WriterOptions {
        directory: config.join("logs"),
        role: EVENT_ROLE.into(),
        boot: format!("{nanos}-{}", std::process::id()),
        layer: EVENT_LAYER,
        clock: monotonic_ns,
        spawn: |body| Ok(crate::routine::spawn_named("event-log-writer", body)),
        queue_events: EVENT_QUEUE_EVENTS,
        queue_bytes: EVENT_QUEUE_BYTES,
        batch_interval: EVENT_BATCH_INTERVAL,
        rotate_bytes: 0,
        pull: None,
        wake: None,
        policy_path: None,
        prune: None,
    })?;
    apply_tool_policy(&log, &config.join("log-policy.json"))?;
    Ok(log)
}

/// One run of the tool: it takes the arguments and the streams and returns the exit status. `run` is the command of the
/// executable.
pub type Command<'a> = &'a dyn Fn(&[String], &mut dyn Write, &mut dyn Write, &Options) -> i32;

/// The configuration folder that the arguments target: the value of `--config-dir` before any `--`, or the default folder of
/// this application.
fn target_config_dir(args: &[String], options: &Options) -> Result<std::path::PathBuf, String> {
    let mut values = HashMap::new();
    let mut index = 0;
    while index < args.len() && args[index] != "--" {
        if let Some(value) = args[index].strip_prefix("--config-dir=") {
            values.insert("config-dir".to_string(), value.to_string());
            break;
        }
        if args[index] == "--config-dir" && index + 1 < args.len() {
            values.insert("config-dir".to_string(), args[index + 1].clone());
            break;
        }
        index += 1;
    }
    config_dir_of(&values, options).map_err(|error| match error {
        Error::Usage(message) | Error::Failed(message) | Error::Refused(message, _) => message,
    })
}

/// Whether `--config-dir` is given before any `--`.
fn has_config_dir(args: &[String]) -> bool {
    args.iter()
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--config-dir" || arg.starts_with("--config-dir="))
}

/// The sok of the application of `SOKSAK_CONFIG_DIR` when it is another sok than the running one: the sok in the folder of the
/// `executable` of its `endpoint.json` (docs/spec/cli.md#the-window-of-an-agent). It returns the running sok, that sok and the
/// configuration directory, or None when the directory comes from `--config-dir`, has no `endpoint.json`, or its folder holds no
/// other sok.
fn application_sok(
    args: &[String],
    options: &Options,
) -> Result<Option<(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf)>, String> {
    let Some(config) = options.config_dir_variable.filter(|dir| !dir.is_empty()) else {
        return Ok(None);
    };
    if has_config_dir(args) {
        return Ok(None);
    }
    let file = Path::new(config).join("endpoint.json");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(crate::files::file_error(file.display(), &error)),
    };
    let endpoint: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| crate::registration::invalid_json(&file, &error))?;
    let executable = endpoint["executable"]
        .as_str()
        .filter(|executable| !executable.is_empty())
        .ok_or_else(|| format!("{} has no executable", file.display()))?;
    // default: an executable path without a folder holds no sok beside it.
    let Some(folder) = Path::new(executable).parent() else {
        return Ok(None);
    };
    // The program file of sok beside the executable: sok on macOS and Linux, sok.exe on Windows
    // (docs/spec/cli.md#the-window-of-an-agent).
    let candidate = crate::platform::current()?.program_file(&folder.join("sok"));
    let to = match dunce::canonicalize(&candidate) {
        Ok(to) => to,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(crate::files::file_error(candidate.display(), &error)),
    };
    let from = crate::setup::running_sok()?;
    if from == to {
        return Ok(None);
    }
    Ok(Some((from, to, std::path::PathBuf::from(config))))
}

/// Passes everything to its stream and keeps the first line of what was written, up to `CALL_TEXT_BYTES`.
struct FirstLine<'a> {
    stream: &'a mut dyn Write,
    text: Vec<u8>,
    ended: bool,
}

impl Write for FirstLine<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if !self.ended {
            let end = data.iter().position(|byte| *byte == b'\n');
            let line = match end {
                Some(end) => &data[..end],
                None => data,
            };
            self.text.extend_from_slice(line);
            self.ended = end.is_some();
        }
        self.stream.write(data)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

/// The command of one run, stored once whichever entrance ends the run.
struct Record {
    log: Arc<EventLog>,
    args: Vec<String>,
    started: Instant,
    recorded: Mutex<bool>,
    /// Whether an entrance ended the event file; the lock also orders the entrances, so a later one waits for that end.
    ended: Mutex<bool>,
}

/// The reason of the error of the running command when the application refused the request itself (Failure::refusal_reason); the
/// record of the command is then at the level info with that reason.
static RUN_REFUSAL: Mutex<Option<&'static str>> = Mutex::new(None);

/// Stores the refusal of the running command, or clears it with None.
pub(crate) fn set_run_refusal(reason: Option<&'static str>) {
    // default: the lock guards only the reason, and a panic of another thread must not stop the record of this command.
    *RUN_REFUSAL.lock().unwrap_or_else(PoisonError::into_inner) = reason;
}

/// Takes the refusal of the running command and clears it.
fn take_run_refusal() -> Option<&'static str> {
    // default: the lock guards only the reason, and a panic of another thread must not stop the record of this command.
    let mut reason = RUN_REFUSAL.lock().unwrap_or_else(PoisonError::into_inner);
    reason.take()
}

impl Record {
    fn finish(&self, status: i32, error_text: &str) {
        // default: the lock guards only the flag that the command was stored, and a panic of another thread must not stop this record.
        let mut recorded = self.recorded.lock().unwrap_or_else(PoisonError::into_inner);
        if *recorded {
            return;
        }
        *recorded = true;
        let joined = self.args.join(" ");
        let (text, mut cut) = cut_text(&joined, CALL_TEXT_BYTES);
        // default: a run without a command word (for example `--help`) records the empty name, as the Go tool does.
        let name = command::command_word(&self.args).unwrap_or("");
        let mut fields = json!({
            "name": name,
            "args": text,
            "micros": self.started.elapsed().as_micros() as u64,
            "ok": status == 0,
            "status": status,
        });
        let mut level = Level::Debug;
        if status != 0 {
            level = Level::Warn;
            if status == 1
                && let Some(reason) = take_run_refusal()
            {
                level = Level::Info;
                fields["reason"] = json!(reason);
            }
            let (error, error_cut) = cut_text(error_text, CALL_TEXT_BYTES);
            fields["error"] = json!(error);
            cut = cut || error_cut;
        }
        if cut {
            fields["truncated"] = json!(true);
        }
        self.log.emit(level, "sok.command", &fields);
    }

    /// Stores the last events of the run with `store`, flushes the event file and ends the writer once, whichever entrance ends
    /// the run: the thread of a signal, the thread of a panic and the end of the command can each call it, and a later call waits
    /// for the first, so none flushes a writer that another ended. It returns the result of the flush to the entrance that ended
    /// the file, which reports a failure, and `None` to a later entrance, which does not run `store`.
    fn end(&self, store: impl FnOnce()) -> Option<Result<(), String>> {
        // default: the lock guards only the flag of the end, and a panic of another thread must not stop this end.
        let mut ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        if *ended {
            return None;
        }
        *ended = true;
        store();
        let flushed = self.log.flush();
        self.log.close();
        Some(flushed)
    }

    fn panicked(&self, panic: &Panic) {
        self.log.emit(
            Level::Error,
            "sok.panic",
            &json!({"name": panic.name, "text": panic.text, "stack": panic.stack}),
        );
    }
}

/// Runs `command` and records it: it starts the event file of the targeted configuration folder, runs the command, stores a
/// panic of the command with its stack as the exit status `PANIC_STATUS`, stores the command with its result, and flushes the
/// file. An event file that cannot be started is reported on the standard error and the command runs without it.
pub fn logged(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    options: &Options,
    command: Command,
) -> i32 {
    let started = Instant::now();
    let log = target_config_dir(args, options).and_then(|config| start_tool_event_log(&config));
    let log = match log {
        Ok(log) => Arc::new(log),
        Err(error) => {
            // When the report cannot be written to standard error, there is nowhere to report it, so it is reported with exit status 3 (docs/spec/cli.md).
            if writeln!(stderr, "sok: event log: {error}").is_err() {
                return 3;
            }
            return command(args, stdout, stderr, options);
        }
    };
    set_run_log(Some(log.clone()));
    let record = Arc::new(Record {
        log,
        args: args.to_vec(),
        started,
        recorded: Mutex::new(false),
        ended: Mutex::new(false),
    });
    {
        let record = record.clone();
        set_recorder(Some(Arc::new(move |panic: &Panic| {
            match record.end(|| {
                record.panicked(panic);
                record.finish(PANIC_STATUS, &format!("sok: panic: {}", panic.text));
            }) {
                Some(Ok(())) => {}
                Some(Err(error)) => eprintln!("sok: event log: {error}"),
                // The panic is on the standard error already; the file that would hold it is closed.
                None => eprintln!(
                    "sok: event log: the panic of {} was not stored: the run had ended its event file",
                    panic.name
                ),
            }
        })));
    }
    {
        let record = record.clone();
        set_interrupt_recorder(Some(Arc::new(move |status: i32, text: &str| {
            if let Some(Err(error)) = record.end(|| record.finish(status, text)) {
                eprintln!("sok: event log: {error}");
            }
        })));
    }
    match application_sok(args, options) {
        Ok(None) => {}
        Ok(Some((from, to, config))) => {
            record.log.emit(
                Level::Info,
                "sok.exec",
                &json!({"from": from.display().to_string(), "to": to.display().to_string(), "config": config.display().to_string()}),
            );
            record.finish(0, "");
            set_recorder(None);
            set_interrupt_recorder(None);
            let flushed = record.log.flush();
            set_run_log(None);
            record.log.close();
            if let Err(error) = flushed
                && writeln!(stderr, "sok: event log: {error}").is_err()
            {
                return 3;
            }
            let error = match crate::platform::current() {
                Ok(platform) => platform.exec(&to, args),
                Err(error) => error,
            };
            return match writeln!(stderr, "sok: {error}") {
                Ok(()) => 1,
                Err(_) => 3,
            };
        }
        Err(error) => {
            record.finish(1, &format!("sok: {error}"));
            set_recorder(None);
            set_interrupt_recorder(None);
            let flushed = record.log.flush();
            set_run_log(None);
            record.log.close();
            let mut status = match writeln!(stderr, "sok: {error}") {
                Ok(()) => 1,
                Err(_) => 3,
            };
            if let Err(error) = flushed
                && writeln!(stderr, "sok: event log: {error}").is_err()
            {
                status = 3;
            }
            return status;
        }
    }
    let mut captured = FirstLine {
        stream: stderr,
        text: Vec::new(),
        ended: false,
    };
    let outcome = guard(|| command(args, stdout, &mut captured, options));
    let mut status = match &outcome {
        Ok(status) => *status,
        Err(panic) => {
            if write!(captured, "sok: panic: {}\n{}", panic.text, panic.stack).is_err() {
                3
            } else {
                PANIC_STATUS
            }
        }
    };
    let ended = record.end(|| {
        if let Err(panic) = &outcome {
            record.panicked(panic);
        }
        record.finish(status, &String::from_utf8_lossy(&captured.text));
    });
    if let Some(Err(error)) = ended
        && writeln!(captured.stream, "sok: event log: {error}").is_err()
    {
        status = 3;
    }
    // The recorders of a signal and of a panic stay installed until the file is closed, so a signal or a panic of a thread that
    // arrives while the run ends waits for that end before the process ends.
    set_recorder(None);
    set_interrupt_recorder(None);
    set_run_log(None);
    status
}

/// Runs `run` with the record of the tool.
pub fn run_logged(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    options: &Options,
) -> i32 {
    logged(args, stdout, stderr, options, &crate::run)
}

#[cfg(test)]
#[path = "logged_test.rs"]
mod tests;
