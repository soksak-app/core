// The switch of the performance trace of the host (docs/spec/performance-trace.md): the process holds it, the page turns it
// on and off, an observation is an event of the event log while it is on, and its markers are events too. No file holds the
// switch and no flag reaches a service.
package host_test

import (
	"encoding/json"
	"errors"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

func traceEvents(t *testing.T, config string, log *host.EventLog) []string {
	t.Helper()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var names []string
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		if name, _ := event["event"].(string); strings.HasPrefix(name, "host.trace.") {
			names = append(names, name)
		}
	}
	return names
}

// contract: performance.trace.switch-accepts-on-and-off-only
func TestTheSwitchAcceptsOnAndOffOnly(t *testing.T) {
	for _, request := range []map[string]any{
		{},
		{"action": 7},
		{"action": "line", "line": map[string]any{"event": "focus"}},
		{"action": "toggle"},
	} {
		if _, err := host.PerformanceCommand(request); err == nil || !strings.Contains(err.Error(), "action must be on or off") {
			t.Errorf("request %v: error %v", request, err)
		}
	}
	if host.PerformanceEnabled() {
		t.Fatal("a refused request turned the trace on")
	}
}

// contract: performance.trace.switch-is-held-by-the-process
func TestTheProcessHoldsTheSwitchAndNoFileDoes(t *testing.T) {
	config := t.TempDir()
	if err := os.MkdirAll(filepath.Join(config, "services", "fixture-service"), 0o700); err != nil {
		t.Fatal(err)
	}
	log := support.StartWriter(t, config)
	t.Cleanup(func() { _, _ = host.PerformanceCommand(map[string]any{"action": "off"}) })
	observe := func() {
		host.PerformanceObserve("host", func() map[string]any { return map[string]any{"event": "probe", "n": 1} })
	}
	observe()
	if _, err := host.PerformanceCommand(map[string]any{"action": "on"}); err != nil {
		t.Fatal(err)
	}
	if !host.PerformanceEnabled() {
		t.Fatal("the trace is off after on")
	}
	observe()
	if _, err := host.PerformanceCommand(map[string]any{"action": "off"}); err != nil {
		t.Fatal(err)
	}
	if host.PerformanceEnabled() {
		t.Fatal("the trace is on after off")
	}
	observe()
	// Only the observation made while the trace was on is stored, between the markers.
	if got, want := strings.Join(traceEvents(t, config, log), " "), "host.trace.on host.trace.probe host.trace.off"; got != want {
		t.Fatalf("trace events %q, want %q", got, want)
	}
	// The switch is not a file, the trace is not a file, and a service directory holds no flag.
	for _, path := range []string{"performance", filepath.Join("logs", "performance.ndjson"), filepath.Join("services", "fixture-service", "performance")} {
		if _, err := os.Stat(filepath.Join(config, path)); !os.IsNotExist(err) {
			t.Fatalf("%s exists after the switch: %v", path, err)
		}
	}
}

// contract: performance.trace.switch-gates-every-host-trace-event
func TestTheSwitchGatesEveryHostTraceEvent(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	t.Cleanup(func() { _, _ = host.PerformanceCommand(map[string]any{"action": "off"}) })
	emit := func(n int) {
		host.EmitHost(host.LevelDebug, "host.trace.exposure.reply", map[string]any{"id": n, "from": "main"})
		host.EmitHostCids(host.LevelDebug, "host.trace.exposure.request", []string{"1-2.3"}, map[string]any{"id": n, "surface": "s", "method": "status.get"})
	}
	emit(1)
	if _, err := host.PerformanceCommand(map[string]any{"action": "on"}); err != nil {
		t.Fatal(err)
	}
	emit(2)
	if _, err := host.PerformanceCommand(map[string]any{"action": "off"}); err != nil {
		t.Fatal(err)
	}
	emit(3)
	// Only the events written while the switch was on are stored, between the markers.
	want := "host.trace.on host.trace.exposure.reply host.trace.exposure.request host.trace.off"
	if got := strings.Join(traceEvents(t, config, log), " "); got != want {
		t.Fatalf("trace events %q, want %q", got, want)
	}
}

