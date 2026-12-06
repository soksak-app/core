//go:build linux

// The tests of the stall watch of the host (docs/spec/logging.md, stalls) against the real platform on Linux. The native library
// reads the turns of the default GLib main context through its poll function and sends no heartbeat to the main thread
// (stall_watch.c), so a heartbeat of the watch is a read of the state of the context, and the context answers only while the main
// thread runs it. Each test therefore runs its scenario in a child process of this test binary: TestMain runs the scenario on the
// main goroutine, which stays on the main thread, and the scenario runs the main context or holds the thread. The watch stores its
// records in the event log of the configuration folder of the test, which the test reads.
package system_test

import (
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/ebitengine/purego"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

const (
	// stallScenarioChild is the environment variable that names the scenario that a child process runs.
	stallScenarioChild = "SOKSAK_STALL_SCENARIO"
	// stallScenarioConfig is the environment variable that names the configuration folder of the scenario.
	stallScenarioConfig = "SOKSAK_STALL_CONFIG"
	// stallScenarioLimit is the time limit of one child process of a stall scenario.
	stallScenarioLimit = 60 * time.Second
	// stallScenarioDeadline is the time after which a scenario that still waits for a record ends with an error.
	stallScenarioDeadline = 30 * time.Second
)

// stallScenarios are the scenarios that a child process runs, by name.
var stallScenarios = map[string]func(config string) error{
	"blocked": blockedScenario,
	"waits":   waitsScenario,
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
	expired bool
	timer   *time.Timer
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
	run := &stallRun{log: log}
	run.changed = sync.NewCond(&run.mu)
	run.timer = time.AfterFunc(stallScenarioDeadline, func() {
		run.mu.Lock()
		run.expired = true
		run.changed.Broadcast()
		run.mu.Unlock()
	})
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

// holdUntil holds the main thread, so that it runs no main context, until the watch stored count records of name.
func (r *stallRun) holdUntil(name string, count int) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	for r.countedLocked(name) < count {
		if r.expired {
			return fmt.Errorf("the watch stored %q, want %d of %s", strings.Join(r.names, ","), count, name)
		}
		r.changed.Wait()
	}
	return nil
}

// pumpUntil runs the main context until the watch stored count records of name.
func (r *stallRun) pumpUntil(name string, count int) error {
	for r.counted(name) < count {
		r.mu.Lock()
		expired, names := r.expired, strings.Join(r.names, ",")
		r.mu.Unlock()
		if expired {
			return fmt.Errorf("the watch stored %q, want %d of %s", names, count, name)
		}
		if err := pumpRunLoop(100 * time.Millisecond); err != nil {
			return err
		}
	}
	return nil
}

// finish stops the watch, which waits for its running sample, and ends the event log, which stores what the watch stored.
func (r *stallRun) finish() {
	r.timer.Stop()
	r.stop()
	host.UseHostEventLog(nil)
	r.log.Close()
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
	ctx, cancel := context.WithTimeout(context.Background(), stallScenarioLimit)
	defer cancel()
	command := exec.CommandContext(ctx, os.Args[0])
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

// requireSample requires the record of a sample that ended without an error and wrote its file, with the time of the system
// sample, which samples the threads for one second.
func (r stallRecord) requireSample(t *testing.T) {
	t.Helper()
	path, _ := r.fields["path"].(string)
	if !strings.Contains(path, "stall-host-") {
		t.Fatalf("the sample path is %q, want a stall-host file", path)
	}
	if failure, failed := r.fields["error"]; failed {
		t.Fatalf("the sample reports %v", failure)
	}
	if sampled := r.milliseconds(t, "sample_ms"); sampled < 1000 {
		t.Fatalf("sample_ms %d of a sample of one second, want 1000 or more", sampled)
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

// blockedScenario runs the main context and holds it from a time on: the watch records the stall and its sample, and when the main
// thread runs the main context again, the end of the stall.
func blockedScenario(config string) error {
	run, err := startStallRun(config, nil)
	if err != nil {
		return err
	}
	// The main thread answers each heartbeat while it runs the main context, and a turn of 600 ms is no stall.
	if err := pumpRunLoop(600 * time.Millisecond); err != nil {
		return err
	}
	if got := run.joined(); got != "" {
		return fmt.Errorf("the watch stored %q for a main thread that ran its main context", got)
	}
	// The thread is held from here: the heartbeat of the watch is late by a second and the sample of that stall ends.
	if err := run.holdUntil("host.stall.sampled", 1); err != nil {
		return err
	}
	// The main thread answers again, which is the end of the stall.
	if err := run.pumpUntil("host.stall.resumed", 1); err != nil {
		return err
	}
	run.finish()
	return nil
}

// contract: host.stall.recorded-without-a-check
func TestABlockedMainThreadIsRecordedWithItsStacksAndItsEnd(t *testing.T) {
	records := stallRecordsOf(t, "blocked")
	if got := namesOf(records); got != "host.stall,host.stall.sampled,host.stall.resumed" {
		t.Fatalf("events %q, want the stall, its sample and its end", got)
	}
	records[0].requireLate(t)
	// The watch wakes on every beat while the main thread is blocked, so its own wake is not late by a beat.
	records[0].requireWatchOnTime(t)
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

// watchBlocks counts the blocks of the watch in sp_stall_await_awake while the main context waits, through the blocked hook of the
// native library (sp_stall_set_blocked_hook_for_test of stall_watch.h), which no event of the system tells.
var watchBlocks atomic.Uint64

// countWatchBlocks installs the blocked hook, which stays installed until the process ends.
func countWatchBlocks() error {
	library, err := purego.Dlopen("libsoksak-linux.so", purego.RTLD_NOW|purego.RTLD_LOCAL)
	if err != nil {
		return fmt.Errorf("load the native library: %w", err)
	}
	address, err := purego.Dlsym(library, "sp_stall_set_blocked_hook_for_test")
	if err != nil {
		return fmt.Errorf("native symbol sp_stall_set_blocked_hook_for_test: %w", err)
	}
	var setHook func(hook uintptr)
	purego.RegisterFunc(&setHook, address)
	setHook(purego.NewCallback(func() { watchBlocks.Add(1) }))
	return nil
}

// waitsScenario starts the watch, runs a main context that waits for 2 s, which is longer than a stall, and then holds it from its
// wake. The heartbeat of the platform counts its calls, and the blocked hook of the native library counts the blocks of the watch in
// the wait of the context.
func waitsScenario(config string) error {
	system, err := platform.Current()
	if err != nil {
		return err
	}
	if err := countWatchBlocks(); err != nil {
		return err
	}
	platformHeartbeat := host.StallHeartbeat(system)
	var calls atomic.Uint64
	heartbeat := func() (time.Duration, time.Duration) {
		calls.Add(1)
		return platformHeartbeat()
	}
	run, err := startStallRun(config, heartbeat)
	if err != nil {
		return err
	}
	// The context waits for 2 s: the watch blocks in that wait without a timer, so it calls no heartbeat for each beat of the 2 s,
	// and stores nothing.
	callsBefore, blocksBefore := calls.Load(), watchBlocks.Load()
	if err := pumpRunLoop(2 * time.Second); err != nil {
		return err
	}
	beats, blocks := calls.Load()-callsBefore, watchBlocks.Load()-blocksBefore
	if blocks == 0 {
		return errors.New("the watch did not block in the wait of the main context")
	}
	// A watch that beat through the wait would call a heartbeat every 250 ms, 8 times in 2 s; a watch that blocks calls one before
	// the wait starts and one after each wake of the context.
	if beats > blocks+1 {
		return fmt.Errorf("the watch called %d heartbeats through a wait of 2 s in which it blocked %d times", beats, blocks)
	}
	// The wake ends the block, and the 2 s of the wait are no lateness.
	if err := pumpRunLoop(600 * time.Millisecond); err != nil {
		return err
	}
	if got := run.joined(); got != "" {
		return fmt.Errorf("the watch stored %q for a main context that waited", got)
	}
	// A main context that wakes and does not turn is a stall, measured from its wake.
	if err := run.holdUntil("host.stall.sampled", 1); err != nil {
		return err
	}
	run.finish()
	return nil
}

// contract: host.stall.waiting-run-loop-takes-no-heartbeat
func TestARunLoopThatWaitsTakesNoHeartbeat(t *testing.T) {
	records := stallRecordsOf(t, "waits")
	if got := namesOf(records); got != "host.stall,host.stall.sampled" {
		t.Fatalf("events %q, want the stall of the wake and its sample only", got)
	}
	records[0].requireLate(t)
	records[0].requireWatchOnTime(t)
	records[1].requireSample(t)
}
