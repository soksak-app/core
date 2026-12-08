package platform

import (
	"errors"
	"fmt"

	"golang.org/x/sys/windows"
)

// WaitProcessExit waits for the exit of the process pid through a handle of the process, which is signaled when the process exits;
// a process that does not exist is refused by OpenProcess with ERROR_INVALID_PARAMETER and has exited.
func WaitProcessExit(pid int) error {
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("watch the exit of %d: %w", pid, err)
	}
	defer windows.CloseHandle(process)
	if _, err := windows.WaitForSingleObject(process, windows.INFINITE); err != nil {
		return fmt.Errorf("wait for the exit of %d: %w", pid, err)
	}
	return nil
}