// contract: performance.trace.already-off-writes-nothing
func TestAlreadyOffWritesNothing(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	if _, err := host.PerformanceCommand(map[string]any{"action": "off"}); err != nil {
		t.Fatal(err)
	}
	if names := traceEvents(t, config, log); len(names) != 0 {
		t.Fatalf("an off request while the trace was off stored %v", names)
	}
}

// contract: performance.sampler.failed-reading-is-explicit
func TestSamplerReportsAFailedReading(t *testing.T) {
	// The resident size of a pid that does not exist cannot be read. It is recorded as an error and not converted to 0.
	record := host.PerformanceMemory(1 << 30)
	if _, ok := record["rss_host_kb"]; ok {
		t.Fatalf("a failed reading was recorded as a size: %v", record)
	}
	// The resident size is read with the footprint in one reading of the system, so the failure names that reading and starts no
	// process.
	if text, want := record["error"].(string), testplatform.FootprintFailurePrefix(1<<30); !strings.HasPrefix(text, want) {
		t.Fatalf("a failed reading names %q, want the failed reading %q", text, want)
	}
	own := host.PerformanceMemory(os.Getpid())
	if size, _ := own["rss_host_kb"].(uint64); size == 0 {
		t.Fatalf("the current process has no resident size: %v", own)
	}
}

// contract: performance.sampler.ends-with-the-switch
func TestTheSamplerEndsWhenTheTraceTurnsOff(t *testing.T) {
	t.Cleanup(func() { _, _ = host.PerformanceCommand(map[string]any{"action": "off"}) })
	before := host.PerformanceSamplerRunning()
	if before {
		t.Fatal("a sampler runs while the trace is off")
	}
	if _, err := host.PerformanceCommand(map[string]any{"action": "on"}); err != nil {
		t.Fatal(err)
	}
	if !host.PerformanceSamplerRunning() {
		t.Fatal("no sampler runs while the trace is on")
	}
	if _, err := host.PerformanceCommand(map[string]any{"action": "off"}); err != nil {
		t.Fatal(err)
	}
	if host.PerformanceSamplerRunning() {
		t.Fatal("the sampler runs after the trace turned off")
	}
	// Turning the trace on again starts a sampler again.
	if _, err := host.PerformanceCommand(map[string]any{"action": "on"}); err != nil {
		t.Fatal(err)
	}
	if !host.PerformanceSamplerRunning() {
		t.Fatal("no sampler runs after the trace turned on again")
	}
}

// The sampler and the surface events of the performance trace (docs/spec/performance-trace.md): the sampler reads the resident
// size of every process that the process registry names, and the surface lifecycle events hold the geometry.
// traceFields returns the fields of the stored events named name, in order.
func traceFields(t *testing.T, config string, log *host.EventLog, name string) []map[string]any {
	t.Helper()
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var found []map[string]any
	for _, event := range support.ReadEvents(t, support.EventLogPath(t, config)) {
		if got, _ := event["event"].(string); got == name {
			found = append(found, event["fields"].(map[string]any))
		}
	}
	return found
}

func traceOn(t *testing.T) {
	t.Helper()
	t.Cleanup(func() { _, _ = host.PerformanceCommand(map[string]any{"action": "off"}) })
	if _, err := host.PerformanceCommand(map[string]any{"action": "on"}); err != nil {
		t.Fatal(err)
	}
}

// waitForFirstSample makes the time between two samples of the sampler an hour and returns when the sampler that the switch
// started stored its first sample, so no sample of the sampler runs among the samples that the check takes.
func waitForFirstSample(t *testing.T) {
	t.Helper()
	host.PerformanceSetSamplerInterval(time.Hour)
	sampled := make(chan struct{}, 1)
	t.Cleanup(func() {
		host.PerformanceOnSample(nil)
		host.PerformanceSetSamplerInterval(0)
	})
	host.PerformanceOnSample(func() {
		select {
		case sampled <- struct{}{}:
		default:
		}
	})
	<-sampled
}

