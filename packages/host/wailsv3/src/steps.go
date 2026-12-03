package adapter

import (
	"runtime"
	"strings"
	"sync"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// stepQueueSize bounds the step records that wait for their report; a step that finds the queue full is counted as lost.
const stepQueueSize = 4096

// stepMessage is a record to report, or, with drained set, a flush that the reporter answers after the records before it.
type stepMessage struct {
	record  host.StepRecord
	drained chan struct{}
}

// steps records the steps of the main thread that the host hands to Wails (Step and Post) while a recording runs. The fork of
// Wails runs the Go code of every main-thread step on a worker thread while the main thread waits (mainthread_darwin.h), so a
// step holds the main thread from its entry to its return. A step hands its record to a reporter goroutine, so the report does
// not run inside the step. The callbacks that AppKit and WebKit hand to Go through the fork are not recorded: the fork reports
// none of them.
var steps struct {
	mu    sync.Mutex
	clock func() (uint64, error)
	queue chan stepMessage
	lost  func(uint64)
}

// recorded wraps task so that, while a recording runs, its entry and return are recorded as a step of the kind closure, named after
// the first function of its callers outside the adapter and the main-thread wrappers of the host.
func recorded(task func()) func() {
	steps.mu.Lock()
	queue, clock, lost := steps.queue, steps.clock, steps.lost
	steps.mu.Unlock()
	if queue == nil {
		return task
	}
	callback := stepCaller()
	return func() {
		entry, entryErr := clock()
		task()
		back, backErr := clock()
		if entryErr != nil || backErr != nil {
			// A step whose time could not be read is lost, and the recording tells the count.
			lost(1)
			return
		}
		record := host.StepRecord{Kind: "closure", Callback: callback, Entry: entry, Return: back, Wait: back - entry}
		steps.mu.Lock()
		defer steps.mu.Unlock()
		if steps.queue != queue {
			return
		}
		select {
		case queue <- stepMessage{record: record}:
		default:
			lost(1)
		}
	}
}

// stepCaller names the first function that requested the step outside this package and the main-thread wrappers of the host.
func stepCaller() string {
	pcs := make([]uintptr, 16)
	frames := runtime.CallersFrames(pcs[:runtime.Callers(3, pcs)])
	for {
		frame, more := frames.Next()
		name := frame.Function
		if !strings.Contains(name, "/packages/host/wailsv3/src.") && !strings.HasSuffix(name, ".mainThreadStep") &&
			!strings.HasSuffix(name, ".mainThreadPost") && !strings.Contains(name, ".mainThreadResult") {
			return name
		}
		if !more {
			return name
		}
	}
}

// RecordSteps has the steps that the host hands to the main thread recorded and given to report until stop returns; flush returns
// after report received each step that returned before it. A step that the platform clock could not time, or that found the
// queue full, is counted to lost. The steps are timed with the clock of the registered platform, so without a registered platform
// RecordSteps returns its error and records nothing.
func (Framework) RecordSteps(report func(host.StepRecord), lost func(uint64)) (flush, stop func(), err error) {
	system, err := platform.Current()
	if err != nil {
		return nil, nil, err
	}
	queue := make(chan stepMessage, stepQueueSize)
	done := make(chan struct{})
	routine.Go("step-records", func() {
		defer close(done)
		for message := range queue {
			if message.drained != nil {
				close(message.drained)
				continue
			}
			report(message.record)
		}
	})
	steps.mu.Lock()
	steps.clock, steps.queue, steps.lost = system.MonotonicNanos, queue, lost
	steps.mu.Unlock()
	flush = func() {
		drained := make(chan struct{})
		steps.mu.Lock()
		running := steps.queue == queue
		if running {
			// The flush waits for room behind the records before it, so it never counts as lost.
			queue <- stepMessage{drained: drained}
		}
		steps.mu.Unlock()
		if running {
			<-drained
		}
	}
	stop = func() {
		steps.mu.Lock()
		if steps.queue == queue {
			steps.queue = nil
			close(queue)
		}
		steps.mu.Unlock()
		<-done
	}
	return flush, stop, nil
}
