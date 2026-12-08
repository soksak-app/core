//go:build linux

package linux

// The sampler of the stack pointer of the main thread for the tests of the Go framework adapters on Linux (docs/spec/hosts.md, main
// thread of the Wails host), with the contract of the functions of the same names of the darwin package
// (tests/platform/darwin/stack_sampler.go). The functions call the sampler of the native test interface of Linux
// (packages/native/tests/platform/linux/support/host_test_api.h), which reads the stack pointer of a running main thread through
// the sample signal of the library and that of a main thread that waits in the kernel from /proc. A sample whose stack pointer lies
// outside the stack of the main thread is a moment in which the main thread runs on a stack that the Go heap holds. The package
// also records the waits and the wakes of the default GLib main context with the counts of the stall watch of the native library,
// which the stall check of both adapters reads through Native (stallcheck).

import (
	"fmt"
	"sync"
	"time"

	"github.com/ebitengine/purego"

	"github.com/soksak-app/core/packages/host/go/tests/platform/stallcheck"
)

// Phases is the number of phases that the sampler counts apart (SP_HOST_TEST_SAMPLER_PHASES).
const Phases = 8

// recorderCapacity is SP_HOST_TEST_RECORDER_CAPACITY, the number of activities that the recorder keeps.
const recorderCapacity = 4096

// The activities of the recorder (SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING and SP_HOST_TEST_RUN_LOOP_AFTER_WAITING).
var runLoopActivityNames = map[int32]string{1: "wait", 2: "wake"}

// PhaseCount is what the sampler counted while one phase was set: the samples, the samples whose stack pointer was outside the
// stack of the main thread, and the stack pointer of the first such sample.
type PhaseCount struct {
	Samples      uint64
	Outside      uint64
	FirstOutside uintptr
}

// samplerTestLibrary is the soname of the native test library, which the dynamic loader finds through the run path of the test
// executable (tests/platform/window_linux.go). The counts and the fault injection of the stall watch are functions of the shared
// object of the native library, which the test library links, so they are found through the handle of the test library.
const samplerTestLibrary = "libsoksak-linux-host-test.so"

var sampler struct {
	once sync.Once
	err  error

	captureMain       func() int32
	start             func() int32
	stop              func() int32
	setPhase          func(phase int32)
	phaseSamples      func(phase int32) uint64
	phaseOutside      func(phase int32) uint64
	phaseFirstOutside func(phase int32) uintptr
	failureCount      func() uint64
	failureLast       func() int32
	stackLow          func() uintptr
	stackHigh         func() uintptr
	recorderStart     func()
	recorderStop      func() uint64
	recorderDropped   func() uint64
	recorderEntryAt   func(index uint64, at *uint64, activity, defaultMode, hasTimer *int32, timerIn *int64, sentInWait, answered *uint64) int32
	stallCounts       func(sent, sentInWait, answered *uint64)
	setSendInNextWait func(send bool)
	event             func(eventClass, level uint8, name, fields *byte) bool
}

// samplerFunctions loads the test library once and binds the functions of the sampler, the recorder, the stall watch and the
// producer of the native event ring; a failure of the load is the answer of every later call.
func samplerFunctions() error {
	sampler.once.Do(func() {
		library, err := purego.Dlopen(samplerTestLibrary, purego.RTLD_NOW|purego.RTLD_LOCAL)
		if err != nil {
			sampler.err = fmt.Errorf("sampler: load the native test library %s: %w", samplerTestLibrary, err)
			return
		}
		for _, each := range []struct {
			symbol   string
			function any
		}{
			{"sp_host_test_sampler_capture_main", &sampler.captureMain},
			{"sp_host_test_sampler_start", &sampler.start},
			{"sp_host_test_sampler_stop", &sampler.stop},
			{"sp_host_test_sampler_set_phase", &sampler.setPhase},
			{"sp_host_test_sampler_phase_samples", &sampler.phaseSamples},
			{"sp_host_test_sampler_phase_outside", &sampler.phaseOutside},
			{"sp_host_test_sampler_phase_first_outside", &sampler.phaseFirstOutside},
			{"sp_host_test_sampler_failure_count", &sampler.failureCount},
			{"sp_host_test_sampler_failure_last", &sampler.failureLast},
			{"sp_host_test_sampler_stack_low", &sampler.stackLow},
			{"sp_host_test_sampler_stack_high", &sampler.stackHigh},
			{"sp_host_test_recorder_start", &sampler.recorderStart},
			{"sp_host_test_recorder_stop", &sampler.recorderStop},
			{"sp_host_test_recorder_dropped", &sampler.recorderDropped},
			{"sp_host_test_recorder_entry_at", &sampler.recorderEntryAt},
			{"sp_stall_counts", &sampler.stallCounts},
			{"sp_stall_set_send_in_next_wait_for_test", &sampler.setSendInNextWait},
			{"sp_event", &sampler.event},
		} {
			address, err := purego.Dlsym(library, each.symbol)
			if err != nil {
				sampler.err = fmt.Errorf("sampler: native test symbol %s: %w", each.symbol, err)
				return
			}
			purego.RegisterFunc(each.function, address)
		}
	})
	return sampler.err
}

