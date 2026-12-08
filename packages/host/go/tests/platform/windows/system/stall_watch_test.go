//go:build windows

// The tests of the stall watch of the host (docs/spec/logging.md, stalls) against the real platform on Windows. The heartbeat of the
// platform posts a message to the task window of the UI thread, which is the main thread of the child process, and the dispatch of
// that message by the message loop of the thread is its answer (src/platform/windows/stall_sample.go). Windows reports the start of
// the wait of a message loop to no other thread, so the watch sends its heartbeat also while the loop waits, and the loop answers it
// at once. Each test runs its scenario in a child process of this test binary: TestMain runs the scenario on the main goroutine,
// which stays on the main thread, and the scenario runs the message loop or holds the thread. The watch stores its records in the
// event log of the configuration folder of the test, which the test reads.
package system_test

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"
	"unsafe"

	sys "golang.org/x/sys/windows"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

const (
	// stallScenarioChild is the environment variable that names the scenario that a child process runs.
	stallScenarioChild = "SOKSAK_STALL_SCENARIO"
	// stallScenarioConfig is the environment variable that names the configuration folder of the scenario.
	stallScenarioConfig = "SOKSAK_STALL_CONFIG"
)

// stallScenarios are the scenarios that a child process runs, by name.
var stallScenarios = map[string]func(config string) error{
	"blocked": blockedScenario,
}

// runStallScenario runs the scenario of a child process on the main goroutine.
func runStallScenario(name string) error {
	scenario, found := stallScenarios[name]
	if !found {
		return fmt.Errorf("unknown stall scenario %q", name)
	}
	config := os.Getenv(stallScenarioConfig)
	if config == "" {
		return fmt.Errorf("the stall scenario %q has no configuration folder in %s", name, stallScenarioConfig)
	}
	return scenario(config)
}

// stallRun is the watch of a scenario with the real platform and the real event log, and the count of the records that the watch
// stored, which the scenario waits for.
type stallRun struct {
	log     *host.EventLog
	stop    func()
	mu      sync.Mutex
	changed *sync.Cond
	names   []string
	// stored is an event of the system that each record of the watch signals, which the message loop of pumpUntil waits for
	// together with the messages of the thread.
	stored sys.Handle
}

// startStallRun starts the event log of the configuration folder with every level stored and the watch of the main thread. A nil
// heartbeat is the heartbeat of the platform.
func startStallRun(config string, heartbeat func() (now, answered time.Duration)) (*stallRun, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	log, err := host.StartHostEventLog(config)
	if err != nil {
		return nil, err
	}
	policy, err := host.ParseLogPolicy("every level", []byte(`{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}`))
	if err != nil {
		return nil, err
	}
	log.SetPolicy(policy, "file")
	if err := log.Flush(); err != nil {
		return nil, err
	}
	host.UseHostEventLog(log)
	stored, err := sys.CreateEvent(nil, 0, 0, nil)
	if err != nil {
		return nil, fmt.Errorf("the event of the stored records: %w", err)
	}
	run := &stallRun{log: log, stored: stored}
	run.changed = sync.NewCond(&run.mu)
	if heartbeat == nil {
		heartbeat = host.StallHeartbeat(system)
	}
	run.stop = host.StartStallWatch(host.StallWatchOptions{
		Heartbeat:  heartbeat,
		AwaitAwake: system.StallAwaitAwake,
		Schedule:   system.StallSchedule,
		Sample:     system.SampleThreads,
		Folder:     filepath.Join(config, "logs"),
		EmitHost:   run.emit,
	})
	return run, nil
}

// emit stores the record of the watch in the event log and counts it.
func (r *stallRun) emit(level host.Level, name string, fields map[string]any) {
	host.EmitHost(level, name, fields)
	r.mu.Lock()
	r.names = append(r.names, name)
	r.changed.Broadcast()
	r.mu.Unlock()
	if err := sys.SetEvent(r.stored); err != nil {
		panic(fmt.Errorf("the event of the stored records: %w", err))
	}
}

// counted is the number of records of name that the watch stored.
func (r *stallRun) counted(name string) int {
	r.mu.Lock()
	defer r.mu.Unlock()
	return r.countedLocked(name)
}

func (r *stallRun) countedLocked(name string) int {
	count := 0
	for _, stored := range r.names {
		if stored == name {
			count++
		}
	}
	return count
}

// joined is the names of the records that the watch stored, in order.
func (r *stallRun) joined() string {
	r.mu.Lock()
	defer r.mu.Unlock()
	return strings.Join(r.names, ",")
}

