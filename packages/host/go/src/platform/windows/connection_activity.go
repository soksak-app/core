//go:build windows

package windows

// The activity that the host holds while a connection of its endpoint is open (docs/spec/endpoint.md#transport). On Windows it is
// the power throttling of the process: the system runs a process that it judges to be in the background in the efficiency mode
// (EcoQoS), on efficient processors and at lower clock speeds. While held, the process controls the execution speed and turns the
// throttling off; the release returns the decision to the system. Windows has no native library, so this file records each change
// as native.connection.activity with held, as the native library of macOS and Linux does.

import (
	"fmt"
	"sync"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"golang.org/x/sys/windows"
)

// powerThrottlingState is PROCESS_POWER_THROTTLING_STATE of processthreadsapi.h, which x/sys/windows does not declare.
type powerThrottlingState struct {
	Version     uint32
	ControlMask uint32
	StateMask   uint32
}

const (
	// processPowerThrottling is ProcessPowerThrottling of PROCESS_INFORMATION_CLASS.
	processPowerThrottling = 4
	// powerThrottlingCurrentVersion is PROCESS_POWER_THROTTLING_CURRENT_VERSION.
	powerThrottlingCurrentVersion = 1
	// powerThrottlingExecutionSpeed is PROCESS_POWER_THROTTLING_EXECUTION_SPEED.
	powerThrottlingExecutionSpeed = 1
)

// setProcessInformation is SetProcessInformation of kernel32, which x/sys/windows does not declare.
var setProcessInformation = windows.NewLazySystemDLL("kernel32.dll").NewProc("SetProcessInformation")

// connectionActivity is the state of the hold. The record of a change follows the change under its lock, so the records of the
// changes keep their order.
var connectionActivity struct {
	sync.Mutex
	held bool
}

// HoldConnectionActivity turns the power throttling of the process off while held, and returns its decision to the system when
// released, and records each change as native.connection.activity; a call that requests the current state changes and records
// nothing.
func (implementation) HoldConnectionActivity(held bool) error {
	connectionActivity.Lock()
	defer connectionActivity.Unlock()
	if held == connectionActivity.held {
		return nil
	}
	if err := setPowerThrottling(held); err != nil {
		return err
	}
	connectionActivity.held = held
	platform.RecordNative("info", "native.connection.activity", map[string]any{"held": held})
	return nil
}

// setPowerThrottling turns the power throttling of the process off when held, and returns its decision to the system otherwise.
func setPowerThrottling(held bool) error {
	state := powerThrottlingState{Version: powerThrottlingCurrentVersion}
	if held {
		state.ControlMask = powerThrottlingExecutionSpeed
	}
	result, _, err := setProcessInformation.Call(uintptr(windows.CurrentProcess()), processPowerThrottling,
		uintptr(unsafe.Pointer(&state)), unsafe.Sizeof(state))
	if result == 0 {
		return fmt.Errorf("cannot set the power throttling of the process: %w", err)
	}
	return nil
}
