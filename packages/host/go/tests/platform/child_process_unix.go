//go:build !windows

package platform

import (
	"errors"
	"fmt"
	"syscall"
)

// EndChildProcess ends the child process pid with SIGKILL and reaps it. A process that already ended (ESRCH) needs no signal, and
// a child that another wait already reaped (ECHILD) needs no wait. A signal of the Go runtime interrupts the wait with EINTR, and
// the wait starts again.
func EndChildProcess(pid int) error {
	if err := syscall.Kill(pid, syscall.SIGKILL); err != nil && !errors.Is(err, syscall.ESRCH) {
		return fmt.Errorf("end the child process %d: %w", pid, err)
	}
	var status syscall.WaitStatus
	for {
		_, err := syscall.Wait4(pid, &status, 0, nil)
		if errors.Is(err, syscall.EINTR) {
			continue
		}
		if err != nil && !errors.Is(err, syscall.ECHILD) {
			return fmt.Errorf("wait for the child process %d: %w", pid, err)
		}
		return nil
	}
}
