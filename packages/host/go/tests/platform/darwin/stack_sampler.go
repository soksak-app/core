//go:build darwin

// Package darwin samples the stack pointer of the main thread for the tests of the Go framework adapters (docs/spec/hosts.md, main
// thread of the Wails host). The sampler reads the stack pointer of the main thread as the collector of a JavaScriptCore VM reads it when it scans a
// thread (captureStack in MachineStackMarker.cpp): it suspends the thread with thread_suspend, reads its registers with
// thread_get_state and resumes it. A sample whose stack pointer lies outside the stack of the main thread is a moment in which
// the main thread runs on a stack that the Go heap holds. The package also records the activities of the main run loop with the
// counts of the stall watch of the native library, which the stall check of both adapters reads through Native (stallcheck).
package darwin

import (
	"fmt"
	"time"

	testabi "github.com/soksak-app/core/packages/host/go/tests/platform/darwin/abi"
	"github.com/soksak-app/core/packages/host/go/tests/platform/stallcheck"
)

// Phases is the number of phases that the sampler counts apart.
const Phases = int(testabi.SP_HOST_TEST_SAMPLER_PHASES)

// PhaseCount is what the sampler counted while one phase was set: the samples, the samples whose stack pointer was outside the
// stack of the main thread, and the stack pointer of the first such sample.
type PhaseCount struct {
	Samples      uint64
	Outside      uint64
	FirstOutside uintptr
}

// CaptureMainThread records the calling thread as the thread that the sampler samples; it fails on a thread other than the main
// thread.
func CaptureMainThread() error {
	functions, err := installedNativeFunctions()
	if err != nil {
		return err
	}
	if functions.SpHostTestSamplerCaptureMain() == 0 {
		return fmt.Errorf("sampler: the calling thread is not the main thread")
	}
	return nil
}

// StartSampler starts the thread that samples the main thread. It samples only while a phase is set.
func StartSampler() error {
	functions, err := installedNativeFunctions()
	if err != nil {
		return err
	}
	if result := functions.SpHostTestSamplerStart(); result != 0 {
		return fmt.Errorf("sampler: pthread_create returned %d", int(result))
	}
	return nil
}

// SetPhase sets the phase that the next samples count for; -1 stops the sampling.
func SetPhase(phase int) {
	functions := requireNativeFunctions()
	if phase >= Phases {
		panic(fmt.Sprintf("sampler: phase %d is not below %d", phase, Phases))
	}
	functions.SpHostTestSamplerSetPhase(int32(phase))
}

// StopSampler ends the sampling thread and returns the count of each phase. A failed suspend, read or resume is an error, with the
// number of failures and the last kernel result.
func StopSampler() ([]PhaseCount, error) {
	functions, err := installedNativeFunctions()
	if err != nil {
		return nil, err
	}
	if result := functions.SpHostTestSamplerStop(); result != 0 {
		return nil, fmt.Errorf("sampler: pthread_join returned %d", int(result))
	}
	counts := make([]PhaseCount, Phases)
	for phase := range counts {
		counts[phase] = PhaseCount{
			Samples:      uint64(functions.SpHostTestSamplerPhaseSamples(int32(phase))),
			Outside:      uint64(functions.SpHostTestSamplerPhaseOutside(int32(phase))),
			FirstOutside: uintptr(functions.SpHostTestSamplerPhaseFirstOutside(int32(phase))),
		}
	}
	if failures := uint64(functions.SpHostTestSamplerFailureCount()); failures > 0 {
		return counts, fmt.Errorf("sampler: %d thread calls failed, the last with kernel result %d", failures, int(functions.SpHostTestSamplerFailureLast()))
	}
	return counts, nil
}

var runLoopActivityNames = map[int32]string{
	int32(testabi.SP_HOST_TEST_RUN_LOOP_ENTRY):          "entry",
	int32(testabi.SP_HOST_TEST_RUN_LOOP_BEFORE_TIMERS):  "timers",
	int32(testabi.SP_HOST_TEST_RUN_LOOP_BEFORE_SOURCES): "sources",
	int32(testabi.SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING): "wait",
	int32(testabi.SP_HOST_TEST_RUN_LOOP_AFTER_WAITING):  "wake",
	int32(testabi.SP_HOST_TEST_RUN_LOOP_EXIT):           "exit",
}

// StartRunLoopRecorder installs the recorder of the main run loop at its first call and keeps every activity from now on.
func StartRunLoopRecorder() {
	functions := requireNativeFunctions()
	functions.SpHostTestRecorderStart()
}

// StopRunLoopRecorder stops keeping activities and returns those that it kept, in their order; it fails when the recorder could
// not keep every activity.
func StopRunLoopRecorder() ([]stallcheck.RunLoopActivity, error) {
	functions, err := installedNativeFunctions()
	if err != nil {
		return nil, err
	}
	count := uint64(functions.SpHostTestRecorderStop())
	activities := make([]stallcheck.RunLoopActivity, 0, count)
	for index := uint64(0); index < count; index++ {
		var at uint64
		var activity, defaultMode, hasTimer int32
		var timerIn int64
		var sentInWait, answered uint64
		if functions.SpHostTestRecorderEntryAt(uint64(index), &at, &activity, &defaultMode, &hasTimer, &timerIn, &sentInWait, &answered) == 0 {
			return activities, fmt.Errorf("run loop recorder: entry %d is incomplete", index)
		}
		name, known := runLoopActivityNames[int32(activity)]
		if !known {
			name = fmt.Sprintf("activity %d", int(activity))
		}
		activities = append(activities, stallcheck.RunLoopActivity{At: time.Duration(at), Activity: name, DefaultMode: defaultMode != 0,
			HasTimer: hasTimer != 0, TimerIn: time.Duration(timerIn), SentInWait: uint64(sentInWait), Answered: uint64(answered)})
	}
	if dropped := uint64(functions.SpHostTestRecorderDropped()); dropped > 0 {
		return activities, fmt.Errorf("run loop recorder: %d activities beyond its %d", dropped, int(testabi.SP_HOST_TEST_RECORDER_CAPACITY))
	}
	return activities, nil
}

// ReadStallCounts returns the counts of the stall watch.
func ReadStallCounts() stallcheck.StallCounts {
	functions := requireNativeFunctions()
	var sent, sentInWait, answered uint64
	functions.SpHostTestReadStallCounts(&sent, &sentInWait, &answered)
	return stallcheck.StallCounts{Sent: uint64(sent), SentInWait: uint64(sentInWait), Answered: uint64(answered)}
}

// SetSendInNextWait sets the fault injection of the watch: the next wait of the watch that finds the run loop waiting sends a
// heartbeat into it instead of blocking.
func SetSendInNextWait(send bool) {
	functions := requireNativeFunctions()
	functions.SpHostTestSetSendInNextWait(bool(send))
}

// StackBounds returns the lowest and the highest address of the stack of the main thread.
func StackBounds() (low, high uintptr) {
	functions := requireNativeFunctions()
	return uintptr(functions.SpHostTestSamplerStackLow()), uintptr(functions.SpHostTestSamplerStackHigh())
}

// Native gives the stall check (stallcheck.CheckStallWatch) the counts of the stall watch and the recorder of the main run loop of
// macOS.
type Native struct{}

func (Native) ReadStallCounts() stallcheck.StallCounts { return ReadStallCounts() }
func (Native) SetSendInNextWait(send bool)             { SetSendInNextWait(send) }
func (Native) StartRunLoopRecorder()                   { StartRunLoopRecorder() }
func (Native) StopRunLoopRecorder() ([]stallcheck.RunLoopActivity, error) {
	return StopRunLoopRecorder()
}