// contract: performance.sampler.reads-every-registered-process
func TestTheSamplerReadsEveryRegisteredProcess(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	// The sampler that the switch started stores its first sample at once; the check starts after it, so that a sample that began
	// before the removal below cannot be stored after it.
	waitForFirstSample(t)
	child := exec.Command("sleep", "30")
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = child.Process.Kill(); _ = child.Wait() })
	host.PerformanceProcessAdd("sidecar", "fixture", child.Process.Pid)
	host.PerformanceSample()
	var found map[string]any
	for _, fields := range traceFields(t, config, log, "host.sampler.memory") {
		if pid, _ := fields["pid"].(float64); int(pid) == child.Process.Pid {
			found = fields
		}
	}
	if found == nil {
		t.Fatalf("no sample names the registered pid %d", child.Process.Pid)
	}
	if found["role"] != "sidecar" || found["name"] != "fixture" {
		t.Fatalf("the sample does not name the role and the name: %v", found)
	}
	if size, _ := found["rss_kb"].(float64); size <= 0 {
		t.Fatalf("the sample holds no resident size: %v", found)
	}
	// Naming the process stores the event `process` with its role, name and pid.
	var named []map[string]any
	for _, fields := range traceFields(t, config, log, "host.trace.process") {
		if pid, _ := fields["pid"].(float64); int(pid) == child.Process.Pid {
			named = append(named, fields)
		}
	}
	if len(named) != 1 || named[0]["role"] != "sidecar" || named[0]["name"] != "fixture" {
		t.Fatalf("the registry did not store one process event for the pid: %v", named)
	}
	// A removed process is not read again.
	host.PerformanceProcessRemove(child.Process.Pid)
	before := len(traceFields(t, config, log, "host.sampler.memory"))
	host.PerformanceSample()
	for _, fields := range traceFields(t, config, log, "host.sampler.memory")[before:] {
		if pid, _ := fields["pid"].(float64); int(pid) == child.Process.Pid {
			t.Fatalf("a removed process was sampled: %v", fields)
		}
	}
	// A registered process whose size cannot be read is reported with its error, not with a size.
	host.PerformanceProcessAdd("sidecar", "ended", 1<<30)
	t.Cleanup(func() { host.PerformanceProcessRemove(1 << 30) })
	host.PerformanceSample()
	samples := traceFields(t, config, log, "host.sampler.memory")
	failed := samples[len(samples)-1]
	if _, ok := failed["rss_kb"]; ok {
		t.Fatalf("a failed reading was recorded as a size: %v", failed)
	}
	if text, _ := failed["error"].(string); text == "" || failed["pid"] != float64(1<<30) || failed["name"] != "ended" {
		t.Fatalf("a failed reading does not name the process and its error: %v", failed)
	}
}

// contract: performance.surface.lifecycle-events-hold-the-geometry
func TestSurfaceLifecycleEventsHoldTheGeometry(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	host.PerformanceSurface("created", "s1", nil)
	host.PerformanceSurface("placed", "s1", &host.Placement{ID: "s1", Rect: host.Rect{X: 1, Y: 2, W: 30, H: 40}, Visible: true})
	host.PerformanceSurface("destroyed", "s1", nil)
	var phases []string
	var placed map[string]any
	for _, fields := range traceFields(t, config, log, "host.trace.surface") {
		phases = append(phases, fields["phase"].(string))
		if fields["phase"] == "placed" {
			placed = fields
		}
	}
	if got := strings.Join(phases, " "); got != "created placed destroyed" {
		t.Fatalf("surface phases %q", got)
	}
	if placed["surface"] != "s1" || placed["x"] != 1.0 || placed["y"] != 2.0 || placed["w"] != 30.0 || placed["h"] != 40.0 || placed["visible"] != true {
		t.Fatalf("the placed event lacks the geometry: %v", placed)
	}
}

