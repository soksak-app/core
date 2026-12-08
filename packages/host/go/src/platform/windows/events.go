//go:build windows

package windows

import (
	"errors"
	"fmt"
	"math"
	"sync"
	"unsafe"

	sys "golang.org/x/sys/windows"
)

var procQueryUnbiasedInterruptTimePrecise = sys.NewLazySystemDLL("kernelbase.dll").NewProc("QueryUnbiasedInterruptTimePrecise")

// MonotonicNanos reads the interrupt time of the system without the time that the machine slept, in nanoseconds:
// QueryUnbiasedInterruptTimePrecise, whose unit is 100 ns (`mono_ns` of docs/spec/logging.md#event). It is the same clock for every
// process of one boot, and it does not step.
func (implementation) MonotonicNanos() (uint64, error) {
	if err := procQueryUnbiasedInterruptTimePrecise.Find(); err != nil {
		return 0, fmt.Errorf("monotonic clock: %w", err)
	}
	var units uint64
	// silent: QueryUnbiasedInterruptTimePrecise returns void and sets no last error, so Call has no result and no error to read.
	procQueryUnbiasedInterruptTimePrecise.Call(uintptr(unsafe.Pointer(&units)))
	if units == 0 {
		return 0, errors.New("monotonic clock returned zero")
	}
	if units > math.MaxUint64/100 {
		return 0, fmt.Errorf("monotonic clock: %d units of 100 ns exceed the nanoseconds of uint64", units)
	}
	return units * 100, nil
}

// Windows has no native library: the platform code of the host records its observations in the host event log, so the native ring
// holds nothing yet and refuses nothing, and its wake is an event that the layer sets when its ring holds something
// (docs/spec/logging.md#writers). The boot identifier and the
// policy are checked as the native layer of macOS and Linux checks them.

// PullNativeEvents pulls the native ring, which holds nothing on Windows.
func (implementation) PullNativeEvents(buffer []byte) (int, error) {
	if len(buffer) == 0 {
		return 0, errors.New("pull native events: the buffer is empty")
	}
	return 0, nil
}

// nativeWake is the wake of the native ring of Windows: an auto-reset event object that the platform creates at the first call of
// NativeEventWake and keeps for the life of the process, and that the native layer of the platform sets when its ring holds a
// record or a loss (docs/spec/logging.md#writers).
var nativeWake struct {
	sync.Mutex
	event sys.Handle
}

// NativeEventWake returns the handle of the event of the wake of the native ring, which every writer of the process shares.
func (implementation) NativeEventWake() (int, error) {
	nativeWake.Lock()
	defer nativeWake.Unlock()
	if nativeWake.event == 0 {
		event, err := sys.CreateEvent(nil, 0, 0, nil)
		if err != nil {
			return 0, fmt.Errorf("native event wake: CreateEvent: %w", err)
		}
		nativeWake.event = event
	}
	return int(nativeWake.event), nil
}

// NativeEventWaiter waits for the event of the wake without a timer; the wait of an auto-reset event takes its set.
func (implementation) NativeEventWaiter(wake int) func() error {
	return func() error {
		result, err := sys.WaitForSingleObject(sys.Handle(wake), sys.INFINITE)
		switch {
		case err != nil:
			return fmt.Errorf("native event wake: %w", err)
		case result != sys.WAIT_OBJECT_0:
			return fmt.Errorf("native event wake: the wait answered %#x", result)
		}
		return nil
	}
}

// TakeNativeEventLoss returns the events and bytes that the native ring refused, which are none on Windows.
func (implementation) TakeNativeEventLoss(uint8) (uint64, uint64, error) { return 0, 0, nil }

// SetNativeEventPolicy checks the policy as the native layer checks it: each level is -1 to 4.
func (implementation) SetNativeEventPolicy(levels [5]int8) error {
	for _, level := range levels {
		if level < -1 || level > 4 {
			return fmt.Errorf("set native event policy: the Windows platform refused %v (a level is -1 to 4)", levels)
		}
	}
	return nil
}

// SetEventBoot checks the boot identifier as the native layer checks it: 1 to 64 letters, digits, '-' and '_'.
func (implementation) SetEventBoot(boot string) error {
	valid := len(boot) >= 1 && len(boot) <= 64
	for i := 0; valid && i < len(boot); i++ {
		c := boot[i]
		valid = c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || c == '-' || c == '_'
	}
	if !valid {
		return fmt.Errorf("set event boot: the Windows platform refused %q (letters, digits, '-' and '_', at most 64 bytes)", boot)
	}
	return nil
}

// FlushNativeObservers stores the summaries of the counted sources of the native observers, of which Windows has none.
func (implementation) FlushNativeObservers() error { return nil }
