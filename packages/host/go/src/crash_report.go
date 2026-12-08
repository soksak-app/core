package host

// The crash reports of the system (docs/spec/logging.md#entrances): when the application crashes, the system writes a
// report into the folder of the crash reports of the user, and the next start of the host announces each report of a run of
// its configuration folder once as the event `host.crash.found`. The folder is shared by every instance of the application,
// so a report is tied to a run by what the report measures: the process identifier and the launch and capture times of the
// process, which contain the moment that the run recorded with its process identifier at its start.

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

const (
	// CrashReportLimit is the number of reports that one lookup reads: the newest reports of the application by name, which
	// carries the date and the time.
	CrashReportLimit = 64
	// crashReportBytes is the largest size in bytes of a report that the lookup reads.
	crashReportBytes = 16 << 20
	// crashLedgerName is the file of the logs folder that lists the reports that were announced.
	crashLedgerName = "crash-found.txt"
	// CrashRunLimit is the number of runs that the run ledger keeps, the newest.
	CrashRunLimit = 64
	// crashRunsName is the file of the logs folder that lists the runs of the configuration folder.
	crashRunsName = "crash-runs.txt"
	// crashReportTime is the form of the times of a report, such as `2026-12-06 14:22:54.4064 +0900`; the fraction of the
	// seconds is read without being named in the form.
	crashReportTime = "2006-01-02 15:04:05 -0700"
)

// CrashRunsPath is the file under the logs folder of config that lists the runs of the configuration folder, one run in each
// line: the process identifier and the time of the record in microseconds since the epoch.
func CrashRunsPath(config string) string {
	return filepath.Join(config, "logs", crashRunsName)
}

// crashRun is a run of the configuration folder: its process and a moment at which that process ran.
type crashRun struct {
	pid int
	at  time.Time
}

// RecordCrashRun adds the run of the process pid, which runs at the moment at, to the run ledger and keeps the newest
// CrashRunLimit runs.
func RecordCrashRun(runs string, pid int, at time.Time) error {
	recorded, err := readCrashRuns(runs)
	if err != nil {
		return err
	}
	recorded = append(recorded, crashRun{pid: pid, at: at})
	if len(recorded) > CrashRunLimit {
		recorded = recorded[len(recorded)-CrashRunLimit:]
	}
	var text strings.Builder
	for _, run := range recorded {
		fmt.Fprintf(&text, "%d %d\n", run.pid, run.at.UnixMicro())
	}
	if err := os.WriteFile(runs, []byte(text.String()), 0o600); err != nil {
		return fmt.Errorf("crash reports: %w", err)
	}
	return nil
}

// readCrashRuns reads the run ledger. A missing file lists no run; a line that is not a run is an error that names the file.
func readCrashRuns(runs string) ([]crashRun, error) {
	data, err := os.ReadFile(runs)
	if errors.Is(err, fs.ErrNotExist) {
		// silent: the first start of a configuration folder creates the ledger, so a missing file lists no earlier run.
		return nil, nil
	}
	if err != nil {
		return nil, fmt.Errorf("crash reports: %w", err)
	}
	var recorded []crashRun
	for _, line := range strings.Split(string(data), "\n") {
		if line == "" {
			continue
		}
		parts := strings.Fields(line)
		if len(parts) != 2 {
			return nil, fmt.Errorf("crash reports: %s: the line %q is not a run", runs, line)
		}
		pid, pidErr := strconv.Atoi(parts[0])
		micros, atErr := strconv.ParseInt(parts[1], 10, 64)
		if err := errors.Join(pidErr, atErr); err != nil {
			return nil, fmt.Errorf("crash reports: %s: the line %q is not a run: %w", runs, line, err)
		}
		recorded = append(recorded, crashRun{pid: pid, at: time.UnixMicro(micros)})
	}
	return recorded, nil
}

// CrashLedgerPath is the file under the logs folder of config that lists the announced crash reports, one path in each line.
func CrashLedgerPath(config string) string {
	return filepath.Join(config, "logs", crashLedgerName)
}

