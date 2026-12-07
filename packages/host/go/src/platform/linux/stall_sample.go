//go:build linux

package linux

// The heartbeat and the sample of a stall of the host on Linux: the native library answers the heartbeat on the main thread in C
// and reads the state of the default GLib main context (stall_watch.h), and it samples the kernel state and the stacks of every
// thread of this process (stall_sample.h, docs/spec/hosts.md#linux-thread-sample).

import (
	"errors"
	"fmt"
	"unsafe"
)

var (
	spStallHeartbeat  func(now, answered *uint64)
	spStallAwaitAwake func()
	spStallSchedule   func(priority *int32, cpu *uint64) int32
	spStallSample     func(path *byte, nativeError **byte) bool
)

func init() {
	bind("sp_stall_heartbeat", &spStallHeartbeat)
	bind("sp_stall_await_awake", &spStallAwaitAwake)
	bind("sp_stall_schedule", &spStallSchedule)
	bind("sp_stall_sample", &spStallSample)
}

// SampleThreads writes the kernel state of every thread of this process and the stacks of the threads that answer the sample
// signal, sampled for one second, into path.
func (implementation) SampleThreads(path string) error {
	if err := withoutNul("thread sample: the path", path); err != nil {
		return err
	}
	target := strdup(path)
	if target == nil {
		return errors.New("thread sample: no memory for the copy of the path")
	}
	defer free(unsafe.Pointer(target))
	var nativeError *byte
	if sampled := spStallSample(target, &nativeError); nativeError != nil || !sampled {
		return errors.New(ownedText(nativeError))
	}
	return nil
}

// StallHeartbeat returns the time of the call and the time of the last answer, on the clock of sp_mono_ns.
func (implementation) StallHeartbeat() (uint64, uint64) {
	var now, answered uint64
	spStallHeartbeat(&now, &answered)
	return now, answered
}

// StallAwaitAwake blocks while the main context waits for an event.
func (implementation) StallAwaitAwake() {
	spStallAwaitAwake()
}

// StallMainStack is an error: the library of Linux records no turn of the main context and reads no stack of the main thread at a
// stall, so the stall record stores this error in moment_error.
func (implementation) StallMainStack() (string, error) {
	return "", errors.New("main thread state is not implemented on linux")
}

// StallSchedule returns the scheduling priority of this process and the CPU time of its threads, in nanoseconds.
func (implementation) StallSchedule() (int32, uint64, error) {
	var priority int32
	var cpu uint64
	if code := spStallSchedule(&priority, &cpu); code != 0 {
		return 0, 0, fmt.Errorf("process schedule: errno %d", code)
	}
	return priority, cpu, nil
}
