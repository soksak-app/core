// The switch and the sampler of the performance trace (docs/spec/performance-trace.md). The process holds the switch; an
// observation is an event of the event log while the switch is on. The page turns it on and off with the call `performance`.
package host

import (
	"encoding/json"
	"fmt"
	"os"
	"sort"
	"sync"
	"sync/atomic"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

var (
	performanceOn atomic.Bool
	// performanceMu orders the requests of the page to switch the trace.
	performanceMu sync.Mutex
)

// PerformanceEnabled reports whether the trace of this process is on.
func PerformanceEnabled() bool { return performanceOn.Load() }

// PerformanceObserve builds and stores an observation only while the trace is on, as an event of the event log
// (`host.trace.<event>`, `host.sampler.<event>`), and reports an error. The measured operation goes on.
func PerformanceObserve(layer string, fields func() map[string]any) {
	if !performanceOn.Load() {
		return
	}
	// The observation is of the class call at the level debug: a policy that does not store it builds no fields.
	if !GateEvent(ClassCall, LevelDebug) {
		return
	}
	if err := emitTrace(layer, fields()); err != nil {
		LogError("performance trace", err)
	}
}

// Performance handles the performance requests of the page.
func (h *Host) Performance(requestJSON json.RawMessage) (any, error) {
	request, err := argument[map[string]any]("request", requestJSON)
	if err != nil {
		return nil, err
	}
	return PerformanceCommand(request)
}

// PerformanceCommand runs the switch requests of the page in the order they arrive. The events of the page travel through
// the call log (event_relay.go), not through this call. Turning the trace on stores the event `host.trace.on` and starts the
// sampler; turning it off stores `host.trace.off` before the switch goes off.
func PerformanceCommand(request map[string]any) (any, error) {
	action, ok := request["action"].(string)
	if !ok {
		return nil, fmt.Errorf("action must be on or off")
	}
	if action != "on" && action != "off" {
		return nil, fmt.Errorf("action must be on or off, not %q", action)
	}
	performanceMu.Lock()
	defer performanceMu.Unlock()
	switch action {
	case "on":
		if performanceOn.Swap(true) {
			return nil, nil
		}
		PerformanceObserve("host", func() map[string]any { return map[string]any{"event": "on"} })
		routine.CountWork(true)
		performanceSamplerStart()
	case "off":
		if !performanceOn.Load() {
			return nil, nil
		}
		PerformanceObserve("host", func() map[string]any { return map[string]any{"event": "off"} })
		performanceOn.Store(false)
		performanceSamplerEnd()
		routine.CountWork(false)
	}
	return nil, nil
}

// The sampler stores the resident size of the host every 5 seconds while the trace is on. It ends with the switch: turning
// the trace off waits until the goroutine returned, and turning it on again starts a new one. samplerRearm brings a new
// interval to the wait of the goroutine.
var (
	samplerMu    sync.Mutex
	samplerStop  chan struct{}
	samplerDone  chan struct{}
	samplerRearm chan struct{}
)

// samplerEvery is the time between two samples of the sampler (docs/spec/performance-trace.md).
const samplerEvery = 5 * time.Second

// samplerInterval is the time between two samples, in nanoseconds; zero is samplerEvery.
var samplerInterval atomic.Int64

// sampleWatch guards the samples that the sampler stored since it started and the observer that hears each of them.
var (
	sampleWatch    sync.Mutex
	sampleCount    int
	sampleObserver func()
)

// PerformanceSetSamplerInterval sets the time between two samples of the sampler, and zero takes the 5 seconds of the trace
// again. A sampler that waits starts its wait again with the new time and takes no sample for the change. A check sets the
// time as its input instead of waiting for it to pass.
func PerformanceSetSamplerInterval(interval time.Duration) {
	samplerInterval.Store(int64(interval))
	samplerMu.Lock()
	defer samplerMu.Unlock()
	if samplerRearm != nil {
		select {
		case samplerRearm <- struct{}{}:
		default:
			// A change that waits already brings the time to the wait.
		}
	}
}

// PerformanceOnSample sets the observer that the sampler calls after each sample it stored. A sampler that stored a sample since
// it started calls it at once. It runs on the goroutine of the sampler or of the caller, so it must not wait. A check of what the
// sampler does not do between two samples starts from this event.
func PerformanceOnSample(observer func()) {
	sampleWatch.Lock()
	defer sampleWatch.Unlock()
	if sampleCount > 0 && observer != nil {
		observer()
	}
	sampleObserver = observer
}

// performanceSampled counts a sample of the sampler and tells the observer.
func performanceSampled() {
	sampleWatch.Lock()
	defer sampleWatch.Unlock()
	sampleCount++
	if sampleObserver != nil {
		sampleObserver()
	}
}

// performanceSamplerEvery is the time between two samples.
func performanceSamplerEvery() time.Duration {
	if interval := time.Duration(samplerInterval.Load()); interval != 0 {
		return interval
	}
	return samplerEvery
}

func performanceSamplerStart() {
	samplerMu.Lock()
	defer samplerMu.Unlock()
	if samplerStop != nil {
		return
	}
	stop, done, rearm := make(chan struct{}), make(chan struct{}), make(chan struct{}, 1)
	samplerStop, samplerDone, samplerRearm = stop, done, rearm
	sampleWatch.Lock()
	sampleCount = 0
	sampleWatch.Unlock()
	workSinceMu.Lock()
	workSince = processTimes()
	workSinceMu.Unlock()
	routine.Go("performance-sampler", func() {
		defer close(done)
		for {
			PerformanceSample()
			performanceSampled()
			// A new interval starts the wait again with it.
			for waiting := true; waiting; {
				// timer clock performance sample: the sampler measures the process over each interval, so elapsed time is its input, and each
				// interval ends with its sample.
				timer := time.NewTimer(performanceSamplerEvery())
				select {
				case <-stop:
					timer.Stop()
					return
				case <-rearm:
					timer.Stop()
				case <-timer.C:
					waiting = false
				}
			}
		}
	})
}

func performanceSamplerEnd() {
	samplerMu.Lock()
	defer samplerMu.Unlock()
	if samplerStop == nil {
		return
	}
	close(samplerStop)
	<-samplerDone
	samplerStop, samplerDone, samplerRearm = nil, nil, nil
}

// processes is the process registry: every sidecar process the host started or connected to, by pid, with the role and the
// name that make a memory reading attribute itself. A process leaves the registry when it ends or its connection ends.
var (
	processesMu sync.Mutex
	processes   = map[int]registeredProcess{}
)

type registeredProcess struct{ role, name string }

// PerformanceProcessAdd names a process for the sampler and stores the event `process` with its role, name and pid, so the
// samples attribute themselves. Naming a pid again replaces its role and name.
func PerformanceProcessAdd(role, name string, pid int) {
	processesMu.Lock()
	processes[pid] = registeredProcess{role: role, name: name}
	processesMu.Unlock()
	PerformanceObserve("host", func() map[string]any {
		return map[string]any{"event": "process", "role": role, "name": name, "pid": pid}
	})
}

// PerformanceProcessRemove removes a process from the registry; a pid that is not named is ignored because both the end of
// a process and the end of its connection remove it.
func PerformanceProcessRemove(pid int) {
	processesMu.Lock()
	delete(processes, pid)
	processesMu.Unlock()
}

// workSince is the moment and the processor time of the process at the last sample of the work of the routines.
var (
	workSinceMu sync.Mutex
	workSince   workMoment
)

type workMoment struct {
	at  time.Time
	cpu time.Duration
}

// processTimes is the moment and the processor time (user and system) that the process used until it.
func processTimes() workMoment {
	moment := workMoment{at: time.Now()}
	current, err := platform.Current()
	if err == nil {
		moment.cpu, err = current.ProcessorTime()
	}
	if err != nil {
		LogError("performance trace", fmt.Errorf("processor time: %w", err))
	}
	return moment
}

// sampleWork stores the event `host.sampler.routines`: the wall time and the processor time of the process since the last sample
// and the work of each named routine in it (docs/spec/performance-trace.md), so the processor time of the process is
// attributed to its routines through the event log.
func sampleWork() {
	workSinceMu.Lock()
	now := processTimes()
	since := workSince
	workSince = now
	totals := routine.TakeWork()
	workSinceMu.Unlock()
	PerformanceObserve("sampler", func() map[string]any {
		routines := make([]map[string]any, 0, len(totals))
		for _, item := range totals {
			routines = append(routines, map[string]any{"name": item.Name, "wakes": item.Wakes, "micros": item.Micros, "bytes": item.Bytes})
		}
		return map[string]any{
			"event": "routines", "wall_us": now.at.Sub(since.at).Microseconds(), "cpu_us": (now.cpu - since.cpu).Microseconds(),
			"routines": routines,
		}
	})
}

// PerformanceSample stores the work of the routines (`host.sampler.routines`) and the memory of the host, of every registered process,
// and of the processes of every open window, each as one event `host.sampler.memory`. A reading that fails is stored with its error instead of the sizes.
func PerformanceSample() {
	sampleWork()
	PerformanceObserve("sampler", func() map[string]any { return PerformanceMemory(os.Getpid()) })
	processesMu.Lock()
	named := make(map[int]registeredProcess, len(processes))
	for pid, process := range processes {
		named[pid] = process
	}
	processesMu.Unlock()
	for pid, process := range named {
		PerformanceObserve("sampler", func() map[string]any {
			return processMemory(map[string]any{"role": process.role, "name": process.name}, pid)
		})
	}
	performanceWindowsMu.Lock()
	windows := make(map[string]PerformanceWindowReader, len(performanceWindows))
	for window, read := range performanceWindows {
		windows[window] = read
	}
	performanceWindowsMu.Unlock()
	// Every window names the one GPU process of the application, so each distinct process is read once after the windows.
	graphics := map[int]bool{}
	for window, read := range windows {
		processes, err := read()
		if err != nil {
			PerformanceObserve("sampler", func() map[string]any {
				return map[string]any{"event": "memory", "role": "page", "window": window, "error": err.Error()}
			})
			continue
		}
		if processes.Page != nil {
			PerformanceObserve("sampler", func() map[string]any {
				return processMemory(map[string]any{"role": "page", "window": window}, *processes.Page)
			})
		}
		if processes.Graphics != nil {
			graphics[*processes.Graphics] = true
		}
		for _, document := range processes.Documents {
			PerformanceObserve("sampler", func() map[string]any {
				return processMemory(map[string]any{"role": "document", "window": window, "surface": document.Surface, "document": document.Document}, document.Process)
			})
		}
	}
	pids := make([]int, 0, len(graphics))
	for pid := range graphics {
		pids = append(pids, pid)
	}
	sort.Ints(pids)
	for _, pid := range pids {
		PerformanceObserve("sampler", func() map[string]any {
			return processMemory(map[string]any{"role": "graphics"}, pid)
		})
	}
}

// processMemory adds the memory of pid to record: rss_kb, footprint_kb and the parts of the footprint, or error when a reading fails. Pid 0 is a web view whose
// WebContent process has not started, so no process can be read for it and its error says so.
func processMemory(record map[string]any, pid int) map[string]any {
	record["event"] = "memory"
	record["pid"] = pid
	if pid <= 0 {
		record["error"] = fmt.Sprintf("the web process has not started (pid %d)", pid)
		return record
	}
	footprint, err := processFootprint(pid)
	if err != nil {
		record["error"] = err.Error()
		return record
	}
	record["rss_kb"] = footprint.Resident
	addFootprint(record, footprint)
	return record
}

// processFootprint is the physical footprint of pid with its parts, read through the registered platform implementation. The
// platform tests and the host both register it at package initialization, so an unregistered platform is an error.
func processFootprint(pid int) (platform.ProcessFootprint, error) {
	current, err := platform.Current()
	if err != nil {
		return platform.ProcessFootprint{}, err
	}
	return current.ProcessFootprint(pid)
}

// addFootprint adds footprint_kb and the parts of the footprint to record (docs/spec/performance-trace.md).
func addFootprint(record map[string]any, footprint platform.ProcessFootprint) {
	record["footprint_kb"] = footprint.Total
	record["internal_kb"] = footprint.Internal
	record["compressed_kb"] = footprint.Compressed
	record["purgeable_kb"] = footprint.Purgeable
	record["graphics_kb"] = footprint.Graphics
	record["media_kb"] = footprint.Media
	record["network_kb"] = footprint.Network
	record["neural_kb"] = footprint.Neural
}

// PerformanceWindowProcesses are the processes of one window that the sampler reads: the WebContent process of its page,
// each document web view with its surface. A process is 0 before it starts, and Page is nil for a window without a main page.
type PerformanceWindowProcesses struct {
	Page *int
	// Graphics is the GPU process of WebKit, which every window of the application names alike; nil while it does not exist or
	// when the platform does not report it.
	Graphics  *int
	Documents []PerformanceDocumentProcess
}

// PerformanceDocumentProcess is the WebContent process of one document web view of a window: a document region or the page of
// a view surface, named by its surface and its document.
type PerformanceDocumentProcess struct {
	Surface  string
	Document string
	Process  int
}

// PerformanceWindowReader reads the processes of a window. The sampler calls it on its own goroutine, not on the UI thread.
type PerformanceWindowReader func() (PerformanceWindowProcesses, error)

// performanceWindows is the window registry of the sampler: every open window by name, with the reader of its processes.
var (
	performanceWindowsMu sync.Mutex
	performanceWindows   = map[string]PerformanceWindowReader{}
)

// PerformanceWindowAdd names a window for the sampler, which reads its processes at each sample. Naming a window again replaces its reader.
func PerformanceWindowAdd(window string, read PerformanceWindowReader) {
	performanceWindowsMu.Lock()
	performanceWindows[window] = read
	performanceWindowsMu.Unlock()
}

// PerformanceWindowRemove removes a window from the registry when it closes; a name that is not registered is ignored.
func PerformanceWindowRemove(window string) {
	performanceWindowsMu.Lock()
	delete(performanceWindows, window)
	performanceWindowsMu.Unlock()
}

// PerformanceSurface stores a phase of the life of a surface (`created`, `placed`, `destroyed`) as the event `surface` of
// the trace. A placement adds the frame the host gave the native view and whether the view is visible.
func PerformanceSurface(phase, surface string, placement *Placement) {
	PerformanceObserve("host", func() map[string]any { return surfaceRecord(phase, surface, placement) })
}

// surfaceRecord is the event `surface` of a phase of the life of a surface. A placement adds the frame the host gave the native view,
// whether the view is visible, and for a visible view the backing scale whose device pixels the host fitted the frame to.
func surfaceRecord(phase, surface string, placement *Placement) map[string]any {
	record := map[string]any{"event": "surface", "phase": phase, "surface": surface}
	if placement != nil {
		record["x"], record["y"], record["w"], record["h"] = placement.X, placement.Y, placement.W, placement.H
		record["visible"] = placement.Visible
		if placement.Visible {
			record["scale"] = placement.Scale
		}
	}
	return record
}

// PerformanceSamplerRunning reports whether the sampler of the trace runs.
func PerformanceSamplerRunning() bool {
	samplerMu.Lock()
	defer samplerMu.Unlock()
	return samplerStop != nil
}

// PerformanceMemory is the memory event of pid that the sampler records.
// When the read fails, it records that error instead of a size.
func PerformanceMemory(pid int) map[string]any {
	footprint, err := processFootprint(pid)
	if err != nil {
		return map[string]any{"event": "memory", "error": err.Error()}
	}
	record := map[string]any{"event": "memory", "rss_host_kb": footprint.Resident}
	addFootprint(record, footprint)
	return record
}