// crashHeader is the first line of a report: the name of the process and the time of the crash.
type crashHeader struct {
	Name      string `json:"app_name"`
	Timestamp string `json:"timestamp"`
}

// AnnounceCrashReports stores the event `host.crash.found` (`path`, `pid`, `time`) for each report of the application in
// directory that the ledger file does not list and that is a crash of a run of the run ledger runs, and lists every report it
// read there; a lookup that keeps no report removes the ledger. A report is a file `<application>-<date>.ips` whose header names
// the application; it is a crash of a run when its `pid` is the process of the run and its `procLaunch` and `captureTime` contain
// the moment of the run, because no other process had that identifier while the run's process ran. The lookup reads the newest
// CrashReportLimit reports. A report that cannot be read is an error that names the file; it is listed too, so the error is
// reported once. A folder that does not exist has no reports. The result joins the errors.
func AnnounceCrashReports(directory, ledger, runs, application string) error {
	entries, err := os.ReadDir(directory)
	if errors.Is(err, fs.ErrNotExist) {
		// Windows reports the listing of a file as a path that is not found, so a path that exists is no missing folder.
		if _, statErr := os.Lstat(directory); statErr == nil {
			return fmt.Errorf("crash reports: %s is no folder: %w", directory, err)
		} else if !errors.Is(statErr, fs.ErrNotExist) {
			return fmt.Errorf("crash reports: %w", statErr)
		}
		// silent: the system creates its folder of crash reports with the first report, so a missing folder holds no report.
		return nil
	}
	if err != nil {
		return fmt.Errorf("crash reports: %w", err)
	}
	announced, err := readCrashLedger(ledger)
	if err != nil {
		return err
	}
	recorded, err := readCrashRuns(runs)
	if err != nil {
		return err
	}
	var names []string
	for _, entry := range entries {
		if !entry.IsDir() && strings.HasPrefix(entry.Name(), application+"-") && strings.HasSuffix(entry.Name(), ".ips") {
			names = append(names, entry.Name())
		}
	}
	sort.Strings(names)
	if len(names) > CrashReportLimit {
		names = names[len(names)-CrashReportLimit:]
	}
	var failures []error
	var kept []string
	for _, name := range names {
		path := filepath.Join(directory, name)
		kept = append(kept, path)
		if announced[path] {
			continue
		}
		report, err := readCrashReport(path, application)
		if err != nil {
			failures = append(failures, err)
			continue
		}
		if report.pid == 0 {
			continue
		}
		mine, err := report.crashOf(path, recorded)
		if err != nil {
			failures = append(failures, err)
			continue
		}
		if mine {
			EmitHost(LevelWarn, "host.crash.found", map[string]any{"path": path, "pid": report.pid, "time": report.stamp})
		}
	}
	// The ledger lists only the reports that the next lookup can still read, so it does not grow with the history of the folder.
	if err := writeCrashLedger(ledger, kept); err != nil {
		failures = append(failures, err)
	}
	return errors.Join(failures...)
}

// writeCrashLedger writes the paths of kept to the ledger, one in each line. A list without a path removes the ledger, so the
// file exists only with a path and a missing file lists none (readCrashLedger).
func writeCrashLedger(ledger string, kept []string) error {
	if len(kept) == 0 {
		// silent: a ledger that does not exist lists no report already, so its absence is the state that the removal makes.
		if err := os.Remove(ledger); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return fmt.Errorf("crash reports: %w", err)
		}
		return nil
	}
	if err := os.WriteFile(ledger, []byte(strings.Join(append(kept, ""), "\n")), 0o600); err != nil {
		return fmt.Errorf("crash reports: %w", err)
	}
	return nil
}

