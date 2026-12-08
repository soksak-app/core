//! The crash reports of the system (docs/spec/logging.md#entrances): when the application crashes, the system writes a
//! report into the folder of the crash reports of the user, and the next start of the host announces each report of a run of
//! its configuration folder once as the event `host.crash.found`. The folder is shared by every instance of the application,
//! so a report is tied to a run by what the report measures: the process identifier and the launch and capture times of the
//! process, which contain the moment that the run recorded with its process identifier at its start.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;

use crate::event_log::Level;
use crate::event_record::emit_host;

/// The number of reports that one lookup reads: the newest reports of the application by name, which carries the date and the
/// time.
pub const CRASH_REPORT_LIMIT: usize = 64;

/// The largest size in bytes of a report that the lookup reads.
const CRASH_REPORT_BYTES: u64 = 16 << 20;

/// The file of the logs folder that lists the reports that the lookup read.
const CRASH_SEEN_NAME: &str = "crash-seen.txt";

/// The number of runs that the run ledger keeps, the newest.
pub const CRASH_RUN_LIMIT: usize = 64;

/// The file of the logs folder that lists the runs of the configuration folder.
const CRASH_RUN_LEDGER_NAME: &str = "crash-run-ledger.txt";

/// The file under the logs folder of `config` that lists the runs of the configuration folder, one run in each line: the
/// process identifier, the time of the record in microseconds since the epoch, and the marks of the platform.
pub fn crash_run_ledger_path(config: &Path) -> PathBuf {
    config.join("logs").join(CRASH_RUN_LEDGER_NAME)
}

/// A run of the configuration folder: its process, a moment, in microseconds since the epoch, at which that process ran, and
/// the marks of the process that the platform gives (`Platform::crash_run_marks`).
#[derive(Clone)]
struct Run {
    pid: i64,
    at_us: i64,
    marks: Vec<String>,
}

/// Adds the run of the process `pid`, which runs at `at_us` microseconds since the epoch and has the `marks` of the platform,
/// to the run ledger and keeps the newest [`CRASH_RUN_LIMIT`] runs. A run ledger whose lines hold another number of marks is
/// an error.
pub fn record_crash_run(
    ledger: &Path,
    pid: i64,
    at_us: i64,
    marks: &[String],
) -> Result<(), String> {
    if let Some(mark) = marks
        .iter()
        .find(|mark| mark.is_empty() || mark.chars().any(char::is_whitespace))
    {
        return Err(format!(
            "crash reports: the mark {mark:?} of the run is empty or holds white space"
        ));
    }
    let mut recorded = read_runs(ledger, marks.len())?;
    recorded.push(Run {
        pid,
        at_us,
        marks: marks.to_vec(),
    });
    if recorded.len() > CRASH_RUN_LIMIT {
        recorded.drain(..recorded.len() - CRASH_RUN_LIMIT);
    }
    let text: String = recorded
        .iter()
        .map(|run| {
            let mut line = format!("{} {}", run.pid, run.at_us);
            for mark in &run.marks {
                line.push(' ');
                line.push_str(mark);
            }
            line.push('\n');
            line
        })
        .collect();
    replace_file(ledger, &text)
}

/// Replaces the file at `path` with `text`: it writes the temporary file `<path>.tmp` and renames it over `path`, so a run that
/// ends during the write leaves the earlier file whole. The process lock of the configuration folder admits one host, so no
/// other writer uses the temporary file, and the write truncates a temporary file that an ended run left.
fn replace_file(path: &Path, text: &str) -> Result<(), String> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, text)
        .map_err(|error| format!("crash reports: {}: {error}", temporary.display()))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let mut failure = format!("crash reports: {}: {error}", path.display());
        if let Err(removal) = std::fs::remove_file(&temporary) {
            failure.push_str(&format!(
                "\ncrash reports: {}: {removal}",
                temporary.display()
            ));
        }
        failure
    })
}

/// Reads the run ledger, whose runs hold `marks` marks. A missing file lists no run; a line that is not a run, also one with
/// another number of marks, is an error that names the file and the line.
fn read_runs(runs: &Path, marks: usize) -> Result<Vec<Run>, String> {
    let text = match std::fs::read_to_string(runs) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // silent: the first start of a configuration folder creates the ledger, so a missing file lists no earlier run.
            return Ok(Vec::new());
        }
        Err(error) => return Err(format!("crash reports: {}: {error}", runs.display())),
    };
    let mut recorded = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let run = match parts[..] {
            [pid, at, ..] if parts.len() == 2 + marks => {
                number(pid, "process").and_then(|pid| Ok((pid, number(at, "moment")?)))
            }
            _ => Err(format!(
                "it holds {} fields, not the process, the moment and {marks} marks",
                parts.len()
            )),
        };
        let (pid, at_us) = run.map_err(|error| {
            format!(
                "crash reports: {}: the line {line:?} is not a run: {error}",
                runs.display()
            )
        })?;
        recorded.push(Run {
            pid,
            at_us,
            marks: parts[2..].iter().map(|mark| mark.to_string()).collect(),
        });
    }
    Ok(recorded)
}

