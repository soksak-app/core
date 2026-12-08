// The policy of the event log (docs/spec/logging.md#classes-and-policy): the file log-policy.json says for each class the least
// severe level that is stored; the gate at the producers builds nothing for an event the policy refuses and counts it.
package host_test

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"runtime"
	"slices"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// policyApplyLimit bounds the wait of one policy change for its application by the watch of the policy file.
const policyApplyLimit = 20 * time.Second

const everything = `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}`

// contract: log.policy.file-names-every-class-and-nothing-else
func TestAPolicyFileNamesEveryClassWithALevelAndNothingElse(t *testing.T) {
	policy, err := host.ParseLogPolicy("config/log-policy.json", []byte(everything))
	if err != nil {
		t.Fatal(err)
	}
	for _, class := range []host.Class{host.ClassLifecycle, host.ClassInput, host.ClassCall, host.ClassIo, host.ClassFrame} {
		for _, level := range []host.Level{host.LevelError, host.LevelWarn, host.LevelInfo, host.LevelDebug, host.LevelTrace} {
			if !policy.Allows(class, level) {
				t.Fatalf("the policy that stores everything refuses %s %s", class, level)
			}
		}
	}
	narrow, err := host.ParseLogPolicy("config/log-policy.json", []byte(`{"schema":1,"classes":{"lifecycle":"trace","input":"debug","call":"info","io":"off","frame":"error"}}`))
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []struct {
		class host.Class
		level host.Level
		ok    bool
	}{
		{host.ClassInput, host.LevelDebug, true}, {host.ClassInput, host.LevelTrace, false}, {host.ClassCall, host.LevelInfo, true},
		{host.ClassCall, host.LevelDebug, false}, {host.ClassIo, host.LevelError, false}, {host.ClassFrame, host.LevelError, true},
		{host.ClassFrame, host.LevelWarn, false}, {host.ClassLifecycle, host.LevelTrace, true},
	} {
		if got := narrow.Allows(want.class, want.level); got != want.ok {
			t.Errorf("Allows(%s, %s) = %v, want %v", want.class, want.level, got, want.ok)
		}
	}
	for text, message := range map[string]string{
		`{"schema":2,"classes":{}}`:                    `config/log-policy.json: schema 2 is not 1`,
		`{"schema":1}`:                                 `config/log-policy.json: classes must be an object that names every class`,
		`{"schema":1,"classes":{"lifecycle":"trace"}}`: `config/log-policy.json: the class input is missing`,
		`{"schema":1,"classes":{"lifecycle":"trace","input":"loud","call":"trace","io":"trace","frame":"trace"}}`:                  `config/log-policy.json: the level "loud" of the class input is not one of off, error, warn, info, debug, trace`,
		`{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace","audio":"trace"}}`: `config/log-policy.json: the class audio is not one of lifecycle, input, call, io, frame`,
		`{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"},"note":1}`:        `config/log-policy.json: the member note is not one of schema, classes`,
		`{broken`: `config/log-policy.json: not JSON`,
	} {
		if _, err := host.ParseLogPolicy("config/log-policy.json", []byte(text)); err == nil || !strings.Contains(err.Error(), message) {
			t.Errorf("%s: error %v, want %q", text, err, message)
		}
	}
}

func startPolicyLog(t *testing.T, policy string) *host.EventLog {
	t.Helper()
	log, err := host.StartEventLog(support.EventLogOptions(t.TempDir()))
	if err != nil {
		t.Fatal(err)
	}
	parsed, err := host.ParseLogPolicy("policy", []byte(policy))
	if err != nil {
		t.Fatal(err)
	}
	log.SetPolicy(parsed, "file")
	return log
}

