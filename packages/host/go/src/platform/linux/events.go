//go:build linux

package linux

// The event ring, its clock and the activity observers of the native library (event_ring.h, observe.h).

import (
	"fmt"
	"os"
	"structs"
)

// eventRingLoss is sp_event_ring_loss of event_ring.h.
type eventRingLoss struct {
	_      structs.HostLayout
	events uint64
	bytes  uint64
}

var (
	spEventDrain          func(buffer *byte, capacity uintptr) uintptr
	spEventWakeFd         func() int32
	spEventTakeLoss       func(channel uint8) eventRingLoss
	spEventSetPolicy      func(levels *int8) bool
	mainSpObserveActivity func()
	spObserveFlush        func()
	spMonoNs              func() uint64
	spEventSetBoot        func(boot string) bool
)

func init() {
	bind("sp_event_drain", &spEventDrain)
	bind("sp_event_wake_fd", &spEventWakeFd)
	bind("sp_event_take_loss", &spEventTakeLoss)
	bind("sp_event_set_policy", &spEventSetPolicy)
	bind("main_sp_observe_activity", &mainSpObserveActivity)
	bind("sp_observe_flush", &spObserveFlush)
	bind("sp_mono_ns", &spMonoNs)
	bind("sp_event_set_boot", &spEventSetBoot)
}

func (implementation) PullNativeEvents(buffer []byte) (int, error) {
	if len(buffer) == 0 {
		return 0, fmt.Errorf("pull native events: the buffer is empty")
	}
	return int(spEventDrain(&buffer[0], uintptr(len(buffer)))), nil
}

func (implementation) NativeEventWake() (int, error) {
	descriptor := int(spEventWakeFd())
	if descriptor < 0 {
		return 0, fmt.Errorf("native event wake: the pipe cannot be made")
	}
	return descriptor, nil
}

// NativeEventWaiter reads the pipe of the wake through one file, whose read sleeps in the runtime poller until a native thread
// writes the pipe. The file stays reachable in the waiter, so the collector never closes the descriptor of the library.
func (implementation) NativeEventWaiter(wake int) func() error {
	pipe := os.NewFile(uintptr(wake), "native event wake")
	buffer := make([]byte, 64)
	return func() error {
		_, err := pipe.Read(buffer)
		return err
	}
}

func (implementation) TakeNativeEventLoss(channel uint8) (uint64, uint64, error) {
	loss := spEventTakeLoss(channel)
	return loss.events, loss.bytes, nil
}

func (implementation) SetNativeEventPolicy(levels [5]int8) error {
	if !spEventSetPolicy(&levels[0]) {
		return fmt.Errorf("set native event policy: the native library refused %v (a level is -1 to 4)", levels)
	}
	return nil
}

func (implementation) MonotonicNanos() (uint64, error) {
	// A framework adapter may time a step of the main thread before host preparation selects the platform.
	if err := ensureNative(); err != nil {
		return 0, err
	}
	return spMonoNs(), nil
}

func (implementation) SetEventBoot(boot string) error {
	if err := withoutNul("set event boot: the boot identifier", boot); err != nil {
		return err
	}
	if !spEventSetBoot(boot) {
		return fmt.Errorf("set event boot: the native library refused %q (letters, digits, '-' and '_', at most 64 bytes)", boot)
	}
	return nil
}

func (implementation) FlushNativeObservers() error {
	spObserveFlush()
	return nil
}

func (implementation) ObserveActivity() error {
	// The observers need the start of the library before the host starts.
	if err := ensureNative(); err != nil {
		return err
	}
	mainSpObserveActivity()
	return nil
}