/// The whole number `text`, or the error that names `what` and the text.
fn number(text: &str, what: &str) -> Result<i64, String> {
    text.parse::<i64>()
        .map_err(|error| format!("the {what} {text:?} is not a number: {error}"))
}

/// The microseconds since the epoch of a time of a report, `2026-12-06 14:22:54.4064 +0900`, or the error that names the part
/// that is not of that form.
fn report_time_us(text: &str) -> Result<i64, String> {
    let form = || format!("{text:?} is not a time of the form 2026-12-06 14:22:54.4064 +0900");
    let (date, rest) = text.split_once(' ').ok_or_else(form)?;
    let (clock, zone) = rest.split_once(' ').ok_or_else(form)?;
    let day: Vec<&str> = date.split('-').collect();
    let [year, month, day_of_month] = day[..] else {
        return Err(form());
    };
    let (year, month, day_of_month) = (
        number(year, "year")?,
        number(month, "month")?,
        number(day_of_month, "day")?,
    );
    // A time in whole seconds has no fraction, which the Go host accepts as well; a fraction holds 1 to 9 digits, and a dot
    // without digits or a fraction of another form is not a time of a report.
    let (whole, micros) = match clock.split_once('.') {
        None => (clock, 0),
        Some((whole, fraction)) => {
            if fraction.is_empty()
                || fraction.len() > 9
                || !fraction.chars().all(|digit| digit.is_ascii_digit())
            {
                return Err(format!(
                    "{text:?} has the fraction {fraction:?}, not 1 to 9 digits"
                ));
            }
            (whole, number(&format!("{fraction:0<6}")[..6], "fraction")?)
        }
    };
    let time: Vec<&str> = whole.split(':').collect();
    let [hour, minute, second] = time[..] else {
        return Err(form());
    };
    let (hour, minute, second) = (
        number(hour, "hour")?,
        number(minute, "minute")?,
        number(second, "second")?,
    );
    let sign = match zone.as_bytes().first() {
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return Err(form()),
    };
    let offset = &zone[1..];
    if offset.len() != 4 || !offset.chars().all(|digit| digit.is_ascii_digit()) {
        return Err(form());
    }
    let offset_minutes = number(&offset[..2], "zone")? * 60 + number(&offset[2..], "zone")?;
    // The days since 1970-01-01 of a civil date (the algorithm of Howard Hinnant).
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = shifted.div_euclid(400);
    let year_of_era = shifted - era * 400;
    let day_of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day_of_month - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    let seconds = days * 86400 + hour * 3600 + minute * 60 + second - sign * offset_minutes * 60;
    Ok(seconds * 1_000_000 + micros)
}

/// The file under the logs folder of `config` that lists the crash reports that the lookup read.
pub fn crash_seen_path(config: &Path) -> PathBuf {
    config.join("logs").join(CRASH_SEEN_NAME)
}

/// The first line of a report: the name of the process and the time of the crash.
#[derive(Deserialize)]
struct Header {
    app_name: String,
    timestamp: String,
}

/// The body of a report, of which the lookup reads the process identifier and the launch and the capture of the process.
#[derive(Deserialize)]
struct Body {
    pid: Option<i64>,
    #[serde(rename = "procLaunch")]
    launch: Option<String>,
    #[serde(rename = "captureTime")]
    capture: Option<String>,
}

/// What a report measures of its process: the identifier, the time of the report, and the texts of the launch and the capture.
struct Report {
    pid: i64,
    time: String,
    launch: Option<String>,
    capture: Option<String>,
}