// requireSamplerFunctions panics when the test library is not loaded, for the functions without an error result.
func requireSamplerFunctions() {
	if err := samplerFunctions(); err != nil {
		panic(err)
	}
}

// CaptureMainThread records the calling thread as the thread that the sampler samples; it fails on a thread other than the main
// thread.
func CaptureMainThread() error {
	if err := samplerFunctions(); err != nil {
		return err
	}
	if sampler.captureMain() == 0 {
		return fmt.Errorf("sampler: the calling thread is not the main thread")
	}
	return nil
}

// StartSampler starts the thread that samples the main thread. It samples only while a phase is set.
func StartSampler() error {
	if err := samplerFunctions(); err != nil {
		return err
	}
	if result := sampler.start(); result != 0 {
		return fmt.Errorf("sampler: the start returned %d", int(result))
	}
	return nil
}

// SetPhase sets the phase that the next samples count for; -1 stops the sampling.
func SetPhase(phase int) {
	requireSamplerFunctions()
	if phase >= Phases {
		panic(fmt.Sprintf("sampler: phase %d is not below %d", phase, Phases))
	}
	sampler.setPhase(int32(phase))
}

// StopSampler ends the sampling thread and returns the count of each phase. A failed read is an error, with the number of failures
// and the last negative error number.
func StopSampler() ([]PhaseCount, error) {
	if err := samplerFunctions(); err != nil {
		return nil, err
	}
	if result := sampler.stop(); result != 0 {
		return nil, fmt.Errorf("sampler: pthread_join returned %d", int(result))
	}
	counts := make([]PhaseCount, Phases)
	for phase := range counts {
		counts[phase] = PhaseCount{
			Samples:      sampler.phaseSamples(int32(phase)),
			Outside:      sampler.phaseOutside(int32(phase)),
			FirstOutside: sampler.phaseFirstOutside(int32(phase)),
		}
	}
	if failures := sampler.failureCount(); failures > 0 {
		return counts, fmt.Errorf("sampler: %d reads of the main thread failed, the last with %d", failures, int(sampler.failureLast()))
	}
	return counts, nil
}

// StackBounds returns the lowest and the highest address of the stack of the main thread.
func StackBounds() (low, high uintptr) {
	requireSamplerFunctions()
	return sampler.stackLow(), sampler.stackHigh()
}

// StartRunLoopRecorder clears the recorder of the default main context and keeps every wait and wake from now on.
func StartRunLoopRecorder() {
	requireSamplerFunctions()
	sampler.recorderStart()
}

// StopRunLoopRecorder stops keeping activities and returns those that it kept, in their order; it fails when the recorder could
// not keep every activity.
func StopRunLoopRecorder() ([]stallcheck.RunLoopActivity, error) {
	if err := samplerFunctions(); err != nil {
		return nil, err
	}
	count := sampler.recorderStop()
	activities := make([]stallcheck.RunLoopActivity, 0, count)
	for index := uint64(0); index < count; index++ {
		var at, sentInWait, answered uint64
		var activity, defaultMode, hasTimer int32
		var timerIn int64
		if sampler.recorderEntryAt(index, &at, &activity, &defaultMode, &hasTimer, &timerIn, &sentInWait, &answered) == 0 {
			return activities, fmt.Errorf("run loop recorder: entry %d is incomplete", index)
		}
		name, known := runLoopActivityNames[activity]
		if !known {
			name = fmt.Sprintf("activity %d", int(activity))
		}
		activities = append(activities, stallcheck.RunLoopActivity{At: time.Duration(at), Activity: name, DefaultMode: defaultMode != 0,
			HasTimer: hasTimer != 0, TimerIn: time.Duration(timerIn), SentInWait: sentInWait, Answered: answered})
	}
	if dropped := sampler.recorderDropped(); dropped > 0 {
		return activities, fmt.Errorf("run loop recorder: %d activities beyond its %d", dropped, recorderCapacity)
	}
	return activities, nil
}

// ReadStallCounts returns the counts of the stall watch.
func ReadStallCounts() stallcheck.StallCounts {
	requireSamplerFunctions()
	var counts stallcheck.StallCounts
	sampler.stallCounts(&counts.Sent, &counts.SentInWait, &counts.Answered)
	return counts
}

// SetSendInNextWait sets the fault injection of the watch: the next wait of the watch that finds the main context waiting wakes it
// once instead of blocking.
func SetSendInNextWait(send bool) {
	requireSamplerFunctions()
	sampler.setSendInNextWait(send)
}

// Native gives the stall check (stallcheck.CheckStallWatch) the counts of the stall watch and the recorder of the default main
// context of Linux.
type Native struct{}

func (Native) ReadStallCounts() stallcheck.StallCounts { return ReadStallCounts() }
func (Native) SetSendInNextWait(send bool)             { SetSendInNextWait(send) }
func (Native) StartRunLoopRecorder()                   { StartRunLoopRecorder() }
func (Native) StopRunLoopRecorder() ([]stallcheck.RunLoopActivity, error) {
	return StopRunLoopRecorder()
}