// contract: log.policy.gate-counts-what-it-did-not-build
func TestAClosedGateStoresNothingAndCountsWhatTheProducerDidNotBuild(t *testing.T) {
	log := startPolicyLog(t, `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"off","frame":"trace"}}`)
	if log.Enabled(host.ClassCall, host.LevelDebug) || !log.Enabled(host.ClassCall, host.LevelWarn) || log.Enabled(host.ClassIo, host.LevelError) {
		t.Fatal("Enabled does not follow the policy")
	}
	// Enabled does not count; Gate counts the event that the producer then does not build.
	for index := 0; index < 5; index++ {
		if log.Gate(host.ClassCall, host.LevelDebug) {
			t.Fatal("the gate of call at debug is open")
		}
	}
	if !log.Gate(host.ClassCall, host.LevelInfo) {
		t.Fatal("the gate of call at info is closed")
	}
	// An event that reaches the writer through a closed gate is not stored and counted too.
	for index := 0; index < 3; index++ {
		if log.Emit(host.LevelDebug, "host.binding.call", map[string]any{"name": "x", "args": "[]", "micros": 1, "ok": true, "truncated": false}) {
			t.Fatal("the writer accepted an event of a closed gate")
		}
	}
	if !log.Emit(host.LevelInfo, "host.app.event", map[string]any{"kind": "started"}) {
		t.Fatal("the writer refused an event of an open gate")
	}
	if log.Emit(host.LevelError, "host.sidecar.request", map[string]any{"name": "n", "surface": "s", "bytes": 1}) {
		t.Fatal("the writer accepted an event of the class io, which the policy turns off")
	}
	// An event of a name that the catalog does not declare has no class, so no gate refuses it.
	if !log.Emit(host.LevelDebug, "host.test.event", map[string]any{}) {
		t.Fatal("the writer refused an undeclared event")
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	counts := map[string]float64{}
	stored := 0
	for _, event := range readEventLog(t, log.Path()) {
		switch event["event"] {
		case "log.gated":
			fields := event["fields"].(map[string]any)
			counts[fmt.Sprint(fields["class"], "/", fields["level"])] += fields["count"].(float64)
			if event["class"] != "lifecycle" || event["level"] != "info" {
				t.Errorf("log.gated line: %v", event)
			}
		case "host.binding.call", "host.sidecar.request", "host.app.event":
			stored++
		}
	}
	if counts["call/debug"] != 8 || counts["io/error"] != 1 || len(counts) != 2 {
		t.Fatalf("log.gated counted %v, want 8 events of call/debug (5 gates and 3 emits) and 1 of io/error", counts)
	}
	if stored != 1 {
		t.Fatalf("%d gated events were stored", stored)
	}
}

// contract: log.policy.change-is-an-event
func TestAPolicyChangeIsAnEventAndTheSamePolicyIsNot(t *testing.T) {
	log := startPolicyLog(t, everything)
	narrow, err := host.ParseLogPolicy("policy", []byte(`{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"trace","frame":"trace"}}`))
	if err != nil {
		t.Fatal(err)
	}
	log.SetPolicy(narrow, "file")
	log.SetPolicy(narrow, "file")
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var changes []map[string]any
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "log.policy" {
			changes = append(changes, event)
		}
	}
	if len(changes) != 2 {
		t.Fatalf("%d log.policy events, want one for the first policy and one for the change: %v", len(changes), changes)
	}
	last := changes[1]["fields"].(map[string]any)
	classes := last["classes"].(map[string]any)
	if last["source"] != "file" || classes["call"] != "info" || classes["lifecycle"] != "trace" || len(classes) != 5 || changes[1]["class"] != "lifecycle" {
		t.Fatalf("the change: %v", changes[1])
	}
}

// contract: log.policy.gate-passes-the-events-of-the-writer-itself
func TestTheEventsOfTheWriterItselfPassAGateThatTurnsTheLifecycleOff(t *testing.T) {
	log := startPolicyLog(t, `{"schema":1,"classes":{"lifecycle":"off","input":"trace","call":"off","io":"trace","frame":"trace"}}`)
	log.Gate(host.ClassCall, host.LevelDebug)
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	names := map[string]bool{}
	for _, event := range readEventLog(t, log.Path()) {
		names[event["event"].(string)] = true
	}
	if !names["log.open"] || !names["log.policy"] || !names["log.gated"] {
		t.Fatalf("the writer stored %v although the policy turns the class lifecycle off", names)
	}
}

