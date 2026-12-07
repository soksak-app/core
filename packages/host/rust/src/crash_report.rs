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

/// The file of the logs folder that lists the announced reports, one path in each line.
const CRASH_LEDGER_NAME: &str = "crash-found.txt";

/// The number of runs that the run ledger keeps, the newest.
pub const CRASH_RUN_LIMIT: usize = 64;

/// The file of the logs folder that lists the runs of the configuration folder.
const CRASH_RUNS_NAME: &str = "crash-runs.txt";

/// The file under the logs folder of `config` that lists the runs of the configuration folder, one run in each line: the
/// process identifier and the time of the record in microseconds since the epoch.
pub fn crash_runs_path(config: &Path) -> PathBuf {
    config.join("logs").join(CRASH_RUNS_NAME)
}

/// A run of the configuration folder: its process and a moment, in microseconds since the epoch, at which that process ran.
#[derive(Clone, Copy)]
struct Run {
    pid: i64,
    at_us: i64,
}

/// Adds the run of the process `pid`, which runs at `at_us` microseconds since the epoch, to the run ledger and keeps the
/// newest [`CRASH_RUN_LIMIT`] runs.
pub fn record_crash_run(runs: &Path, pid: i64, at_us: i64) -> Result<(), String> {
    let mut recorded = read_runs(runs)?;
    recorded.push(Run { pid, at_us });
    if recorded.len() > CRASH_RUN_LIMIT {
        recorded.drain(..recorded.len() - CRASH_RUN_LIMIT);
    }
    let text: String = recorded
        .iter()
        .map(|run| format!("{} {}\n", run.pid, run.at_us))
        .collect();
    std::fs::write(runs, text)
        .map_err(|error| format!("crash reports: {}: {error}", runs.display()))
}

/// Reads the run ledger. A missing file lists no run; a line that is not a run is an error that names the file.
fn read_runs(runs: &Path) -> Result<Vec<Run>, String> {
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
        let mut parts = line.split_whitespace();
        let run = match (parts.next(), parts.next(), parts.next()) {
            (Some(pid), Some(at), None) => {
                number(pid, "process").and_then(|pid| Ok((pid, number(at, "moment")?)))
            }
            _ => Err("it does not hold two fields".to_string()),
        };
        let (pid, at_us) = run.map_err(|error| {
            format!(
                "crash reports: {}: the line {line:?} is not a run: {error}",
                runs.display()
            )
        })?;
        recorded.push(Run { pid, at_us });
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

/// The file under the logs folder of `config` that lists the announced crash reports.
pub fn crash_ledger_path(config: &Path) -> PathBuf {
    config.join("logs").join(CRASH_LEDGER_NAME)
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

/// Stores the event `host.crash.found` (`path`, `pid`, `time`) for each report of the application in `directory` that the ledger
/// file does not list and that is a crash of a run of the run ledger `runs`, and lists every report it read there; a lookup that
/// keeps no report removes the ledger. A report is a file `<application>-<date>.ips` whose header names the application; it is a
/// crash of a run when its `pid` is the process of the run and its `procLaunch` and `captureTime` contain the moment of the run.
/// The lookup reads the newest [`CRASH_REPORT_LIMIT`] reports. A report that cannot be read is an error that names the file; it is
/// listed too, so the error is reported once. A folder that does not exist has no reports. The error joins the failures with a
/// line feed.
pub fn announce_crash_reports(
    directory: &Path,
    ledger: &Path,
    runs: &Path,
    application: &str,
) -> Result<(), String> {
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
    let announced = read_ledger(ledger)?;
    let recorded = read_runs(runs)?;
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
        kept.push_str(&path.to_string_lossy());
        kept.push('\n');
        if announced.contains(&path.to_string_lossy().into_owned()) {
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
    // The ledger lists only the reports that the next lookup can still read, so it does not grow with the history of the folder.
    if let Err(error) = write_ledger(ledger, &kept) {
        failures.push(error);
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Writes `kept`, the paths of the kept reports with a line feed after each, to the ledger. A list without a path removes the
/// ledger, so the file exists only with a path and a missing file lists none ([`read_ledger`]).
fn write_ledger(ledger: &Path, kept: &str) -> Result<(), String> {
    if kept.is_empty() {
        return match std::fs::remove_file(ledger) {
            Ok(()) => Ok(()),
            // silent: a ledger that does not exist lists no report already, so its absence is the state that the removal makes.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("crash reports: {}: {error}", ledger.display())),
        };
    }
    std::fs::write(ledger, kept)
        .map_err(|error| format!("crash reports: {}: {error}", ledger.display()))
}

/// Reads the paths of the announced reports. A missing file lists none.
fn read_ledger(ledger: &Path) -> Result<HashSet<String>, String> {
    match std::fs::read_to_string(ledger) {
        Ok(text) => Ok(text
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // silent: a lookup that keeps a report creates the ledger, so a missing file lists no announced report.
            Ok(HashSet::new())
        }
        Err(error) => Err(format!("crash reports: {}: {error}", ledger.display())),
    }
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
    let runs = crash_runs_path(config);
    let now_us = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| format!("crash reports: {error}"))?
        .as_micros();
    let now_us = i64::try_from(now_us).map_err(|error| format!("crash reports: {error}"))?;
    record_crash_run(&runs, i64::from(std::process::id()), now_us)?;
    announce_crash_reports(&directory, &crash_ledger_path(config), &runs, application)
}
