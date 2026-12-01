package adapter

import (
	"runtime"
	"strings"
	"sync"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// steps records the steps of the main thread that the host hands to Wails (Step and Post) while a recording runs. The fork of
// Wails runs the Go code of every main-thread step on a worker thread while the main thread waits (mainthread_darwin.h), so a
// step holds the main thread from its entry to its return. The callbacks that AppKit and WebKit hand to Go through the fork are
// not recorded: the fork reports none of them.
var steps struct {
	mu      sync.Mutex
	on      bool
	clock   func() (uint64, error)
	report  func(host.StepRecord)
	lost    func(uint64)
	records []host.StepRecord
}

// recorded wraps task so that, while a recording runs, its entry and return are recorded as a step of the kind closure, named after
// the first function of its callers outside the adapter and the main-thread wrappers of the host.
func recorded(task func()) func() {
	steps.mu.Lock()
	on, clock := steps.on, steps.clock
	steps.mu.Unlock()
	if !on {
		return task
	}
	callback := stepCaller()
	return func() {
		entry, entryErr := clock()
		task()
		back, backErr := clock()
		steps.mu.Lock()
		defer steps.mu.Unlock()
		if !steps.on {
			return
		}
		if entryErr != nil || backErr != nil {
			// A step whose time could not be read is lost, and the recording tells the count.
			steps.lost(1)
			return
		}
		steps.records = append(steps.records, host.StepRecord{Kind: "closure", Callback: callback, Entry: entry, Return: back, Wait: back - entry})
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

// RecordSteps has the steps that the host hands to the main thread recorded until stop returns; flush gives the records so far to
// report. A step that the platform clock could not time is counted to lost.
func (Framework) RecordSteps(report func(host.StepRecord), lost func(uint64)) (flush, stop func()) {
	system, err := platform.Current()
	if err != nil {
		lost(1)
		return func() {}, func() {}
	}
	steps.mu.Lock()
	steps.on, steps.clock, steps.report, steps.lost, steps.records = true, system.MonotonicNanos, report, lost, nil
	steps.mu.Unlock()
	drain := func() {
		steps.mu.Lock()
		records := steps.records
		steps.records = nil
		steps.mu.Unlock()
		for _, record := range records {
			report(record)
		}
	}
	return drain, func() {
		steps.mu.Lock()
		steps.on = false
		steps.mu.Unlock()
		drain()
	}
}