// contract: log.policy.gate-passes-the-start-of-the-workbench
func TestTheStartOfTheWorkbenchPassesAGateThatTurnsTheLifecycleOff(t *testing.T) {
	log := startPolicyLog(t, `{"schema":1,"classes":{"lifecycle":"off","input":"trace","call":"off","io":"trace","frame":"trace"}}`)
	start := map[string]any{"ts_us": float64(1_791_000_000_000_001), "mono_ns": float64(5_000_000_001), "level": "info", "event": "workbench.start",
		"start": "1791948729050", "fields": map[string]any{"started_at": float64(1791948729050), "url": "fixture://localhost/"}}
	if _, err := host.LogCommand(log, map[string]any{"action": "batch", "events": []any{start}}); err != nil {
		t.Fatal(err)
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	names := []string{}
	for _, event := range readEventLog(t, log.Path()) {
		names = append(names, event["event"].(string))
	}
	if !slices.Contains(names, "workbench.start") {
		t.Fatalf("the writer stored %v although workbench.start passes every gate", names)
	}
}

// The stop of the watch returns after every load that a notification started, so no load applies a policy or calls applied after
// the stop (docs/spec/logging.md#policy). The second load blocks in applied until the stop has begun; a stop that does not wait
// returns while that load still runs.
// contract: log.policy.file-is-watched
func TestTheStopOfTheWatchReturnsAfterTheLoadsThatItStarted(t *testing.T) {
	config := t.TempDir()
	options := support.EventLogOptions(filepath.Join(config, "logs"))
	options.PolicyPath = filepath.Join(config, "log-policy.json")
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	var started, finished atomic.Int64
	entered, release := make(chan struct{}), make(chan struct{})
	stop, err := host.StartLogPolicy(log, func(source, detail string) {
		// The first call is the load of the start, which runs before StartLogPolicy returns.
		if started.Add(1) == 2 {
			entered <- struct{}{}
			<-release
		}
		finished.Add(1)
	})
	if err != nil {
		t.Fatal(err)
	}
	replacement := options.PolicyPath + ".new"
	if err := os.WriteFile(replacement, []byte(everything), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Rename(replacement, options.PolicyPath); err != nil {
		t.Fatal(err)
	}
	<-entered
	stopping, released := make(chan struct{}), make(chan struct{})
	go func() {
		<-stopping
		// The yields let a stop that does not wait return before the release; a stop that waits holds the release order.
		for range 10000 {
			runtime.Gosched()
		}
		close(release)
		close(released)
	}()
	close(stopping)
	stop()
	got, want := finished.Load(), started.Load()
	<-released
	if got != want {
		t.Fatalf("the stop of the watch returned while a load still ran: %d of %d loads finished", got, want)
	}
}

// writePolicies writes 200 policies that alternate between two, and then a third, with write, and returns what the loads applied up
// to the load that put the third in force. The third policy differs from the two, so only a load of its whole file applies it.
func writePolicies(t *testing.T, write func(path, policy string) error) [][2]string {
	t.Helper()
	config := t.TempDir()
	options := support.EventLogOptions(filepath.Join(config, "logs"))
	options.PolicyPath = filepath.Join(config, "log-policy.json")
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	applied := make(chan [2]string, 1024)
	stop, err := host.StartLogPolicy(log, func(source, detail string) { applied <- [2]string{source, detail} })
	if err != nil {
		t.Fatal(err)
	}
	defer stop()
	narrow := `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"trace","frame":"trace"}}`
	last := `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"debug","io":"trace","frame":"trace"}}`
	for round := 0; round < 200; round++ {
		content := everything
		if round%2 == 1 {
			content = narrow
		}
		if err := write(options.PolicyPath, content); err != nil {
			t.Fatal(err)
		}
	}
	if err := write(options.PolicyPath, last); err != nil {
		t.Fatal(err)
	}
	policy, err := host.ParseLogPolicy("last", []byte(last))
	if err != nil {
		t.Fatal(err)
	}
	want, err := policy.JSON()
	if err != nil {
		t.Fatal(err)
	}
	var loads [][2]string
	for {
		select {
		case load := <-applied:
			loads = append(loads, load)
			if load == [2]string{"file", string(want)} {
				return loads
			}
		case <-time.After(10 * time.Second):
			t.Fatalf("the last policy was not put in force; the loads applied %q", loads)
		}
	}
}

// A write in place can be read in part; that read is refused as a file that is not JSON, and the end of the write gives the
// notification whose load puts the whole file in force (docs/spec/logging.md#policy).
// contract: log.policy.file-is-watched
func TestAWriteInPlacePutsTheWholeFileInForceAtItsEnd(t *testing.T) {
	loads := writePolicies(t, func(path, policy string) error { return os.WriteFile(path, []byte(policy), 0o600) })
	for _, load := range loads {
		if load[0] == "error" && !strings.Contains(load[1], ": not JSON: ") {
			t.Fatalf("a write in place was refused for another reason than a file that is not JSON: %q", load[1])
		}
	}
}

// A writer that replaces the file through a rename gives every read the whole previous or the whole new file
// (docs/spec/logging.md#policy). The rename is the one of the platform, which renames with POSIX semantics on Windows, where a
// rename of os.Rename fails while a read holds the file.
// contract: log.policy.file-is-watched
func TestAReplacementThroughARenameIsNeverRefused(t *testing.T) {
	loads := writePolicies(t, func(path, policy string) error {
		if err := os.WriteFile(path+".new", []byte(policy), 0o600); err != nil {
			return err
		}
		return sokplatform.ReplaceFile(path+".new", path)
	})
	for _, load := range loads {
		if load[0] == "error" {
			t.Fatalf("a replacement was refused: %q", load[1])
		}
	}
}

// contract: log.policy.file-is-watched, log.policy.default-stores-errors
func TestThePolicyFileIsWatchedAndEveryChangeIsAppliedOnce(t *testing.T) {
	config := t.TempDir()
	options := support.EventLogOptions(filepath.Join(config, "logs"))
	options.PolicyPath = filepath.Join(config, "log-policy.json")
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	applied := make(chan [2]string, 16)
	stop, err := host.StartLogPolicy(log, func(source, detail string) { applied <- [2]string{source, detail} })
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(stop)
	// The step names the change that the check made, so a failure states which change gave which source and detail.
	// Each wait has a bound, so a policy that is never applied fails the test at its step instead of waiting for the test timeout.
	wait := func(step, want string) {
		t.Helper()
		select {
		case got := <-applied:
			if got[0] != want {
				t.Fatalf("%s: applied %q (%s), want %q", step, got[0], got[1], want)
			}
		case <-time.After(policyApplyLimit):
			t.Fatalf("%s: no policy was applied within %s, want %q", step, policyApplyLimit, want)
		}
	}
	// The file does not exist: the default policy, which stores only errors, is in force.
	wait("start without a file", "default")
	assertDefaultGate(t, log, "start without a file")
	narrow := `{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"info","io":"trace","frame":"trace"}}`
	// An atomic replacement (a new file renamed over the path) is applied.
	temporary := filepath.Join(config, ".log-policy.tmp")
	if err := os.WriteFile(temporary, []byte(narrow), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Rename(temporary, options.PolicyPath); err != nil {
		t.Fatal(err)
	}
	wait("atomic replacement", "file")
	if log.Enabled(host.ClassCall, host.LevelDebug) {
		t.Fatal("the policy of the file is not in force")
	}
	// A write in place is applied too.
	if err := os.WriteFile(options.PolicyPath, []byte(everything), 0o600); err != nil {
		t.Fatal(err)
	}
	wait("write in place", "file")
	if !log.Enabled(host.ClassCall, host.LevelDebug) {
		t.Fatal("the written policy is not in force")
	}
	// A file that breaks the format is an error record that names the file, and the policy in force stays.
	if err := os.WriteFile(options.PolicyPath, []byte(`{"schema":9}`), 0o600); err != nil {
		t.Fatal(err)
	}
	wait("refused file", "error")
	if !log.Enabled(host.ClassCall, host.LevelDebug) {
		t.Fatal("a broken file changed the policy")
	}
	// The removal of the file returns to the default policy.
	if err := os.Remove(options.PolicyPath); err != nil {
		t.Fatal(err)
	}
	wait("removal", "default")
	assertDefaultGate(t, log, "removal")
}

// assertDefaultGate checks the gate of a writer under the default policy: an error event of every class is stored and an event of
// every class below error is refused.
func assertDefaultGate(t *testing.T, log *host.EventLog, step string) {
	t.Helper()
	for _, class := range []host.Class{host.ClassLifecycle, host.ClassInput, host.ClassCall, host.ClassIo, host.ClassFrame} {
		if !log.Enabled(class, host.LevelError) {
			t.Fatalf("%s: the default policy refuses an error event of the class %v", step, class)
		}
		for _, level := range []host.Level{host.LevelWarn, host.LevelInfo, host.LevelDebug, host.LevelTrace} {
			if log.Enabled(class, level) {
				t.Fatalf("%s: the default policy stores a %v event of the class %v", step, level, class)
			}
		}
	}
}

// contract: log.policy.page-sets-the-file
func TestThePageSetsThePolicyThroughTheLogCallAndTheHostWritesTheFile(t *testing.T) {
	config := t.TempDir()
	options := support.EventLogOptions(filepath.Join(config, "logs"))
	options.PolicyPath = filepath.Join(config, "log-policy.json")
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	request := map[string]any{"action": "policy", "classes": map[string]any{"lifecycle": "trace", "input": "trace", "call": "warn", "io": "trace", "frame": "off"}}
	if _, err := host.LogCommand(log, request); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(options.PolicyPath)
	if err != nil {
		t.Fatal(err)
	}
	written, err := host.ParseLogPolicy(options.PolicyPath, data)
	if err != nil {
		t.Fatal(err)
	}
	if written.Allows(host.ClassCall, host.LevelInfo) || !written.Allows(host.ClassCall, host.LevelWarn) || written.Allows(host.ClassFrame, host.LevelError) {
		t.Fatalf("the file holds %s", data)
	}
	if err := testplatform.PrivateFile(options.PolicyPath); err != nil {
		t.Fatalf("the policy file: %v", err)
	}
	// A request that names a class twice, a class that does not exist or a level outside the contract is refused and writes nothing.
	for name, bad := range map[string]map[string]any{
		"a missing class":          {"lifecycle": "trace"},
		"an unknown class":         {"lifecycle": "trace", "input": "trace", "call": "trace", "io": "trace", "frame": "trace", "audio": "trace"},
		"an unknown level":         {"lifecycle": "trace", "input": "loud", "call": "trace", "io": "trace", "frame": "trace"},
		"a level that is not text": {"lifecycle": 4, "input": "trace", "call": "trace", "io": "trace", "frame": "trace"},
	} {
		if err := os.Remove(options.PolicyPath); err != nil && !errors.Is(err, os.ErrNotExist) {
			t.Fatal(err)
		}
		if _, err := host.LogCommand(log, map[string]any{"action": "policy", "classes": bad}); err == nil {
			t.Errorf("%s was accepted", name)
		}
		if _, err := os.Stat(options.PolicyPath); err == nil {
			t.Errorf("%s wrote the file", name)
		}
	}
	bare, err := host.StartEventLog(support.EventLogOptions(t.TempDir()))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := host.LogCommand(bare, request); err == nil || !strings.Contains(err.Error(), "policy file") {
		t.Fatalf("a writer without a policy file: %v", err)
	}
}

// contract: log.policy.read-answers-the-policy-in-force
func TestTheActionPolicyReadAnswersTheClassesOfThePolicyInForce(t *testing.T) {
	log, err := host.StartEventLog(support.EventLogOptions(t.TempDir()))
	if err != nil {
		t.Fatal(err)
	}
	reply, err := host.LogCommand(log, map[string]any{"action": "policy-read"})
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]string{"lifecycle": "error", "input": "error", "call": "error", "io": "error", "frame": "error"}
	if !reflect.DeepEqual(reply.Classes, want) {
		t.Fatalf("the default policy reads %v, want %v", reply.Classes, want)
	}
	policy, err := host.ParseLogPolicy("test", []byte(everything))
	if err != nil {
		t.Fatal(err)
	}
	log.SetPolicy(policy, "file")
	reply, err = host.LogCommand(log, map[string]any{"action": "policy-read"})
	if err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(reply.Classes, policy.Classes()) {
		t.Fatalf("the policy of the file reads %v, want %v", reply.Classes, policy.Classes())
	}
}

// contract: log.policy.event-reaches-every-document
func TestEachAppliedPolicyIsTheEventLogPolicyAndARefusedFileIsNot(t *testing.T) {
	config := t.TempDir()
	options := support.EventLogOptions(filepath.Join(config, "logs"))
	options.PolicyPath = filepath.Join(config, "log-policy.json")
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	type emitted struct {
		name    string
		payload any
	}
	sent := make(chan emitted, 16)
	stop, err := host.StartLogPolicy(log, host.LogPolicyAnnouncer(log, func(name string, payload any) { sent <- emitted{name, payload} }))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(stop)
	wait := func(step string, want map[string]string) {
		t.Helper()
		got := <-sent
		if got.name != "log-policy" || !reflect.DeepEqual(got.payload, map[string]any{"classes": want}) {
			t.Fatalf("%s: emitted %q %v, want log-policy {classes: %v}", step, got.name, got.payload, want)
		}
	}
	wait("start without a file", host.DefaultLogPolicy().Classes())
	if err := os.WriteFile(options.PolicyPath, []byte(`{"schema":9}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(options.PolicyPath, []byte(everything), 0o600); err != nil {
		t.Fatal(err)
	}
	policy, err := host.ParseLogPolicy("test", []byte(everything))
	if err != nil {
		t.Fatal(err)
	}
	// A refused file emits nothing, so the next event is the policy of the file.
	wait("write in place", policy.Classes())
}

// contract: log.policy.carries-the-cids-of-the-change
func TestThePolicyThatAPageChangeWritesCarriesTheCidsOfTheChange(t *testing.T) {
	config := t.TempDir()
	options := support.EventLogOptions(filepath.Join(config, "logs"))
	options.PolicyPath = filepath.Join(config, "log-policy.json")
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	applied := make(chan [2]string, 16)
	stop, err := host.StartLogPolicy(log, func(source, detail string) { applied <- [2]string{source, detail} })
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(stop)
	// Each wait has a bound, so a policy that is never applied fails the test at its step instead of waiting for the test timeout.
	wait := func(step, want string) {
		t.Helper()
		select {
		case got := <-applied:
			if got[0] != want {
				t.Fatalf("%s: applied %q (%s), want %q", step, got[0], got[1], want)
			}
		case <-time.After(policyApplyLimit):
			t.Fatalf("%s: no policy was applied within %s, want %q", step, policyApplyLimit, want)
		}
	}
	command := func(step string, request map[string]any) {
		t.Helper()
		if _, err := host.LogCommand(log, request); err != nil {
			t.Fatalf("%s: %v", step, err)
		}
	}
	wait("start without a file", "default")
	narrow := map[string]any{"lifecycle": "trace", "input": "trace", "call": "info", "io": "trace", "frame": "trace"}
	every := map[string]any{"lifecycle": "trace", "input": "trace", "call": "trace", "io": "trace", "frame": "trace"}
	// The policy of a change carries the cids of that change.
	command("the change p1.2", map[string]any{"action": "policy", "classes": narrow, "cids": []any{"p1.2"}})
	wait("the change p1.2", "file")
	// The same policy again stores nothing, and its cids do not reach a later policy that another writer of the file brings.
	command("the same policy", map[string]any{"action": "policy", "classes": narrow, "cids": []any{"p2.2"}})
	if err := os.WriteFile(options.PolicyPath, []byte(everything), 0o600); err != nil {
		t.Fatal(err)
	}
	wait("a write of another writer", "file")
	// A policy that a request without cids writes carries none.
	command("a request without cids", map[string]any{"action": "policy", "classes": narrow})
	wait("a request without cids", "file")
	command("the change p3.2", map[string]any{"action": "policy", "classes": every, "cids": []any{"p3.2"}})
	wait("the change p3.2", "file")
	// A list that a line cannot hold is refused and writes nothing.
	for _, bad := range []struct {
		name string
		cids any
	}{
		{"an identifier with a quote", []any{"p\"4.2"}},
		{"an empty identifier", []any{""}},
		{"a list of numbers", []any{float64(4)}},
		{"a text", "p4.2"},
	} {
		_, err := host.LogCommand(log, map[string]any{"action": "policy", "classes": narrow, "cids": bad.cids})
		if err == nil || !strings.Contains(err.Error(), "cids") {
			t.Errorf("%s: %v", bad.name, err)
		}
	}
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var policies [][2]any
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "log.policy" {
			policies = append(policies, [2]any{event["fields"].(map[string]any)["classes"].(map[string]any)["call"], event["cids"]})
		}
	}
	want := [][2]any{{"error", nil}, {"info", []any{"p1.2"}}, {"trace", nil}, {"info", nil}, {"trace", []any{"p3.2"}}}
	if !reflect.DeepEqual(policies, want) {
		t.Fatalf("the policies and their cids: %v, want %v", policies, want)
	}
	data, err := os.ReadFile(options.PolicyPath)
	if err != nil {
		t.Fatal(err)
	}
	written, err := host.ParseLogPolicy(options.PolicyPath, data)
	if err != nil || !written.Allows(host.ClassCall, host.LevelTrace) {
		t.Fatalf("a refused request wrote the file: %s, %v", data, err)
	}
}
