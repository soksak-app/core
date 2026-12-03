//go:build linux

package linux

// The heartbeat of a stall of the host on Linux: the native library answers the heartbeat on the main thread in C and reads the
// state of the default GLib main context (stall_watch.h). The sample of the stacks of every thread is not implemented on Linux
// (unsupported.go).

import "fmt"

var (
	spStallHeartbeat  func(now, answered *uint64)
	spStallAwaitAwake func()
	spStallSchedule   func(priority *int32, cpu *uint64) int32
)

func init() {
	bind("sp_stall_heartbeat", &spStallHeartbeat)
	bind("sp_stall_await_awake", &spStallAwaitAwake)
	bind("sp_stall_schedule", &spStallSchedule)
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

// StallSchedule returns the scheduling priority of this process and the CPU time of its threads, in nanoseconds.
func (implementation) StallSchedule() (int32, uint64, error) {
	var priority int32
	var cpu uint64
	if code := spStallSchedule(&priority, &cpu); code != 0 {
		return 0, 0, fmt.Errorf("process schedule: errno %d", code)
	}
	return priority, cpu, nil
}