// contract: performance.sampler.reads-the-graphics-process
func TestTheSamplerReadsTheGraphicsProcessOnce(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	// The sampler that the switch started stores its first sample at once; the check starts after it.
	waitForFirstSample(t)
	graphics := exec.Command("sleep", "30")
	if err := graphics.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = graphics.Process.Kill(); _ = graphics.Wait() })
	// Two windows name the one GPU process of the application, and a third names none.
	for _, window := range []string{"window-a", "window-b"} {
		host.PerformanceWindowAdd(window, func() (host.PerformanceWindowProcesses, error) {
			return host.PerformanceWindowProcesses{Graphics: &graphics.Process.Pid}, nil
		})
	}
	host.PerformanceWindowAdd("window-c", func() (host.PerformanceWindowProcesses, error) {
		return host.PerformanceWindowProcesses{}, nil
	})
	t.Cleanup(func() {
		for _, window := range []string{"window-a", "window-b", "window-c"} {
			host.PerformanceWindowRemove(window)
		}
	})
	host.PerformanceSample()
	var found []map[string]any
	for _, fields := range traceFields(t, config, log, "host.sampler.memory") {
		if fields["role"] == "graphics" {
			found = append(found, fields)
		}
	}
	if len(found) != 1 {
		t.Fatalf("graphics samples are %v, want one", found)
	}
	if pid, _ := found[0]["pid"].(float64); int(pid) != graphics.Process.Pid {
		t.Fatalf("the graphics sample names pid %v, want %d: %v", found[0]["pid"], graphics.Process.Pid, found[0])
	}
	if _, named := found[0]["window"]; named {
		t.Fatalf("the graphics sample names a window: %v", found[0])
	}
	if size, _ := found[0]["footprint_kb"].(float64); size <= 0 {
		t.Fatalf("the graphics sample holds no footprint: %v", found[0])
	}
	if size, _ := found[0]["rss_kb"].(float64); size <= 0 {
		t.Fatalf("the graphics sample holds no resident size: %v", found[0])
	}
}

// contract: performance.sampler.reads-every-window-process
func TestTheSamplerReadsTheProcessesOfEveryWindow(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	// The sampler that the switch started stores its first sample at once; the check starts after it.
	waitForFirstSample(t)
	page := exec.Command("sleep", "30")
	document := exec.Command("sleep", "30")
	for _, child := range []*exec.Cmd{page, document} {
		if err := child.Start(); err != nil {
			t.Fatal(err)
		}
		t.Cleanup(func() { _ = child.Process.Kill(); _ = child.Wait() })
	}
	host.PerformanceWindowAdd("window-a", func() (host.PerformanceWindowProcesses, error) {
		return host.PerformanceWindowProcesses{Page: &page.Process.Pid, Documents: []host.PerformanceDocumentProcess{
			{Surface: "surface-a", Document: "page", Process: document.Process.Pid},
			{Surface: "surface-b", Document: "page", Process: 0},
		}}, nil
	})
	host.PerformanceWindowAdd("window-b", func() (host.PerformanceWindowProcesses, error) {
		return host.PerformanceWindowProcesses{}, errors.New("window facts unavailable")
	})
	host.PerformanceWindowAdd("window-c", func() (host.PerformanceWindowProcesses, error) {
		return host.PerformanceWindowProcesses{}, nil
	})
	t.Cleanup(func() {
		host.PerformanceWindowRemove("window-a")
		host.PerformanceWindowRemove("window-b")
		host.PerformanceWindowRemove("window-c")
	})
	host.PerformanceSample()
	var pageFields, documentFields, notStarted, unreadable map[string]any
	for _, fields := range traceFields(t, config, log, "host.sampler.memory") {
		switch {
		case fields["role"] == "page" && fields["window"] == "window-c":
			t.Fatalf("a window without a main page has a page sample: %v", fields)
		case fields["role"] == "page" && fields["window"] == "window-a":
			pageFields = fields
		case fields["role"] == "document" && fields["surface"] == "surface-a":
			documentFields = fields
		case fields["role"] == "document" && fields["surface"] == "surface-b":
			notStarted = fields
		case fields["role"] == "page" && fields["window"] == "window-b":
			unreadable = fields
		}
	}
	if pageFields == nil {
		t.Fatal("no page sample names window-a")
	}
	if pid, _ := pageFields["pid"].(float64); int(pid) != page.Process.Pid {
		t.Fatalf("the page sample names pid %v, want %d: %v", pageFields["pid"], page.Process.Pid, pageFields)
	}
	if size, _ := pageFields["rss_kb"].(float64); size <= 0 {
		t.Fatalf("the page sample holds no resident size: %v", pageFields)
	}
	if size, _ := pageFields["footprint_kb"].(float64); size <= 0 {
		t.Fatalf("the page sample holds no footprint: %v", pageFields)
	}
	if documentFields == nil {
		t.Fatal("no document sample names surface-a")
	}
	if pid, _ := documentFields["pid"].(float64); int(pid) != document.Process.Pid || documentFields["window"] != "window-a" ||
		documentFields["document"] != "page" {
		t.Fatalf("the document sample does not name window-a, the document page and pid %d: %v", document.Process.Pid, documentFields)
	}
	if size, _ := documentFields["footprint_kb"].(float64); size <= 0 {
		t.Fatalf("the document sample holds no footprint: %v", documentFields)
	}
	if text, _ := notStarted["error"].(string); text == "" || notStarted["window"] != "window-a" {
		t.Fatalf("a web view whose process has not started has no error: %v", notStarted)
	}
	if _, ok := notStarted["rss_kb"]; ok {
		t.Fatalf("a web view whose process has not started was recorded as a size: %v", notStarted)
	}
	if text, _ := unreadable["error"].(string); text == "" {
		t.Fatalf("a window whose facts cannot be read has no error: %v", unreadable)
	}
}

