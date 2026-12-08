//go:build windows

package windows

import (
	"syscall"

	"endedowner/platform"
)

func init() { platform.Register(startEnded) }

// startEnded starts the process, waits for its end and keeps its handle open. Windows takes the ID of an ended process again soon
// after its last handle closes, so the handle that this program holds until it exits keeps the ID from a new process, and the process
// still reads as ended: its exit code is no longer STILL_ACTIVE.
func startEnded(executable string, args ...string) (int, error) {
	pid, handle, err := syscall.StartProcess(executable, append([]string{executable}, args...), &syscall.ProcAttr{
		// StartProcess takes the three standard handles of the process; it gets those of this program.
		Files: []uintptr{uintptr(syscall.Stdin), uintptr(syscall.Stdout), uintptr(syscall.Stderr)},
	})
	if err != nil {
		return 0, err
	}
	if _, err := syscall.WaitForSingleObject(syscall.Handle(handle), syscall.INFINITE); err != nil {
		return 0, err
	}
	return pid, nil
}
