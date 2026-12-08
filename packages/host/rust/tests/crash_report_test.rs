//! The crash reports of the system (docs/spec/logging.md#entrances): the start of the host announces each crash report
//! of a run of its configuration folder once as the event `host.crash.found`. The same cases run in the Go host.

use soksak_host_test_support::folder;

use soksak_host_test_support::records;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use soksak_host::crash_report::{
    CRASH_REPORT_LIMIT, CRASH_RUN_LIMIT, announce_crash_reports, crash_run_ledger_path,
    crash_seen_path, record_crash_run,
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

/// The marks of a run of this process that the platform gives.
fn marks() -> Vec<String> {
    soksak_host::platform::current()
        .unwrap()
        .crash_run_marks()
        .unwrap()
}

/// Writes a run ledger of the processes `pids` beside `seen`, each recorded at the moment of the runs with the marks of this
/// process, and returns its path.
fn runs_of(seen: &Path, pids: &[i64]) -> PathBuf {
    let runs = seen.with_file_name("crash-run-ledger.txt");
    if runs.exists() {
        fs::remove_file(&runs).unwrap();
    }
    for pid in pids {
        record_crash_run(&runs, *pid, RUN_MOMENT_US, &marks()).unwrap();
    }
    runs
}

/// The line of the seen state for the file at `path` as it is now: its index, its modification time in nanoseconds since the
/// epoch, its size and its path, after the word file.
fn seen_line(path: &Path) -> String {
    let metadata = fs::metadata(path).unwrap();
    let index = soksak_host::platform::current()
        .unwrap()
        .file_index(path, &metadata)
        .unwrap();
    let modified = metadata
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!(
        "file {index} {modified} {} {}\n",
        metadata.len(),
        path.display()
    )
}

/// Sets the modification time of the file at `path` to `seconds` after the moment of the runs, so a test names the time that
/// tells two contents apart.
fn set_modified(path: &Path, seconds: u64) {
    let at = std::time::UNIX_EPOCH
        + std::time::Duration::from_micros(RUN_MOMENT_US as u64)
        + std::time::Duration::from_secs(seconds);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

/// The events `host.crash.found` that the writer stored.
fn found(log: &EventLog) -> Vec<Value> {
    log.flush().unwrap();
    records::read_events(log.path())
        .into_iter()
        .filter(|event| event["event"] == "host.crash.found")
        .collect()
}

/// Runs `body` with a writer attached and a folder of reports and a seen file in disposable folders.
fn with_log(body: impl FnOnce(&Arc<EventLog>, &Path, &Path)) {
    let _serial = SERIAL.lock().unwrap_or_else(|poison| poison.into_inner());
    let config = folder::Folder::new();
    let reports = folder::Folder::new();
    let seen = folder::Folder::new();
    let log = records::start_writer(config.path());
    body(&log, reports.path(), &seen.path().join("crash-seen.txt"));
    use_host_event_log(None);
}

// contract: diagnostics.crash.report-is-announced-once
#[test]
fn a_crash_report_of_the_application_is_announced_once() {
    with_log(|log, reports, seen| {
        let path = write_report(
            reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        let runs = runs_of(seen, &[4242, 77]);
        for _ in 0..2 {
            announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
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
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(events[1]["fields"]["path"], later.to_str().unwrap());
    });
}

// contract: diagnostics.crash.report-belongs-to-the-application
#[test]
fn only_a_report_of_the_application_is_announced() {
    with_log(|log, reports, seen| {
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
        announce_crash_reports(reports, seen, &runs_of(seen, &[1, 2, 3]), "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["fields"]["path"], mine.to_str().unwrap());
    });
}

// contract: diagnostics.crash.lookup-is-bounded
#[test]
fn the_lookup_of_crash_reports_reads_the_newest_reports_only() {
    with_log(|log, reports, seen| {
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
        let runs = runs_of(seen, &pids[pids.len() - CRASH_RUN_LIMIT..]);
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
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
    with_log(|log, reports, seen| {
        let broken = reports.join("soksak-2026-10-11-023343.ips");
        fs::write(
            &broken,
            "{\"app_name\":\"soksak\",\"timestamp\":\"2026-10-11 02:33:43.00 +0900\"}\nnot json\n",
        )
        .unwrap();
        let runs = runs_of(seen, &[]);
        let error = announce_crash_reports(reports, seen, &runs, "soksak").unwrap_err();
        assert!(
            error.contains(broken.to_str().unwrap()) && error.contains("pid"),
            "{error}"
        );
        assert_eq!(
            announce_crash_reports(reports, seen, &runs, "soksak"),
            Ok(())
        );
        assert!(found(log).is_empty());
    });
}

// contract: diagnostics.crash.missing-folder-has-no-reports
#[test]
fn a_missing_folder_of_crash_reports_has_no_reports() {
    with_log(|log, reports, seen| {
        assert_eq!(
            announce_crash_reports(&reports.join("absent"), seen, &runs_of(seen, &[]), "soksak"),
            Ok(())
        );
        assert!(found(log).is_empty());
    });
}

// contract: diagnostics.crash.seen-state-exists-only-with-reports
#[test]
fn the_seen_state_of_crash_reports_exists_only_with_a_report() {
    with_log(|_, reports, seen| {
        // The seen state lists each report that the lookup read, a crash of a run of the run ledger or not.
        let runs = runs_of(seen, &[4242]);
        assert_eq!(
            announce_crash_reports(reports, seen, &runs, "soksak"),
            Ok(())
        );
        assert!(
            !seen.exists(),
            "the seen {} exists after a lookup in a folder without a report of the application",
            seen.display()
        );
        let path = write_report(
            reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        assert_eq!(
            announce_crash_reports(reports, seen, &runs, "soksak"),
            Ok(())
        );
        assert_eq!(fs::read_to_string(seen).unwrap(), seen_line(&path));
        // A report that the system removed is no longer seen, so the seen state that listed it is removed.
        fs::remove_file(&path).unwrap();
        assert_eq!(
            announce_crash_reports(reports, seen, &runs, "soksak"),
            Ok(())
        );
        assert!(
            !seen.exists(),
            "the seen {} exists after the lookup that no longer sees its report",
            seen.display()
        );
    });
}

// contract: diagnostics.crash.folder-that-cannot-be-read-is-an-error
#[test]
fn a_folder_of_crash_reports_that_cannot_be_read_is_an_error() {
    with_log(|_, reports, seen| {
        let file = reports.join("file");
        fs::write(&file, "").unwrap();
        let error = announce_crash_reports(&file, seen, &runs_of(seen, &[]), "soksak").unwrap_err();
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
    with_log(|log, reports, seen| {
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
        announce_crash_reports(reports, seen, &runs_of(seen, &[]), "soksak").unwrap();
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
    with_log(|log, reports, seen| {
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
        announce_crash_reports(reports, seen, &runs_of(seen, &[500]), "soksak").unwrap();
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
    let runs = folder.path().join("crash-run-ledger.txt");
    for pid in 1..=(CRASH_RUN_LIMIT as i64 + 3) {
        record_crash_run(&runs, pid, RUN_MOMENT_US, &marks()).unwrap();
    }
    let text = fs::read_to_string(&runs).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), CRASH_RUN_LIMIT);
    assert!(lines[0].starts_with("4 "), "{lines:?}");
}

// contract: diagnostics.crash.report-times-are-read-exactly
#[test]
fn a_time_in_whole_seconds_is_read_and_a_malformed_time_is_an_error() {
    with_log(|log, reports, seen| {
        let whole = write_report_of(
            reports,
            "soksak-2026-10-11-020100.ips",
            "soksak",
            600,
            "2026-10-11 02:01:00.00 +0900",
            "2026-10-11 01:59:00 +0900",
            "2026-10-11 02:01:00 +0900",
        );
        announce_crash_reports(reports, seen, &runs_of(seen, &[600]), "soksak").unwrap();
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
        let error =
            announce_crash_reports(reports, seen, &runs_of(seen, &[601]), "soksak").unwrap_err();
        assert!(error.contains(malformed.to_str().unwrap()), "{error}");
    });
}

// contract: diagnostics.crash.run-ledger-has-the-marks-of-the-system
#[test]
fn the_run_ledger_holds_the_marks_of_the_system_and_rejects_another_count() {
    with_log(|_, reports, seen| {
        let config = folder::Folder::new();
        let runs = crash_run_ledger_path(config.path());
        assert_eq!(
            runs,
            config.path().join("logs").join("crash-run-ledger.txt")
        );
        fs::create_dir_all(runs.parent().unwrap()).unwrap();
        let marks = marks();
        record_crash_run(&runs, 4242, RUN_MOMENT_US, &marks).unwrap();
        let mut want = format!("4242 {RUN_MOMENT_US}");
        for mark in &marks {
            want.push(' ');
            want.push_str(mark);
        }
        assert_eq!(fs::read_to_string(&runs).unwrap(), format!("{want}\n"));
        // A line with a mark more than the system gives is not a run of this system: the record and the lookup name the file and
        // the line.
        let other = format!("{want} extra");
        fs::write(&runs, format!("{other}\n")).unwrap();
        for error in [
            record_crash_run(&runs, 4243, RUN_MOMENT_US, &marks).unwrap_err(),
            announce_crash_reports(reports, seen, &runs, "soksak").unwrap_err(),
        ] {
            assert!(
                error.contains(runs.to_str().unwrap()) && error.contains(&other),
                "{error}"
            );
        }
    });
}

// contract: diagnostics.crash.seen-state-keys-a-file-by-its-index-time-and-size
#[test]
fn a_report_replaced_at_its_path_is_read_again() {
    with_log(|log, reports, seen| {
        let config = folder::Folder::new();
        assert_eq!(
            crash_seen_path(config.path()),
            config.path().join("logs").join("crash-seen.txt")
        );
        let runs = runs_of(seen, &[4242, 77]);
        let name = "soksak-2026-10-11-023343.ips";
        let path = write_report(
            reports,
            name,
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        set_modified(&path, 0);
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        // The system writes a new report at the same path, as apport does: another file, time and size.
        fs::remove_file(&path).unwrap();
        write_report(reports, name, "soksak", 77, "2026-10-11 02:34:00.00 +0900");
        set_modified(&path, 60);
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(events[1]["fields"]["pid"], 77);
        // A report that could not be read is read again once its content changed.
        fs::write(
            &path,
            "{\"app_name\":\"soksak\",\"timestamp\":\"2026-10-11 02:35:00.00 +0900\"}\nnot json\n",
        )
        .unwrap();
        set_modified(&path, 120);
        let error = announce_crash_reports(reports, seen, &runs, "soksak").unwrap_err();
        assert!(error.contains(path.to_str().unwrap()), "{error}");
        assert_eq!(
            announce_crash_reports(reports, seen, &runs, "soksak"),
            Ok(())
        );
        write_report(
            reports,
            name,
            "soksak",
            4242,
            "2026-10-11 02:36:00.00 +0900",
        );
        set_modified(&path, 180);
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 3, "{events:?}");
        assert_eq!(events[2]["fields"]["time"], "2026-10-11 02:36:00.00 +0900");
    });
}

// contract: diagnostics.crash.seen-state-keys-a-file-by-its-index-time-and-size
#[test]
fn a_seen_line_of_another_form_is_an_error_and_a_path_with_a_space_is_kept() {
    with_log(|log, reports, seen| {
        let reports = reports.join("crash reports");
        fs::create_dir(&reports).unwrap();
        let runs = runs_of(seen, &[4242]);
        let path = write_report(
            &reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        for _ in 0..2 {
            announce_crash_reports(&reports, seen, &runs, "soksak").unwrap();
        }
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(fs::read_to_string(seen).unwrap(), seen_line(&path));
        // A line of the earlier form, the path alone, is not a line of the seen state.
        fs::write(seen, format!("{}\n", path.display())).unwrap();
        // The error quotes the line, so a Windows path is named with its backslashes escaped.
        let error = announce_crash_reports(&reports, seen, &runs, "soksak").unwrap_err();
        assert!(
            error.contains(seen.to_str().unwrap())
                && error.contains(&format!("{:?}", path.to_str().unwrap())),
            "{error}"
        );
    });
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
#[test]
fn a_report_of_an_earlier_run_that_appears_later_is_announced() {
    with_log(|log, reports, seen| {
        let runs = runs_of(seen, &[500, 600]);
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        // The system writes the report of the run 500 after the run 600 started and looked up the folder.
        let path = write_report(
            reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            500,
            "2026-10-11 02:33:43.00 +0900",
        );
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        let events = found(log);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["fields"]["path"], path.to_str().unwrap());
    });
}

// contract: diagnostics.crash.files-are-replaced-whole
#[test]
fn a_leftover_temporary_file_does_not_stop_the_writes() {
    with_log(|_, reports, seen| {
        let runs = seen.with_file_name("crash-run-ledger.txt");
        // A run that ended during a write left its temporary files.
        for path in [&runs, seen] {
            fs::write(format!("{}.tmp", path.display()), "a partial write").unwrap();
        }
        record_crash_run(&runs, 4242, RUN_MOMENT_US, &marks()).unwrap();
        let path = write_report(
            reports,
            "soksak-2026-10-11-023343.ips",
            "soksak",
            4242,
            "2026-10-11 02:33:43.00 +0900",
        );
        announce_crash_reports(reports, seen, &runs, "soksak").unwrap();
        assert_eq!(fs::read_to_string(seen).unwrap(), seen_line(&path));
        let mut names: Vec<String> = fs::read_dir(seen.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["crash-run-ledger.txt", "crash-seen.txt"]);
    });
}
