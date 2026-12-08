//go:build windows

package windows

import (
	"errors"
	"syscall"

	"sokprocesswait/platform"
)

func init() { platform.Register(runs) }

const (
	processQueryLimitedInformation = 0x1000
	stillActive                    = 259
	errorInvalidParameter          = syscall.Errno(87)
)

// runs tells whether the process pid runs: OpenProcess refuses the ID of a process that does not exist with
// ERROR_INVALID_PARAMETER, and a process that ended while a handle keeps it has an exit code other than STILL_ACTIVE.
func runs(pid int) (bool, error) {
	handle, err := syscall.OpenProcess(processQueryLimitedInformation, false, uint32(pid))
	if errors.Is(err, errorInvalidParameter) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	defer syscall.CloseHandle(handle)
	var code uint32
	if err := syscall.GetExitCodeProcess(handle, &code); err != nil {
		return false, err
	}
	return code == stillActive, nil
}