// readCrashLedger reads the paths of the announced reports. A missing file lists none.
func readCrashLedger(ledger string) (map[string]bool, error) {
	data, err := os.ReadFile(ledger)
	if errors.Is(err, fs.ErrNotExist) {
		// silent: a lookup that keeps a report creates the ledger, so a missing file lists no announced report.
		return map[string]bool{}, nil
	}
	if err != nil {
		return nil, fmt.Errorf("crash reports: %w", err)
	}
	announced := map[string]bool{}
	for _, line := range strings.Split(string(data), "\n") {
		if line != "" {
			announced[line] = true
		}
	}
	return announced, nil
}

// crashReport is what a report measures of its process: the identifier, the time of the report, and the texts of the launch and
// the capture of the process.
type crashReport struct {
	pid     int
	stamp   string
	launch  string
	capture string
}

// crashOf tells whether the report is a crash of one of the runs: the same process identifier, launched at or before the moment
// of the run and captured at or after it. A report of the identifier of a run whose times cannot be read is an error.
func (r crashReport) crashOf(path string, recorded []crashRun) (bool, error) {
	for _, run := range recorded {
		if run.pid != r.pid {
			continue
		}
		launch, launchErr := time.Parse(crashReportTime, r.launch)
		capture, captureErr := time.Parse(crashReportTime, r.capture)
		if err := errors.Join(launchErr, captureErr); err != nil {
			return false, fmt.Errorf("crash report %s: the process %d of a run: its procLaunch or captureTime: %w", path, r.pid, err)
		}
		if !launch.After(run.at) && !capture.Before(run.at) {
			return true, nil
		}
	}
	return false, nil
}

// readCrashReport reads the process identifier, the time and the launch and capture times of the report at path. A report
// whose header names another application returns the identifier 0 and no error.
func readCrashReport(path, application string) (crashReport, error) {
	file, err := os.Open(path)
	if err != nil {
		return crashReport{}, fmt.Errorf("crash report %s: %w", path, err)
	}
	defer file.Close()
	reader := bufio.NewReader(io.LimitReader(file, crashReportBytes))
	line, err := reader.ReadBytes('\n')
	if err != nil {
		return crashReport{}, fmt.Errorf("crash report %s: the header line cannot be read: %w", path, err)
	}
	var header crashHeader
	if err := json.Unmarshal(line, &header); err != nil {
		return crashReport{}, fmt.Errorf("crash report %s: the header is not JSON: %w", path, err)
	}
	if header.Name != application {
		// silent: a report of another process whose name starts with the name of the application is not a report of it.
		return crashReport{}, nil
	}
	if header.Timestamp == "" {
		return crashReport{}, fmt.Errorf("crash report %s: the header has no timestamp", path)
	}
	var body struct {
		Pid     *int   `json:"pid"`
		Launch  string `json:"procLaunch"`
		Capture string `json:"captureTime"`
	}
	if err := json.NewDecoder(reader).Decode(&body); err != nil {
		return crashReport{}, fmt.Errorf("crash report %s: the body has no readable pid: %w", path, err)
	}
	if body.Pid == nil || *body.Pid <= 0 {
		return crashReport{}, fmt.Errorf("crash report %s: the body has no pid", path)
	}
	return crashReport{pid: *body.Pid, stamp: header.Timestamp, launch: body.Launch, capture: body.Capture}, nil
}

// AnnounceCrashReportsAtStart records the run of this process in the run ledger of config, then looks up the crash reports of
// this application in the folder that the system names and announces the crashes of the runs of config. The application is the
// name of the executable.
func AnnounceCrashReportsAtStart(config string) error {
	system, err := platform.Current()
	if err != nil {
		return fmt.Errorf("crash reports: %w", err)
	}
	directory, err := system.DiagnosticReportsDirectory()
	if err != nil {
		return fmt.Errorf("crash reports: %w", err)
	}
	executable, err := os.Executable()
	if err != nil {
		return fmt.Errorf("crash reports: %w", err)
	}
	runs := CrashRunsPath(config)
	if err := RecordCrashRun(runs, os.Getpid(), time.Now()); err != nil {
		return err
	}
	return AnnounceCrashReports(directory, CrashLedgerPath(config), runs, filepath.Base(executable))
}
