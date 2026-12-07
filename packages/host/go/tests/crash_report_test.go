// The crash reports of the system (docs/spec/logging.md#entrances): the start of the host announces each crash report
// of a run of its configuration folder once as the event `host.crash.found`. The same cases run in the Tauri host.
package host_test

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"os/user"
	"path/filepath"
	"runtime/debug"
	"strings"
	"syscall"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	watch "github.com/soksak-app/core/packages/watch/go/src"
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

// runsOf writes a run ledger of the processes pids, each recorded at runMoment, and returns its path.
func runsOf(t *testing.T, pids ...int) string {
	t.Helper()
	runs := filepath.Join(t.TempDir(), "crash-runs.txt")
	for _, pid := range pids {
		if err := host.RecordCrashRun(runs, pid, runMoment); err != nil {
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
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	runs := runsOf(t, 4242, 77)
	for run := 0; run < 2; run++ {
		if err := host.AnnounceCrashReports(reports, ledger, runs, "soksak"); err != nil {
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
	if err := host.AnnounceCrashReports(reports, ledger, runs, "soksak"); err != nil {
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
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	writeCrashReport(t, reports, "other-2026-10-11-023343.ips", "other", 1, "2026-10-11 02:33:43.00 +0900")
	writeCrashReport(t, reports, "soksak-helper-2026-10-11-023344.ips", "soksak-helper", 2, "2026-10-11 02:33:44.00 +0900")
	if err := os.WriteFile(filepath.Join(reports, "soksak-2026-10-11-023345.diag"), []byte("not a crash report"), 0o600); err != nil {
		t.Fatal(err)
	}
	mine := writeCrashReport(t, reports, "soksak-2026-10-11-023346.ips", "soksak", 3, "2026-10-11 02:33:46.00 +0900")
	if err := host.AnnounceCrashReports(reports, ledger, runsOf(t, 1, 2, 3), "soksak"); err != nil {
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
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	var pids []int
	for i := 0; i < host.CrashReportLimit+6; i++ {
		writeCrashReport(t, reports, fmt.Sprintf("soksak-2026-10-11-%06d.ips", i), "soksak", 100+i, "2026-10-11 00:00:00.00 +0900")
		pids = append(pids, 100+i)
	}
	if err := host.AnnounceCrashReports(reports, ledger, runsOf(t, pids[len(pids)-host.CrashRunLimit:]...), "soksak"); err != nil {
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
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	broken := filepath.Join(reports, "soksak-2026-10-11-023343.ips")
	if err := os.WriteFile(broken, []byte("{\"app_name\":\"soksak\",\"timestamp\":\"2026-10-11 02:33:43.00 +0900\"}\nnot json\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	runs := runsOf(t)
	err := host.AnnounceCrashReports(reports, ledger, runs, "soksak")
	if err == nil || !strings.Contains(err.Error(), broken) || !strings.Contains(err.Error(), "pid") {
		t.Fatalf("error %v, want one that names %s and the pid", err, broken)
	}
	if again := host.AnnounceCrashReports(reports, ledger, runs, "soksak"); again != nil {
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
	if err := host.AnnounceCrashReports(missing, filepath.Join(t.TempDir(), "crash-found.txt"), runsOf(t), "soksak"); err != nil {
		t.Fatalf("a folder that the system has not created yet is an error: %v", err)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("events %v for a missing folder", found)
	}
}

// contract: diagnostics.crash.ledger-exists-only-with-reports
func TestTheLedgerOfCrashReportsExistsOnlyWithAReport(t *testing.T) {
	support.UseEventLog(t)
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	// The ledger lists each report that the lookup read, a crash of a run of the run ledger or not.
	runs := runsOf(t, 4242)
	absent := func(when string) {
		t.Helper()
		if _, err := os.Stat(ledger); !os.IsNotExist(err) {
			t.Fatalf("the ledger %s exists %s (stat error %v), want no file", ledger, when, err)
		}
	}
	if err := host.AnnounceCrashReports(reports, ledger, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	absent("after a lookup in a folder without a report of the application")
	path := writeCrashReport(t, reports, "soksak-2026-10-11-023343.ips", "soksak", 4242, "2026-10-11 02:33:43.00 +0900")
	if err := host.AnnounceCrashReports(reports, ledger, runs, "soksak"); err != nil {
		t.Fatal(err)
	}
	if data, err := os.ReadFile(ledger); err != nil || string(data) != path+"\n" {
		t.Fatalf("the ledger holds %q (error %v), want %q", data, err, path+"\n")
	}
	// A report that the system removed is no longer seen, so the ledger that listed it is removed.
	if err := os.Remove(path); err != nil {
		t.Fatal(err)
	}
	if err := host.AnnounceCrashReports(reports, ledger, runs, "soksak"); err != nil {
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
	err := host.AnnounceCrashReports(file, filepath.Join(t.TempDir(), "crash-found.txt"), runsOf(t), "soksak")
	if err == nil || !strings.Contains(err.Error(), file) {
		t.Fatalf("error %v, want one that names %s", err, file)
	}
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestAFreshInstanceAnnouncesNoReportOfAnotherRun(t *testing.T) {
	log := support.UseEventLog(t)
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	writeCrashReport(t, reports, "soksak-2026-11-30-233700.ips", "soksak", 22465, "2026-11-30 23:37:00.00 +0900")
	writeCrashReport(t, reports, "soksak-2026-12-01-001251.ips", "soksak", 43428, "2026-12-01 00:12:51.00 +0900")
	if err := host.AnnounceCrashReports(reports, ledger, runsOf(t), "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("a fresh instance announced %d reports of other runs: %v", len(found), found)
	}
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestAReportOfTheIdentifierOfARunOutsideItsMomentIsNotAnnounced(t *testing.T) {
	log := support.UseEventLog(t)
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	// The identifier came back to another process: one launched after the moment of the run, one that ended before it.
	writeCrashReportOf(t, reports, "soksak-2026-10-11-030000.ips", "soksak", 500, "2026-10-11 03:00:00.00 +0900", runMoment.Add(time.Second), runMoment.Add(time.Hour))
	writeCrashReportOf(t, reports, "soksak-2026-10-11-010000.ips", "soksak", 500, "2026-10-11 01:00:00.00 +0900", runMoment.Add(-time.Hour), runMoment.Add(-time.Second))
	if err := host.AnnounceCrashReports(reports, ledger, runsOf(t, 500), "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 0 {
		t.Fatalf("reports of other processes of the same identifier were announced: %v", found)
	}
}

// contract: diagnostics.crash.run-ledger-is-bounded
func TestTheRunLedgerKeepsTheNewestRuns(t *testing.T) {
	runs := filepath.Join(t.TempDir(), "crash-runs.txt")
	for pid := 1; pid <= host.CrashRunLimit+3; pid++ {
		if err := host.RecordCrashRun(runs, pid, runMoment); err != nil {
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
	reports, ledger := t.TempDir(), filepath.Join(t.TempDir(), "crash-found.txt")
	whole := writeCrashReportText(t, reports, "soksak-2026-10-11-020100.ips", "soksak", 600, "2026-10-11 02:01:00.00 +0900", "2026-10-11 01:59:00 +0900", "2026-10-11 02:01:00 +0900")
	if err := host.AnnounceCrashReports(reports, ledger, runsOf(t, 600), "soksak"); err != nil {
		t.Fatal(err)
	}
	if found := foundEvents(t, log); len(found) != 1 || found[0]["fields"].(map[string]any)["path"] != whole {
		t.Fatalf("a report with times in whole seconds was not announced once: %v", found)
	}
	malformed := writeCrashReportText(t, reports, "soksak-2026-10-11-020200.ips", "soksak", 601, "2026-10-11 02:02:00.00 +0900", "2026-10-11 01:59:00. +0900", "2026-10-11 02:02:00.0000 +0900")
	err := host.AnnounceCrashReports(reports, ledger, runsOf(t, 601), "soksak")
	if err == nil || !strings.Contains(err.Error(), malformed) {
		t.Fatalf("a report of a run with a dot and no fraction gave %v, want an error that names %s", err, malformed)
	}
}

// A crash of a run of the configuration folder is announced from the report that the system writes for it: the test starts a
// child run that records itself in the run ledger and aborts, waits for the report of the system, and announces the folder of
// the reports of the user.

// systemReportsDirectory is the folder in which the system writes the crash reports of the user. The runner of the tests moves
// the home folder of Core Foundation to a disposable folder (CFFIXED_USER_HOME, scripts/test-runner.mjs), so the folder that
// the platform names there is not where the system writes; the home folder of the account is.
func systemReportsDirectory(t *testing.T) string {
	account, err := user.Current()
	if err != nil {
		t.Fatal(err)
	}
	return filepath.Join(account.HomeDir, "Library", "Logs", "DiagnosticReports")
}

// crashRunVariable names the run ledger of a child run that records itself and aborts.
const crashRunVariable = "SOKSAK_TEST_CRASH_RUNS"

// runCrashingRun is the child: it records its run in the ledger and ends by SIGABRT, which the Go runtime raises again
// under the traceback mode crash, so the system writes a crash report of the process.
func runCrashingRun(runs string) int {
	if err := host.RecordCrashRun(runs, os.Getpid(), time.Now()); err != nil {
		return 3
	}
	debug.SetTraceback("crash")
	if err := testplatform.AbortSelf(); err != nil {
		return 4
	}
	select {}
}

// reportOfProcess answers the path of the report of the process pid in directory whose name starts with application, or "" when
// none is there yet. A report that the system is still writing does not read and is not answered.
func reportOfProcess(directory, application string, pid int) string {
	entries, err := os.ReadDir(directory)
	if err != nil {
		return ""
	}
	for _, entry := range entries {
		if !strings.HasPrefix(entry.Name(), application+"-") || !strings.HasSuffix(entry.Name(), ".ips") {
			continue
		}
		path := filepath.Join(directory, entry.Name())
		file, err := os.Open(path)
		if err != nil {
			continue
		}
		reader := bufio.NewReader(file)
		var header struct {
			Name string `json:"app_name"`
		}
		var body struct {
			Pid int `json:"pid"`
		}
		line, lineErr := reader.ReadBytes('\n')
		ok := lineErr == nil && json.Unmarshal(line, &header) == nil && header.Name == application &&
			json.NewDecoder(reader).Decode(&body) == nil && body.Pid == pid
		file.Close()
		if ok {
			return path
		}
	}
	return ""
}

// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestACrashOfARunOfTheFolderIsAnnouncedFromTheReportOfTheSystem(t *testing.T) {
	log := support.UseEventLog(t)
	reports := systemReportsDirectory(t)
	if err := os.MkdirAll(reports, 0o700); err != nil {
		t.Fatal(err)
	}
	application := filepath.Base(os.Args[0])
	runs, ledger := filepath.Join(t.TempDir(), "crash-runs.txt"), filepath.Join(t.TempDir(), "crash-found.txt")
	// The watch of the folder is held before the child starts, so the report that the system writes for it is an event.
	changes := make(chan struct{}, 1)
	watcher, err := watch.New(func(_ string, fn func()) { go fn() }, func(watch.Watch) {
		select {
		case changes <- struct{}{}:
		default:
		}
	}, func(err error) { t.Errorf("watch of the crash reports: %v", err) })
	if err != nil {
		t.Fatal(err)
	}
	defer watcher.Close()
	if _, err := watcher.Watch([]string{reports}, false); err != nil {
		t.Fatal(err)
	}
	child := exec.Command(os.Args[0])
	child.Env = append(os.Environ(), crashRunVariable+"="+runs)
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	pid := child.Process.Pid
	state, _ := child.Process.Wait()
	if status, ok := state.Sys().(syscall.WaitStatus); !ok || !status.Signaled() || status.Signal() != syscall.SIGABRT {
		t.Fatalf("the child run ended with %v, want SIGABRT", state)
	}
	// The wait ends at the change of the folder that holds the report of the child; it has no limit of its own.
	report := reportOfProcess(reports, application, pid)
	for report == "" {
		<-changes
		report = reportOfProcess(reports, application, pid)
	}
	t.Cleanup(func() { _ = os.Remove(report) })
	// A run that started later records itself, as the start of the host does, and announces the folder of the user, which
	// holds the reports of other processes of the same name too.
	if err := host.RecordCrashRun(runs, os.Getpid(), time.Now()); err != nil {
		t.Fatal(err)
	}
	if err := host.AnnounceCrashReports(reports, ledger, runs, application); err != nil {
		t.Fatal(err)
	}
	found := foundEvents(t, log)
	if len(found) != 1 || found[0]["fields"].(map[string]any)["path"] != report || found[0]["fields"].(map[string]any)["pid"] != float64(pid) {
		t.Fatalf("events %v, want one for the report %s of the child %d", found, report, pid)
	}
}