// holdUntil holds the main thread, so that it runs no message loop, until the watch stored count records of name.
func (r *stallRun) holdUntil(name string, count int) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	for r.countedLocked(name) < count {
		r.changed.Wait()
	}
	return nil
}

// pumpUntil runs the message loop until the watch stored count records of name.
func (r *stallRun) pumpUntil(name string, count int) error {
	for r.counted(name) < count {
		// The wait returns at a record of the watch or at a message of the thread, which the loop dispatches.
		waited, _, err := procMsgWaitForMultipleObjects.Call(1, uintptr(unsafe.Pointer(&r.stored)), 0, sys.INFINITE, qsAllInput)
		if uint32(waited) == sys.WAIT_FAILED {
			return fmt.Errorf("the wait for a record or a message: %w", err)
		}
		dispatchMessages()
	}
	return nil
}

// finish stops the watch, which waits for its running sample, and ends the event log, which stores what the watch stored.
func (r *stallRun) finish() {
	r.stop()
	host.UseHostEventLog(nil)
	r.log.Close()
	if err := sys.CloseHandle(r.stored); err != nil {
		panic(fmt.Errorf("the event of the stored records: %w", err))
	}
}

// stallRecord is a record of the watch in the event log.
type stallRecord struct {
	name   string
	level  string
	fields map[string]any
}

// stallRecordsOf runs the scenario in a child process of this test binary and returns the records of the watch in the event log of
// its configuration folder.
func stallRecordsOf(t *testing.T, scenario string) []stallRecord {
	t.Helper()
	config := t.TempDir()
	command := exec.Command(os.Args[0])
	command.Env = append(os.Environ(), stallScenarioChild+"="+scenario, stallScenarioConfig+"="+config)
	if output, err := command.CombinedOutput(); err != nil {
		t.Fatalf("child %s ended with %v, output %q", scenario, err, output)
	}
	var records []stallRecord
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		name, _ := event["event"].(string)
		if !strings.HasPrefix(name, "host.stall") {
			continue
		}
		level, _ := event["level"].(string)
		fields, _ := event["fields"].(map[string]any)
		records = append(records, stallRecord{name, level, fields})
	}
	return records
}

// namesOf joins the names of the records.
func namesOf(records []stallRecord) string {
	names := make([]string, len(records))
	for i, record := range records {
		names[i] = record.name
	}
	return strings.Join(names, ",")
}

// milliseconds returns a field of a record, which the event log stores as a number.
func (r stallRecord) milliseconds(t *testing.T, key string) int64 {
	t.Helper()
	value, ok := r.fields[key].(float64)
	if !ok {
		t.Fatalf("%s field %s is %v (%T), want a number", r.name, key, r.fields[key], r.fields[key])
	}
	return int64(value)
}

// requireLate requires the late_ms of a stall found by a heartbeat that is one second or more late, at most one beat and the
// scheduling of a loaded system after the threshold.
func (r stallRecord) requireLate(t *testing.T) {
	t.Helper()
	if late := r.milliseconds(t, "late_ms"); late < 1000 || late >= 2000 {
		t.Fatalf("late_ms %d of a main thread that did not turn, want 1000 up to 2000", late)
	}
}

// requireWatchOnTime requires the watch_late_ms of a watch that wakes on time, which is less than a beat.
func (r stallRecord) requireWatchOnTime(t *testing.T) {
	t.Helper()
	if late := r.milliseconds(t, "watch_late_ms"); late >= 250 {
		t.Fatalf("watch_late_ms %d, want a watch that wakes on time", late)
	}
}

// requireSample requires the record of a sample that ended without an error and wrote its file. The sample of the platform takes
// ten snapshots over one second.
func (r stallRecord) requireSample(t *testing.T) {
	t.Helper()
	path, _ := r.fields["path"].(string)
	if !strings.Contains(path, "stall-host-") {
		t.Fatalf("the sample path is %q, want a stall-host file", path)
	}
	if failure, failed := r.fields["error"]; failed {
		t.Fatalf("the sample reports %v", failure)
	}
	if sampled := r.milliseconds(t, "sample_ms"); sampled < 900 {
		t.Fatalf("sample_ms %d of a sample of one second, want 900 or more", sampled)
	}
	if _, err := os.Stat(path); err != nil {
		t.Fatalf("the sample file: %v", err)
	}
}

// requireLevels requires the level of each record: the stall and its dump are warnings, which the policy stores through the gate
// exception of PassesEveryGate, and the end of the stall is info.
func requireLevels(t *testing.T, records []stallRecord) {
	t.Helper()
	for _, record := range records {
		want := "warn"
		if record.name == "host.stall.resumed" {
			want = "info"
		}
		if record.level != want {
			t.Fatalf("%s at %v, want %v", record.name, record.level, want)
		}
	}
}

