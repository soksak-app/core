// The crash reports of the system (docs/spec/logging.md#entrances): the start of the host announces each crash report
// of a run of its configuration folder once as the event `host.crash.found`. The same cases run in the Tauri host.
package host_test

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// runMoment is the moment that the runs of the fixture reports recorded; the reports of those runs contain it.
var runMoment = time.Date(2026, 10, 11, 2, 0, 0, 0, time.FixedZone("", 9*3600))

// writeCrashReport writes a report of the process pid of the application in the form of the system: a header line with
// the name and the time, and the body, a JSON document with the process identifier and the launch and the capture of the
// process, which contain runMoment.
func writeCrashReport(t *testing.T, directory, name, application string, pid int, stamp string) string {
	t.Helper()
	return writeCrashReportOf(t, directory, name, application, pid, stamp, runMoment.Add(-time.Minute), runMoment.Add(time.Minute))
}

// writeCrashReportOf writes a report whose process was launched at launch and captured at capture.
func writeCrashReportOf(t *testing.T, directory, name, application string, pid int, stamp string, launch, capture time.Time) string {
	t.Helper()
	const form = "2006-01-02 15:04:05.0000 -0700"
	return writeCrashReportText(t, directory, name, application, pid, stamp, launch.Format(form), capture.Format(form))
}