impl Report {
    /// Whether the report is a crash of one of the runs: the same process identifier, launched at or before the moment of the
    /// run and captured at or after it, because no other process had that identifier while the process of the run ran. A
    /// report of the identifier of a run whose times cannot be read is an error.
    fn crash_of(&self, path: &Path, runs: &[Run]) -> Result<bool, String> {
        for run in runs.iter().filter(|run| run.pid == self.pid) {
            let read = |name: &str, time: &Option<String>| {
                let text = time.as_deref().ok_or_else(|| format!("it has no {name}"))?;
                report_time_us(text).map_err(|error| format!("its {name} {error}"))
            };
            let times = read("procLaunch", &self.launch)
                .and_then(|launch| Ok((launch, read("captureTime", &self.capture)?)));
            let (launch, capture) = times.map_err(|error| {
                format!(
                    "crash report {}: the process {} of a run: {error}",
                    path.display(),
                    self.pid
                )
            })?;
            if launch <= run.at_us && run.at_us <= capture {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// A file of the folder of the crash reports as the seen state lists it: its index in its volume (`Platform::file_index`), its
/// modification time in nanoseconds since the epoch, its size and its path. A file that the system writes again at the same
/// path, as apport does, has another index, time or size, so the lookup reads it again.
#[derive(Clone, PartialEq, Eq, Hash)]
struct SeenFile {
    index: u64,
    modified_ns: i128,
    size: u64,
    path: String,
}

impl SeenFile {
    /// The line of the seen state for the file: the word file, the index, the time, the size and the path, which is last
    /// because it can hold a space.
    fn line(&self) -> String {
        format!(
            "file {} {} {} {}\n",
            self.index, self.modified_ns, self.size, self.path
        )
    }
}

/// Stores the event `host.crash.found` (`path`, `pid`, `time`) for each report of the application in `directory` that the seen
/// state `seen` does not list and that is a crash of a run of the run ledger `ledger`, and lists every report it read there; a
/// lookup that keeps no report removes the seen state. A report is a file `<application>-<date>.ips` whose header names the
/// application; it is a crash of a run when its `pid` is the process of the run and its `procLaunch` and `captureTime` contain the
/// moment of the run. Each report is matched against every run of the ledger, so a report that the system writes after a later
/// run started is a crash of its run. The lookup reads the newest [`CRASH_REPORT_LIMIT`] reports. A report that cannot be read is
/// an error that names the file; it is listed too, so the error is reported once until the file changes. A folder that does not
/// exist has no reports. The error joins the failures with a line feed.
pub fn announce_crash_reports(
    directory: &Path,
    seen: &Path,
    ledger: &Path,
    application: &str,
) -> Result<(), String> {
    let system = crate::platform::current().map_err(|error| format!("crash reports: {error}"))?;
    let marks = system
        .crash_run_marks()
        .map_err(|error| format!("crash reports: {error}"))?;
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // silent: the system creates its folder of crash reports with the first report, so a missing folder holds no report.
            return Ok(());
        }
        Err(error) => {
            return Err(format!("crash reports: {}: {error}", directory.display()));
        }
    };
    let listed = read_seen(seen)?;
    let recorded = read_runs(ledger, marks.len())?;
    let prefix = format!("{application}-");
    let mut names = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("crash reports: {}: {error}", directory.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_file = entry
            .file_type()
            .map(|kind| !kind.is_dir())
            .map_err(|error| format!("crash reports: {}: {error}", entry.path().display()))?;
        if is_file && name.starts_with(&prefix) && name.ends_with(".ips") {
            names.push(name);
        }
    }
    names.sort();
    if names.len() > CRASH_REPORT_LIMIT {
        names.drain(..names.len() - CRASH_REPORT_LIMIT);
    }
    let mut failures = Vec::new();
    let mut kept = String::new();
    for name in names {
        let path = directory.join(&name);
        let file = match seen_file(system, &path) {
            Ok(file) => file,
            Err(error) => {
                failures.push(error);
                continue;
            }
        };
        kept.push_str(&file.line());
        if listed.contains(&file) {
            continue;
        }
        match read_report(&path, application).and_then(|report| {
            report
                .map(|report| report.crash_of(&path, &recorded).map(|mine| (report, mine)))
                .transpose()
        }) {
            Ok(Some((report, true))) => emit_host(
                Level::Warn,
                "host.crash.found",
                json!({"path": path.to_string_lossy(), "pid": report.pid, "time": report.time}),
            ),
            Ok(_) => {}
            Err(error) => failures.push(error),
        }
    }
    // The seen state lists only the reports that the next lookup can still read, so it does not grow with the history of the
    // folder.
    if let Err(error) = write_seen(seen, &kept) {
        failures.push(error);
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// The seen file of the report at `path` as it is now. A path that is not text or holds a line feed cannot be a line of the
/// seen state and is an error that names it.
fn seen_file(system: &dyn crate::platform::Platform, path: &Path) -> Result<SeenFile, String> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("crash report {}: the path is not text", path.display()))?;
    if text.contains('\n') {
        return Err(format!(
            "crash report {text:?}: the path holds a line feed, which the seen state cannot list"
        ));
    }
    let failure = |error: String| format!("crash report {text}: {error}");
    let metadata = std::fs::metadata(path).map_err(|error| failure(error.to_string()))?;
    let index = system.file_index(path, &metadata).map_err(failure)?;
    let modified = metadata
        .modified()
        .map_err(|error| failure(error.to_string()))?;
    let modified_ns = match modified.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    };
    Ok(SeenFile {
        index,
        modified_ns,
        size: metadata.len(),
        path: text.to_string(),
    })
}

/// Writes `kept`, the lines of the kept reports, to the seen state. A list without a line removes the seen state, so the file
/// exists only with a line and a missing file lists none ([`read_seen`]).
fn write_seen(seen: &Path, kept: &str) -> Result<(), String> {
    if kept.is_empty() {
        return match std::fs::remove_file(seen) {
            Ok(()) => Ok(()),
            // silent: a seen state that does not exist lists no report already, so its absence is the state that the removal
            // makes.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("crash reports: {}: {error}", seen.display())),
        };
    }
    replace_file(seen, kept)
}

/// Reads the files of the seen state. A missing file lists none; a line that is not `file <index> <modification time> <size>
/// <path>` is an error that names the file and the line.
fn read_seen(seen: &Path) -> Result<HashSet<SeenFile>, String> {
    let text = match std::fs::read_to_string(seen) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // silent: a lookup that keeps a report creates the seen state, so a missing file lists no report.
            return Ok(HashSet::new());
        }
        Err(error) => return Err(format!("crash reports: {}: {error}", seen.display())),
    };
    let mut listed = HashSet::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let parts: Vec<&str> = line.splitn(5, ' ').collect();
        let file = match parts[..] {
            ["file", index, modified, size, path] if !path.is_empty() => index
                .parse::<u64>()
                .map_err(|error| format!("the index {index:?}: {error}"))
                .and_then(|index| {
                    Ok(SeenFile {
                        index,
                        modified_ns: modified
                            .parse::<i128>()
                            .map_err(|error| format!("the time {modified:?}: {error}"))?,
                        size: size
                            .parse::<u64>()
                            .map_err(|error| format!("the size {size:?}: {error}"))?,
                        path: path.to_string(),
                    })
                }),
            _ => Err("it has not these five fields".to_string()),
        };
        listed.insert(file.map_err(|error| {
            format!(
                "crash reports: {}: the line {line:?} is not `file <index> <modification time> <size> <path>`: {error}",
                seen.display()
            )
        })?);
    }
    Ok(listed)
}

