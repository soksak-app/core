//go:build darwin

package darwin

import (
	"fmt"
	"os"
	"unsafe"
)

func (implementation) PullNativeEvents(buffer []byte) (int, error) {
	if len(buffer) == 0 {
		return 0, fmt.Errorf("pull native events: the buffer is empty")
	}
	return int(native.SpEventDrain((*uint8)(unsafe.Pointer(&buffer[0])), uint64(len(buffer)))), nil
}

func (implementation) NativeEventWake() (int, error) {
	descriptor := int(native.SpEventWakeFd())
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
	loss := native.SpEventTakeLoss(uint8(channel))
	return uint64(loss.Events), uint64(loss.Bytes), nil
}

func (implementation) SetNativeEventPolicy(levels [5]int8) error {
	if !bool(native.SpEventSetPolicy((*int8)(unsafe.Pointer(&levels[0])))) {
		return fmt.Errorf("set native event policy: the native library refused %v (a level is -1 to 4)", levels)
	}
	return nil
}

func (implementation) MonotonicNanos() (uint64, error) {
	// A framework adapter may time a step of the main thread before host preparation selects the platform.
	if err := ensureNative(); err != nil {
		return 0, err
	}
	return uint64(native.SpMonoNs()), nil
}

func (implementation) SetEventBoot(boot string) error {
	cboot := native.CString(boot)
	defer native.Free(unsafe.Pointer(cboot))
	if !bool(native.SpEventSetBoot(cboot)) {
		return fmt.Errorf("set event boot: the native library refused %q (letters, digits, '-' and '_', at most 64 bytes)", boot)
	}
	return nil
}

func (implementation) FlushNativeObservers() error {
	native.SpObserveFlush()
	return nil
}

func (implementation) ObserveActivity() error {
	// The native functions are installed when the native provider starts, which the observers need before the host starts.
	if err := ensureNative(); err != nil {
		return err
	}
	native.MainSpObserveActivity()
	return nil
}
