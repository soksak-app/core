//go:build darwin

package system_test

import (
	"bufio"
	"encoding/json"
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
	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	watch "github.com/soksak-app/core/packages/watch/go/src"
)

// contract: diagnostics.crash.folder-is-named-by-the-platform
func TestThePlatformNamesTheFolderOfCrashReports(t *testing.T) {
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	directory, err := system.DiagnosticReportsDirectory()
	if err != nil {
		t.Fatal(err)
	}
	if !filepath.IsAbs(directory) || !strings.HasSuffix(directory, "/Library/Logs/DiagnosticReports") {
		t.Fatalf("the folder of the crash reports is %q", directory)
	}
}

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

// foundEvents flushes the writer and returns the events `host.crash.found` that it stored.
func foundEvents(t *testing.T, log *host.EventLog) []map[string]any {
	t.Helper()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var found []map[string]any
	for _, event := range support.ReadEvents(t, log.Path()) {
		if event["event"] == "host.crash.found" {
			found = append(found, event)
		}
	}
	return found
}

// runMarks returns the marks of a run of this process that the platform gives.
func runMarks() ([]string, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	return system.CrashRunMarks()
}

// crashRunVariable names the run ledger of a child run that records itself and aborts.
const crashRunVariable = "SOKSAK_TEST_CRASH_RUNS"

// runCrashingRun is the child: it records its run in the ledger and ends by SIGABRT, which the Go runtime raises again
// under the traceback mode crash, so the system writes a crash report of the process.
func runCrashingRun(runs string) int {
	marks, err := runMarks()
	if err != nil {
		return 3
	}
	if err := host.RecordCrashRun(runs, os.Getpid(), time.Now(), marks); err != nil {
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

// A crash of a run of the configuration folder is announced from the report that the system writes for it: the test starts a
// child run that records itself in the run ledger and aborts, waits for the report of the system, and announces the folder of
// the reports of the user.
// contract: diagnostics.crash.report-is-a-crash-of-a-run-of-the-folder
func TestACrashOfARunOfTheFolderIsAnnouncedFromTheReportOfTheSystem(t *testing.T) {
	log := support.UseEventLog(t)
	reports := systemReportsDirectory(t)
	if err := os.MkdirAll(reports, 0o700); err != nil {
		t.Fatal(err)
	}
	application := filepath.Base(os.Args[0])
	runs, seen := filepath.Join(t.TempDir(), "crash-run-ledger.txt"), filepath.Join(t.TempDir(), "crash-seen.txt")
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
	state, err := child.Process.Wait()
	if err != nil {
		t.Fatal(err)
	}
	if status, ok := state.Sys().(syscall.WaitStatus); !ok || !status.Signaled() || status.Signal() != syscall.SIGABRT {
		t.Fatalf("the child run ended with %v, want SIGABRT", state)
	}
	// The wait ends at the change of the folder that holds the report of the child. The folder watch is the event of the report,
	// so the wait has no bound of its own; the limit of the test runner ends a run in which the system writes no report.
	report := reportOfProcess(reports, application, pid)
	for report == "" {
		<-changes
		report = reportOfProcess(reports, application, pid)
	}
	t.Cleanup(func() { _ = os.Remove(report) })
	// A run that started later records itself, as the start of the host does, and announces the folder of the user, which
	// holds the reports of other processes of the same name too.
	marks, err := runMarks()
	if err != nil {
		t.Fatal(err)
	}
	if err := host.RecordCrashRun(runs, os.Getpid(), time.Now(), marks); err != nil {
		t.Fatal(err)
	}
	if err := host.AnnounceCrashReports(reports, seen, runs, application); err != nil {
		t.Fatal(err)
	}
	found := foundEvents(t, log)
	if len(found) != 1 || found[0]["fields"].(map[string]any)["path"] != report || found[0]["fields"].(map[string]any)["pid"] != float64(pid) {
		t.Fatalf("events %v, want one for the report %s of the child %d", found, report, pid)
	}
}
