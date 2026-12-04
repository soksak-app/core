//go:build windows

package windows

import (
	"errors"
	"fmt"
	"math"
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
	_, _, _ = procQueryUnbiasedInterruptTimePrecise.Call(uintptr(unsafe.Pointer(&units)))
	if units == 0 {
		return 0, errors.New("monotonic clock returned zero")
	}
	if units > math.MaxUint64/100 {
		return 0, fmt.Errorf("monotonic clock: %d units of 100 ns exceed the nanoseconds of uint64", units)
	}
	return units * 100, nil
}
