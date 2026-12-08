//! The crash report that macOS writes for a real crash of a run (docs/spec/logging.md#entrances): a run of the configuration
//! folder that recorded itself and aborted is announced from the report of the system in the folder of the user. Only macOS writes
//! these reports, so the case has this target of its own; the cases of the reports that the tests write run on every system in
//! tests/crash_report_test.rs, and the same case runs in the Go host.
#![cfg(target_os = "macos")]

use soksak_host_test_support::folder;

use soksak_host_test_support::records;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use soksak_host::crash_report::{announce_crash_reports, record_crash_run};
use soksak_host::event_log::EventLog;
use soksak_host::event_record::use_host_event_log;

/// The records of the host are process-wide, so the tests of this file run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// The events `host.crash.found` that the writer stored.
fn found(log: &EventLog) -> Vec<Value> {
    log.flush().unwrap();
    records::read_events(log.path())
        .into_iter()
        .filter(|event| event["event"] == "host.crash.found")
        .collect()
}

/// Runs `body` with a writer attached and a folder of reports and a ledger file in disposable folders.
fn with_log(body: impl FnOnce(&Arc<EventLog>, &Path, &Path)) {
    let _serial = SERIAL.lock().unwrap_or_else(|poison| poison.into_inner());
    let config = folder::Folder::new();
    let reports = folder::Folder::new();
    let ledger = folder::Folder::new();
    let log = records::start_writer(config.path());
    body(&log, reports.path(), &ledger.path().join("crash-found.txt"));
    use_host_event_log(None);
}

/// The folder in which the system writes the crash reports of the user. The runner of the tests moves the home folder of Core
/// Foundation to a disposable folder (CFFIXED_USER_HOME, scripts/test-runner.mjs), so the folder that the platform names here is
/// not where the system writes; the home folder of the account is.
fn system_reports_directory() -> PathBuf {
    // SAFETY: getpwuid answers a record of the system or null; its home field is read before any other call of the family.
    let home = unsafe {
        let record = libc::getpwuid(libc::getuid());
        assert!(
            !record.is_null(),
            "the system names no account for the user"
        );
        std::ffi::CStr::from_ptr((*record).pw_dir)
            .to_str()
            .unwrap()
            .to_string()
    };
    Path::new(&home).join("Library/Logs/DiagnosticReports")
}

/// The bound of the wait for the report that the system writes after the crash of the child. ReportCrash writes the report of a
/// process of the user within seconds of its end, so a report that is still missing after the bound was not written.
const CRASH_REPORT_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The run ledger of a child run of this test binary that records itself and aborts.
const CRASH_RUN_VARIABLE: &str = "SOKSAK_TEST_CRASH_RUNS";

/// The path of the report of the process `pid` in `directory` whose name starts with `application`, when the system has written
/// it; a report that the system is still writing does not read and is not answered.
fn report_of_process(directory: &Path, application: &str, pid: u32) -> Option<PathBuf> {
    let prefix = format!("{application}-");
    fs::read_dir(directory).ok()?.flatten().find_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&prefix) || !name.ends_with(".ips") {
            return None;
        }
        let text = fs::read_to_string(entry.path()).ok()?;
        let (header, body) = text.split_once('\n')?;
        let header: Value = serde_json::from_str(header).ok()?;
        let body: Value = serde_json::from_str(body).ok()?;
        (header["app_name"] == application && body["pid"] == pid).then(|| entry.path())
    })
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
#[test]
fn a_crash_of_a_run_of_the_folder_is_announced_from_the_report_of_the_system() {
    // The child: the run records itself and ends by the abort, for which the system writes a crash report.
    if let Ok(runs) = std::env::var(CRASH_RUN_VARIABLE) {
        let now_us = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_micros() as i64;
        record_crash_run(Path::new(&runs), i64::from(std::process::id()), now_us).unwrap();
        std::process::abort();
    }
    with_log(|log, _, ledger| {
        let reports = system_reports_directory();
        fs::create_dir_all(&reports).unwrap();
        let executable = std::env::current_exe().unwrap();
        let application = executable
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        let runs = ledger.with_file_name("crash-runs.txt");
        // The watch of the folder is held before the child starts, so the report that the system writes for it is an event.
        let (changed, changes) = std::sync::mpsc::sync_channel::<()>(1);
        let watcher = soksak_watch::Watcher::new(
            move |_| {
                let _ = changed.try_send(());
            },
            |error| panic!("watch of the crash reports: {error}"),
        )
        .unwrap();
        watcher
            .watch(std::slice::from_ref(&reports), false)
            .unwrap();
        let mut child = std::process::Command::new(&executable)
            .args([
                "--exact",
                "a_crash_of_a_run_of_the_folder_is_announced_from_the_report_of_the_system",
                "--test-threads=1",
            ])
            .env(CRASH_RUN_VARIABLE, &runs)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        let status = child.wait().unwrap();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            status.signal(),
            Some(libc::SIGABRT),
            "the child run ended with {status}"
        );
        // The wait ends at the change of the folder that holds the report of the child, or fails after CRASH_REPORT_WAIT.
        let limit = std::time::Instant::now() + CRASH_REPORT_WAIT;
        let report = loop {
            if let Some(report) = report_of_process(&reports, &application, pid) {
                break report;
            }
            let left = limit.saturating_duration_since(std::time::Instant::now());
            if changes.recv_timeout(left).is_err() {
                panic!(
                    "the system wrote no report of the child {pid} in {} within {CRASH_REPORT_WAIT:?}",
                    reports.display()
                );
            }
        };
        let removal = scopeguard_remove(report.clone());
        // A run that started later records itself, as the start of the host does, and announces the folder of the user, which
        // holds the reports of other processes of the same name too.
        let now_us = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_micros() as i64;
        record_crash_run(&runs, i64::from(std::process::id()), now_us).unwrap();
        announce_crash_reports(&reports, ledger, &runs, &application).unwrap();
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["fields"]["path"], report.to_str().unwrap());
        assert_eq!(events[0]["fields"]["pid"], pid);
        drop(removal);
    });
}

/// Removes the report of the child when it is dropped, also after a failed check, so the folder of the user keeps no report of
/// the test.
struct Removal(PathBuf);

impl Drop for Removal {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn scopeguard_remove(path: PathBuf) -> Removal {
    Removal(path)
}
