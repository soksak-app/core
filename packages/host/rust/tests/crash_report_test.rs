//! The crash reports of the system (docs/spec/logging.md#entrances): the start of the host announces each crash report
//! of a run of its configuration folder once as the event `host.crash.found`. The same cases run in the Go host.

use soksak_host_test_support::folder;

use soksak_host_test_support::records;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use soksak_host::crash_report::{
    CRASH_REPORT_LIMIT, CRASH_RUN_LIMIT, announce_crash_reports, record_crash_run,
};
use soksak_host::event_log::EventLog;
use soksak_host::event_record::use_host_event_log;

/// The records of the host are process-wide, so the tests of this file run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// The moment, in microseconds since the epoch, that the runs of the fixture reports recorded: 2026-10-11 02:00:00 +0900.
const RUN_MOMENT_US: i64 = 1_791_651_600_000_000;

/// Writes a report of the process `pid` of the application in the form of the system: a header line with the name and the
/// time, and the body, a JSON document with the process identifier and the launch and the capture of the process, which contain
/// the moment of the runs.
fn write_report(directory: &Path, name: &str, application: &str, pid: u64, stamp: &str) -> PathBuf {
    write_report_of(
        directory,
        name,
        application,
        pid,
        stamp,
        "2026-10-11 01:59:00.0000 +0900",
        "2026-10-11 02:01:00.0000 +0900",
    )
}

/// Writes a report whose process was launched at `launch` and captured at `capture`.
fn write_report_of(
    directory: &Path,
    name: &str,
    application: &str,
    pid: u64,
    stamp: &str,
    launch: &str,
    capture: &str,
) -> PathBuf {
    let path = directory.join(name);
    fs::write(
        &path,
        format!("{{\"app_name\":\"{application}\",\"timestamp\":\"{stamp}\",\"bug_type\":\"309\"}}\n{{\n  \"pid\" : {pid},\n  \"procName\" : \"{application}\",\n  \"procLaunch\" : \"{launch}\",\n  \"captureTime\" : \"{capture}\"\n}}\n"),
    )
    .unwrap();
    path
}

/// Writes a run ledger of the processes `pids` beside `ledger`, each recorded at the moment of the runs, and returns its path.
fn runs_of(ledger: &Path, pids: &[i64]) -> PathBuf {
    let runs = ledger.with_file_name("crash-runs.txt");
    let _ = fs::remove_file(&runs);
    for pid in pids {
        record_crash_run(&runs, *pid, RUN_MOMENT_US).unwrap();
    }
    runs
}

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