// footprintParts are the fields of a process reading that divide footprint_kb (docs/spec/performance-trace.md).
var footprintParts = []string{"internal_kb", "compressed_kb", "purgeable_kb", "graphics_kb", "media_kb", "network_kb", "neural_kb"}

// contract: performance.sampler.divides-the-footprint
func TestTheSamplerDividesTheFootprintOfEachProcess(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	waitForFirstSample(t)
	page := exec.Command("sleep", "30")
	if err := page.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = page.Process.Kill(); _ = page.Wait() })
	host.PerformanceWindowAdd("window-a", func() (host.PerformanceWindowProcesses, error) {
		return host.PerformanceWindowProcesses{Page: &page.Process.Pid, Documents: []host.PerformanceDocumentProcess{
			{Surface: "surface-b", Document: "page", Process: 0},
		}}, nil
	})
	t.Cleanup(func() { host.PerformanceWindowRemove("window-a") })
	host.PerformanceSample()
	var pageFields, hostFields, notStarted map[string]any
	for _, fields := range traceFields(t, config, log, "host.sampler.memory") {
		switch {
		case fields["role"] == "page" && fields["window"] == "window-a":
			pageFields = fields
		case fields["role"] == "document" && fields["surface"] == "surface-b":
			notStarted = fields
		case fields["rss_host_kb"] != nil:
			hostFields = fields
		}
	}
	for name, fields := range map[string]map[string]any{"page": pageFields, "host": hostFields} {
		for _, part := range footprintParts {
			if size, ok := fields[part].(float64); !ok || size < 0 {
				t.Fatalf("the %s sample holds no %s: %v", name, part, fields)
			}
		}
		// Every running process holds anonymous memory, so its internal ledger is above zero.
		if size, _ := fields["internal_kb"].(float64); size <= 0 {
			t.Fatalf("the %s sample holds no internal memory: %v", name, fields)
		}
	}
	if notStarted == nil {
		t.Fatal("no document sample names surface-b")
	}
	for _, part := range footprintParts {
		if _, ok := notStarted[part]; ok {
			t.Fatalf("a web view whose process has not started was recorded with %s: %v", part, notStarted)
		}
	}
}

