//go:build windows

package windows

// The activity that the host holds while a connection of its endpoint is open (docs/spec/endpoint.md#transport). On Windows it is
// the power throttling of the process: the system runs a process that it judges to be in the background in the efficiency mode
// (EcoQoS), on efficient processors and at lower clock speeds. While held, the process controls the execution speed and turns the
// throttling off; the release returns the decision to the system.

import (
	"fmt"
	"unsafe"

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

// HoldConnectionActivity turns the power throttling of the process off while held, and returns its decision to the system when
// released; a call that requests the current state changes nothing.
func (implementation) HoldConnectionActivity(held bool) error {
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