// writeCrashReportText writes a report whose procLaunch and captureTime are the texts launch and capture.
func writeCrashReportText(t *testing.T, directory, name, application string, pid int, stamp, launch, capture string) string {
	t.Helper()
	path := filepath.Join(directory, name)
	text := fmt.Sprintf("{\"app_name\":%q,\"timestamp\":%q,\"bug_type\":\"309\"}\n{\n  \"pid\" : %d,\n  \"procName\" : %q,\n  \"procLaunch\" : %q,\n  \"captureTime\" : %q\n}\n",
		application, stamp, pid, application, launch, capture)
	if err := os.WriteFile(path, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// marksOf returns the marks of a run of this process that the platform gives.
func marksOf(t *testing.T) []string {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	marks, err := system.CrashRunMarks()
	if err != nil {
		t.Fatal(err)
	}
	return marks
}

// runsOf writes a run ledger of the processes pids, each recorded at runMoment with the marks of this process, and returns its path.
func runsOf(t *testing.T, pids ...int) string {
	t.Helper()
	runs := filepath.Join(t.TempDir(), "crash-run-ledger.txt")
	for _, pid := range pids {
		if err := host.RecordCrashRun(runs, pid, runMoment, marksOf(t)); err != nil {
			t.Fatal(err)
		}
	}
	return runs
}

// foundEvents flushes the writer and returns the events `host.crash.found` that it stored.
func foundEvents(t *testing.T, log *host.EventLog) []map[string]any {
	t.Helper()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var found []map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "host.crash.found" {
			found = append(found, event)
		}
	}
	return found
}

// contract: diagnostics.crash.report-is-announced-once
func TestACrashReportOfTheApplicationIsAnnouncedOnce(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	runs := runsOf(t, 4242, 77)
	for run := 0; run < 2; run++ {
		if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
			t.Fatal(err)
		}
	}
	found := foundEvents(t, log)
	if len(found) != 1 {
		t.Fatalf("%d events host.crash.found after two starts, want 1: %v", len(found), found)
	}
	fields := found[0]["fields"].(map[string]any)
	if found[0]["level"] != "warn" || fields["path"] != path || fields["pid"] != float64(4242) || fields["time"] != "2026-10-11 02:33:43.00 +0900" {
		t.Fatalf("event %v", found[0])
	}
	// A report that appears after the first start is announced at the next start, and the earlier one is not announced again.
	later := writeCrashReport(t, reports, "soksak-2026-10-12-010000.ips", "soksak", 77, "2026-10-12 01:00:00.00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	found = foundEvents(t, log)
	if len(found) != 2 || found[1]["fields"].(map[string]any)["path"] != later {
		t.Fatalf("events after the later report: %v", found)
	}
}

// contract: diagnostics.crash.report-belongs-to-the-application
func TestOnlyAReportOfTheApplicationIsAnnounced(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	writeCrashReport(t, reports, "other-2026-10-11-023343.ips", "other", 1, "2026-10-11 02:33:43.00 +0900")
	writeCrashReport(t, reports, "soksak-helper-2026-10-11-023344.ips", "soksak-helper", 2, "2026-10-11 02:33:44.00 +0900")
	if err := os.WriteFile(filepath.Join(reports, "soksak-2026-10-11-023345.diag"), []byte("not a crash report"), 0o600); err != nil {
		t.Fatal(err)
	}
	mine := writeCrashReport(t, reports, "soksak-2026-10-11-023346.ips", "soksak", 3, "2026-10-11 02:33:46.00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runsOf(t, 1, 2, 3), "soksak"); err != nil {
		t.Fatal(err)
	}
	found := foundEvents(t, log)
	if len(found) != 1 || found[0]["fields"].(map[string]any)["path"] != mine {
		t.Fatalf("events %v, want only %s", found, mine)
	}
}

// contract: diagnostics.crash.lookup-is-bounded
func TestTheLookupOfCrashReportsReadsTheNewestReportsOnly(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	var pids []int
	for i := 0; i < host.CrashReportLimit+6; i++ {
		writeCrashReport(t, reports, fmt.Sprintf("soksak-2026-10-11-%06d.ips", i), "soksak", 100+i, "2026-10-11 00:00:00.00 +0900")
		pids = append(pids, 100+i)
	}
	if err := host.AnnounceCrashReports(reports, seen, runsOf(t, pids[len(pids)-host.CrashRunLimit:]...), "soksak"); err != nil {
		t.Fatal(err)
	}
	found := foundEvents(t, log)
	if len(found) != host.CrashReportLimit {
		t.Fatalf("%d events host.crash.found, want %d", len(found), host.CrashReportLimit)
	}
	if first := found[0]["fields"].(map[string]any)["path"].(string); !strings.HasSuffix(first, "000006.ips") {
		t.Fatalf("the oldest announced report is %s, want the seventh", first)
	}
}

// contract: diagnostics.crash.unreadable-report-is-an-error
func TestAReportThatCannotBeReadIsAnErrorAndIsNotRepeated(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	broken := filepath.Join(reports, "soksak-2026-10-11-023343.ips")
	if err := os.WriteFile(broken, []byte("{\"app_name\":\"soksak\",\"timestamp\":\"2026-10-11 02:33:43.00 +0900\"}\nnot json\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	runs := runsOf(t)
	err := host.AnnounceCrashReports(reports, seen, runs, "soksak")
	if err == nil || !strings.Contains(err.Error(), broken) || !strings.Contains(err.Error(), "pid") {
		t.Fatalf("error %v, want one that names %s and the pid", err, broken)
	}
	if again := host.AnnounceCrashReports(reports, seen, runs, "soksak"); again != nil {
		t.Fatalf("the second start reports %v, want nothing: the error was reported once", again)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("events %v for a report without a pid", found)
	}
}

// contract: diagnostics.crash.missing-folder-has-no-reports
func TestAMissingFolderOfCrashReportsHasNoReports(t *testing.T) {
	log := support.UseEventLog(t)
	missing := filepath.Join(t.TempDir(), "absent")
	if err := host.AnnounceCrashReports(missing, filepath.Join(t.TempDir(), "crash-seen.txt"), runsOf(t), "soksak"); err != nil {
		t.Fatalf("a folder that the system has not created yet is an error: %v", err)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("events %v for a missing folder", found)
	}
}

// contract: diagnostics.crash.seen-state-exists-only-with-reports
func TestTheSeenStateOfCrashReportsExistsOnlyWithAReport(t *testing.T) {
	support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	// The seen state lists each report that the lookup read, a crash of a run of the run ledger or not.
	runs := runsOf(t, 4242)
	absent := func(when string) {
		t.Helper()
		if _, err := os.Stat(seen); !os.IsNotExist(err) {
			t.Fatalf("the seen state %s exists %s (stat error %v), want no file", seen, when, err)
		}
	}
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	absent("after a lookup in a folder without a report of the application")
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	if data, want := readFile(t, seen), seenLine(t, path); data != want {
		t.Fatalf("the seen state holds %q, want %q", data, want)
	}
	// A report that the system removed is no longer seen, so the seen state that listed it is removed.
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	absent("after the lookup that no longer sees its report")
}

// contract: diagnostics.crash.folder-that-cannot-be-read-is-an-error
func TestAFolderOfCrashReportsThatCannotBeReadIsAnError(t *testing.T) {
	support.UseEventLog(t)
	file := filepath.Join(t.TempDir(), "file")
	if err := os.WriteFile(file, nil, 0o600); err != nil {
		t.Fatal(err)
	}
	err := host.AnnounceCrashReports(file, filepath.Join(t.TempDir(), "crash-seen.txt"), runsOf(t), "soksak")
	if err == nil || !strings.Contains(err.Error(), file) {
		t.Fatalf("error %v, want one that names %s", err, file)
	}
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestAFreshInstanceAnnouncesNoReportOfAnotherRun(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	writeCrashReport(t, reports, "soksak-2026-11-30-233700.ips", "soksak", 22465, "2026-11-30 23:37:00.00 +0900")
	writeCrashReport(t, reports, "soksak-2026-12-01-001251.ips", "soksak", 43428, "2026-12-01 00:12:51.00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runsOf(t), "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("a fresh instance announced %d reports of other runs: %v", len(found), found)
	}
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestAReportOfTheIdentifierOfARunOutsideItsMomentIsNotAnnounced(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	// The identifier came back to another process: one launched after the moment of the run, one that ended before it.
	writeCrashReportOf(t, reports, "soksak-2026-10-11-030000.ips", "soksak", 500, "2026-10-11 03:00:00.00 +0900", runMoment.Add(time.Second), runMoment.Add(time.Hour))
	writeCrashReportOf(t, reports, "soksak-2026-10-11-010000.ips", "soksak", 500, "2026-10-11 01:00:00.00 +0900", runMoment.Add(-time.Hour), runMoment.Add(-time.Second))
	if err := host.AnnounceCrashReports(reports, seen, runsOf(t, 500), "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("reports of other processes of the same identifier were announced: %v", found)
	}
}

// contract: diagnostics.crash.run-ledger-is-bounded
func TestTheRunLedgerKeepsTheNewestRuns(t *testing.T) {
	runs := filepath.Join(t.TempDir(), "crash-run-ledger.txt")
	for pid := 1; pid <= host.CrashRunLimit+3; pid++ {
		if err := host.RecordCrashRun(runs, pid, runMoment, marksOf(t)); err != nil {
			t.Fatal(err)
		}
	}
	data, err := os.ReadFile(runs)
	if err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(strings.TrimSpace(string(data)), "\n")
	if len(lines) != host.CrashRunLimit || !strings.HasPrefix(lines[0], "4 ") {
		t.Fatalf("the ledger holds %d runs from %q, want %d from the run 4", len(lines), lines[0], host.CrashRunLimit)
	}
}

// contract: diagnostics.crash.report-times-are-read-exactly
func TestATimeInWholeSecondsIsReadAndAMalformedTimeIsAnError(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	whole := writeCrashReportText(t, reports, "soksak-2026-10-11-020100.ips", "soksak", 600, "2026-10-11 02:01:00.00 +0900", "2026-10-11 01:59:00 +0900", "2026-10-11 02:01:00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runsOf(t, 600), "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 1 || found[0]["fields"].(map[string]any)["path"] != whole {
		t.Fatalf("a report with times in whole seconds was not announced once: %v", found)
	}
	malformed := writeCrashReportText(t, reports, "soksak-2026-10-11-020200.ips", "soksak", 601, "2026-10-11 02:02:00.00 +0900", "2026-10-11 01:59:00. +0900", "2026-10-11 02:02:00.0000 +0900")
	err := host.AnnounceCrashReports(reports, seen, runsOf(t, 601), "soksak")
	if err == nil || !strings.Contains(err.Error(), malformed) {
		t.Fatalf("a report of a run with a dot and no fraction gave %v, want an error that names %s", err, malformed)
	}
}

// readFile returns the text of the file at path.
func readFile(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// seenLine is the line of the seen state for the file at path as it is now: its index, its modification time in nanoseconds since
// the epoch, its size and its path, after the word file.
func seenLine(t *testing.T, path string) string {
	t.Helper()
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	index, err := system.FileIndex(path, info)
	if err != nil {
		t.Fatal(err)
	}
	return fmt.Sprintf("file %d %d %d %s\n", index, info.ModTime().UnixNano(), info.Size(), path)
}

// setModified sets the modification time of the file at path, so a test names the time that tells two contents apart.
func setModified(t *testing.T, path string, at time.Time) {
	t.Helper()
	if err := os.Chtimes(path, at, at); err != nil {
		t.Fatal(err)
	}
}

// contract: diagnostics.crash.run-ledger-has-the-marks-of-the-system
func TestTheRunLedgerHoldsTheMarksOfTheSystemAndRejectsAnotherCount(t *testing.T) {
	support.UseEventLog(t)
	config := t.TempDir()
	runs := host.CrashRunLedgerPath(config)
	if want := filepath.Join(config, "logs", "crash-run-ledger.txt"); runs != want {
		t.Fatalf("the run ledger is %s, want %s", runs, want)
	}
	if err := os.MkdirAll(filepath.Dir(runs), 0o700); err != nil {
		t.Fatal(err)
	}
	marks := marksOf(t)
	if err := host.RecordCrashRun(runs, 4242, runMoment, marks); err != nil {
		t.Fatal(err)
	}
	want := strings.Join(append([]string{"4242", fmt.Sprint(runMoment.UnixMicro())}, marks...), " ") + "\n"
	if got := readFile(t, runs); got != want {
		t.Fatalf("the run ledger holds %q, want %q", got, want)
	}
	// A line with a mark more than the system gives is not a run of this system: the record and the lookup name the file and the line.
	other := strings.TrimSuffix(want, "\n") + " extra"
	if err := os.WriteFile(runs, []byte(other+"\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	err := host.RecordCrashRun(runs, 4243, runMoment, marks)
	if err == nil || !strings.Contains(err.Error(), runs) || !strings.Contains(err.Error(), other) {
		t.Fatalf("the record gave %v, want an error that names %s and the line %q", err, runs, other)
	}
	err = host.AnnounceCrashReports(t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt"), runs, "soksak")
	if err == nil || !strings.Contains(err.Error(), runs) || !strings.Contains(err.Error(), other) {
		t.Fatalf("the lookup gave %v, want an error that names %s and the line %q", err, runs, other)
	}
}

// contract: diagnostics.crash.seen-state-keys-a-file-by-its-index-time-and-size
func TestAReportReplacedAtItsPathIsReadAgain(t *testing.T) {
	log := support.UseEventLog(t)
	config := t.TempDir()
	if want := filepath.Join(config, "logs", "crash-seen.txt"); host.CrashSeenPath(config) != want {
		t.Fatalf("the seen state is %s, want %s", host.CrashSeenPath(config), want)
	}
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	runs := runsOf(t, 4242, 77)
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	setModified(t, path, runMoment)
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	// The system writes a new report at the same path, as apport does: another file, time and size.
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 77, "2026-10-11 02:34:00.00 +0900")
	setModified(t, path, runMoment.Add(time.Minute))
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	found := foundEvents(t, log)
	if len(found) != 2 || found[1]["fields"].(map[string]any)["pid"] != float64(77) {
		t.Fatalf("events %v, want the report of 4242 and then the one of 77 at the same path", found)
	}
	// A report that could not be read is read again once its content changed.
	if err := os.WriteFile(path, []byte("{\"app_name\":\"soksak\",\"timestamp\":\"2026-10-11 02:35:00.00 +0900\"}\nnot json\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	setModified(t, path, runMoment.Add(2*time.Minute))
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err == nil || !strings.Contains(err.Error(), path) {
		t.Fatalf("the unreadable report gave %v, want an error that names %s", err, path)
	}
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatalf("the unreadable report was reported again: %v", err)
	}
	writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:36:00.00 +0900")
	setModified(t, path, runMoment.Add(3*time.Minute))
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 3 || found[2]["fields"].(map[string]any)["time"] != "2026-10-11 02:36:00.00 +0900" {
		t.Fatalf("events %v, want the report written over the unreadable one announced", found)
	}
}

// contract: diagnostics.crash.seen-state-keys-a-file-by-its-index-time-and-size
func TestASeenLineOfAnotherFormIsAnErrorAndAPathWithASpaceIsKept(t *testing.T) {
	log := support.UseEventLog(t)
	reports := filepath.Join(t.TempDir(), "crash reports")
	if err := os.Mkdir(reports, 0o700); err != nil {
		t.Fatal(err)
	}
	seen := filepath.Join(t.TempDir(), "crash-seen.txt")
	runs := runsOf(t, 4242)
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	for run := 0; run < 2; run++ {
		if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
			t.Fatal(err)
		}
	}
	if found := foundEvents(t, log); len(found) != 1 {
		t.Fatalf("%d events for a report in a folder whose name holds a space, want 1: %v", len(found), found)
	}
	if got, want := readFile(t, seen), seenLine(t, path); got != want {
		t.Fatalf("the seen state holds %q, want %q", got, want)
	}
	// A line of the earlier form, the path alone, is not a line of the seen state.
	if err := os.WriteFile(seen, []byte(path+"\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	// The error quotes the line, so a Windows path is named with its backslashes escaped.
	err := host.AnnounceCrashReports(reports, seen, runs, "soksak")
	if err == nil || !strings.Contains(err.Error(), seen) || !strings.Contains(err.Error(), fmt.Sprintf("%q", path)) {
		t.Fatalf("the lookup gave %v, want an error that names %s and the line %q", err, seen, path)
	}
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestAReportOfAnEarlierRunThatAppearsLaterIsAnnounced(t *testing.T) {
	log := support.UseEventLog(t)
	reports, seen := t.TempDir(), filepath.Join(t.TempDir(), "crash-seen.txt")
	runs := runsOf(t, 500, 600)
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	// The system writes the report of the run 500 after the run 600 started and looked up the folder.
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 500, "2026-10-11 02:33:43.00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 1 || found[0]["fields"].(map[string]any)["path"] != path {
		t.Fatalf("events %v, want the late report of the run 500", found)
	}
}

// contract: diagnostics.crash.files-are-replaced-whole
func TestALeftoverTemporaryFileDoesNotStopTheWrites(t *testing.T) {
	support.UseEventLog(t)
	reports, folder := t.TempDir(), t.TempDir()
	runs, seen := filepath.Join(folder, "crash-run-ledger.txt"), filepath.Join(folder, "crash-seen.txt")
	// A run that ended during a write left its temporary files.
	for _, path := range []string{runs, seen} {
		if err := os.WriteFile(path+".tmp", []byte("a partial write"), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	if err := host.RecordCrashRun(runs, 4242, runMoment, marksOf(t)); err != nil {
		t.Fatal(err)
	}
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	if err := host.AnnounceCrashReports(reports, seen, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	if got, want := readFile(t, seen), seenLine(t, path); got != want {
		t.Fatalf("the seen state holds %q, want %q", got, want)
	}
	entries, err := os.ReadDir(folder)
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, entry := range entries {
		names = append(names, entry.Name())
	}
	if strings.Join(names, " ") != "crash-run-ledger.txt crash-seen.txt" {
		t.Fatalf("the folder holds %v, want the ledger and the seen state alone", names)
	}
}