// contract: diagnostics.crash.report-is-announced-once
#[test]
fn a_crash_report_of_the_application_is_announced_once() {
    with_log(|log, reports, ledger| {
        let path = write_report(
            reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        let runs = runs_of(ledger, &[4242, 77]);
        for _ in 0..2 {
            announce_crash_reports(reports, ledger, &runs, "soksak").unwrap();
        }
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        let fields = &events[0]["fields"];
        assert_eq!(events[0]["level"], "warn");
        assert_eq!(fields["path"], path.to_str().unwrap());
        assert_eq!(fields["pid"], 4242);
        assert_eq!(fields["time"], "2026-10-11 02:33:43.00 +0900");
        // A report that appears after the first start is announced at the next start, and the earlier one is not announced again.
        let later = write_report(
            reports,
            "soksak-2026-10-12-010000.ips",
            "soksak",
            77,
            "2026-10-12 01:00:00.00 +0900",
        );
        announce_crash_reports(reports, ledger, &runs, "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(events[1]["fields"]["path"], later.to_str().unwrap());
    });
}

// contract: diagnostics.crash.report-belongs-to-the-application
#[test]
fn only_a_report_of_the_application_is_announced() {
    with_log(|log, reports, ledger| {
        write_report(
            reports,
            "other-2026-10-11-023343.ips",
            "other",
            1,
            "2026-10-11 02:33:43.00 +0900",
        );
        write_report(
            reports,
            "soksak-helper-2026-10-11-023344.ips",
            "soksak-helper",
            2,
            "2026-10-11 02:33:44.00 +0900",
        );
        fs::write(
            reports.join("soksak-2026-10-11-023345.diag"),
            "not a crash report",
        )
        .unwrap();
        let mine = write_report(
            reports,
            "soksak-2026-10-11-023346.ips",
            "soksak",
            3,
            "2026-10-11 02:33:46.00 +0900",
        );
        announce_crash_reports(reports, ledger, &runs_of(ledger, &[1, 2, 3]), "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["fields"]["path"], mine.to_str().unwrap());
    });
}

// contract: diagnostics.crash.lookup-is-bounded
#[test]
fn the_lookup_of_crash_reports_reads_the_newest_reports_only() {
    with_log(|log, reports, ledger| {
        for index in 0..CRASH_REPORT_LIMIT + 6 {
            write_report(
                reports,
                &format!("soksak-2026-10-11-{index:06}.ips"),
                "soksak",
                100 + index as u64,
                "2026-10-11 00:00:00.00 +0900",
            );
        }
        let pids: Vec<i64> = (0..CRASH_REPORT_LIMIT + 6)
            .map(|index| 100 + index as i64)
            .collect();
        let runs = runs_of(ledger, &pids[pids.len() - CRASH_RUN_LIMIT..]);
        announce_crash_reports(reports, ledger, &runs, "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), CRASH_REPORT_LIMIT);
        assert!(
            events[0]["fields"]["path"]
                .as_str()
                .unwrap()
                .ends_with("000006.ips")
        );
    });
}

// contract: diagnostics.crash.unreadable-report-is-an-error
#[test]
fn a_report_that_cannot_be_read_is_an_error_and_is_not_repeated() {
    with_log(|log, reports, ledger| {
        let broken = reports.join("soksak-2026-10-11-023343.ips");
        fs::write(
            &broken,
            "{\"app_name\":\"soksak\",\"timestamp\":\"2026-10-11 02:33:43.00 +0900\"}\nnot json\n",
        )
        .unwrap();
        let runs = runs_of(ledger, &[]);
        let error = announce_crash_reports(reports, ledger, &runs, "soksak").unwrap_err();
        assert!(
            error.contains(broken.to_str().unwrap()) && error.contains("pid"),
            "{error}"
        );
        assert_eq!(
            announce_crash_reports(reports, ledger, &runs, "soksak"),
            Ok(())
        );
        assert!(found(log).is_empty());
    });
}

// contract: diagnostics.crash.missing-folder-has-no-reports
#[test]
fn a_missing_folder_of_crash_reports_has_no_reports() {
    with_log(|log, reports, ledger| {
        assert_eq!(
            announce_crash_reports(
                &reports.join("absent"),
                ledger,
                &runs_of(ledger, &[]),
                "soksak"
            ),
            Ok(())
        );
        assert!(found(log).is_empty());
    });
}

// contract: diagnostics.crash.ledger-exists-only-with-reports
#[test]
fn the_ledger_of_crash_reports_exists_only_with_a_report() {
    with_log(|_, reports, ledger| {
        // The ledger lists each report that the lookup read, a crash of a run of the run ledger or not.
        let runs = runs_of(ledger, &[4242]);
        assert_eq!(
            announce_crash_reports(reports, ledger, &runs, "soksak"),
            Ok(())
        );
        assert!(
            !ledger.exists(),
            "the ledger {} exists after a lookup in a folder without a report of the application",
            ledger.display()
        );
        let path = write_report(
            reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        assert_eq!(
            announce_crash_reports(reports, ledger, &runs, "soksak"),
            Ok(())
        );
        assert_eq!(
            fs::read_to_string(ledger).unwrap(),
            format!("{}\n", path.display())
        );
        // A report that the system removed is no longer seen, so the ledger that listed it is removed.
        fs::remove_file(&path).unwrap();
        assert_eq!(
            announce_crash_reports(reports, ledger, &runs, "soksak"),
            Ok(())
        );
        assert!(
            !ledger.exists(),
            "the ledger {} exists after the lookup that no longer sees its report",
            ledger.display()
        );
    });
}

// contract: diagnostics.crash.folder-that-cannot-be-read-is-an-error
#[test]
fn a_folder_of_crash_reports_that_cannot_be_read_is_an_error() {
    with_log(|_, reports, ledger| {
        let file = reports.join("file");
        fs::write(&file, "").unwrap();
        let error =
            announce_crash_reports(&file, ledger, &runs_of(ledger, &[]), "soksak").unwrap_err();
        assert!(error.contains(file.to_str().unwrap()), "{error}");
    });
}

// contract: diagnostics.crash.folder-is-named-by-the-platform
#[test]
fn the_platform_names_the_folder_of_crash_reports() {
    let answer = soksak_host::platform::current()
        .unwrap()
        .diagnostic_reports_directory();
    soksak_host_test_support::test_system::judge_crash_reports_folder(answer);
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
#[test]
fn a_fresh_instance_announces_no_report_of_another_run() {
    with_log(|log, reports, ledger| {
        write_report(
            reports,
            "soksak-2026-11-30-233700.ips",
            "soksak",
            22465,
            "2026-11-30 23:37:00.00 +0900",
        );
        write_report(
            reports,
            "soksak-2026-12-01-001251.ips",
            "soksak",
            43428,
            "2026-12-01 00:12:51.00 +0900",
        );
        announce_crash_reports(reports, ledger, &runs_of(ledger, &[]), "soksak").unwrap();
        let events = found(log);
        assert!(
            events.is_empty(),
            "a fresh instance announced {} reports of other runs: {events:?}",
            events.len()
        );
    });
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
#[test]
fn a_report_of_the_identifier_of_a_run_outside_its_moment_is_not_announced() {
    with_log(|log, reports, ledger| {
        // The identifier came back to another process: one launched after the moment of the run, one that ended before it.
        write_report_of(
            reports,
            "soksak-2026-10-11-030000.ips",
            "soksak",
            500,
            "2026-10-11 03:00:00.00 +0900",
            "2026-10-11 02:00:01.0000 +0900",
            "2026-10-11 03:00:00.0000 +0900",
        );
        write_report_of(
            reports,
            "soksak-2026-10-11-010000.ips",
            "soksak",
            500,
            "2026-10-11 01:00:00.00 +0900",
            "2026-10-11 01:00:00.0000 +0900",
            "2026-10-11 01:59:59.0000 +0900",
        );
        announce_crash_reports(reports, ledger, &runs_of(ledger, &[500]), "soksak").unwrap();
        let events = found(log);
        assert!(
            events.is_empty(),
            "reports of other processes of the same identifier were announced: {events:?}"
        );
    });
}

// contract: diagnostics.crash.run-ledger-is-bounded
#[test]
fn the_run_ledger_keeps_the_newest_runs() {
    let folder = folder::Folder::new();
    let runs = folder.path().join("crash-runs.txt");
    for pid in 1..=(CRASH_RUN_LIMIT as i64 + 3) {
        record_crash_run(&runs, pid, RUN_MOMENT_US).unwrap();
    }
    let text = fs::read_to_string(&runs).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), CRASH_RUN_LIMIT);
    assert!(lines[0].starts_with("4 "), "{lines:?}");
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
        let runs = runs_of(ledger, &[]);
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
        // The wait ends at the change of the folder that holds the report of the child; it has no limit of its own.
        let report = loop {
            if let Some(report) = report_of_process(&reports, &application, pid) {
                break report;
            }
            changes.recv().unwrap();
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

// contract: diagnostics.crash.report-times-are-read-exactly
#[test]
fn a_time_in_whole_seconds_is_read_and_a_malformed_time_is_an_error() {
    with_log(|log, reports, ledger| {
        let whole = write_report_of(
            reports,
            "soksak-2026-10-11-020100.ips",
            "soksak",
            600,
            "2026-10-11 02:01:00.00 +0900",
            "2026-10-11 01:59:00 +0900",
            "2026-10-11 02:01:00 +0900",
        );
        announce_crash_reports(reports, ledger, &runs_of(ledger, &[600]), "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["fields"]["path"], whole.to_str().unwrap());
        let malformed = write_report_of(
            reports,
            "soksak-2026-10-11-020200.ips",
            "soksak",
            601,
            "2026-10-11 02:02:00.00 +0900",
            "2026-10-11 01:59:00. +0900",
            "2026-10-11 02:02:00.0000 +0900",
        );
        let error = announce_crash_reports(reports, ledger, &runs_of(ledger, &[601]), "soksak")
            .unwrap_err();
        assert!(error.contains(malformed.to_str().unwrap()), "{error}");
    });
}