// contract: performance.sampler.attributes-the-work-of-the-routines
func TestTheSamplerAttributesTheWorkOfTheRoutines(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	waitForFirstSample(t)
	// The sample that the switch stored at once starts the interval; the work below falls into the next sample.
	file := filepath.Join(t.TempDir(), "host-a.jsonl")
	lines := `{"ts_us":1000,"mono_ns":1,"seq":1,"level":"info","layer":"host","event":"log.open","fields":{"schema":3,"pid":1,"role":"host","boot":"a"}}` + "\n" +
		`{"ts_us":1001,"mono_ns":2,"seq":2,"level":"debug","layer":"host","event":"host.x.y","fields":{"n":2}}` + "\n"
	if err := os.WriteFile(file, []byte(lines), 0o644); err != nil {
		t.Fatal(err)
	}
	updated := make(chan error, 1)
	observe, stop := host.StartLogIndexer(func(_ string, _ sok.IndexUpdate, err error) { updated <- err })
	t.Cleanup(stop)
	observe(file, int64(len(lines)))
	if err := <-updated; err != nil {
		t.Fatal(err)
	}
	host.PerformanceSample()
	samples := traceFields(t, config, log, "host.sampler.routines")
	if len(samples) < 2 {
		t.Fatalf("the sampler stored %d records of the routines, want one at each sample", len(samples))
	}
	last := samples[len(samples)-1]
	wall, _ := last["wall_us"].(float64)
	cpu, _ := last["cpu_us"].(float64)
	if wall <= 0 || cpu < 0 {
		t.Fatalf("the record holds no wall time or processor time: %v", last)
	}
	routines, _ := last["routines"].([]any)
	var index map[string]any
	for _, item := range routines {
		if entry, _ := item.(map[string]any); entry["name"] == "log-index" {
			index = entry
		}
	}
	if index == nil || index["wakes"] != float64(1) || index["bytes"] != float64(len(lines)) {
		t.Fatalf("the record does not count one wake of log-index that read %d bytes: %v", len(lines), last)
	}
	if micros, _ := index["micros"].(float64); micros < 0 || micros > wall {
		t.Fatalf("the work of log-index took %v microseconds of %v: %v", micros, wall, last)
	}
}

// A wake of service-messages also counts as the routine of the kind of its line: a message for the owning window as
// service-messages.message and an image message as service-messages.image, so the sampler attributes the work of the lines to
// the kinds of messages. The service echoes each line that the host sends.
// contract: performance.sampler.attributes-the-kinds-of-service-messages
func TestTheSamplerAttributesTheKindsOfServiceMessages(t *testing.T) {
	config := t.TempDir()
	log := support.StartWriter(t, config)
	traceOn(t)
	waitForFirstSample(t)
	root := t.TempDir()
	socket := filepath.Join(support.SocketParent(t), "s.sock")
	listener, err := net.Listen("unix", socket)
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	writeHarnessEndpoint(t, root, socket)
	serveHelloVersion(t, listener, nil)
	sidecars, err := host.NewSidecars(support.HarnessDeclarations(t.TempDir()), root)
	if err != nil {
		t.Fatal(err)
	}
	defer sidecars.Stop()
	owner := support.NewSidecarRecorder(t, "/kinds")
	for _, body := range []string{`{"operation":"open"}`, `{"operation":"output"}`} {
		if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(body)); err != nil {
			t.Fatal(err)
		}
		owner.Next(t)
	}
	// The detach acknowledgement is an image message that the window does not receive; the echo of the message after it shows
	// that the reader handled it. The stop ends the reader after its last wake, so every wake has counted before the sample.
	for _, body := range []string{`{"image":{"detached":5}}`, `{"operation":"output"}`} {
		if err := owner.Send(sidecars, "fixture-service", "surface", json.RawMessage(body)); err != nil {
			t.Fatal(err)
		}
	}
	owner.Next(t)
	sidecars.Stop()
	host.PerformanceSample()
	wakes := map[string]float64{}
	for _, sample := range traceFields(t, config, log, "host.sampler.routines") {
		routines, _ := sample["routines"].([]any)
		for _, item := range routines {
			entry, _ := item.(map[string]any)
			name, _ := entry["name"].(string)
			count, _ := entry["wakes"].(float64)
			wakes[name] += count
		}
	}
	// The stop ends the connection and sends no close-owner, so each wake is the wake of a line of a kind.
	want := map[string]float64{"service-messages": 4, "service-messages.message": 3, "service-messages.image": 1}
	for name, count := range want {
		if wakes[name] != count {
			t.Errorf("the samples count %v wakes of %s, want %v: %v", wakes[name], name, count, wakes)
		}
	}
}