/// Reads the process identifier, the time and the launch and capture times of the report at `path`. A report whose header names
/// another application returns `None`.
fn read_report(path: &Path, application: &str) -> Result<Option<Report>, String> {
    let file = std::fs::File::open(path)
        .map_err(|error| format!("crash report {}: {error}", path.display()))?;
    let mut reader = BufReader::new(file.take(CRASH_REPORT_BYTES));
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|error| {
        format!(
            "crash report {}: the header line cannot be read: {error}",
            path.display()
        )
    })?;
    let header: Header = serde_json::from_str(&line).map_err(|error| {
        format!(
            "crash report {}: the header is not JSON: {error}",
            path.display()
        )
    })?;
    if header.app_name != application {
        // silent: a report of another process whose name starts with the name of the application is not a report of it.
        return Ok(None);
    }
    let body: Body = serde_json::from_reader(reader).map_err(|error| {
        format!(
            "crash report {}: the body has no readable pid: {error}",
            path.display()
        )
    })?;
    match body.pid {
        Some(pid) if pid > 0 => Ok(Some(Report {
            pid,
            time: header.timestamp,
            launch: body.launch,
            capture: body.capture,
        })),
        _ => Err(format!(
            "crash report {}: the body has no pid",
            path.display()
        )),
    }
}

/// Records the run of this process in the run ledger of `config`, then looks up the crash reports of this application in the
/// folder that the system names and announces the crashes of the runs of `config`. The application is the name of the
/// executable.
pub fn announce_crash_reports_at_start(config: &Path) -> Result<(), String> {
    let directory = crate::platform::current()
        .map_err(|error| format!("crash reports: {error}"))?
        .diagnostic_reports_directory()
        .map_err(|error| format!("crash reports: {error}"))?;
    let executable = std::env::current_exe().map_err(|error| format!("crash reports: {error}"))?;
    let application = executable
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            format!(
                "crash reports: the executable name of {} is not text",
                executable.display()
            )
        })?;
    let marks = crate::platform::current()
        .and_then(|system| system.crash_run_marks())
        .map_err(|error| format!("crash reports: {error}"))?;
    let ledger = crash_run_ledger_path(config);
    let now_us = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| format!("crash reports: {error}"))?
        .as_micros();
    let now_us = i64::try_from(now_us).map_err(|error| format!("crash reports: {error}"))?;
    record_crash_run(&ledger, i64::from(std::process::id()), now_us, &marks)?;
    announce_crash_reports(&directory, &crash_seen_path(config), &ledger, application)
}