var (
	user32                        = sys.NewLazySystemDLL("user32.dll")
	procMsgWaitForMultipleObjects = user32.NewProc("MsgWaitForMultipleObjects")
	procPeekMessageW              = user32.NewProc("PeekMessageW")
	procTranslateMessage          = user32.NewProc("TranslateMessage")
	procDispatchMessageW          = user32.NewProc("DispatchMessageW")
)

const (
	pmRemove   = 0x0001 // PM_REMOVE
	qsAllInput = 0x04FF // QS_ALLINPUT
)

// pumpRunLoop runs the message loop of the calling thread, which must be the main thread, for duration: the loop waits for a message
// of the thread while it has none, and dispatches each message, the heartbeat of the watch to the task window included. The duration
// is the idle time of the message loop that a scenario checks, not a bound of a wait for an outcome.
func pumpRunLoop(duration time.Duration) error {
	end := time.Now().Add(duration)
	for rest := time.Until(end); rest > 0; rest = time.Until(end) {
		// The wait returns at the next message of the thread or after the rest of the time; its answer tells only which of the two.
		procMsgWaitForMultipleObjects.Call(0, 0, 0, uintptr(rest.Milliseconds()), qsAllInput)
		dispatchMessages()
	}
	return nil
}

// dispatchMessages dispatches each message that the thread has, the heartbeat of the watch to the task window included.
func dispatchMessages() {
	var message [48]byte // MSG
	for {
		// default: PeekMessageW answers whether it removed a message and sets no error.
		if got, _, _ := procPeekMessageW.Call(uintptr(unsafe.Pointer(&message[0])), 0, 0, 0, pmRemove); got == 0 {
			return
		}
		// default: TranslateMessage answers only whether the message was a key that gave a character.
		procTranslateMessage.Call(uintptr(unsafe.Pointer(&message[0])))
		// The result of a dispatch is the result of the window procedure, which reports its own failures.
		procDispatchMessageW.Call(uintptr(unsafe.Pointer(&message[0])))
	}
}

// blockedScenario runs the message loop and holds the main thread from a time on: the watch records the stall and its sample, and
// when the main thread runs the message loop again, the end of the stall.
func blockedScenario(config string) error {
	run, err := startStallRun(config, nil)
	if err != nil {
		return err
	}
	// The loop waits for 2 s, longer than a stall, and dispatches each heartbeat when it arrives, so the wait is no stall.
	if err := pumpRunLoop(2 * time.Second); err != nil {
		return err
	}
	if got := run.joined(); got != "" {
		return fmt.Errorf("the watch stored %q for a main thread that ran its message loop", got)
	}
	// The thread is held from here: the heartbeat of the watch is late by a second and the sample of that stall ends.
	if err := run.holdUntil("host.stall.sampled", 1); err != nil {
		return err
	}
	// The main thread dispatches again, which is the end of the stall.
	if err := run.pumpUntil("host.stall.resumed", 1); err != nil {
		return err
	}
	run.finish()
	return nil
}

// A message loop that waits for 2 s stores nothing, a main thread that the child then holds is a stall with its sample, and the next
// dispatch of the loop ends it.
// contract: host.stall.recorded-without-a-check, host.stall.watch-late-separates-blocked-main, host.stall.carries-priority, host.stall.resumed-carries-cpu
func TestABlockedMainThreadIsRecordedWithItsStacksAndItsEnd(t *testing.T) {
	records := stallRecordsOf(t, "blocked")
	if got := namesOf(records); got != "host.stall,host.stall.sampled,host.stall.resumed" {
		t.Fatalf("events %q, want the stall, its sample and its end", got)
	}
	records[0].requireLate(t)
	// The watch wakes on every beat while the main thread is blocked, so its own wake is not late by a beat.
	records[0].requireWatchOnTime(t)
	// The real platform reads the schedule of the process: the stall carries its priority and the end its CPU time.
	if _, ok := records[0].fields["priority"].(float64); !ok {
		t.Fatalf("the stall carries no priority: %v", records[0].fields)
	}
	records[2].milliseconds(t, "cpu_ms")
	records[1].requireSample(t)
	if stalled, late := records[2].milliseconds(t, "stalled_ms"), records[0].milliseconds(t, "late_ms"); stalled < late {
		t.Fatalf("stalled_ms %d is shorter than late_ms %d of the same stall", stalled, late)
	}
	requireLevels(t, records)
}
